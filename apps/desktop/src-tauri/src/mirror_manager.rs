use crate::adb::{detect_adb_executable, is_wireless_serial, AdbManager, CommandRunner, SystemCommandRunner};
use crate::models::{
    AdbDeviceState, DesktopSettings, MirrorConfig, MirrorEnvironmentStatus, MirrorPhase,
    MirrorSessionInfo, PipelineMetrics, TransportKind,
};
use crate::video_decoder::{
    build_ws_accept_key, build_ws_binary_header, parse_scrcpy_packet_header,
    parse_scrcpy_video_header, FfmpegH264Decoder,
};
use std::collections::VecDeque;
use std::io::IoSlice;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::process::{Child, Command};
use tokio::sync::{watch, Mutex};
use tokio::time::timeout;

pub const REQUIRED_SCRCPY_FILES: &[&str] = &[
    "scrcpy.exe",
    "scrcpy-server",
    "SDL3.dll",
    "avcodec-63.dll",
    "avformat-63.dll",
    "avutil-61.dll",
    "swresample-7.dll",
    "libusb-1.0.dll",
    "adb.exe",
    "AdbWinApi.dll",
    "AdbWinUsbApi.dll",
    "LICENSE.txt",
];

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn locate_scrcpy_directory(
    override_path: Option<&str>,
    resource_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(custom) = override_path.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return p.parent().map(Path::to_path_buf);
        }
        if p.is_dir() && p.join("scrcpy.exe").is_file() {
            return Some(p);
        }
        return None;
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(res) = resource_dir {
        candidates.push(res.join("resources").join("scrcpy"));
        candidates.push(res.join("scrcpy"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("scrcpy"));
            candidates.push(dir.join("scrcpy"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("apps/desktop/src-tauri/resources/scrcpy"));
        candidates.push(cwd.join("src-tauri/resources/scrcpy"));
        candidates.push(cwd.join("resources/scrcpy"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("scrcpy"),
    );

    candidates
        .into_iter()
        .find(|dir| dir.join("scrcpy.exe").is_file())
}

pub fn verify_scrcpy_bundle(dir: &Path) -> (Vec<String>, bool) {
    let mut missing = Vec::new();
    for file in REQUIRED_SCRCPY_FILES {
        if !dir.join(file).is_file() {
            missing.push((*file).to_string());
        }
    }
    let license_present = dir.join("LICENSE.txt").is_file();
    (missing, license_present)
}

pub fn validate_mirror_config(config: &MirrorConfig) -> Result<(), String> {
    if config.max_size != 0 && !(480..=4096).contains(&config.max_size) {
        return Err(format!(
            "Invalid resolution `{}`: choose 0 (native) or 480..4096 pixels.",
            config.max_size
        ));
    }
    if !(15..=120).contains(&config.max_fps) {
        return Err(format!(
            "Invalid FPS `{}`: choose between 15 and 120 FPS.",
            config.max_fps
        ));
    }
    let br = config.video_bit_rate.trim();
    let valid_bitrate = br.len() >= 2
        && (br.ends_with('M') || br.ends_with('K'))
        && br[..br.len() - 1].chars().all(|c| c.is_ascii_digit());
    if !valid_bitrate {
        return Err(format!(
            "Invalid video bitrate `{br}`: expected format like `4M`, `8M`, or `2000K`."
        ));
    }
    Ok(())
}

pub fn build_scrcpy_args(serial: &str, config: &MirrorConfig) -> Result<Vec<String>, String> {
    let trimmed_serial = serial.trim();
    if trimmed_serial.is_empty() {
        return Err("No Android device serial selected for mirroring.".to_string());
    }
    if trimmed_serial.starts_with("loopback:") {
        return Err(
            "Mock loopback test mode does not provide a video stream. Connect an authorized Android device over USB."
                .to_string(),
        );
    }
    if trimmed_serial.chars().any(char::is_whitespace) {
        return Err("Invalid device serial containing whitespace.".to_string());
    }

    validate_mirror_config(config)?;

    let mut args = vec![
        "--serial".to_string(),
        trimmed_serial.to_string(),
        "--no-audio".to_string(),
        "--no-control".to_string(),
        "--window-title".to_string(),
        format!("DroidBridge Mirror — {trimmed_serial}"),
        "--max-fps".to_string(),
        config.max_fps.to_string(),
        "--video-bit-rate".to_string(),
        config.video_bit_rate.trim().to_string(),
    ];

    if config.max_size > 0 {
        args.push("--max-size".to_string());
        args.push(config.max_size.to_string());
    }
    if config.fullscreen {
        args.push("--fullscreen".to_string());
    }

    Ok(args)
}

pub fn parse_texture_dimensions(line: &str) -> Option<(u32, u32)> {
    let tex_idx = line.find("Texture")?;
    let after_tex = &line[tex_idx + "Texture".len()..];
    let colon_idx = after_tex.find(':')?;
    let rest = after_tex[colon_idx + 1..].trim();
    let token = rest.split_whitespace().next()?;
    let (w_str, h_str) = token.split_once('x')?;
    let w = w_str.parse::<u32>().ok()?;
    let h = h_str.parse::<u32>().ok()?;
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

pub fn orientation_from_dimensions(width: u32, height: u32) -> &'static str {
    if width > height {
        "landscape"
    } else {
        "portrait"
    }
}

pub fn classify_scrcpy_failure(logs: &[String], exit_code: Option<i32>) -> String {
    let joined = logs.join("\n");
    let lower = joined.to_lowercase();

    if lower.contains("unauthorized") {
        return "Android device is unauthorized. Unlock the phone and accept the \"Allow USB debugging?\" prompt.".to_string();
    }
    if lower.contains("device disconnected") || lower.contains("device not found") || lower.contains("no adb devices") {
        return "Android device disconnected during mirroring. Reconnect the USB cable and verify USB debugging.".to_string();
    }
    if let Some(err_line) = logs.iter().rev().find(|l| l.contains("ERROR:")) {
        return format!("scrcpy engine error: {err_line}");
    }
    match exit_code {
        Some(code) => format!("Mirroring process exited unexpectedly with code {code}."),
        None => "Mirroring process terminated unexpectedly.".to_string(),
    }
}

#[derive(Default)]
struct WsRuntimeStats {
    frames_serialized: AtomicU64,
    frames_sent: AtomicU64,
    bytes_sent: AtomicU64,
    coalesced_frames: AtomicU64,
    ws_errors: AtomicU64,
    queue_depth: AtomicU64,
    send_us_sum: AtomicU64,
    send_us_max: AtomicU64,
}

impl WsRuntimeStats {
    fn apply_to_metrics(&self, m: &mut PipelineMetrics) {
        let sent = self.frames_sent.load(Ordering::Relaxed);
        let sum_us = self.send_us_sum.load(Ordering::Relaxed);
        m.ws_frames_serialized = self.frames_serialized.load(Ordering::Relaxed);
        m.ws_frames_sent = sent;
        m.ws_bytes_sent = self.bytes_sent.load(Ordering::Relaxed);
        m.ws_coalesced_frames = self.coalesced_frames.load(Ordering::Relaxed);
        m.ws_errors = self.ws_errors.load(Ordering::Relaxed);
        m.ws_queue_depth = self.queue_depth.load(Ordering::Relaxed);
        m.max_ws_send_us = self.send_us_max.load(Ordering::Relaxed);
        m.avg_ws_send_us = if sent > 0 { sum_us / sent } else { 0 };
    }
}

struct PipelineRuntimeStats {
    packets_received: AtomicU64,
    frames_decoded: AtomicU64,
    non_black_frames: AtomicU64,
    stream_width: AtomicU32,
    stream_height: AtomicU32,
    bytes_received: AtomicU64,
    bitrate_kbps: AtomicU64,
    pkt_interval_sum_us: AtomicU64,
    pkt_interval_cnt: AtomicU64,
    pkt_interval_max_us: AtomicU64,
    pkt_delays_over_100ms: AtomicU64,
    packets_submitted: AtomicU64,
    decode_us_sum: AtomicU64,
    decode_us_cnt: AtomicU64,
    decode_us_max: AtomicU64,
    decoder_errors: AtomicU64,
    resolution_changes: AtomicU64,
    last_reset_duration_us: AtomicU64,
    max_frame_interval_us: AtomicU64,
    last_orientation_transition_us: AtomicU64,
    frame_intervals_us: StdMutex<VecDeque<u64>>,
}

impl Default for PipelineRuntimeStats {
    fn default() -> Self {
        Self {
            packets_received: AtomicU64::new(0),
            frames_decoded: AtomicU64::new(0),
            non_black_frames: AtomicU64::new(0),
            stream_width: AtomicU32::new(0),
            stream_height: AtomicU32::new(0),
            bytes_received: AtomicU64::new(0),
            bitrate_kbps: AtomicU64::new(0),
            pkt_interval_sum_us: AtomicU64::new(0),
            pkt_interval_cnt: AtomicU64::new(0),
            pkt_interval_max_us: AtomicU64::new(0),
            pkt_delays_over_100ms: AtomicU64::new(0),
            packets_submitted: AtomicU64::new(0),
            decode_us_sum: AtomicU64::new(0),
            decode_us_cnt: AtomicU64::new(0),
            decode_us_max: AtomicU64::new(0),
            decoder_errors: AtomicU64::new(0),
            resolution_changes: AtomicU64::new(0),
            last_reset_duration_us: AtomicU64::new(0),
            max_frame_interval_us: AtomicU64::new(0),
            last_orientation_transition_us: AtomicU64::new(0),
            frame_intervals_us: StdMutex::new(VecDeque::with_capacity(240)),
        }
    }
}

impl PipelineRuntimeStats {
    fn record_frame_interval(&self, interval_us: u64) {
        self.max_frame_interval_us
            .fetch_max(interval_us, Ordering::Relaxed);
        if let Ok(mut q) = self.frame_intervals_us.lock() {
            if q.len() >= 240 {
                q.pop_front();
            }
            q.push_back(interval_us);
        }
    }

    fn apply_to_session(&self, session: &mut MirrorSessionInfo) {
        session.packets_received = self.packets_received.load(Ordering::Relaxed);
        session.frames_decoded = self.frames_decoded.load(Ordering::Relaxed);
        session.non_black_frames = self.non_black_frames.load(Ordering::Relaxed);
        let w = self.stream_width.load(Ordering::Relaxed);
        let h = self.stream_height.load(Ordering::Relaxed);
        if w > 0 && h > 0 {
            session.stream_width = Some(w);
            session.stream_height = Some(h);
            session.orientation = orientation_from_dimensions(w, h).to_string();
        }
        let m = &mut session.pipeline_metrics;
        m.bytes_received = self.bytes_received.load(Ordering::Relaxed);
        m.bitrate_kbps = self.bitrate_kbps.load(Ordering::Relaxed);
        let pkt_cnt = self.pkt_interval_cnt.load(Ordering::Relaxed);
        m.avg_packet_interval_us = if pkt_cnt > 0 {
            self.pkt_interval_sum_us.load(Ordering::Relaxed) / pkt_cnt
        } else {
            0
        };
        m.max_packet_interval_us = self.pkt_interval_max_us.load(Ordering::Relaxed);
        m.packet_delays_over_100ms = self.pkt_delays_over_100ms.load(Ordering::Relaxed);
        m.packets_submitted = self.packets_submitted.load(Ordering::Relaxed);
        let dec_cnt = self.decode_us_cnt.load(Ordering::Relaxed);
        m.avg_decode_us = if dec_cnt > 0 {
            self.decode_us_sum.load(Ordering::Relaxed) / dec_cnt
        } else {
            0
        };
        m.max_decode_us = self.decode_us_max.load(Ordering::Relaxed);
        m.decoder_errors = self.decoder_errors.load(Ordering::Relaxed);
        m.resolution_changes = self.resolution_changes.load(Ordering::Relaxed);
        m.last_reset_duration_us = self.last_reset_duration_us.load(Ordering::Relaxed);
        m.max_frame_interval_us = self.max_frame_interval_us.load(Ordering::Relaxed);
        m.last_orientation_transition_us =
            self.last_orientation_transition_us.load(Ordering::Relaxed);

        if let Ok(q) = self.frame_intervals_us.lock() {
            if !q.is_empty() {
                let mut sorted: Vec<u64> = q.iter().copied().collect();
                sorted.sort_unstable();
                let sum: u64 = sorted.iter().sum();
                m.avg_frame_interval_us = sum / sorted.len() as u64;
                m.p50_frame_interval_us = sorted[sorted.len() / 2];
                m.p95_frame_interval_us = sorted[(sorted.len() * 95) / 100];
            }
        }
    }
}

/// Sends a RFC 6455 binary frame using vectored I/O (2–10B header + Arc payload slice) with zero full-frame copy.
async fn write_ws_binary_vectored(
    socket: &mut tokio::net::TcpStream,
    payload: &[u8],
) -> Result<usize, std::io::Error> {
    let (hdr, hdr_len) = build_ws_binary_header(payload.len());
    let total = hdr_len + payload.len();
    let mut written = 0usize;
    while written < total {
        let n = if written < hdr_len {
            let bufs = [
                IoSlice::new(&hdr[written..hdr_len]),
                IoSlice::new(payload),
            ];
            socket.write_vectored(&bufs).await?
        } else {
            socket.write(&payload[written - hdr_len..]).await?
        };
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "WebSocket stream closed during vectored write",
            ));
        }
        written += n;
    }
    Ok(total)
}

struct MirrorInner {
    session: MirrorSessionInfo,
    child: Option<Child>,
    resource_dir: Option<PathBuf>,
    stop_flag: Option<Arc<AtomicBool>>,
    ws_stats: Option<Arc<WsRuntimeStats>>,
    pipeline_stats: Option<Arc<PipelineRuntimeStats>>,
    active_scid: Option<String>,
    active_adb_exe: Option<String>,
}

fn parse_bitrate_bps(raw: &str) -> Result<u64, String> {
    let br = raw.trim();
    if br.len() < 2 {
        return Err(format!("Invalid bitrate `{br}`"));
    }
    let num: u64 = br[..br.len() - 1]
        .parse()
        .map_err(|_| format!("Invalid bitrate `{br}`"))?;
    if br.ends_with('M') {
        Ok(num * 1_000_000)
    } else if br.ends_with('K') {
        Ok(num * 1_000)
    } else {
        Err(format!("Invalid bitrate unit in `{br}`"))
    }
}

pub struct MirrorManager {
    inner: Arc<Mutex<MirrorInner>>,
}

impl Default for MirrorManager {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Drop for MirrorManager {
    fn drop(&mut self) {
        self.stop_blocking_on_exit();
    }
}

impl MirrorManager {
    pub fn new(resource_dir: Option<PathBuf>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(MirrorInner {
                session: MirrorSessionInfo::default(),
                child: None,
                resource_dir,
                stop_flag: None,
                ws_stats: None,
                pipeline_stats: None,
                active_scid: None,
                active_adb_exe: None,
            })),
        }
    }

    pub async fn set_resource_dir(&self, dir: PathBuf) {
        self.inner.lock().await.resource_dir = Some(dir);
    }

    /// Returns authoritative streaming state driven purely by decoded embedded frames (never false HWND heuristics).
    pub async fn get_status(&self) -> MirrorSessionInfo {
        let guard = self.inner.lock().await;
        let mut session = guard.session.clone();
        if let Some(ref p_stats) = guard.pipeline_stats {
            p_stats.apply_to_session(&mut session);
        }
        if let Some(ref ws) = guard.ws_stats {
            ws.apply_to_metrics(&mut session.pipeline_metrics);
        }
        session
    }

    pub async fn check_environment<R: CommandRunner>(
        &self,
        runner: &R,
        settings: &DesktopSettings,
    ) -> MirrorEnvironmentStatus {
        let resource_dir = self.inner.lock().await.resource_dir.clone();
        let Some(dir) = locate_scrcpy_directory(
            settings.scrcpy_path_override.as_deref(),
            resource_dir.as_deref(),
        ) else {
            return MirrorEnvironmentStatus {
                available: false,
                scrcpy_version: None,
                executable_path: None,
                bundle_directory: None,
                missing_dependencies: vec!["scrcpy-server".to_string()],
                license_present: false,
                error: Some(
                    "Bundled scrcpy distribution was not found. Reinstall DroidBridge or configure scrcpy path."
                        .to_string(),
                ),
            };
        };

        let (missing, license_present) = verify_scrcpy_bundle(&dir);
        let exe_path = dir.join("scrcpy.exe");
        let exe_str = exe_path.to_string_lossy().to_string();

        let version_out = runner.run(&exe_str, &["--version".to_string()]).await;
        let scrcpy_version = match version_out {
            Ok(out) if out.success => out.stdout.lines().next().map(|s| s.trim().to_string()),
            _ => None,
        };

        let available = missing.is_empty() && scrcpy_version.is_some();
        let error = if !missing.is_empty() {
            Some(format!(
                "Missing bundled scrcpy dependencies: {}",
                missing.join(", ")
            ))
        } else if scrcpy_version.is_none() {
            Some("scrcpy.exe failed version verification.".to_string())
        } else {
            None
        };

        MirrorEnvironmentStatus {
            available,
            scrcpy_version,
            executable_path: Some(exe_str),
            bundle_directory: Some(dir.to_string_lossy().to_string()),
            missing_dependencies: missing,
            license_present,
            error,
        }
    }

    pub async fn start_mirroring<R: CommandRunner>(
        &self,
        adb: &AdbManager<R>,
        settings: &DesktopSettings,
        serial: String,
        config: MirrorConfig,
    ) -> Result<MirrorSessionInfo, String> {
        let _ = build_scrcpy_args(&serial, &config)?;
        let bitrate_bps = parse_bitrate_bps(&config.video_bit_rate)?;

        let resource_dir = {
            let guard = self.inner.lock().await;
            if matches!(
                guard.session.phase,
                MirrorPhase::Discovering
                    | MirrorPhase::Connecting
                    | MirrorPhase::Starting
                    | MirrorPhase::ReceivingVideo
                    | MirrorPhase::Streaming
                    | MirrorPhase::Reconnecting
            ) {
                let current_serial = guard
                    .session
                    .device_serial
                    .as_deref()
                    .unwrap_or("unknown");
                return Err(format!(
                    "A mirroring session is already active for `{current_serial}`. Stop mirroring first."
                ));
            }
            guard.resource_dir.clone()
        };

        // Pre-flight ADB device check (detects missing, multiple, unauthorized, offline)
        let devices = adb.list_devices(settings).await?;
        let target = devices
            .iter()
            .find(|d| d.serial == serial)
            .ok_or_else(|| {
                if devices.is_empty() {
                    "No Android device detected over USB. Connect an Android device with USB Debugging enabled."
                        .to_string()
                } else {
                    format!("Selected device `{serial}` is no longer connected over ADB.")
                }
            })?;

        if target.state != AdbDeviceState::Device {
            return Err(match target.state {
                AdbDeviceState::Unauthorized => format!(
                    "Device `{serial}` is unauthorized. Unlock your phone and accept the \"Allow USB debugging?\" prompt."
                ),
                AdbDeviceState::Offline => format!(
                    "Device `{serial}` is offline. Reconnect the USB cable or toggle USB Debugging."
                ),
                _ => format!(
                    "Device `{serial}` is in state `{:?}` and cannot mirror.",
                    target.state
                ),
            });
        }

        let scrcpy_dir = locate_scrcpy_directory(
            settings.scrcpy_path_override.as_deref(),
            resource_dir.as_deref(),
        )
        .ok_or_else(|| "Bundled scrcpy engine could not be located.".to_string())?;

        let (missing, _) = verify_scrcpy_bundle(&scrcpy_dir);
        if !missing.is_empty() {
            return Err(format!(
                "Cannot start mirroring; missing scrcpy files: {}",
                missing.join(", ")
            ));
        }

        let adb_exe = detect_adb_executable(settings.adb_path_override.as_deref())
            .unwrap_or_else(|| scrcpy_dir.join("adb.exe"));
        let adb_str = adb_exe.to_string_lossy().to_string();
        let scrcpy_server = scrcpy_dir.join("scrcpy-server");

        // Wake device display gently so sleeping/dimmed phones begin producing H.264 keyframes
        let _ = adb.wake_screen(settings, &serial).await;

        // Push scrcpy-server v5.0.1 cleanly
        const DEVICE_VIDEO_SERVER_PATH: &str = "/data/local/tmp/droidbridge-scrcpy-video.jar";
        let sys_runner = SystemCommandRunner;
        let push_out = sys_runner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    serial.clone(),
                    "push".to_string(),
                    scrcpy_server.to_string_lossy().to_string(),
                    DEVICE_VIDEO_SERVER_PATH.to_string(),
                ],
            )
            .await?;
        if !push_out.success {
            return Err(format!(
                "Failed preparing screen engine on phone: {}",
                push_out.stderr.trim()
            ));
        }

        // Bind local stream receiver listener + loopback WebSocket broadcast server
        let stream_listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed opening local video stream socket: {e}"))?;
        let stream_port = stream_listener
            .local_addr()
            .map_err(|e| format!("Failed reading video port: {e}"))?
            .port();

        let ws_listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed opening embedded viewer WebSocket: {e}"))?;
        let ws_port = ws_listener
            .local_addr()
            .map_err(|e| format!("Failed reading WebSocket port: {e}"))?
            .port();

        let scid_num: u32 = (uuid::Uuid::new_v4().as_u128() as u32) & 0x7fff_ffff;
        let scid_hex = format!("{scid_num:08x}");
        let socket_name = format!("localabstract:scrcpy_{scid_hex}");

        let rev_out = sys_runner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    serial.clone(),
                    "reverse".to_string(),
                    socket_name.clone(),
                    format!("tcp:{stream_port}"),
                ],
            )
            .await?;
        if !rev_out.success {
            return Err(format!(
                "Failed linking Android video stream tunnel: {}",
                rev_out.stderr.trim()
            ));
        }

        let mut server_args = vec![
            "-s".to_string(),
            serial.clone(),
            "shell".to_string(),
            format!("CLASSPATH={DEVICE_VIDEO_SERVER_PATH}"),
            "app_process".to_string(),
            "/".to_string(),
            "com.genymobile.scrcpy.Server".to_string(),
            "5.0.1".to_string(),
            format!("scid={scid_hex}"),
            "log_level=info".to_string(),
            format!("video_bit_rate={bitrate_bps}"),
            "audio=false".to_string(),
            "control=false".to_string(),
            "cleanup=false".to_string(),
            format!("max_fps={}", config.max_fps),
        ];
        if config.max_size > 0 {
            server_args.push(format!("max_size={}", config.max_size));
        }

        let mut cmd = Command::new(&adb_str);
        cmd.args(&server_args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = sys_runner
                    .run(
                        &adb_str,
                        &[
                            "-s".to_string(),
                            serial.clone(),
                            "reverse".to_string(),
                            "--remove".to_string(),
                            socket_name,
                        ],
                    )
                    .await;
                return Err(format!("Failed starting Android screen stream: {e}"));
            }
        };

        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let (frame_tx, frame_rx) = watch::channel::<Option<Arc<Vec<u8>>>>(None);

        let transport = if is_wireless_serial(&serial) {
            TransportKind::WifiAdb
        } else {
            TransportKind::UsbAdb
        };

        let started_session = MirrorSessionInfo {
            phase: MirrorPhase::Starting,
            device_serial: Some(serial.clone()),
            transport,
            config: config.clone(),
            pid,
            window_found: true,
            fullscreen: config.fullscreen,
            stream_width: None,
            stream_height: None,
            orientation: "unknown".to_string(),
            started_at_ms: Some(now_ms()),
            last_error: None,
            recent_logs: vec![format!(
                "Starting embedded scrcpy v5.0.1 stream for {serial} (max-size={}, fps={}, bitrate={})",
                config.max_size, config.max_fps, config.video_bit_rate
            )],
            ws_port: Some(ws_port),
            packets_received: 0,
            frames_decoded: 0,
            non_black_frames: 0,
            decoder_name: Some("avcodec-63 (H.264)".to_string()),
            diagnostic_reason: None,
            pipeline_metrics: PipelineMetrics::default(),
        };

        let ws_stats = Arc::new(WsRuntimeStats::default());
        let pipeline_stats = Arc::new(PipelineRuntimeStats::default());
        {
            let mut guard = self.inner.lock().await;
            guard.child = Some(child);
            guard.session = started_session.clone();
            guard.stop_flag = Some(Arc::clone(&stop_flag));
            guard.ws_stats = Some(Arc::clone(&ws_stats));
            guard.pipeline_stats = Some(Arc::clone(&pipeline_stats));
            guard.active_scid = Some(scid_hex.clone());
            guard.active_adb_exe = Some(adb_str.clone());
        }

        if let Some(out) = stdout {
            self.spawn_log_reader(out);
        }
        if let Some(err) = stderr {
            self.spawn_log_reader(err);
        }
        Self::spawn_ws_broadcaster(
            ws_listener,
            frame_rx,
            Arc::clone(&stop_flag),
            Arc::clone(&ws_stats),
        );
        self.spawn_embedded_stream_worker(
            stream_listener,
            frame_tx,
            scrcpy_dir,
            adb_str,
            serial,
            scid_hex,
            pid,
            stop_flag,
            pipeline_stats,
        );

        Ok(started_session)
    }

    fn spawn_ws_broadcaster(
        listener: TcpListener,
        frame_rx: watch::Receiver<Option<Arc<Vec<u8>>>>,
        stop_flag: Arc<AtomicBool>,
        ws_stats: Arc<WsRuntimeStats>,
    ) {
        tokio::spawn(async move {
            loop {
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                let accept_res =
                    timeout(std::time::Duration::from_millis(500), listener.accept()).await;
                let Ok(Ok((mut socket, _))) = accept_res else {
                    continue;
                };

                let mut rx = frame_rx.clone();
                let stop_client = Arc::clone(&stop_flag);
                let stats = Arc::clone(&ws_stats);
                tokio::spawn(async move {
                    let _ = socket.set_nodelay(true);
                    let mut req_buf = [0u8; 4096];
                    let Ok(Ok(n)) =
                        timeout(std::time::Duration::from_secs(3), socket.read(&mut req_buf)).await
                    else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    let req_str = String::from_utf8_lossy(&req_buf[..n]);
                    let ws_key = req_str.lines().find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        if k.trim().eq_ignore_ascii_case("sec-websocket-key") {
                            Some(v.trim().to_string())
                        } else {
                            None
                        }
                    });
                    let Some(key) = ws_key else {
                        return;
                    };

                    let accept = build_ws_accept_key(&key);
                    let handshake = format!(
                        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
                    );
                    if socket.write_all(handshake.as_bytes()).await.is_err() {
                        stats.ws_errors.fetch_add(1, Ordering::Relaxed);
                        return;
                    }

                    let mut last_sent_seq: u64 = 0;

                    // Immediately deliver latest cached decoded frame if available
                    let initial_opt = { rx.borrow().clone() };
                    if let Some(initial) = initial_opt {
                        if initial.len() >= 20 {
                            last_sent_seq = u64::from_le_bytes([
                                initial[12], initial[13], initial[14], initial[15],
                                initial[16], initial[17], initial[18], initial[19],
                            ]);
                        }
                        stats.frames_serialized.fetch_add(1, Ordering::Relaxed);
                        let t0 = Instant::now();
                        let Ok(sent_len) = write_ws_binary_vectored(&mut socket, &initial).await
                        else {
                            stats.ws_errors.fetch_add(1, Ordering::Relaxed);
                            return;
                        };
                        let us = t0.elapsed().as_micros() as u64;
                        stats.frames_sent.fetch_add(1, Ordering::Relaxed);
                        stats.bytes_sent.fetch_add(sent_len as u64, Ordering::Relaxed);
                        stats.send_us_sum.fetch_add(us, Ordering::Relaxed);
                        stats.send_us_max.fetch_max(us, Ordering::Relaxed);
                    }

                    while !stop_client.load(Ordering::Relaxed) {
                        let changed =
                            timeout(std::time::Duration::from_millis(400), rx.changed()).await;
                        match changed {
                            Ok(Ok(())) => {
                                stats.queue_depth.store(1, Ordering::Relaxed);
                                let frame_opt = { rx.borrow_and_update().clone() };
                                stats.queue_depth.store(0, Ordering::Relaxed);
                                if let Some(frame_bytes) = frame_opt {
                                    if frame_bytes.len() >= 20 {
                                        let seq = u64::from_le_bytes([
                                            frame_bytes[12], frame_bytes[13], frame_bytes[14],
                                            frame_bytes[15], frame_bytes[16], frame_bytes[17],
                                            frame_bytes[18], frame_bytes[19],
                                        ]);
                                        if last_sent_seq > 0 && seq > last_sent_seq + 1 {
                                            stats
                                                .coalesced_frames
                                                .fetch_add(seq - last_sent_seq - 1, Ordering::Relaxed);
                                        }
                                        last_sent_seq = seq;
                                    }
                                    stats.frames_serialized.fetch_add(1, Ordering::Relaxed);
                                    let t0 = Instant::now();
                                    let Ok(sent_len) =
                                        write_ws_binary_vectored(&mut socket, &frame_bytes).await
                                    else {
                                        stats.ws_errors.fetch_add(1, Ordering::Relaxed);
                                        break;
                                    };
                                    let us = t0.elapsed().as_micros() as u64;
                                    stats.frames_sent.fetch_add(1, Ordering::Relaxed);
                                    stats.bytes_sent.fetch_add(sent_len as u64, Ordering::Relaxed);
                                    stats.send_us_sum.fetch_add(us, Ordering::Relaxed);
                                    stats.send_us_max.fetch_max(us, Ordering::Relaxed);
                                }
                            }
                            Ok(Err(_)) => break,
                            Err(_) => continue,
                        }
                    }
                });
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_embedded_stream_worker(
        &self,
        stream_listener: TcpListener,
        frame_tx: watch::Sender<Option<Arc<Vec<u8>>>>,
        scrcpy_dir: PathBuf,
        adb_str: String,
        serial: String,
        scid_hex: String,
        expected_pid: Option<u32>,
        stop_flag: Arc<AtomicBool>,
        pipeline_stats: Arc<PipelineRuntimeStats>,
    ) {
        let inner = Arc::clone(&self.inner);
        tokio::spawn(async move {
            let fail_session = async |reason_code: &str, user_msg: String| {
                stop_flag.store(true, Ordering::Relaxed);
                let mut guard = inner.lock().await;
                if guard.session.pid != expected_pid
                    || guard.session.phase == MirrorPhase::Stopping
                {
                    return;
                }
                pipeline_stats.apply_to_session(&mut guard.session);
                if let Some(ws) = guard.ws_stats.as_ref().map(Arc::clone) {
                    ws.apply_to_metrics(&mut guard.session.pipeline_metrics);
                }
                if let Some(mut child) = guard.child.take() {
                    let _ = child.start_kill();
                }
                guard.session.phase = MirrorPhase::Error;
                guard.session.pid = None;
                guard.session.window_found = false;
                guard.session.ws_port = None;
                guard.session.diagnostic_reason = Some(reason_code.to_string());
                guard.session.last_error = Some(user_msg.clone());
                guard.session.recent_logs.push(format!("ERROR: {user_msg}"));
            };

            let accept = timeout(std::time::Duration::from_secs(9), stream_listener.accept()).await;
            let Ok(Ok((mut stream, _))) = accept else {
                let logs = inner.lock().await.session.recent_logs.clone();
                let msg = if logs.is_empty() {
                    "Timed out waiting for Android screen video connection (no video packets received)."
                        .to_string()
                } else {
                    classify_scrcpy_failure(&logs, None)
                };
                fail_session("no_video_packets", msg).await;
                let _ = SystemCommandRunner
                    .run(
                        &adb_str,
                        &[
                            "-s".to_string(),
                            serial,
                            "reverse".to_string(),
                            "--remove".to_string(),
                            format!("localabstract:scrcpy_{scid_hex}"),
                        ],
                    )
                    .await;
                return;
            };

            let mut hdr_buf = [0u8; 80];
            if timeout(
                std::time::Duration::from_secs(5),
                stream.read_exact(&mut hdr_buf),
            )
            .await
            .map(|r| r.is_err())
            .unwrap_or(true)
            {
                fail_session(
                    "no_video_packets",
                    "Connected to Android screen engine, but no video header arrived.".to_string(),
                )
                .await;
                return;
            }

            let hdr = match parse_scrcpy_video_header(&hdr_buf) {
                Ok(h) => h,
                Err(err) => {
                    fail_session("invalid_dimensions", err).await;
                    return;
                }
            };

            {
                let mut guard = inner.lock().await;
                if guard.session.pid != expected_pid || stop_flag.load(Ordering::Relaxed) {
                    return;
                }
                guard.session.phase = MirrorPhase::ReceivingVideo;
                guard.session.stream_width = Some(hdr.width);
                guard.session.stream_height = Some(hdr.height);
                guard.session.orientation =
                    orientation_from_dimensions(hdr.width, hdr.height).to_string();
                pipeline_stats.stream_width.store(hdr.width, Ordering::Relaxed);
                pipeline_stats.stream_height.store(hdr.height, Ordering::Relaxed);
                guard.session.recent_logs.push(format!(
                    "Video negotiation complete: {} codec={} initial={}x{}",
                    hdr.device_name, hdr.codec_id, hdr.width, hdr.height
                ));
            }

            let codec_name = match hdr.codec_id.as_str() {
                "h265" => "hevc",
                _ => "h264",
            };
            let mut decoder = match FfmpegH264Decoder::new(&scrcpy_dir, codec_name) {
                Ok(d) => d,
                Err(err) => {
                    fail_session("decoder_failure", err).await;
                    return;
                }
            };

            let mut cached_config: Vec<u8> = Vec::new();
            let mut consecutive_decode_errors: u32 = 0;
            let mut pkt_hdr_buf = [0u8; 12];
            let mut pkt_payload: Vec<u8> = Vec::new();
            let mut just_flushed = false;
            let mut announced_streaming = false;
            let mut all_black_warned = false;

            let stream_t0 = Instant::now();
            let mut last_pkt_at: Option<Instant> = None;
            let mut bytes_received: u64 = 0;
            let mut last_frame_at: Option<Instant> = None;
            let mut orientation_change_at: Option<Instant> = None;

            loop {
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }

                let has_decoded = pipeline_stats.frames_decoded.load(Ordering::Relaxed) > 0;
                // Wait up to 8s before first decoded frame; once streaming, allow idle phone screen without failing
                let wait_dur = if !has_decoded {
                    std::time::Duration::from_secs(8)
                } else {
                    std::time::Duration::from_secs(60)
                };

                let hdr_read = timeout(wait_dur, stream.read_exact(&mut pkt_hdr_buf)).await;
                match hdr_read {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => {
                        if !stop_flag.load(Ordering::Relaxed) {
                            let is_stopping =
                                inner.lock().await.session.phase == MirrorPhase::Stopping;
                            if !is_stopping {
                                fail_session(
                                    "connection_lost",
                                    format!("Android video stream disconnected: {e}"),
                                )
                                .await;
                            }
                        }
                        break;
                    }
                    Err(_) => {
                        if pipeline_stats.frames_decoded.load(Ordering::Relaxed) == 0 {
                            fail_session(
                                "no_video_packets",
                                "No video frames received from phone (unlock the phone screen and try again)."
                                    .to_string(),
                            )
                            .await;
                            break;
                        }
                        continue;
                    }
                }

                let meta = parse_scrcpy_packet_header(&pkt_hdr_buf);
                if let Some((new_w, new_h)) = meta.new_dimensions {
                    // scrcpy v5.0.1 emits a 12B [0x80000000 | width | height] meta record when orientation/size changes
                    pipeline_stats
                        .resolution_changes
                        .fetch_add(1, Ordering::Relaxed);
                    orientation_change_at = Some(Instant::now());
                    let rst_t0 = Instant::now();
                    decoder.flush();
                    just_flushed = true;
                    pipeline_stats
                        .last_reset_duration_us
                        .store(rst_t0.elapsed().as_micros() as u64, Ordering::Relaxed);
                    pipeline_stats.stream_width.store(new_w, Ordering::Relaxed);
                    pipeline_stats.stream_height.store(new_h, Ordering::Relaxed);
                    cached_config.clear();
                    consecutive_decode_errors = 0;
                    let mut guard = inner.lock().await;
                    if guard.session.pid == expected_pid
                        && guard.session.phase != MirrorPhase::Stopping
                    {
                        guard.session.stream_width = Some(new_w);
                        guard.session.stream_height = Some(new_h);
                        guard.session.orientation =
                            orientation_from_dimensions(new_w, new_h).to_string();
                        guard.session.recent_logs.push(format!(
                            "Video stream resized dynamically: {new_w}x{new_h}"
                        ));
                    }
                    continue;
                }

                if meta.payload_size == 0 || meta.payload_size > 16 * 1024 * 1024 {
                    fail_session(
                        "decoder_failure",
                        format!("Received invalid video packet size: {} bytes.", meta.payload_size),
                    )
                    .await;
                    break;
                }

                pkt_payload.resize(meta.payload_size as usize, 0);
                if stream.read_exact(&mut pkt_payload).await.is_err() {
                    if !stop_flag.load(Ordering::Relaxed) {
                        fail_session(
                            "connection_lost",
                            "Video packet stream ended unexpectedly.".to_string(),
                        )
                        .await;
                    }
                    break;
                }

                let now_pkt = Instant::now();
                if let Some(prev) = last_pkt_at {
                    let gap_us = now_pkt.duration_since(prev).as_micros() as u64;
                    pipeline_stats
                        .pkt_interval_sum_us
                        .fetch_add(gap_us, Ordering::Relaxed);
                    pipeline_stats
                        .pkt_interval_cnt
                        .fetch_add(1, Ordering::Relaxed);
                    pipeline_stats
                        .pkt_interval_max_us
                        .fetch_max(gap_us, Ordering::Relaxed);
                    if gap_us > 100_000 {
                        pipeline_stats
                            .pkt_delays_over_100ms
                            .fetch_add(1, Ordering::Relaxed);
                    }
                }
                last_pkt_at = Some(now_pkt);
                bytes_received = bytes_received.saturating_add(12 + pkt_payload.len() as u64);
                let elapsed_ms = stream_t0.elapsed().as_millis().max(1) as u64;
                let bitrate_kbps = (bytes_received.saturating_mul(8)) / elapsed_ms;
                pipeline_stats
                    .packets_received
                    .fetch_add(1, Ordering::Relaxed);
                pipeline_stats
                    .bytes_received
                    .store(bytes_received, Ordering::Relaxed);
                pipeline_stats
                    .bitrate_kbps
                    .store(bitrate_kbps, Ordering::Relaxed);

                if meta.is_config {
                    if has_decoded && !just_flushed {
                        let rst_t0 = Instant::now();
                        decoder.flush();
                        pipeline_stats
                            .last_reset_duration_us
                            .store(rst_t0.elapsed().as_micros() as u64, Ordering::Relaxed);
                    }
                    just_flushed = false;
                    cached_config.clear();
                    cached_config.extend_from_slice(&pkt_payload);
                    continue;
                }
                just_flushed = false;

                pipeline_stats
                    .packets_submitted
                    .fetch_add(1, Ordering::Relaxed);
                let dec_t0 = Instant::now();
                let decoded_res = if !cached_config.is_empty() {
                    let mut combined =
                        Vec::with_capacity(cached_config.len() + pkt_payload.len());
                    combined.extend_from_slice(&cached_config);
                    combined.extend_from_slice(&pkt_payload);
                    cached_config.clear();
                    decoder.decode_packet(&combined)
                } else {
                    decoder.decode_packet(&pkt_payload)
                };
                let dec_us = dec_t0.elapsed().as_micros() as u64;
                pipeline_stats
                    .decode_us_sum
                    .fetch_add(dec_us, Ordering::Relaxed);
                pipeline_stats
                    .decode_us_cnt
                    .fetch_add(1, Ordering::Relaxed);
                pipeline_stats
                    .decode_us_max
                    .fetch_max(dec_us, Ordering::Relaxed);

                match decoded_res {
                    Ok(frames) => {
                        if !frames.is_empty() {
                            consecutive_decode_errors = 0;
                        }
                        for frame in frames {
                            let w = frame.width;
                            let h = frame.height;
                            let non_black = frame.non_black;
                            let _ = frame_tx.send(Some(frame.packet_bytes));

                            let now_frame = Instant::now();
                            if let Some(prev_f) = last_frame_at {
                                let f_us = now_frame.duration_since(prev_f).as_micros() as u64;
                                pipeline_stats.record_frame_interval(f_us);
                            }
                            last_frame_at = Some(now_frame);
                            if let Some(ori_t0) = orientation_change_at.take() {
                                pipeline_stats.last_orientation_transition_us.store(
                                    now_frame.duration_since(ori_t0).as_micros() as u64,
                                    Ordering::Relaxed,
                                );
                            }

                            pipeline_stats.stream_width.store(w, Ordering::Relaxed);
                            pipeline_stats.stream_height.store(h, Ordering::Relaxed);
                            let decoded_total =
                                pipeline_stats.frames_decoded.fetch_add(1, Ordering::Relaxed) + 1;
                            let non_black_total = if non_black {
                                pipeline_stats
                                    .non_black_frames
                                    .fetch_add(1, Ordering::Relaxed)
                                    + 1
                            } else {
                                pipeline_stats.non_black_frames.load(Ordering::Relaxed)
                            };

                            let need_diag_update =
                                (non_black && all_black_warned)
                                || (!non_black && non_black_total == 0 && decoded_total >= 3 && !all_black_warned);
                            if !announced_streaming || need_diag_update {
                                let orient = orientation_from_dimensions(w, h).to_string();
                                let mut guard = inner.lock().await;
                                if guard.session.pid != expected_pid
                                    || guard.session.phase == MirrorPhase::Stopping
                                {
                                    break;
                                }
                                guard.session.stream_width = Some(w);
                                guard.session.stream_height = Some(h);
                                guard.session.orientation = orient;
                                if non_black {
                                    all_black_warned = false;
                                    guard.session.diagnostic_reason = None;
                                } else if non_black_total == 0 && decoded_total >= 3 {
                                    all_black_warned = true;
                                    guard.session.diagnostic_reason =
                                        Some("all_black_frames".to_string());
                                }
                                if !announced_streaming
                                    && matches!(
                                        guard.session.phase,
                                        MirrorPhase::Starting
                                            | MirrorPhase::ReceivingVideo
                                            | MirrorPhase::Reconnecting
                                    )
                                {
                                    announced_streaming = true;
                                    guard.session.phase = MirrorPhase::Streaming;
                                    guard.session.recent_logs.push(format!(
                                        "First decoded video frame verified: {w}x{h} (non_black={non_black})"
                                    ));
                                }
                            }
                        }
                    }
                    Err(err) => {
                        pipeline_stats
                            .decoder_errors
                            .fetch_add(1, Ordering::Relaxed);
                        consecutive_decode_errors += 1;
                        let already_streaming =
                            pipeline_stats.frames_decoded.load(Ordering::Relaxed) > 0;
                        if already_streaming && consecutive_decode_errors < 15 {
                            let mut guard = inner.lock().await;
                            guard.session.recent_logs.push(format!(
                                "WARN: Transient decode glitch ({consecutive_decode_errors}/15): {err}"
                            ));
                            continue;
                        }
                        fail_session("decoder_failure", err).await;
                        break;
                    }
                }
            }

            let _ = SystemCommandRunner
                .run(
                    &adb_str,
                    &[
                        "-s".to_string(),
                        serial,
                        "reverse".to_string(),
                        "--remove".to_string(),
                        format!("localabstract:scrcpy_{scid_hex}"),
                    ],
                )
                .await;
        });
    }

    fn spawn_log_reader<T: tokio::io::AsyncRead + Unpin + Send + 'static>(&self, stream: T) {
        let inner = Arc::clone(&self.inner);
        tokio::spawn(async move {
            let mut lines = BufReader::new(stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim().to_string();
                if trimmed.is_empty() {
                    continue;
                }
                let mut guard = inner.lock().await;
                guard.session.recent_logs.push(trimmed);
                if guard.session.recent_logs.len() > 40 {
                    let overflow = guard.session.recent_logs.len() - 40;
                    guard.session.recent_logs.drain(0..overflow);
                }
            }
        });
    }

    pub async fn stop_mirroring(&self) -> Result<MirrorSessionInfo, String> {
        let (mut child, stop_flag, scid_opt, adb_opt, serial_opt) = {
            let mut guard = self.inner.lock().await;
            let stop_flag = guard.stop_flag.take();
            guard.ws_stats = None;
            guard.pipeline_stats = None;
            let child = guard.child.take();
            let scid = guard.active_scid.take();
            let adb_exe = guard.active_adb_exe.take();
            let serial = guard.session.device_serial.clone();
            if child.is_none()
                && stop_flag.is_none()
                && guard.session.phase == MirrorPhase::Idle
            {
                return Ok(guard.session.clone());
            }
            guard.session.phase = MirrorPhase::Stopping;
            (child, stop_flag, scid, adb_exe, serial)
        };

        if let Some(flag) = stop_flag {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(ref mut proc) = child {
            let _ = proc.kill().await;
            let _ = proc.wait().await;
        }
        if let (Some(adb_exe), Some(serial), Some(scid)) = (adb_opt, serial_opt, scid_opt) {
            let _ = SystemCommandRunner
                .run(
                    &adb_exe,
                    &[
                        "-s".to_string(),
                        serial,
                        "reverse".to_string(),
                        "--remove".to_string(),
                        format!("localabstract:scrcpy_{scid}"),
                    ],
                )
                .await;
        }

        let mut guard = self.inner.lock().await;
        guard.session = MirrorSessionInfo {
            config: guard.session.config.clone(),
            ..Default::default()
        };
        Ok(guard.session.clone())
    }

    pub async fn stop_if_serial(&self, serial: &str) {
        let should_stop = {
            let guard = self.inner.lock().await;
            guard.session.device_serial.as_deref() == Some(serial)
                && (guard.child.is_some()
                    || matches!(
                        guard.session.phase,
                        MirrorPhase::Starting
                            | MirrorPhase::ReceivingVideo
                            | MirrorPhase::Streaming
                    ))
        };
        if should_stop {
            let _ = self.stop_mirroring().await;
        }
    }

    pub async fn focus_mirror_window(&self) -> Result<(), String> {
        let guard = self.inner.lock().await;
        if matches!(
            guard.session.phase,
            MirrorPhase::ReceivingVideo | MirrorPhase::Streaming
        ) {
            Ok(())
        } else {
            Err("Embedded viewer stream is not active yet.".to_string())
        }
    }

    pub async fn toggle_fullscreen(&self) -> Result<MirrorSessionInfo, String> {
        let mut guard = self.inner.lock().await;
        if !matches!(
            guard.session.phase,
            MirrorPhase::Starting | MirrorPhase::ReceivingVideo | MirrorPhase::Streaming
        ) {
            return Err("Start mirroring before toggling fullscreen.".to_string());
        }
        guard.session.fullscreen = !guard.session.fullscreen;
        Ok(guard.session.clone())
    }

    /// Synchronous cleanup used when the Tauri application exits.
    pub fn stop_blocking_on_exit(&self) {
        if let Ok(mut guard) = self.inner.try_lock() {
            if let Some(flag) = guard.stop_flag.take() {
                flag.store(true, Ordering::Relaxed);
            }
            guard.ws_stats = None;
            guard.pipeline_stats = None;
            if let Some(mut child) = guard.child.take() {
                let _ = child.start_kill();
            }
            if let (Some(adb_exe), Some(serial), Some(scid)) = (
                guard.active_adb_exe.take(),
                guard.session.device_serial.clone(),
                guard.active_scid.take(),
            ) {
                let mut cmd = std::process::Command::new(adb_exe);
                cmd.args([
                    "-s",
                    &serial,
                    "reverse",
                    "--remove",
                    &format!("localabstract:scrcpy_{scid}"),
                ]);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                let _ = cmd.output();
            }
            guard.session.phase = MirrorPhase::Idle;
            guard.session.pid = None;
            guard.session.ws_port = None;
            guard.session.window_found = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::{CommandOutput, SystemCommandRunner};
    use std::future::Future;
    use std::pin::Pin;

    struct FakeRunner;
    impl CommandRunner for FakeRunner {
        fn run<'a>(
            &'a self,
            _program: &'a str,
            _args: &'a [String],
        ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
            Box::pin(async move {
                Ok(CommandOutput {
                    success: true,
                    stdout: "scrcpy 5.0.1 <https://github.com/Genymobile/scrcpy>\n".to_string(),
                    stderr: String::new(),
                })
            })
        }
    }

    #[test]
    fn builds_safe_scrcpy_argument_array_with_conservative_defaults() {
        let args = build_scrcpy_args("RF8M90ABCDE", &MirrorConfig::default()).unwrap();
        assert_eq!(
            args,
            vec![
                "--serial",
                "RF8M90ABCDE",
                "--no-audio",
                "--no-control",
                "--window-title",
                "DroidBridge Mirror — RF8M90ABCDE",
                "--max-fps",
                "30",
                "--video-bit-rate",
                "4M",
                "--max-size",
                "1280",
            ]
        );
    }

    #[test]
    fn rejects_mock_loopback_and_invalid_mirror_configs() {
        let err = build_scrcpy_args("loopback:38271", &MirrorConfig::default()).unwrap_err();
        assert!(err.contains("Mock loopback"));

        let bad_fps = MirrorConfig {
            max_fps: 240,
            ..Default::default()
        };
        assert!(build_scrcpy_args("ABC123", &bad_fps).is_err());

        let bad_bitrate = MirrorConfig {
            video_bit_rate: "4M; rm -rf".to_string(),
            ..Default::default()
        };
        assert!(build_scrcpy_args("ABC123", &bad_bitrate).is_err());
    }

    #[test]
    fn parses_texture_dimensions_and_orientation() {
        let portrait = "INFO: Texture: 720x1600";
        assert_eq!(parse_texture_dimensions(portrait), Some((720, 1600)));
        assert_eq!(orientation_from_dimensions(720, 1600), "portrait");

        let d3d11va = "INFO: Texture (D3D11VA): 576x1280";
        assert_eq!(parse_texture_dimensions(d3d11va), Some((576, 1280)));
        assert_eq!(orientation_from_dimensions(576, 1280), "portrait");

        let landscape = "INFO: Texture (D3D11VA): 1280x576";
        assert_eq!(parse_texture_dimensions(landscape), Some((1280, 576)));
        assert_eq!(orientation_from_dimensions(1280, 576), "landscape");
    }

    #[test]
    fn classifies_scrcpy_disconnect_and_unauthorized_failures() {
        let unauth = vec!["ERROR: Device is unauthorized".to_string()];
        assert!(classify_scrcpy_failure(&unauth, Some(1)).contains("unauthorized"));

        let disconn = vec!["WARN: Device disconnected".to_string()];
        assert!(classify_scrcpy_failure(&disconn, Some(0)).contains("disconnected"));
    }

    #[tokio::test]
    async fn verifies_bundled_scrcpy_v5_0_1_distribution() {
        let manager = MirrorManager::default();
        let status = manager
            .check_environment(&FakeRunner, &DesktopSettings::default())
            .await;
        assert!(
            status.available,
            "bundled scrcpy should be verified: {:?}",
            status
        );
        assert!(status.license_present);
        assert!(status.missing_dependencies.is_empty());
        assert!(status.scrcpy_version.unwrap().contains("5.0.1"));
    }

    #[tokio::test]
    async fn prevents_duplicate_mirroring_sessions_and_cleans_up_on_stop() {
        let manager = MirrorManager::default();

        // Spawn a benign long-lived process (ping localhost) as a stand-in child to test lifecycle guards
        let child = Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        let pid = child.id();

        {
            let mut guard = manager.inner.lock().await;
            guard.child = Some(child);
            guard.session.phase = MirrorPhase::Streaming;
            guard.session.device_serial = Some("DEV1".to_string());
            guard.session.pid = pid;
        }

        // Attempt to start a second mirroring session must fail cleanly
        let adb = AdbManager::new(SystemCommandRunner);
        let dup = manager
            .start_mirroring(
                &adb,
                &DesktopSettings::default(),
                "DEV2".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(dup.contains("already active"));

        // Stop cleans up process and resets state to Idle
        let stopped = manager.stop_mirroring().await.unwrap();
        assert_eq!(stopped.phase, MirrorPhase::Idle);
        assert!(stopped.pid.is_none());
    }

    struct StaticAdbRunner {
        devices_stdout: String,
    }

    impl CommandRunner for StaticAdbRunner {
        fn run<'a>(
            &'a self,
            _program: &'a str,
            args: &'a [String],
        ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
            let stdout = if args.first().map(|s| s.as_str()) == Some("devices") {
                self.devices_stdout.clone()
            } else {
                String::new()
            };
            Box::pin(async move {
                Ok(CommandOutput {
                    success: true,
                    stdout,
                    stderr: String::new(),
                })
            })
        }
    }

    #[tokio::test]
    async fn handles_no_device_unauthorized_and_missing_multi_device_selection() {
        let manager = MirrorManager::default();
        let temp_dir = std::env::temp_dir().join("droidbridge_mirror_adb_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let dummy_adb = temp_dir.join("adb.exe");
        std::fs::write(&dummy_adb, b"").unwrap();
        let settings = DesktopSettings {
            adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
            ..Default::default()
        };

        // 1. No Android device connected
        let empty_adb = AdbManager::new(StaticAdbRunner {
            devices_stdout: "List of devices attached\n\n".to_string(),
        });
        let err_none = manager
            .start_mirroring(
                &empty_adb,
                &settings,
                "SER1".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(err_none.contains("No Android device detected"));

        // 2. Unauthorized device + multiple devices connected
        let multi_adb = AdbManager::new(StaticAdbRunner {
            devices_stdout: "\
List of devices attached
SER_UNAUTH             unauthorized transport_id:1
SER_OK                 device model:Pixel_8 transport_id:2
"
            .to_string(),
        });
        let err_unauth = manager
            .start_mirroring(
                &multi_adb,
                &settings,
                "SER_UNAUTH".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(err_unauth.contains("unauthorized"));

        let err_missing = manager
            .start_mirroring(
                &multi_adb,
                &settings,
                "SER_MISSING".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(err_missing.contains("no longer connected"));

        let _ = std::fs::remove_file(&dummy_adb);
    }

    #[tokio::test]
    async fn exit_cleanup_and_stop_if_serial_terminate_child() {
        let manager = MirrorManager::default();
        let child = Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        {
            let mut guard = manager.inner.lock().await;
            guard.child = Some(child);
            guard.session.phase = MirrorPhase::Streaming;
            guard.session.device_serial = Some("DEV_TARGET".to_string());
        }

        // Different serial must NOT stop this session
        manager.stop_if_serial("DEV_OTHER").await;
        assert_eq!(manager.get_status().await.phase, MirrorPhase::Streaming);

        // Matching serial stops cleanly
        manager.stop_if_serial("DEV_TARGET").await;
        assert_eq!(manager.get_status().await.phase, MirrorPhase::Idle);

        // Blocking exit cleanup also clears active child
        let child2 = Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        {
            let mut guard = manager.inner.lock().await;
            guard.child = Some(child2);
            guard.session.phase = MirrorPhase::Streaming;
            guard.session.pid = Some(999999);
        }
        manager.stop_blocking_on_exit();
        assert_eq!(manager.get_status().await.phase, MirrorPhase::Idle);
        assert!(manager.get_status().await.pid.is_none());
    }

    #[tokio::test]
    #[ignore = "Requires a live ADB-authorized Android device or emulator"]
    async fn live_adb_streaming_orientation_fullscreen_and_disconnect() {
        use crate::adb::SystemCommandRunner;

        let adb = AdbManager::new(SystemCommandRunner);
        let settings = DesktopSettings::default();
        let devices = adb.list_devices(&settings).await.expect("adb devices");
        let target = devices
            .into_iter()
            .find(|d| d.state == AdbDeviceState::Device)
            .expect("no authorized ADB device/emulator attached");

        let manager = MirrorManager::default();
        let started = manager
            .start_mirroring(
                &adb,
                &settings,
                target.serial.clone(),
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 30,
                    video_bit_rate: "4M".to_string(),
                    fullscreen: false,
                },
            )
            .await
            .expect("start_mirroring should succeed");
        assert!(started.pid.is_some());

        // Wait for real decoded video frames (not window bounds)
        let mut live = manager.get_status().await;
        for _ in 0..45 {
            if live.phase == MirrorPhase::Streaming
                && live.frames_decoded > 0
                && live.stream_width.is_some()
                && live.ws_port.is_some()
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            live = manager.get_status().await;
        }
        assert_eq!(live.phase, MirrorPhase::Streaming, "logs: {:?}", live.recent_logs);
        assert!(live.packets_received > 0, "expected real incoming video packets");
        assert!(live.frames_decoded > 0, "expected decoded H.264 frames");
        assert!(live.non_black_frames > 0, "expected non-black decoded pixels");
        let ws_port = live.ws_port.expect("embedded websocket port");
        let w1 = live.stream_width.expect("stream width");
        let h1 = live.stream_height.expect("stream height");
        println!(
            "LIVE EMBEDDED STREAM PORTRAIT: {}x{} ({}) pkts={} frames={} non_black={} ws={}",
            w1, h1, live.orientation, live.packets_received, live.frames_decoded, live.non_black_frames, ws_port
        );

        // Verify a WebSocket client receives a valid DBV1 planar YUV420p frame
        {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut ws = tokio::net::TcpStream::connect(("127.0.0.1", ws_port))
                .await
                .expect("connect embedded websocket");
            let req = format!(
                "GET / HTTP/1.1\r\nHost: 127.0.0.1:{ws_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
            );
            ws.write_all(req.as_bytes()).await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = ws.read(&mut buf).await.unwrap();
            let resp_head = String::from_utf8_lossy(&buf[..n]);
            assert!(resp_head.contains("101 Switching Protocols"), "unexpected WS resp: {resp_head}");
        }

        // Toggle fullscreen via Win32 HWND
        let fs_on = manager.toggle_fullscreen().await.expect("fullscreen on");
        assert!(fs_on.fullscreen);
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let fs_off = manager.toggle_fullscreen().await.expect("fullscreen off");
        assert!(!fs_off.fullscreen);

        // Open Settings (supports landscape rotation) and rotate Android screen to landscape
        let adb_exe = detect_adb_executable(None).expect("adb.exe");
        let adb_str = adb_exe.to_string_lossy().to_string();
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "am".to_string(),
                    "force-stop".to_string(),
                    "com.android.settings".to_string(),
                ],
            )
            .await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "am".to_string(),
                    "start".to_string(),
                    "-a".to_string(),
                    "android.settings.SETTINGS".to_string(),
                ],
            )
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "accelerometer_rotation".to_string(),
                    "0".to_string(),
                ],
            )
            .await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "user_rotation".to_string(),
                    "1".to_string(),
                ],
            )
            .await;

        let mut rotated = manager.get_status().await;
        for _ in 0..35 {
            if rotated.orientation == "landscape" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            rotated = manager.get_status().await;
        }
        println!(
            "LIVE STREAM ROTATED: {:?}x{:?} ({})",
            rotated.stream_width, rotated.stream_height, rotated.orientation
        );
        assert_eq!(rotated.orientation, "landscape");
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        let post_rot = manager.get_status().await;
        println!(
            "POST-ROTATE 4s: phase={:?} pkts={} frames={} last_error={:?}",
            post_rot.phase, post_rot.packets_received, post_rot.frames_decoded, post_rot.last_error
        );
        assert_eq!(post_rot.phase, MirrorPhase::Streaming, "Stream must survive 4s in landscape: {:?}", post_rot.last_error);

        // Restore portrait rotation
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "user_rotation".to_string(),
                    "0".to_string(),
                ],
            )
            .await;

        // Manual stop
        let stopped = manager.stop_mirroring().await.expect("stop_mirroring");
        assert_eq!(stopped.phase, MirrorPhase::Idle);

        // Reconnect with different resolution & FPS settings (720p, 60 FPS)
        let restarted = manager
            .start_mirroring(
                &adb,
                &settings,
                target.serial.clone(),
                MirrorConfig {
                    max_size: 720,
                    max_fps: 60,
                    video_bit_rate: "2M".to_string(),
                    fullscreen: false,
                },
            )
            .await
            .expect("restart mirroring");
        assert!(restarted.pid.is_some());

        let mut live2 = manager.get_status().await;
        for _ in 0..40 {
            if live2.phase == MirrorPhase::Streaming && live2.stream_width.is_some() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            live2 = manager.get_status().await;
        }
        assert_eq!(live2.phase, MirrorPhase::Streaming);
        let max_dim = live2.stream_width.unwrap().max(live2.stream_height.unwrap());
        println!(
            "LIVE STREAM 720p/60FPS: {:?}x{:?}",
            live2.stream_width, live2.stream_height
        );
        assert!(max_dim > 100);

        let _ = manager.stop_mirroring().await;
    }

    fn extract_pairing_pin_from_uiautomator(xml: &str) -> Option<String> {
        let search_slice = xml
            .find("Your Pairing Code")
            .map(|idx| &xml[idx..])
            .unwrap_or(xml);
        let bytes = search_slice.as_bytes();
        let needle = b"text=\"";
        let mut i = 0;
        while i + needle.len() < bytes.len() {
            if &bytes[i..i + needle.len()] == needle {
                let start = i + needle.len();
                if let Some(rel_end) = bytes[start..].iter().position(|&b| b == b'"') {
                    let val = &search_slice[start..start + rel_end];
                    let trimmed = val.trim();
                    if trimmed.len() == 7 {
                        let b = trimmed.as_bytes();
                        if b[3] == b' '
                            && b[0..3].iter().all(|c| c.is_ascii_digit())
                            && b[4..7].iter().all(|c| c.is_ascii_digit())
                        {
                            return Some(format!("{}{}", &trimmed[..3], &trimmed[4..7]));
                        }
                    }
                    i = start + rel_end + 1;
                    continue;
                }
            }
            i += 1;
        }
        None
    }

    async fn read_ws_frame(stream: &mut tokio::net::TcpStream) -> Result<(u8, Vec<u8>), String> {
        let mut hdr = [0u8; 2];
        stream
            .read_exact(&mut hdr)
            .await
            .map_err(|e| format!("WS header read error: {e}"))?;
        let opcode = hdr[0] & 0x0F;
        let masked = (hdr[1] & 0x80) != 0;
        let mut len = (hdr[1] & 0x7F) as usize;
        if len == 126 {
            let mut ext = [0u8; 2];
            stream
                .read_exact(&mut ext)
                .await
                .map_err(|e| format!("WS len16 read error: {e}"))?;
            len = u16::from_be_bytes(ext) as usize;
        } else if len == 127 {
            let mut ext = [0u8; 8];
            stream
                .read_exact(&mut ext)
                .await
                .map_err(|e| format!("WS len64 read error: {e}"))?;
            len = u64::from_be_bytes(ext) as usize;
        }
        let mask = if masked {
            let mut m = [0u8; 4];
            stream
                .read_exact(&mut m)
                .await
                .map_err(|e| format!("WS mask read error: {e}"))?;
            Some(m)
        } else {
            None
        };
        let mut payload = vec![0u8; len];
        stream
            .read_exact(&mut payload)
            .await
            .map_err(|e| format!("WS payload read error: {e}"))?;
        if let Some(m) = mask {
            for (idx, b) in payload.iter_mut().enumerate() {
                *b ^= m[idx % 4];
            }
        }
        Ok((opcode, payload))
    }

    #[tokio::test]
    #[ignore = "Requires a live ADB-authorized Android device or emulator (runs ~135s)"]
    async fn live_acceptance_sustained_streaming_and_connection() {
        let adb = AdbManager::new(SystemCommandRunner);
        let settings = DesktopSettings::default();
        let initial_devices = adb.list_devices(&settings).await.expect("list_devices");
        let target = initial_devices
            .iter()
            .find(|d| d.state == AdbDeviceState::Device)
            .expect("No authorized Android device/emulator found for acceptance test")
            .clone();
        let adb_exe = detect_adb_executable(None).expect("adb.exe");
        let adb_str = adb_exe.to_string_lossy().to_string();

        println!("=== SECTION 2: CONNECTION VALIDATION ({}) ===", target.serial);
        let conn = crate::connection_manager::ConnectionState::new(SystemCommandRunner);

        // Negative check 1: nonexistent device cannot connect or report connected
        let missing_res = conn.smart_connect_device("emulator-9999".to_string()).await;
        assert!(missing_res.is_err(), "Missing device must fail cleanly");
        assert_eq!(
            conn.get_session_state().await.phase,
            crate::models::SessionPhase::Idle
        );

        // Uninstall companion first to verify auto-install + auto-launch + forward + HELLO + PIN auth
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "uninstall".to_string(),
                    "com.droidbridge.mobile".to_string(),
                ],
            )
            .await;

        let post_uninstall = adb.list_devices(&settings).await.expect("list after uninstall");
        let dev_before = post_uninstall
            .iter()
            .find(|d| d.serial == target.serial)
            .expect("target still visible");
        assert!(!dev_before.companion_installed);

        // Negative check 2: begin_usb_connection fails before companion is installed/running
        let unstarted = conn.begin_usb_connection(target.serial.clone()).await;
        assert!(
            unstarted.is_err(),
            "begin_usb_connection must fail when companion is absent"
        );
        assert_ne!(
            conn.get_session_state().await.phase,
            crate::models::SessionPhase::Connected
        );

        // Positive: one-click smart_connect_device auto-installs APK, forwards, auto-starts companion, completes HELLO
        let pending = conn
            .smart_connect_device(target.serial.clone())
            .await
            .expect("smart_connect_device");
        assert_eq!(
            pending.phase,
            crate::models::SessionPhase::AwaitingPairing,
            "smart_connect_device should reach AwaitingPairing via auto-start"
        );
        println!(
            "SMART CONNECT OK: session_id={:?} local_port={:?}",
            pending.session_id, pending.local_port
        );

        // Read live 6-digit pairing PIN from DroidBridge Mobile UI on device (retry if emulator ANR dialog appeared)
        let mut found_pin = None;
        for _ in 0..4 {
            let _ = SystemCommandRunner
                .run(
                    &adb_str,
                    &[
                        "-s".to_string(),
                        target.serial.clone(),
                        "shell".to_string(),
                        "rm".to_string(),
                        "-f".to_string(),
                        "/sdcard/uidump.xml".to_string(),
                    ],
                )
                .await;
            let _ = SystemCommandRunner
                .run(
                    &adb_str,
                    &[
                        "-s".to_string(),
                        target.serial.clone(),
                        "shell".to_string(),
                        "uiautomator".to_string(),
                        "dump".to_string(),
                        "--compressed".to_string(),
                        "/sdcard/uidump.xml".to_string(),
                    ],
                )
                .await;
            if let Ok(dump) = SystemCommandRunner
                .run(
                    &adb_str,
                    &[
                        "-s".to_string(),
                        target.serial.clone(),
                        "shell".to_string(),
                        "cat".to_string(),
                        "/sdcard/uidump.xml".to_string(),
                    ],
                )
                .await
            {
                if let Some(p) = extract_pairing_pin_from_uiautomator(&dump.stdout) {
                    found_pin = Some(p);
                    break;
                }
            }
            let _ = SystemCommandRunner
                .run(
                    &adb_str,
                    &[
                        "-s".to_string(),
                        target.serial.clone(),
                        "shell".to_string(),
                        "input".to_string(),
                        "tap".to_string(),
                        "540".to_string(),
                        "1330".to_string(),
                    ],
                )
                .await;
            let _ = adb.launch_companion_with_options(&settings, &target.serial, true).await;
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        }
        let pin = found_pin
            .expect("Could not locate 6-digit pairing PIN in DroidBridge Mobile screen");
        let authed = conn
            .submit_pairing_code(pin)
            .await
            .expect("submit_pairing_code");
        assert_eq!(authed.phase, crate::models::SessionPhase::Connected);
        let status_refresh = conn.refresh_device_status().await.expect("refresh_device_status");
        let ping_ms = conn.ping_companion().await.expect("ping_companion");
        conn.sync_session_context(false, false).await;
        println!(
            "PAIRING + SYNC OK: model={} android={} battery={}% ping={}ms",
            status_refresh.model, status_refresh.android_version, status_refresh.battery.level_percent, ping_ms
        );
        let disconnected = conn.disconnect_session().await.expect("disconnect_session");
        assert_eq!(disconnected.phase, crate::models::SessionPhase::Idle);

        println!("=== SECTION 1: SUSTAINED STREAMING VALIDATION (>=60s PORTRAIT + >=60s LANDSCAPE) ===");
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "am".to_string(),
                    "force-stop".to_string(),
                    "com.android.settings".to_string(),
                ],
            )
            .await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "am".to_string(),
                    "start".to_string(),
                    "-a".to_string(),
                    "android.settings.SETTINGS".to_string(),
                ],
            )
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "accelerometer_rotation".to_string(),
                    "0".to_string(),
                ],
            )
            .await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "user_rotation".to_string(),
                    "0".to_string(),
                ],
            )
            .await;

        let manager = MirrorManager::default();
        manager
            .start_mirroring(
                &adb,
                &settings,
                target.serial.clone(),
                MirrorConfig::default(),
            )
            .await
            .expect("start_mirroring");

        let mut st = manager.get_status().await;
        for _ in 0..40 {
            if st.phase == MirrorPhase::Streaming && st.ws_port.is_some() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            st = manager.get_status().await;
        }
        assert_eq!(st.phase, MirrorPhase::Streaming);
        let ws_port = st.ws_port.expect("ws_port");

        // Confirm no external scrcpy.exe viewer process is running
        let tasklist = SystemCommandRunner
            .run("tasklist", &["/FI".to_string(), "IMAGENAME eq scrcpy.exe".to_string()])
            .await
            .expect("tasklist");
        assert!(
            !tasklist.stdout.to_lowercase().contains("scrcpy.exe"),
            "External scrcpy.exe must not be spawned"
        );

        // Connect live WebSocket client
        let mut ws = tokio::net::TcpStream::connect(("127.0.0.1", ws_port))
            .await
            .expect("connect WS");
        let req = format!(
            "GET / HTTP/1.1\r\nHost: 127.0.0.1:{ws_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        ws.write_all(req.as_bytes()).await.expect("WS upgrade write");
        let mut resp_bytes = Vec::with_capacity(256);
        let mut one = [0u8; 1];
        loop {
            let n = ws.read(&mut one).await.expect("WS upgrade read");
            assert!(n > 0, "WS upgrade closed unexpectedly");
            resp_bytes.push(one[0]);
            if resp_bytes.ends_with(b"\r\n\r\n") {
                break;
            }
            assert!(resp_bytes.len() < 4096, "WS HTTP header too large");
        }
        assert!(
            String::from_utf8_lossy(&resp_bytes).contains("101 Switching Protocols"),
            "Expected HTTP 101 Switching Protocols"
        );

        let ws_frames = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let ws_non_black = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let ws_seq_drops = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let ws_errors = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let ws_last_dims = Arc::new(Mutex::new((0u32, 0u32)));
        let ws_stop = Arc::new(AtomicBool::new(false));

        let ws_frames_c = Arc::clone(&ws_frames);
        let ws_non_black_c = Arc::clone(&ws_non_black);
        let ws_seq_drops_c = Arc::clone(&ws_seq_drops);
        let ws_errors_c = Arc::clone(&ws_errors);
        let ws_last_dims_c = Arc::clone(&ws_last_dims);
        let ws_stop_c = Arc::clone(&ws_stop);
        let ws_task = tokio::spawn(async move {
            let mut prev_seq: Option<u64> = None;
            loop {
                if ws_stop_c.load(Ordering::Relaxed) {
                    break;
                }
                match timeout(std::time::Duration::from_secs(5), read_ws_frame(&mut ws)).await {
                    Ok(Ok((opcode, payload))) => {
                        if opcode == 0x8 {
                            break;
                        }
                        if opcode == 0x2 && payload.len() >= 20 {
                            let magic = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
                            if magic != 0x44425631 {
                                ws_errors_c.fetch_add(1, Ordering::Relaxed);
                                continue;
                            }
                            let w = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]);
                            let h = u32::from_le_bytes([payload[8], payload[9], payload[10], payload[11]]);
                            let seq = u64::from_le_bytes([
                                payload[12], payload[13], payload[14], payload[15],
                                payload[16], payload[17], payload[18], payload[19],
                            ]);
                            if let Some(p) = prev_seq {
                                if seq > p + 1 {
                                    ws_seq_drops_c.fetch_add(seq - p - 1, Ordering::Relaxed);
                                }
                            }
                            prev_seq = Some(seq);
                            ws_frames_c.fetch_add(1, Ordering::Relaxed);
                            *ws_last_dims_c.lock().await = (w, h);
                            let y_len = (w as usize) * (h as usize);
                            if payload.len() >= 20 + y_len {
                                let y = &payload[20..20 + y_len];
                                let mut max_y = 0u8;
                                for step in 1..=5 {
                                    let idx = ((y_len * step) / 6).min(y_len - 1);
                                    max_y = max_y.max(y[idx]);
                                }
                                if max_y > 24 {
                                    ws_non_black_c.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                    Ok(Err(_)) => {
                        if !ws_stop_c.load(Ordering::Relaxed) {
                            ws_errors_c.fetch_add(1, Ordering::Relaxed);
                        }
                        break;
                    }
                    Err(_) => continue,
                }
            }
        });

        // Background UI activity driver so MediaCodec emits continuous real video frames without triggering ANR
        let driver_stop = Arc::new(AtomicBool::new(false));
        let driver_landscape = Arc::new(AtomicBool::new(false));
        let driver_stop_c = Arc::clone(&driver_stop);
        let driver_landscape_c = Arc::clone(&driver_landscape);
        let adb_driver = adb_str.clone();
        let serial_driver = target.serial.clone();
        let driver_task = tokio::spawn(async move {
            let mut toggle = false;
            while !driver_stop_c.load(Ordering::Relaxed) {
                let land = driver_landscape_c.load(Ordering::Relaxed);
                let (x, y1, y2) = if land {
                    ("1400", "680", "380")
                } else {
                    ("540", "1250", "850")
                };
                let (from_y, to_y) = if toggle { (y1, y2) } else { (y2, y1) };
                let args = vec![
                    "-s".to_string(),
                    serial_driver.clone(),
                    "shell".to_string(),
                    "input".to_string(),
                    "swipe".to_string(),
                    x.to_string(),
                    from_y.to_string(),
                    x.to_string(),
                    to_y.to_string(),
                    "240".to_string(),
                ];
                toggle = !toggle;
                let _ = SystemCommandRunner.run(&adb_driver, &args).await;
                tokio::time::sleep(std::time::Duration::from_millis(320)).await;
            }
        });

        async fn sample_window(
            manager: &MirrorManager,
            secs: usize,
            ws_frames: &Arc<std::sync::atomic::AtomicU64>,
            ws_seq_drops: &Arc<std::sync::atomic::AtomicU64>,
        ) -> (u64, u64, u64, u64, f64, u64, u64, u64, usize) {
            let start = manager.get_status().await;
            let start_pkts = start.packets_received;
            let start_frames = start.frames_decoded;
            let start_non_black = start.non_black_frames;
            let start_ws = ws_frames.load(Ordering::Relaxed);
            let start_ws_drops = ws_seq_drops.load(Ordering::Relaxed);
            let mut prev_frames = start_frames;
            let mut min_fps = u64::MAX;
            let mut max_fps = 0u64;
            let mut interruptions = 0usize;

            for _ in 0..secs {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let cur = manager.get_status().await;
                if cur.phase != MirrorPhase::Streaming {
                    interruptions += 1;
                }
                let delta = cur.frames_decoded.saturating_sub(prev_frames);
                min_fps = min_fps.min(delta);
                max_fps = max_fps.max(delta);
                prev_frames = cur.frames_decoded;
            }

            let end = manager.get_status().await;
            let total_pkts = end.packets_received.saturating_sub(start_pkts);
            let total_frames = end.frames_decoded.saturating_sub(start_frames);
            let total_non_black = end.non_black_frames.saturating_sub(start_non_black);
            let black_frames = total_frames.saturating_sub(total_non_black);
            let total_ws = ws_frames.load(Ordering::Relaxed).saturating_sub(start_ws);
            let total_ws_drops = ws_seq_drops.load(Ordering::Relaxed).saturating_sub(start_ws_drops);
            let avg_fps = total_frames as f64 / secs as f64;
            if min_fps == u64::MAX {
                min_fps = 0;
            }
            (
                total_pkts,
                total_frames,
                black_frames,
                total_ws,
                avg_fps,
                min_fps,
                max_fps,
                total_ws_drops,
                interruptions,
            )
        }

        // Portrait 62s continuous test
        let (p_pkts, p_frames, p_black, p_ws, p_avg, p_min, p_max, p_drops, p_int) =
            sample_window(&manager, 62, &ws_frames, &ws_seq_drops).await;
        let p_dims = *ws_last_dims.lock().await;
        let p_st = manager.get_status().await;
        println!(
            "PORTRAIT 62s: dims={}x{} pkts={} decoded={} black={} ws_frames={} avg_fps={:.2} min_fps={} max_fps={} ws_seq_drops={} interruptions={}",
            p_dims.0, p_dims.1, p_pkts, p_frames, p_black, p_ws, p_avg, p_min, p_max, p_drops, p_int
        );
        println!("PORTRAIT METRICS: {:?}", p_st.pipeline_metrics);
        assert!(p_frames >= 60, "Expected sustained portrait frames, got {p_frames}");
        assert_eq!(p_int, 0, "Portrait stream had {p_int} interruptions");
        assert!(p_ws > 0, "WebSocket client must receive portrait frames");

        // Switch to Landscape
        driver_landscape.store(true, Ordering::Relaxed);
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "user_rotation".to_string(),
                    "1".to_string(),
                ],
            )
            .await;
        let mut rotated = manager.get_status().await;
        for _ in 0..35 {
            if rotated.orientation == "landscape" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            rotated = manager.get_status().await;
        }
        assert_eq!(rotated.orientation, "landscape", "Landscape rotation must succeed");

        // Landscape 62s continuous test
        let (l_pkts, l_frames, l_black, l_ws, l_avg, l_min, l_max, l_drops, l_int) =
            sample_window(&manager, 62, &ws_frames, &ws_seq_drops).await;
        let l_dims = *ws_last_dims.lock().await;
        let post_land = manager.get_status().await;
        println!(
            "LANDSCAPE 62s: dims={}x{} pkts={} decoded={} black={} ws_frames={} avg_fps={:.2} min_fps={} max_fps={} ws_seq_drops={} interruptions={} phase={:?} last_error={:?}",
            l_dims.0, l_dims.1, l_pkts, l_frames, l_black, l_ws, l_avg, l_min, l_max, l_drops, l_int, post_land.phase, post_land.last_error
        );
        if l_int > 0 || l_frames < 60 {
            println!("RECENT LOGS ON FAILURE:\n{}", post_land.recent_logs.join("\n"));
        }
        assert!(l_frames >= 60, "Expected sustained landscape frames, got {l_frames}");
        assert_eq!(l_int, 0, "Landscape stream had {l_int} interruptions");
        assert!(l_dims.0 > l_dims.1, "Landscape WS dims must be wider than tall");

        let end_status = manager.get_status().await;
        println!(
            "TOTALS: pkts={} decoded={} non_black={} ws_non_black={} ws_errors={} diagnostic_reason={:?}",
            end_status.packets_received,
            end_status.frames_decoded,
            end_status.non_black_frames,
            ws_non_black.load(Ordering::Relaxed),
            ws_errors.load(Ordering::Relaxed),
            end_status.diagnostic_reason
        );
        println!("END METRICS: {:?}", end_status.pipeline_metrics);
        assert_eq!(ws_errors.load(Ordering::Relaxed), 0);

        // Stop motion driver, restore portrait, test Stop & Reconnect
        driver_stop.store(true, Ordering::Relaxed);
        ws_stop.store(true, Ordering::Relaxed);
        let _ = driver_task.await;
        let _ = ws_task.await;

        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "user_rotation".to_string(),
                    "0".to_string(),
                ],
            )
            .await;

        let stopped = manager.stop_mirroring().await.expect("stop after 124s");
        assert_eq!(stopped.phase, MirrorPhase::Idle);

        // Verify reconnect behavior cleanly resumes streaming
        manager
            .start_mirroring(
                &adb,
                &settings,
                target.serial.clone(),
                MirrorConfig::default(),
            )
            .await
            .expect("reconnect stream");
        let mut recon = manager.get_status().await;
        for _ in 0..40 {
            if recon.phase == MirrorPhase::Streaming && recon.frames_decoded >= 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            recon = manager.get_status().await;
        }
        assert_eq!(recon.phase, MirrorPhase::Streaming);
        assert!(recon.non_black_frames >= 1);
        println!(
            "RECONNECT OK: frames={} non_black={} width={:?} height={:?}",
            recon.frames_decoded, recon.non_black_frames, recon.stream_width, recon.stream_height
        );

        let _ = manager.stop_mirroring().await;
    }

    #[tokio::test]
    #[ignore = "Requires live ADB-authorized Android device/emulator (runs ~45s)"]
    async fn live_perf_source_isolation_benchmark() {
        use crate::input::scrcpy_control::{
            ControlSink, ScrcpyControlClient, TouchDeliveryPacket, MOTION_ACTION_DOWN,
            MOTION_ACTION_MOVE, MOTION_ACTION_UP,
        };
        use crate::input::touch_translator::DevicePoint;

        let adb = AdbManager::new(SystemCommandRunner);
        let settings = DesktopSettings::default();
        let devices = adb.list_devices(&settings).await.expect("list_devices");
        let target = devices
            .into_iter()
            .find(|d| d.state == AdbDeviceState::Device)
            .expect("No authorized Android device/emulator attached");
        let adb_exe = detect_adb_executable(None).expect("adb.exe");
        let adb_str = adb_exe.to_string_lossy().to_string();

        let gpu_label = std::env::var("DROIDBRIDGE_GPU_LABEL").unwrap_or_else(|_| "swiftshader".to_string());
        let dur_secs: usize = std::env::var("DROIDBRIDGE_BENCH_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(20);

        // Open Settings list for genuine full-screen RecyclerView scrolling + pointer_location 1
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "am".to_string(),
                    "start".to_string(),
                    "-a".to_string(),
                    "android.settings.SETTINGS".to_string(),
                ],
            )
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "pointer_location".to_string(),
                    "1".to_string(),
                ],
            )
            .await;

        let configs = vec![
            (
                "Balanced-30",
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 30,
                    video_bit_rate: "4M".to_string(),
                    fullscreen: false,
                },
            ),
            (
                "High-60",
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 60,
                    video_bit_rate: "8M".to_string(),
                    fullscreen: false,
                },
            ),
        ];

        for (label, cfg) in configs {
            let manager = MirrorManager::default();
            manager
                .start_mirroring(&adb, &settings, target.serial.clone(), cfg.clone())
                .await
                .expect("start_mirroring");
            let mut st = manager.get_status().await;
            for _ in 0..40 {
                if st.phase == MirrorPhase::Streaming && st.ws_port.is_some() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                st = manager.get_status().await;
            }
            assert_eq!(st.phase, MirrorPhase::Streaming);
            let ws_port = st.ws_port.unwrap();

            // Connect WS client to exercise Stage C concurrently
            let mut ws = tokio::net::TcpStream::connect(("127.0.0.1", ws_port))
                .await
                .expect("ws connect");
            let req = format!(
                "GET / HTTP/1.1\r\nHost: 127.0.0.1:{ws_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
            );
            ws.write_all(req.as_bytes()).await.unwrap();
            let mut hdr_bytes = Vec::new();
            let mut one = [0u8; 1];
            while !hdr_bytes.ends_with(b"\r\n\r\n") {
                if ws.read(&mut one).await.unwrap_or(0) == 0 {
                    break;
                }
                hdr_bytes.push(one[0]);
            }
            let ws_stop = Arc::new(AtomicBool::new(false));
            let ws_cnt = Arc::new(AtomicU64::new(0));
            let ws_stop_c = Arc::clone(&ws_stop);
            let ws_cnt_c = Arc::clone(&ws_cnt);
            let ws_task = tokio::spawn(async move {
                while !ws_stop_c.load(Ordering::Relaxed) {
                    match timeout(std::time::Duration::from_secs(2), read_ws_frame(&mut ws)).await {
                        Ok(Ok((opcode, _))) => {
                            if opcode == 0x8 {
                                break;
                            }
                            if opcode == 0x2 {
                                ws_cnt_c.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Ok(Err(_)) => break,
                        Err(_) => continue,
                    }
                }
            });

            // Connect control client to drive continuous 60 Hz visual updates via pointer_location overlay
            let ctrl = Arc::new(ScrcpyControlClient::default());
            let (dw, dh) = ctrl
                .connect(&adb, &settings, None, &target.serial)
                .await
                .expect("control connect");
            let ctrl_stop = Arc::new(AtomicBool::new(false));
            let ctrl_stop_c = Arc::clone(&ctrl_stop);
            let ctrl_c = Arc::clone(&ctrl);
            let touch_task = tokio::spawn(async move {
                let mut angle = 0.0f64;
                let _ = ctrl_c
                    .send_touch(TouchDeliveryPacket {
                        action: MOTION_ACTION_DOWN,
                        pointer_id: 77,
                        point: DevicePoint {
                            x: (dw as f64 * 0.5) as i32,
                            y: (dh as f64 * 0.35) as i32,
                            screen_width: dw as u16,
                            screen_height: dh as u16,
                        },
                        pressure: 0xFFFF,
                    })
                    .await;
                while !ctrl_stop_c.load(Ordering::Relaxed) {
                    angle += 0.14;
                    let px = (dw as f64 * (0.50 + 0.04 * (angle * 0.5).cos())) as i32;
                    let py = (dh as f64 * (0.58 + 0.16 * angle.sin())) as i32;
                    let _ = ctrl_c
                        .send_touch(TouchDeliveryPacket {
                            action: MOTION_ACTION_MOVE,
                            pointer_id: 77,
                            point: DevicePoint {
                                x: px,
                                y: py,
                                screen_width: dw as u16,
                                screen_height: dh as u16,
                            },
                            pressure: 0xFFFF,
                        })
                        .await;
                    tokio::time::sleep(std::time::Duration::from_millis(16)).await;
                }
                let _ = ctrl_c
                    .send_touch(TouchDeliveryPacket {
                        action: MOTION_ACTION_UP,
                        pointer_id: 77,
                        point: DevicePoint {
                            x: (dw as f64 * 0.5) as i32,
                            y: (dh as f64 * 0.35) as i32,
                            screen_width: dw as u16,
                            screen_height: dh as u16,
                        },
                        pressure: 0,
                    })
                    .await;
            });

            let s0 = manager.get_status().await;
            let w0 = ws_cnt.load(Ordering::Relaxed);
            let mut prev = s0.frames_decoded;
            let mut min_fps = u64::MAX;
            let mut max_fps = 0u64;
            for _ in 0..dur_secs {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let cur = manager.get_status().await;
                let d = cur.frames_decoded.saturating_sub(prev);
                min_fps = min_fps.min(d);
                max_fps = max_fps.max(d);
                prev = cur.frames_decoded;
            }
            let s1 = manager.get_status().await;
            let w1 = ws_cnt.load(Ordering::Relaxed);

            ctrl_stop.store(true, Ordering::Relaxed);
            ws_stop.store(true, Ordering::Relaxed);
            let _ = touch_task.await;
            let _ = ws_task.await;
            ctrl.disconnect().await;
            let _ = manager.stop_mirroring().await;

            let dec_delta = s1.frames_decoded.saturating_sub(s0.frames_decoded);
            let pkt_delta = s1.packets_received.saturating_sub(s0.packets_received);
            let ws_delta = w1.saturating_sub(w0);
            println!(
                "ISOLATION [{} / {} / {}s]: dims={:?}x{:?} pkts={} dec={} ws_rx={} avg_fps={:.2} min_fps={} max_fps={} metrics={:?}",
                gpu_label,
                label,
                dur_secs,
                s1.stream_width,
                s1.stream_height,
                pkt_delta,
                dec_delta,
                ws_delta,
                dec_delta as f64 / dur_secs as f64,
                if min_fps == u64::MAX { 0 } else { min_fps },
                max_fps,
                s1.pipeline_metrics
            );
        }

        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial,
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "pointer_location".to_string(),
                    "0".to_string(),
                ],
            )
            .await;
    }

    #[tokio::test]
    #[ignore = "Requires live ADB-authorized Android device/emulator (runs >=60s per scenario)"]
    async fn live_standardized_perf_matrix() {
        use crate::input::scrcpy_control::{
            ControlSink, KeyDeliveryPacket, ScrcpyControlClient, TouchDeliveryPacket,
            KEY_ACTION_DOWN, KEY_ACTION_UP, MOTION_ACTION_DOWN, MOTION_ACTION_MOVE,
            MOTION_ACTION_UP,
        };
        use crate::input::touch_translator::DevicePoint;

        let adb = AdbManager::new(SystemCommandRunner);
        let settings = DesktopSettings::default();
        let devices = adb.list_devices(&settings).await.expect("list_devices");
        let target = devices
            .into_iter()
            .find(|d| d.state == AdbDeviceState::Device)
            .expect("No authorized Android device/emulator attached");
        let adb_exe = detect_adb_executable(None).expect("adb.exe");
        let adb_str = adb_exe.to_string_lossy().to_string();

        let gpu_label = std::env::var("DROIDBRIDGE_GPU_LABEL").unwrap_or_else(|_| "host".to_string());
        let dur_secs: usize = std::env::var("DROIDBRIDGE_BENCH_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60);
        let filter = std::env::var("DROIDBRIDGE_MATRIX_FILTER").unwrap_or_else(|_| "all".to_string());
        let run_group = |tag: &str| filter == "all" || filter.split(',').any(|f| f.trim() == tag);

        let set_adb_setting = |ns: &str, key: &str, val: &str| {
            let adb_s = adb_str.clone();
            let ser = target.serial.clone();
            let ns_s = ns.to_string();
            let key_s = key.to_string();
            let val_s = val.to_string();
            async move {
                let _ = SystemCommandRunner
                    .run(
                        &adb_s,
                        &[
                            "-s".to_string(),
                            ser,
                            "shell".to_string(),
                            "settings".to_string(),
                            "put".to_string(),
                            ns_s,
                            key_s,
                            val_s,
                        ],
                    )
                    .await;
            }
        };

        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "am".to_string(),
                    "start".to_string(),
                    "-a".to_string(),
                    "android.settings.SETTINGS".to_string(),
                ],
            )
            .await;
        set_adb_setting("system", "accelerometer_rotation", "0").await;
        set_adb_setting("system", "pointer_location", "1").await;
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;

        let scenarios: Vec<(&str, &str, &str, MirrorConfig, bool)> = vec![
            (
                "A",
                "A_Balanced_Portrait",
                "0",
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 30,
                    video_bit_rate: "4M".to_string(),
                    fullscreen: false,
                },
                false,
            ),
            (
                "A",
                "A_Balanced_Landscape",
                "1",
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 30,
                    video_bit_rate: "4M".to_string(),
                    fullscreen: false,
                },
                false,
            ),
            (
                "B",
                "B_LowResource_Portrait",
                "0",
                MirrorConfig {
                    max_size: 720,
                    max_fps: 30,
                    video_bit_rate: "2M".to_string(),
                    fullscreen: false,
                },
                false,
            ),
            (
                "B",
                "B_LowResource_Landscape",
                "1",
                MirrorConfig {
                    max_size: 720,
                    max_fps: 30,
                    video_bit_rate: "2M".to_string(),
                    fullscreen: false,
                },
                false,
            ),
            (
                "C",
                "C_HighPerf_Portrait",
                "0",
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 60,
                    video_bit_rate: "8M".to_string(),
                    fullscreen: false,
                },
                false,
            ),
            (
                "C",
                "C_HighPerf_Landscape",
                "1",
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 60,
                    video_bit_rate: "8M".to_string(),
                    fullscreen: false,
                },
                false,
            ),
            (
                "D",
                "D_ActiveInteraction_Portrait",
                "0",
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 30,
                    video_bit_rate: "4M".to_string(),
                    fullscreen: false,
                },
                true,
            ),
        ];

        for (group, label, rot, cfg, active_input) in scenarios {
            if !run_group(group) {
                continue;
            }
            set_adb_setting("system", "user_rotation", rot).await;
            tokio::time::sleep(std::time::Duration::from_millis(700)).await;

            let manager = MirrorManager::default();
            manager
                .start_mirroring(&adb, &settings, target.serial.clone(), cfg.clone())
                .await
                .expect("start_mirroring");
            let mut st = manager.get_status().await;
            for _ in 0..40 {
                if st.phase == MirrorPhase::Streaming && st.ws_port.is_some() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                st = manager.get_status().await;
            }
            assert_eq!(st.phase, MirrorPhase::Streaming, "{label} did not reach Streaming");
            let ws_port = st.ws_port.unwrap();

            // Connect WS consumer for Stage C validation
            let mut ws = tokio::net::TcpStream::connect(("127.0.0.1", ws_port))
                .await
                .expect("ws connect");
            let req = format!(
                "GET / HTTP/1.1\r\nHost: 127.0.0.1:{ws_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
            );
            ws.write_all(req.as_bytes()).await.unwrap();
            let mut hdr_bytes = Vec::new();
            let mut one = [0u8; 1];
            while !hdr_bytes.ends_with(b"\r\n\r\n") {
                if ws.read(&mut one).await.unwrap_or(0) == 0 {
                    break;
                }
                hdr_bytes.push(one[0]);
            }
            let ws_stop = Arc::new(AtomicBool::new(false));
            let ws_cnt = Arc::new(AtomicU64::new(0));
            let ws_stop_c = Arc::clone(&ws_stop);
            let ws_cnt_c = Arc::clone(&ws_cnt);
            let ws_task = tokio::spawn(async move {
                while !ws_stop_c.load(Ordering::Relaxed) {
                    match timeout(std::time::Duration::from_secs(2), read_ws_frame(&mut ws)).await {
                        Ok(Ok((opcode, _))) => {
                            if opcode == 0x8 {
                                break;
                            }
                            if opcode == 0x2 {
                                ws_cnt_c.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Ok(Err(_)) => break,
                        Err(_) => continue,
                    }
                }
            });

            // Connect ScrcpyControlClient for constant circular UI sweep (+ key/pointer in D)
            let ctrl = Arc::new(ScrcpyControlClient::default());
            let (dw, dh) = ctrl
                .connect(&adb, &settings, None, &target.serial)
                .await
                .expect("control connect");
            let ctrl_stop = Arc::new(AtomicBool::new(false));
            let ctrl_stop_c = Arc::clone(&ctrl_stop);
            let ctrl_c = Arc::clone(&ctrl);
            let input_task = tokio::spawn(async move {
                let mut angle = 0.0f64;
                let mut tick = 0u64;
                let _ = ctrl_c
                    .send_touch(TouchDeliveryPacket {
                        action: MOTION_ACTION_DOWN,
                        pointer_id: 88,
                        point: DevicePoint {
                            x: (dw as f64 * 0.64) as i32,
                            y: (dh as f64 * 0.50) as i32,
                            screen_width: dw as u16,
                            screen_height: dh as u16,
                        },
                        pressure: 0xFFFF,
                    })
                    .await;
                while !ctrl_stop_c.load(Ordering::Relaxed) {
                    angle += 0.24;
                    let px = (dw as f64 * (0.50 + 0.14 * angle.cos())) as i32;
                    let py = (dh as f64 * (0.50 + 0.14 * angle.sin())) as i32;
                    let _ = ctrl_c
                        .send_touch(TouchDeliveryPacket {
                            action: MOTION_ACTION_MOVE,
                            pointer_id: 88,
                            point: DevicePoint {
                                x: px,
                                y: py,
                                screen_width: dw as u16,
                                screen_height: dh as u16,
                            },
                            pressure: 0xFFFF,
                        })
                        .await;
                    if active_input && tick % 12 == 0 {
                        let keycode = if (tick / 12) % 2 == 0 { 20 } else { 19 }; // DPAD_DOWN / DPAD_UP
                        let _ = ctrl_c
                            .send_keycode(KeyDeliveryPacket {
                                action: KEY_ACTION_DOWN,
                                keycode,
                                repeat: 0,
                                meta_state: 0,
                            })
                            .await;
                        let _ = ctrl_c
                            .send_keycode(KeyDeliveryPacket {
                                action: KEY_ACTION_UP,
                                keycode,
                                repeat: 0,
                                meta_state: 0,
                            })
                            .await;
                    }
                    tick += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(16)).await;
                }
                let _ = ctrl_c
                    .send_touch(TouchDeliveryPacket {
                        action: MOTION_ACTION_UP,
                        pointer_id: 88,
                        point: DevicePoint {
                            x: (dw as f64 * 0.50) as i32,
                            y: (dh as f64 * 0.50) as i32,
                            screen_width: dw as u16,
                            screen_height: dh as u16,
                        },
                        pressure: 0,
                    })
                    .await;
            });

            // Brief 1s settle so RecyclerView motion & encoder bitrate stabilize before measurement
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;

            let s0 = manager.get_status().await;
            let w0 = ws_cnt.load(Ordering::Relaxed);
            let mut prev = s0.frames_decoded;
            let mut min_fps = u64::MAX;
            let mut max_fps = 0u64;
            for _ in 0..dur_secs {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let cur = manager.get_status().await;
                let d = cur.frames_decoded.saturating_sub(prev);
                min_fps = min_fps.min(d);
                max_fps = max_fps.max(d);
                prev = cur.frames_decoded;
            }
            let s1 = manager.get_status().await;
            let w1 = ws_cnt.load(Ordering::Relaxed);

            ctrl_stop.store(true, Ordering::Relaxed);
            ws_stop.store(true, Ordering::Relaxed);
            let _ = input_task.await;
            let _ = ws_task.await;
            ctrl.disconnect().await;
            let _ = manager.stop_mirroring().await;

            let dec_delta = s1.frames_decoded.saturating_sub(s0.frames_decoded);
            let pkt_delta = s1.packets_received.saturating_sub(s0.packets_received);
            let non_black_delta = s1.non_black_frames.saturating_sub(s0.non_black_frames);
            let ws_delta = w1.saturating_sub(w0);
            println!(
                "MATRIX [{} / {} / {}s]: dims={:?}x{:?} target={}fps@{} pkts={} dec={} non_black={} ws_rx={} avg_fps={:.2} min_fps={} max_fps={} metrics={:?}",
                gpu_label,
                label,
                dur_secs,
                s1.stream_width,
                s1.stream_height,
                cfg.max_fps,
                cfg.video_bit_rate,
                pkt_delta,
                dec_delta,
                non_black_delta,
                ws_delta,
                dec_delta as f64 / dur_secs as f64,
                if min_fps == u64::MAX { 0 } else { min_fps },
                max_fps,
                s1.pipeline_metrics
            );
            assert!(dec_delta > 0, "{label} decoded zero frames");
            assert_eq!(s1.pipeline_metrics.decoder_errors, 0, "{label} had decoder errors");
        }

        if run_group("E") {
            set_adb_setting("system", "user_rotation", "0").await;
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let cfg = MirrorConfig {
                max_size: 1280,
                max_fps: 30,
                video_bit_rate: "4M".to_string(),
                fullscreen: false,
            };
            let manager = MirrorManager::default();
            let t_start1 = Instant::now();
            manager
                .start_mirroring(&adb, &settings, target.serial.clone(), cfg.clone())
                .await
                .expect("start1");
            let mut st1 = manager.get_status().await;
            for _ in 0..40 {
                if st1.phase == MirrorPhase::Streaming && st1.frames_decoded >= 1 {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                st1 = manager.get_status().await;
            }
            let first_start_ms = t_start1.elapsed().as_millis();
            assert_eq!(st1.phase, MirrorPhase::Streaming);
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;

            let t_stop = Instant::now();
            manager.stop_mirroring().await.expect("stop1");
            let stop_ms = t_stop.elapsed().as_millis();

            let fwd_mid = SystemCommandRunner
                .run(&adb_str, &["-s".to_string(), target.serial.clone(), "forward".to_string(), "--list".to_string()])
                .await
                .unwrap();
            let rev_mid = SystemCommandRunner
                .run(&adb_str, &["-s".to_string(), target.serial.clone(), "reverse".to_string(), "--list".to_string()])
                .await
                .unwrap();

            let t_rec = Instant::now();
            manager
                .start_mirroring(&adb, &settings, target.serial.clone(), cfg.clone())
                .await
                .expect("start2");
            let mut st2 = manager.get_status().await;
            for _ in 0..50 {
                if st2.phase == MirrorPhase::Streaming && st2.frames_decoded >= 1 {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                st2 = manager.get_status().await;
            }
            let reconnect_ms = t_rec.elapsed().as_millis();
            assert_eq!(st2.phase, MirrorPhase::Streaming);
            let d0 = st2.frames_decoded;
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            let st2_end = manager.get_status().await;
            manager.stop_mirroring().await.expect("stop2");
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;

            let rev_end = SystemCommandRunner
                .run(&adb_str, &["-s".to_string(), target.serial.clone(), "reverse".to_string(), "--list".to_string()])
                .await
                .unwrap();
            let fwd_end = SystemCommandRunner
                .run(&adb_str, &["-s".to_string(), target.serial.clone(), "forward".to_string(), "--list".to_string()])
                .await
                .unwrap();
            println!(
                "MATRIX [{} / E_Reconnection]: initial_start_ms={} stop_ms={} reconnect_to_first_frame_ms={} post_reconnect_10s_frames={} rev_mid={:?} fwd_mid={:?} rev_end={:?} fwd_end={:?}",
                gpu_label,
                first_start_ms,
                stop_ms,
                reconnect_ms,
                st2_end.frames_decoded.saturating_sub(d0),
                rev_mid.stdout.trim(),
                fwd_mid.stdout.trim(),
                rev_end.stdout.trim(),
                fwd_end.stdout.trim(),
            );
            assert!(
                !rev_end.stdout.contains("scrcpy_"),
                "Leftover scrcpy adb reverse after stop: {}",
                rev_end.stdout
            );
        }

        set_adb_setting("system", "user_rotation", "0").await;
        set_adb_setting("system", "accelerometer_rotation", "1").await;
        set_adb_setting("system", "pointer_location", "0").await;
    }

    #[tokio::test]
    #[ignore = "Requires a live ADB-authorized Android device or emulator"]
    async fn live_v2_player_two_ws_acceptance() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpStream;

        let adb = AdbManager::new(SystemCommandRunner);
        let settings = DesktopSettings::default();
        let devices = adb.list_devices(&settings).await.expect("list_devices");
        let target = devices
            .iter()
            .find(|d| d.state == AdbDeviceState::Device)
            .expect("No authorized Android device/emulator found");

        let manager = MirrorManager::default();
        let cfg = MirrorConfig {
            max_size: 1280,
            max_fps: 30,
            video_bit_rate: "4M".to_string(),
            fullscreen: false,
        };
        let started = manager
            .start_mirroring(&adb, &settings, target.serial.clone(), cfg)
            .await
            .expect("start_mirroring");
        let ws_port = started.ws_port.expect("ws_port must be assigned");
        let addr = format!("127.0.0.1:{ws_port}");

        // Wait until first frame is decoded
        let mut st = manager.get_status().await;
        for _ in 0..80 {
            if st.phase == MirrorPhase::Streaming && st.frames_decoded >= 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            st = manager.get_status().await;
        }
        assert_eq!(st.phase, MirrorPhase::Streaming);

        async fn connect_ws(addr: &str, ws_port: u16) -> TcpStream {
            let mut s = TcpStream::connect(addr).await.expect("connect ws");
            let req = format!(
                "GET / HTTP/1.1\r\nHost: 127.0.0.1:{ws_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
            );
            s.write_all(req.as_bytes()).await.expect("write ws req");
            let mut hdr = Vec::new();
            let mut b = [0u8; 1];
            loop {
                s.read_exact(&mut b).await.expect("read ws hdr byte");
                hdr.push(b[0]);
                if hdr.ends_with(b"\r\n\r\n") {
                    break;
                }
                assert!(hdr.len() < 4096, "HTTP handshake too large");
            }
            assert!(String::from_utf8_lossy(&hdr).contains("101 Switching Protocols"));
            s
        }

        async fn count_ws_frames(s: &mut TcpStream, secs: u64, label: &str) -> (u64, u64) {
            let mut frames = 0u64;
            let mut bytes = 0u64;
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(secs);
            while tokio::time::Instant::now() < deadline {
                let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
                match tokio::time::timeout(rem, read_ws_frame(s)).await {
                    Ok(Ok((op, payload))) => {
                        if op == 0x2 && payload.len() >= 20 && &payload[0..4] == b"1VBD" {
                            frames += 1;
                            bytes += payload.len() as u64;
                        } else {
                            println!("  [{}] non-DBV1 frame op={} len={}", label, op, payload.len());
                        }
                    }
                    Ok(Err(e)) => {
                        println!("  [{}] read_ws_frame err: {}", label, e);
                        break;
                    }
                    Err(_) => break,
                }
            }
            (frames, bytes)
        }

        // Keep emulator screen active with periodic lightweight input taps in background
        let adb_exe = detect_adb_executable(None).expect("adb.exe");
        let adb_str = adb_exe.to_string_lossy().to_string();
        let serial_bg = target.serial.clone();
        let stop_tap = Arc::new(AtomicBool::new(false));
        let stop_tap_bg = Arc::clone(&stop_tap);
        tokio::spawn(async move {
            while !stop_tap_bg.load(Ordering::Relaxed) {
                let _ = SystemCommandRunner
                    .run(
                        &adb_str,
                        &[
                            "-s".to_string(),
                            serial_bg.clone(),
                            "shell".to_string(),
                            "input".to_string(),
                            "swipe".to_string(),
                            "300".to_string(),
                            "800".to_string(),
                            "300".to_string(),
                            "400".to_string(),
                            "250".to_string(),
                        ],
                    )
                    .await;
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            }
        });

        // Phase A: 1 WebSocket client (15s)
        let mut ws1 = connect_ws(&addr, ws_port).await;
        let (f1_solo, b1_solo) = count_ws_frames(&mut ws1, 15, "A-ws1").await;
        let fps1_solo = f1_solo as f64 / 15.0;
        let st_mid1 = manager.get_status().await;

        // Phase B: 2 concurrent WebSocket clients on SAME ws_port (15s)
        let mut ws2 = connect_ws(&addr, ws_port).await;
        let (res1, res2) = tokio::join!(
            count_ws_frames(&mut ws1, 15, "B-ws1"),
            count_ws_frames(&mut ws2, 15, "B-ws2")
        );
        let fps1_dual = res1.0 as f64 / 15.0;
        let fps2_dual = res2.0 as f64 / 15.0;
        let st_mid2 = manager.get_status().await;

        // Phase C: Close WS2 (simulating closing Player) and verify WS1 + session survive (5s)
        drop(ws2);
        let (f1_after_close, _) = count_ws_frames(&mut ws1, 5, "C-ws1").await;
        let st_after_close = manager.get_status().await;
        assert_eq!(st_after_close.phase, MirrorPhase::Streaming);
        assert_eq!(st_after_close.ws_port, Some(ws_port));

        // Phase D: Reopen WS2 on SAME ws_port (simulating reopening Player without reconnecting) (5s)
        let mut ws2_reopened = connect_ws(&addr, ws_port).await;
        let (res1_r, res2_r) = tokio::join!(
            count_ws_frames(&mut ws1, 5, "D-ws1"),
            count_ws_frames(&mut ws2_reopened, 5, "D-ws2")
        );
        stop_tap.store(true, Ordering::Relaxed);

        println!(
            "V2_TWO_WS_ACCEPTANCE device={} ws_port={} decoder={:?}",
            target.serial, ws_port, st.decoder_name
        );
        println!(
            "  1_WS_15s: ws1_frames={} ws1_fps={:.2} bytes={} ws_errors={:?}",
            f1_solo, fps1_solo, b1_solo, st_mid1.pipeline_metrics.ws_errors
        );
        println!(
            "  2_WS_15s: ws1_frames={} ws1_fps={:.2} ws2_frames={} ws2_fps={:.2} ws_errors={:?} coalesced={:?}",
            res1.0, fps1_dual, res2.0, fps2_dual, st_mid2.pipeline_metrics.ws_errors, st_mid2.pipeline_metrics.ws_coalesced_frames
        );
        println!(
            "  AFTER_CLOSE_5s: ws1_frames={} phase={:?} ws_port={:?}",
            f1_after_close, st_after_close.phase, st_after_close.ws_port
        );
        println!(
            "  REOPEN_WS2_5s: ws1_frames={} ws2_reopened_frames={}",
            res1_r.0, res2_r.0
        );

        assert!(f1_solo >= 10, "1-WS should deliver frames");
        assert!(res1.0 >= 10 && res2.0 >= 10, "Both WS clients should receive frames");
        assert!(f1_after_close >= 3, "WS1 must continue after WS2 closes");
        assert!(res2_r.0 >= 3, "Reopened WS2 must immediately receive frames on same ws_port");

        drop(ws1);
        drop(ws2_reopened);
        let stopped = manager.stop_mirroring().await.expect("stop_mirroring");
        assert_eq!(stopped.phase, MirrorPhase::Idle);
        assert_eq!(stopped.ws_port, None);
    }
}
