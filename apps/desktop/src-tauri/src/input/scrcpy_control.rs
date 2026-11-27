use crate::adb::{detect_adb_executable, AdbManager, CommandRunner, SystemCommandRunner};
use crate::input::touch_translator::DevicePoint;
use crate::mirror_manager::locate_scrcpy_directory;
use crate::models::{AdbDeviceState, DesktopSettings};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio::time::timeout;

/// Pinned scrcpy v5.0.1 control protocol constants (ControlMessage.java / ControlMessageReader.java).
pub const SCRCPY_CONTROL_VERSION: &str = "5.0.1";
pub const TYPE_INJECT_KEYCODE: u8 = 0;
pub const TYPE_INJECT_TOUCH_EVENT: u8 = 2;

pub const MOTION_ACTION_DOWN: u8 = 0;
pub const MOTION_ACTION_UP: u8 = 1;
pub const MOTION_ACTION_MOVE: u8 = 2;

pub const KEY_ACTION_DOWN: u8 = 0;
pub const KEY_ACTION_UP: u8 = 1;

const CONTROL_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
const DEVICE_SERVER_TMP_PATH: &str = "/data/local/tmp/droidbridge-scrcpy-server.jar";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchDeliveryPacket {
    pub action: u8,
    pub pointer_id: i64,
    pub point: DevicePoint,
    pub pressure: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyDeliveryPacket {
    pub action: u8,
    pub keycode: i32,
    pub repeat: i32,
    pub meta_state: i32,
}

/// Encodes a 32-byte `TYPE_INJECT_TOUCH_EVENT` frame matching scrcpy v5.0.1 `ControlMessageReader`.
pub fn encode_inject_touch_event(packet: &TouchDeliveryPacket) -> [u8; 32] {
    let mut buf = [0u8; 32];
    buf[0] = TYPE_INJECT_TOUCH_EVENT;
    buf[1] = packet.action;
    buf[2..10].copy_from_slice(&packet.pointer_id.to_be_bytes());
    buf[10..14].copy_from_slice(&packet.point.x.to_be_bytes());
    buf[14..18].copy_from_slice(&packet.point.y.to_be_bytes());
    buf[18..20].copy_from_slice(&packet.point.screen_width.to_be_bytes());
    buf[20..22].copy_from_slice(&packet.point.screen_height.to_be_bytes());
    buf[22..24].copy_from_slice(&packet.pressure.to_be_bytes());
    // actionButton (4 bytes) and buttons (4 bytes) remain 0 for touchscreen pointer injection
    buf
}

/// Encodes a 14-byte `TYPE_INJECT_KEYCODE` frame matching scrcpy v5.0.1 `ControlMessageReader`.
pub fn encode_inject_keycode(packet: &KeyDeliveryPacket) -> [u8; 14] {
    let mut buf = [0u8; 14];
    buf[0] = TYPE_INJECT_KEYCODE;
    buf[1] = packet.action;
    buf[2..6].copy_from_slice(&packet.keycode.to_be_bytes());
    buf[6..10].copy_from_slice(&packet.repeat.to_be_bytes());
    buf[10..14].copy_from_slice(&packet.meta_state.to_be_bytes());
    buf
}

pub fn parse_wm_size_output(stdout: &str) -> Option<(u32, u32)> {
    let mut physical: Option<(u32, u32)> = None;
    let mut override_sz: Option<(u32, u32)> = None;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Physical size:") {
            if let Some((w, h)) = parse_wxh(rest.trim()) {
                physical = Some((w, h));
            }
        } else if let Some(rest) = trimmed.strip_prefix("Override size:") {
            if let Some((w, h)) = parse_wxh(rest.trim()) {
                override_sz = Some((w, h));
            }
        }
    }
    override_sz.or(physical)
}

fn parse_wxh(token: &str) -> Option<(u32, u32)> {
    let (w_s, h_s) = token.split_once('x')?;
    let w = w_s.trim().parse::<u32>().ok()?;
    let h = h_s.trim().parse::<u32>().ok()?;
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

pub trait ControlSink: Send + Sync {
    fn send_touch<'a>(
        &'a self,
        packet: TouchDeliveryPacket,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

    fn send_keycode<'a>(
        &'a self,
        packet: KeyDeliveryPacket,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;
}

#[derive(Default)]
pub struct RecordingControlSink {
    pub touch_events: Mutex<Vec<TouchDeliveryPacket>>,
    pub key_events: Mutex<Vec<KeyDeliveryPacket>>,
}

impl ControlSink for RecordingControlSink {
    fn send_touch<'a>(
        &'a self,
        packet: TouchDeliveryPacket,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            self.touch_events.lock().await.push(packet);
            Ok(())
        })
    }

    fn send_keycode<'a>(
        &'a self,
        packet: KeyDeliveryPacket,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            self.key_events.lock().await.push(packet);
            Ok(())
        })
    }
}

struct ScrcpyControlInner {
    stream: Option<TcpStream>,
    server_child: Option<Child>,
    serial: Option<String>,
    local_port: Option<u16>,
    adb_exe: Option<String>,
}

/// Persistent control-only channel backed by pinned scrcpy v5.0.1 server (`video=false audio=false control=true`).
/// Does not invoke per-event `adb shell input` subprocesses and stays independent of companion port 38271.
pub struct ScrcpyControlClient {
    inner: Arc<Mutex<ScrcpyControlInner>>,
}

impl Default for ScrcpyControlClient {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(ScrcpyControlInner {
                stream: None,
                server_child: None,
                serial: None,
                local_port: None,
                adb_exe: None,
            })),
        }
    }
}

impl Drop for ScrcpyControlClient {
    fn drop(&mut self) {
        self.stop_blocking_on_exit();
    }
}

impl ScrcpyControlClient {
    pub async fn is_connected(&self) -> bool {
        self.inner.lock().await.stream.is_some()
    }

    pub async fn query_device_dimensions<R: CommandRunner>(
        &self,
        runner: &R,
        adb_exe: &str,
        serial: &str,
    ) -> Result<(u32, u32), String> {
        let out = runner
            .run(
                adb_exe,
                &[
                    "-s".to_string(),
                    serial.to_string(),
                    "shell".to_string(),
                    "wm".to_string(),
                    "size".to_string(),
                ],
            )
            .await?;
        if !out.success {
            return Err(format!("Failed querying Android display size: {}", out.stderr.trim()));
        }
        parse_wm_size_output(&out.stdout)
            .ok_or_else(|| format!("Could not parse `wm size` output: {}", out.stdout.trim()))
    }

    pub async fn connect(
        &self,
        adb: &AdbManager<SystemCommandRunner>,
        settings: &DesktopSettings,
        resource_dir: Option<&Path>,
        serial: &str,
    ) -> Result<(u32, u32), String> {
        self.disconnect().await;

        let devices = adb.list_devices(settings).await?;
        let target = devices
            .iter()
            .find(|d| d.serial == serial)
            .ok_or_else(|| format!("Device `{serial}` is not connected over ADB."))?;
        if target.state != AdbDeviceState::Device {
            return Err(format!(
                "Device `{serial}` is not authorized for control injection (state: {:?}).",
                target.state
            ));
        }

        let scrcpy_dir = locate_scrcpy_directory(
            settings.scrcpy_path_override.as_deref(),
            resource_dir,
        )
        .ok_or_else(|| "Bundled scrcpy-server was not found.".to_string())?;
        let server_jar = scrcpy_dir.join("scrcpy-server");
        if !server_jar.is_file() {
            return Err(format!(
                "Missing scrcpy-server at `{}`.",
                server_jar.display()
            ));
        }

        let adb_exe = detect_adb_executable(settings.adb_path_override.as_deref())
            .unwrap_or_else(|| scrcpy_dir.join("adb.exe"));
        let adb_str = adb_exe.to_string_lossy().to_string();
        let runner = SystemCommandRunner;

        let (disp_w, disp_h) = self
            .query_device_dimensions(&runner, &adb_str, serial)
            .await?;

        // Push scrcpy-server to device
        let push_out = runner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    serial.to_string(),
                    "push".to_string(),
                    server_jar.to_string_lossy().to_string(),
                    DEVICE_SERVER_TMP_PATH.to_string(),
                ],
            )
            .await?;
        if !push_out.success {
            return Err(format!(
                "Failed pushing scrcpy-server for control channel: {}",
                push_out.stderr.trim()
            ));
        }

        // Choose a free ephemeral local TCP port for control tunnel (independent of 38271)
        let local_port = {
            let probe = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .map_err(|e| format!("Failed allocating local control port: {e}"))?;
            probe
                .local_addr()
                .map_err(|e| format!("Failed reading local port: {e}"))?
                .port()
        };

        let scid_num: u32 = (uuid::Uuid::new_v4().as_u128() as u32) & 0x7fff_ffff;
        let scid_hex = format!("{scid_num:08x}");
        let socket_name = format!("localabstract:scrcpy_{scid_hex}");

        // Forward local TCP port to Android abstract socket
        let fwd_out = runner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    serial.to_string(),
                    "forward".to_string(),
                    format!("tcp:{local_port}"),
                    socket_name,
                ],
            )
            .await?;
        if !fwd_out.success {
            return Err(format!(
                "ADB control forward failed: {}",
                fwd_out.stderr.trim()
            ));
        }

        // Launch control-only scrcpy-server via argument array
        let app_process_args = vec![
            "-s".to_string(),
            serial.to_string(),
            "shell".to_string(),
            format!("CLASSPATH={DEVICE_SERVER_TMP_PATH}"),
            "app_process".to_string(),
            "/".to_string(),
            "com.genymobile.scrcpy.Server".to_string(),
            SCRCPY_CONTROL_VERSION.to_string(),
            format!("scid={scid_hex}"),
            "log_level=info".to_string(),
            "tunnel_forward=true".to_string(),
            "video=false".to_string(),
            "audio=false".to_string(),
            "control=true".to_string(),
            "cleanup=false".to_string(),
            "send_device_meta=false".to_string(),
            "send_dummy_byte=true".to_string(),
        ];

        let mut cmd = Command::new(&adb_str);
        cmd.args(&app_process_args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = runner
                    .run(
                        &adb_str,
                        &[
                            "-s".to_string(),
                            serial.to_string(),
                            "forward".to_string(),
                            "--remove".to_string(),
                            format!("tcp:{local_port}"),
                        ],
                    )
                    .await;
                return Err(format!("Failed spawning scrcpy control server: {e}"));
            }
        };

        // Connect TCP client with retries while app_process binds LocalServerSocket
        let addr = format!("127.0.0.1:{local_port}");
        let mut connected_stream: Option<TcpStream> = None;
        for _ in 0..25 {
            if let Ok(Some(exit_st)) = child.try_wait() {
                let _ = runner
                    .run(
                        &adb_str,
                        &[
                            "-s".to_string(),
                            serial.to_string(),
                            "forward".to_string(),
                            "--remove".to_string(),
                            format!("tcp:{local_port}"),
                        ],
                    )
                    .await;
                return Err(format!(
                    "scrcpy control server exited prematurely ({exit_st})."
                ));
            }
            if let Ok(Ok(mut stream)) = timeout(CONTROL_CONNECT_TIMEOUT, TcpStream::connect(&addr)).await {
                let _ = stream.set_nodelay(true);
                let mut dummy = [0u8; 1];
                if let Ok(Ok(n)) = timeout(std::time::Duration::from_secs(2), stream.read(&mut dummy)).await {
                    if n == 1 {
                        connected_stream = Some(stream);
                        break;
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(120)).await;
        }

        let Some(stream) = connected_stream else {
            let _ = child.kill().await;
            let _ = child.wait().await;
            let _ = runner
                .run(
                    &adb_str,
                    &[
                        "-s".to_string(),
                        serial.to_string(),
                        "forward".to_string(),
                        "--remove".to_string(),
                        format!("tcp:{local_port}"),
                    ],
                )
                .await;
            return Err("Timed out connecting to scrcpy control socket on Android.".to_string());
        };

        let mut guard = self.inner.lock().await;
        guard.stream = Some(stream);
        guard.server_child = Some(child);
        guard.serial = Some(serial.to_string());
        guard.local_port = Some(local_port);
        guard.adb_exe = Some(adb_str);

        Ok((disp_w, disp_h))
    }

    pub async fn disconnect(&self) {
        let (stream, mut child, serial, local_port, adb_exe) = {
            let mut guard = self.inner.lock().await;
            (
                guard.stream.take(),
                guard.server_child.take(),
                guard.serial.take(),
                guard.local_port.take(),
                guard.adb_exe.take(),
            )
        };

        if let Some(mut s) = stream {
            let _ = s.shutdown().await;
        }
        if let Some(ref mut c) = child {
            let _ = c.kill().await;
            let _ = c.wait().await;
        }
        if let (Some(adb), Some(ser), Some(port)) = (adb_exe, serial, local_port) {
            let _ = SystemCommandRunner
                .run(
                    &adb,
                    &[
                        "-s".to_string(),
                        ser,
                        "forward".to_string(),
                        "--remove".to_string(),
                        format!("tcp:{port}"),
                    ],
                )
                .await;
        }
    }

    pub fn stop_blocking_on_exit(&self) {
        if let Ok(mut guard) = self.inner.try_lock() {
            guard.stream.take();
            if let Some(mut child) = guard.server_child.take() {
                let _ = child.start_kill();
            }
            if let (Some(adb), Some(ser), Some(port)) = (
                guard.adb_exe.take(),
                guard.serial.take(),
                guard.local_port.take(),
            ) {
                let mut cmd = std::process::Command::new(adb);
                cmd.args(["-s", &ser, "forward", "--remove", &format!("tcp:{port}")])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                let _ = cmd.status();
            }
        }
    }
}

impl ControlSink for ScrcpyControlClient {
    fn send_touch<'a>(
        &'a self,
        packet: TouchDeliveryPacket,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            let bytes = encode_inject_touch_event(&packet);
            let mut guard = self.inner.lock().await;
            let stream = guard
                .stream
                .as_mut()
                .ok_or_else(|| "Control delivery channel is not connected.".to_string())?;
            stream
                .write_all(&bytes)
                .await
                .map_err(|e| format!("Failed writing touch event to control channel: {e}"))?;
            Ok(())
        })
    }

    fn send_keycode<'a>(
        &'a self,
        packet: KeyDeliveryPacket,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            let bytes = encode_inject_keycode(&packet);
            let mut guard = self.inner.lock().await;
            let stream = guard
                .stream
                .as_mut()
                .ok_or_else(|| "Control delivery channel is not connected.".to_string())?;
            stream
                .write_all(&bytes)
                .await
                .map_err(|e| format!("Failed writing key event to control channel: {e}"))?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_scrcpy_v5_touch_and_keycode_frames_correctly() {
        let touch = TouchDeliveryPacket {
            action: MOTION_ACTION_DOWN,
            pointer_id: 1000,
            point: DevicePoint {
                x: 540,
                y: 1200,
                screen_width: 1080,
                screen_height: 2400,
            },
            pressure: u16::MAX,
        };
        let bytes = encode_inject_touch_event(&touch);
        assert_eq!(bytes[0], TYPE_INJECT_TOUCH_EVENT);
        assert_eq!(bytes[1], MOTION_ACTION_DOWN);
        assert_eq!(i64::from_be_bytes(bytes[2..10].try_into().unwrap()), 1000);
        assert_eq!(i32::from_be_bytes(bytes[10..14].try_into().unwrap()), 540);
        assert_eq!(i32::from_be_bytes(bytes[14..18].try_into().unwrap()), 1200);
        assert_eq!(u16::from_be_bytes(bytes[18..20].try_into().unwrap()), 1080);
        assert_eq!(u16::from_be_bytes(bytes[20..22].try_into().unwrap()), 2400);
        assert_eq!(u16::from_be_bytes(bytes[22..24].try_into().unwrap()), 0xFFFF);

        let key = KeyDeliveryPacket {
            action: KEY_ACTION_DOWN,
            keycode: 4, // KEYCODE_BACK
            repeat: 0,
            meta_state: 0,
        };
        let kbytes = encode_inject_keycode(&key);
        assert_eq!(kbytes[0], TYPE_INJECT_KEYCODE);
        assert_eq!(kbytes[1], KEY_ACTION_DOWN);
        assert_eq!(i32::from_be_bytes(kbytes[2..6].try_into().unwrap()), 4);
    }

    #[test]
    fn parses_wm_size_with_override_precedence() {
        let out = "Physical size: 1080x2400\nOverride size: 720x1600\n";
        assert_eq!(parse_wm_size_output(out), Some((720, 1600)));

        let phys = "Physical size: 1080x2400\n";
        assert_eq!(parse_wm_size_output(phys), Some((1080, 2400)));
    }
}
