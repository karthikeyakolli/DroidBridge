use crate::adb::{AdbManager, SystemCommandRunner};
use crate::input::config_store::{default_sqlite_path, InputConfigStore};
use crate::input::mapping_engine::InputMappingEngine;
use crate::input::models::{
    ControlMode, ControlProfile, ControlSessionStatus, InputTrigger, InputTriggerKind,
    RawInputEvent, MAX_SIMULTANEOUS_POINTERS,
};
use crate::input::profile_manager::ControlProfileManager;
use crate::input::scrcpy_control::ScrcpyControlClient;
use crate::input::touch_translator::{DisplayGeometry, TouchEventTranslator};
use crate::mirror_manager::MirrorManager;
use crate::models::{DesktopSettings, MirrorPhase};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

enum CaptureWorkerMsg {
    Input(RawInputEvent),
    FocusLost,
}

pub struct InputCaptureManager {
    profiles: Mutex<ControlProfileManager>,
    engine: Arc<Mutex<InputMappingEngine>>,
    sink: Arc<ScrcpyControlClient>,
    status: Arc<Mutex<ControlSessionStatus>>,
    resource_dir: Mutex<Option<PathBuf>>,
    hook_guard: Mutex<Option<win32_hooks::HookHandle>>,
    dispatch_tx: Mutex<Option<mpsc::UnboundedSender<CaptureWorkerMsg>>>,
}

impl Default for InputCaptureManager {
    fn default() -> Self {
        let store = Arc::new(
            InputConfigStore::open_file(&default_sqlite_path())
                .unwrap_or_else(|_| InputConfigStore::open_in_memory().expect("in-memory sqlite")),
        );
        Self::with_store(store)
    }
}

impl Drop for InputCaptureManager {
    fn drop(&mut self) {
        self.stop_blocking_on_exit();
    }
}

impl InputCaptureManager {
    pub fn with_store(store: Arc<InputConfigStore>) -> Self {
        let manager = ControlProfileManager::new(store);
        let default_profile = manager
            .list_profiles()
            .ok()
            .and_then(|list| list.into_iter().next());

        let geom = DisplayGeometry::new(1080, 2400, "portrait").expect("default geometry");
        let mut engine = InputMappingEngine::new(TouchEventTranslator::new(geom));
        let (profile_id, profile_name) = if let Some(ref p) = default_profile {
            (Some(p.id.clone()), Some(p.name.clone()))
        } else {
            (None, None)
        };
        engine.set_profile(default_profile);

        Self {
            profiles: Mutex::new(manager),
            engine: Arc::new(Mutex::new(engine)),
            sink: Arc::new(ScrcpyControlClient::default()),
            status: Arc::new(Mutex::new(ControlSessionStatus {
                profile_id,
                profile_name,
                ..Default::default()
            })),
            resource_dir: Mutex::new(None),
            hook_guard: Mutex::new(None),
            dispatch_tx: Mutex::new(None),
        }
    }
    pub async fn set_resource_dir(&self, dir: PathBuf) {
        *self.resource_dir.lock().await = Some(dir);
    }

    pub fn sink(&self) -> Arc<ScrcpyControlClient> {
        Arc::clone(&self.sink)
    }

    pub async fn list_profiles(&self) -> Result<Vec<ControlProfile>, String> {
        self.profiles.lock().await.list_profiles()
    }

    pub async fn create_profile(
        &self,
        name: String,
        target_app_id: Option<String>,
        reference_width: u32,
        reference_height: u32,
    ) -> Result<ControlProfile, String> {
        self.profiles
            .lock()
            .await
            .create_profile(name, target_app_id, reference_width, reference_height)
    }

    pub async fn save_profile(&self, profile: ControlProfile) -> Result<ControlProfile, String> {
        let saved = self.profiles.lock().await.save_profile(profile)?;
        let active_id = self.status.lock().await.profile_id.clone();
        if active_id.as_deref() == Some(saved.id.as_str()) {
            let mut eng = self.engine.lock().await;
            eng.release_all(self.sink.as_ref()).await;
            eng.set_profile(Some(saved.clone()));
            let mut st = self.status.lock().await;
            st.profile_name = Some(saved.name.clone());
        }
        Ok(saved)
    }

    pub async fn delete_profile(&self, id: &str) -> Result<Vec<ControlProfile>, String> {
        let next_list = self.profiles.lock().await.delete_profile(id)?;
        let active_id = self.status.lock().await.profile_id.clone();
        if active_id.as_deref() == Some(id) {
            if let Some(fallback) = next_list.first().cloned() {
                self.select_profile(&fallback.id).await?;
            }
        }
        Ok(next_list)
    }

    pub async fn rename_profile(
        &self,
        id: &str,
        new_name: String,
        target_app_id: Option<String>,
    ) -> Result<ControlProfile, String> {
        let updated = self
            .profiles
            .lock()
            .await
            .rename_profile(id, new_name, target_app_id)?;
        let active_id = self.status.lock().await.profile_id.clone();
        if active_id.as_deref() == Some(updated.id.as_str()) {
            let mut eng = self.engine.lock().await;
            eng.set_profile(Some(updated.clone()));
            self.status.lock().await.profile_name = Some(updated.name.clone());
        }
        Ok(updated)
    }

    pub async fn duplicate_profile(
        &self,
        id: &str,
        new_name: Option<String>,
    ) -> Result<ControlProfile, String> {
        let dup = self
            .profiles
            .lock()
            .await
            .duplicate_profile(id, new_name)?;
        self.select_profile(&dup.id).await?;
        Ok(dup)
    }

    pub async fn restore_default_profile(&self) -> Result<ControlProfile, String> {
        let restored = self.profiles.lock().await.restore_defaults()?;
        self.select_profile(&restored.id).await?;
        Ok(restored)
    }

    pub async fn export_profile_json(&self, id: &str) -> Result<String, String> {
        self.profiles.lock().await.export_profile_json(id)
    }

    pub async fn import_profile_json(&self, raw_json: &str) -> Result<ControlProfile, String> {
        let imported = self.profiles.lock().await.import_profile_json(raw_json)?;
        self.select_profile(&imported.id).await?;
        Ok(imported)
    }

    pub async fn select_profile(&self, id: &str) -> Result<ControlProfile, String> {
        let profile = self
            .profiles
            .lock()
            .await
            .get_profile(id)?
            .ok_or_else(|| format!("Control profile `{id}` not found."))?;
        {
            let mut eng = self.engine.lock().await;
            eng.release_all(self.sink.as_ref()).await;
            eng.set_profile(Some(profile.clone()));
        }
        let mut st = self.status.lock().await;
        st.profile_id = Some(profile.id.clone());
        st.profile_name = Some(profile.name.clone());
        Ok(profile)
    }

    pub async fn get_status(&self, mirror: &MirrorManager) -> ControlSessionStatus {
        let mirror_status = mirror.get_status().await;
        let connected = self.sink.is_connected().await;

        let mut st = self.status.lock().await;
        if st.active && !connected {
            st.active = false;
            st.mode = ControlMode::Edit;
            st.active_pointers = 0;
            st.active_keys.clear();
        }

        if mirror_status.phase == MirrorPhase::Streaming
            && mirror_status.orientation != "unknown"
            && mirror_status.orientation != st.orientation
        {
            let mut eng = self.engine.lock().await;
            eng.release_all(self.sink.as_ref()).await;
            eng.translator_mut().set_orientation(&mirror_status.orientation);
            let (w, h) = eng.translator().active_dimensions();
            st.orientation = mirror_status.orientation.clone();
            st.display_width = Some(w);
            st.display_height = Some(h);
        }

        let eng = self.engine.lock().await;
        st.active_pointers = eng.active_pointer_count();
        st.active_keys = eng.active_trigger_codes();
        st.mirror_window_focused = st.active && win32_hooks::is_pid_foreground(std::process::id());
        st.clone()
    }

    pub async fn start_control_session(
        &self,
        adb: &AdbManager<SystemCommandRunner>,
        settings: &DesktopSettings,
        mirror: &MirrorManager,
        serial: String,
    ) -> Result<ControlSessionStatus, String> {
        if serial.trim().is_empty() || serial.starts_with("loopback:") {
            return Err(
                "Control delivery requires an authorized USB Android device (mock loopback is unsupported)."
                    .to_string(),
            );
        }

        let resource_dir = self.resource_dir.lock().await.clone();
        let (disp_w, disp_h) = self
            .sink
            .connect(adb, settings, resource_dir.as_deref(), &serial)
            .await?;

        let mirror_status = mirror.get_status().await;
        let orientation = if mirror_status.orientation != "unknown" {
            mirror_status.orientation.clone()
        } else if disp_w > disp_h {
            "landscape".to_string()
        } else {
            "portrait".to_string()
        };

        {
            let mut eng = self.engine.lock().await;
            eng.translator_mut()
                .set_dimensions(disp_w, disp_h, &orientation)?;
        }

        let (active_w, active_h) = self.engine.lock().await.translator().active_dimensions();
        {
            let mut st = self.status.lock().await;
            st.active = true;
            st.mode = ControlMode::Edit;
            st.device_serial = Some(serial);
            st.display_width = Some(active_w);
            st.display_height = Some(active_h);
            st.orientation = orientation;
            st.simultaneous_touch_supported = true;
            st.max_simultaneous_pointers = MAX_SIMULTANEOUS_POINTERS;
            st.last_error = None;
        }

        Ok(self.get_status(mirror).await)
    }

    pub async fn set_mode(
        &self,
        mode: ControlMode,
        mirror: &MirrorManager,
    ) -> Result<ControlSessionStatus, String> {
        {
            let st = self.status.lock().await;
            if mode == ControlMode::Interact && !st.active {
                return Err(
                    "Connect the Android control channel before switching to Interaction Mode."
                        .to_string(),
                );
            }
        }

        if mode == ControlMode::Edit {
            self.stop_hooks_and_release().await;
            self.status.lock().await.mode = ControlMode::Edit;
        } else {
            self.start_hooks_and_worker(mirror).await?;
            self.status.lock().await.mode = ControlMode::Interact;
        }

        Ok(self.get_status(mirror).await)
    }

    async fn start_hooks_and_worker(&self, mirror: &MirrorManager) -> Result<(), String> {
        self.stop_hooks_and_release().await;

        let (tx, mut rx) = mpsc::unbounded_channel::<CaptureWorkerMsg>();
        *self.dispatch_tx.lock().await = Some(tx.clone());

        let engine = Arc::clone(&self.engine);
        let sink = Arc::clone(&self.sink);
        let status = Arc::clone(&self.status);

        tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                match msg {
                    CaptureWorkerMsg::Input(ev) => {
                        let res = {
                            let mut eng = engine.lock().await;
                            eng.process_input(ev, sink.as_ref()).await
                        };
                        if let Err(err) = res {
                            status.lock().await.last_error = Some(err);
                        }
                    }
                    CaptureWorkerMsg::FocusLost => {
                        let mut eng = engine.lock().await;
                        eng.release_all(sink.as_ref()).await;
                    }
                }
            }
        });

        let mirror_pid = mirror.get_status().await.pid;
        let handle = win32_hooks::start_capture_hook(mirror_pid, tx)?;
        *self.hook_guard.lock().await = Some(handle);
        Ok(())
    }

    async fn stop_hooks_and_release(&self) {
        if let Some(handle) = self.hook_guard.lock().await.take() {
            handle.stop();
        }
        self.dispatch_tx.lock().await.take();
        let mut eng = self.engine.lock().await;
        eng.release_all(self.sink.as_ref()).await;
    }

    pub async fn dispatch_input_event(
        &self,
        trigger_kind: InputTriggerKind,
        code: String,
        pressed: bool,
    ) -> Result<bool, String> {
        {
            let st = self.status.lock().await;
            if !st.active || st.mode != ControlMode::Interact {
                return Ok(false);
            }
        }
        let mut eng = self.engine.lock().await;
        eng.process_input(
            RawInputEvent {
                trigger: InputTrigger {
                    kind: trigger_kind,
                    code,
                },
                pressed,
            },
            self.sink.as_ref(),
        )
        .await
    }

    pub async fn release_all_inputs(&self) {
        let mut eng = self.engine.lock().await;
        eng.release_all(self.sink.as_ref()).await;
    }

    /// Injects a normalized pointer down/move/up event directly from the embedded Android viewer canvas.
    pub async fn inject_direct_touch(
        &self,
        norm_x: f64,
        norm_y: f64,
        action: &str,
    ) -> Result<(), String> {
        use crate::input::scrcpy_control::{
            ControlSink, TouchDeliveryPacket, MOTION_ACTION_DOWN, MOTION_ACTION_MOVE,
            MOTION_ACTION_UP,
        };
        if !self.sink.is_connected().await {
            return Err("Control channel is not connected yet.".to_string());
        }
        let motion_action = match action {
            "down" => MOTION_ACTION_DOWN,
            "move" => MOTION_ACTION_MOVE,
            "up" => MOTION_ACTION_UP,
            other => return Err(format!("Invalid direct touch action `{other}`")),
        };
        let point = {
            let eng = self.engine.lock().await;
            eng.translator().normalized_to_device(norm_x, norm_y)?
        };
        let pressure = if motion_action == MOTION_ACTION_UP {
            0
        } else {
            u16::MAX
        };
        self.sink
            .send_touch(TouchDeliveryPacket {
                action: motion_action,
                pointer_id: 999,
                point,
                pressure,
            })
            .await
    }

    pub async fn sync_orientation(&self, orientation: &str) {
        let mut eng = self.engine.lock().await;
        eng.release_all(self.sink.as_ref()).await;
        eng.translator_mut().set_orientation(orientation);
        let (w, h) = eng.translator().active_dimensions();
        drop(eng);
        let mut st = self.status.lock().await;
        st.orientation = orientation.to_string();
        st.display_width = Some(w);
        st.display_height = Some(h);
    }

    pub async fn stop_control_session(&self) -> ControlSessionStatus {
        self.stop_hooks_and_release().await;
        self.sink.disconnect().await;
        let mut st = self.status.lock().await;
        st.active = false;
        st.mode = ControlMode::Edit;
        st.device_serial = None;
        st.active_pointers = 0;
        st.active_keys.clear();
        st.mirror_window_focused = false;
        st.clone()
    }

    pub async fn stop_if_serial(&self, serial: &str) {
        let matches = self.status.lock().await.device_serial.as_deref() == Some(serial);
        if matches {
            let _ = self.stop_control_session().await;
        }
    }

    pub fn stop_blocking_on_exit(&self) {
        if let Ok(mut guard) = self.hook_guard.try_lock() {
            if let Some(handle) = guard.take() {
                handle.stop();
            }
        }
        self.sink.stop_blocking_on_exit();
    }
}

#[cfg(windows)]
mod win32_hooks {
    use super::CaptureWorkerMsg;
    use crate::input::models::{InputTrigger, InputTriggerKind, RawInputEvent};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Mutex;
    use tokio::sync::mpsc::UnboundedSender;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetClientRect, GetForegroundWindow, GetMessageW,
        GetWindowThreadProcessId, PostThreadMessageW, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, WindowFromPoint, EVENT_SYSTEM_FOREGROUND,
        HHOOK, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
        WINEVENT_OUTOFCONTEXT, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP,
        WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
    };

    struct HookContext {
        tx: UnboundedSender<CaptureWorkerMsg>,
        mirror_pid: Option<u32>,
        app_pid: u32,
    }

    static HOOK_CTX: Mutex<Option<HookContext>> = Mutex::new(None);
    static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);

    pub struct HookHandle {
        thread_id: u32,
        join: Option<std::thread::JoinHandle<()>>,
    }

    impl HookHandle {
        pub fn stop(mut self) {
            if self.thread_id != 0 {
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
                }
            }
            if let Some(handle) = self.join.take() {
                let _ = handle.join();
            }
        }
    }

    pub fn is_pid_foreground(pid: u32) -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                return false;
            }
            let mut fg_pid: u32 = 0;
            GetWindowThreadProcessId(fg, &mut fg_pid);
            fg_pid == pid
        }
    }

    fn is_target_foreground(ctx: &HookContext) -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                return false;
            }
            let mut fg_pid: u32 = 0;
            GetWindowThreadProcessId(fg, &mut fg_pid);
            fg_pid == ctx.app_pid || ctx.mirror_pid.is_some_and(|m| m == fg_pid)
        }
    }

    fn is_point_inside_mirror_client(ctx: &HookContext, pt: POINT) -> bool {
        let Some(mirror_pid) = ctx.mirror_pid else {
            return false;
        };
        unsafe {
            let hwnd: HWND = WindowFromPoint(pt);
            if hwnd.is_null() {
                return false;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != mirror_pid {
                return false;
            }
            let mut client_pt = pt;
            if ScreenToClient(hwnd, &mut client_pt) == 0 {
                return false;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(hwnd, &mut rect) == 0 {
                return false;
            }
            client_pt.x >= rect.left
                && client_pt.x < rect.right
                && client_pt.y >= rect.top
                && client_pt.y < rect.bottom
        }
    }

    fn vk_to_code(vk: u32) -> Option<String> {
        match vk {
            0x41..=0x5A => {
                let ch = (vk as u8) as char;
                Some(format!("Key{ch}"))
            }
            0x30..=0x39 => {
                let ch = (vk as u8) as char;
                Some(format!("Digit{ch}"))
            }
            0x20 => Some("Space".to_string()),
            0x0D => Some("Enter".to_string()),
            0x1B => Some("Escape".to_string()),
            0x09 => Some("Tab".to_string()),
            0x10 | 0xA0 | 0xA1 => Some("ShiftLeft".to_string()),
            0x11 | 0xA2 | 0xA3 => Some("ControlLeft".to_string()),
            0x25 => Some("ArrowLeft".to_string()),
            0x26 => Some("ArrowUp".to_string()),
            0x27 => Some("ArrowRight".to_string()),
            0x28 => Some("ArrowDown".to_string()),
            _ => None,
        }
    }

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
            let msg = wparam as u32;
            let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let released = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            if (pressed || released) && kb.vkCode != 0 {
                if let Ok(guard) = HOOK_CTX.lock() {
                    if let Some(ref ctx) = *guard {
                        if is_target_foreground(ctx) {
                            if let Some(key_name) = vk_to_code(kb.vkCode) {
                                let _ = ctx.tx.send(CaptureWorkerMsg::Input(RawInputEvent {
                                    trigger: InputTrigger {
                                        kind: InputTriggerKind::Key,
                                        code: key_name,
                                    },
                                    pressed,
                                }));
                            }
                        } else if released {
                            let _ = ctx.tx.send(CaptureWorkerMsg::FocusLost);
                        }
                    }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let ms = &*(lparam as *const MSLLHOOKSTRUCT);
            let msg = wparam as u32;
            let mapped = match msg {
                WM_LBUTTONDOWN => Some(("MouseLeft", true)),
                WM_LBUTTONUP => Some(("MouseLeft", false)),
                WM_RBUTTONDOWN => Some(("MouseRight", true)),
                WM_RBUTTONUP => Some(("MouseRight", false)),
                WM_MBUTTONDOWN => Some(("MouseMiddle", true)),
                WM_MBUTTONUP => Some(("MouseMiddle", false)),
                WM_XBUTTONDOWN => {
                    let btn = (ms.mouseData >> 16) & 0xFFFF;
                    Some((if btn == 1 { "MouseBack" } else { "MouseForward" }, true))
                }
                WM_XBUTTONUP => {
                    let btn = (ms.mouseData >> 16) & 0xFFFF;
                    Some((if btn == 1 { "MouseBack" } else { "MouseForward" }, false))
                }
                _ => None,
            };

            if let Some((btn_code, pressed)) = mapped {
                if let Ok(guard) = HOOK_CTX.lock() {
                    if let Some(ref ctx) = *guard {
                        if !pressed || is_point_inside_mirror_client(ctx, ms.pt) {
                            if is_target_foreground(ctx) {
                                let _ = ctx.tx.send(CaptureWorkerMsg::Input(RawInputEvent {
                                    trigger: InputTrigger {
                                        kind: InputTriggerKind::Mouse,
                                        code: btn_code.to_string(),
                                    },
                                    pressed,
                                }));
                            }
                        }
                    }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    unsafe extern "system" fn foreground_event_proc(
        _hook: HWINEVENTHOOK,
        _event: u32,
        _hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        if let Ok(guard) = HOOK_CTX.lock() {
            if let Some(ref ctx) = *guard {
                if !is_target_foreground(ctx) {
                    let _ = ctx.tx.send(CaptureWorkerMsg::FocusLost);
                }
            }
        }
    }

    pub fn start_capture_hook(
        mirror_pid: Option<u32>,
        tx: UnboundedSender<CaptureWorkerMsg>,
    ) -> Result<HookHandle, String> {
        {
            let mut guard = HOOK_CTX.lock().map_err(|_| "Hook context poisoned")?;
            *guard = Some(HookContext {
                tx,
                mirror_pid,
                app_pid: std::process::id(),
            });
        }

        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<u32, String>>();
        let join = std::thread::Builder::new()
            .name("droidbridge-input-hook".to_string())
            .spawn(move || unsafe {
                let tid = GetCurrentThreadId();
                HOOK_THREAD_ID.store(tid, Ordering::SeqCst);

                let kb_hook: HHOOK =
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), std::ptr::null_mut(), 0);
                let ms_hook: HHOOK =
                    SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), std::ptr::null_mut(), 0);
                let fg_hook: HWINEVENTHOOK = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    std::ptr::null_mut(),
                    Some(foreground_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );

                if kb_hook.is_null() || ms_hook.is_null() {
                    if !kb_hook.is_null() {
                        UnhookWindowsHookEx(kb_hook);
                    }
                    if !ms_hook.is_null() {
                        UnhookWindowsHookEx(ms_hook);
                    }
                    if !fg_hook.is_null() {
                        UnhookWinEvent(fg_hook);
                    }
                    let _ = ready_tx.send(Err("Failed registering Windows input hooks.".to_string()));
                    return;
                }

                let _ = ready_tx.send(Ok(tid));
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                UnhookWindowsHookEx(kb_hook);
                UnhookWindowsHookEx(ms_hook);
                if !fg_hook.is_null() {
                    UnhookWinEvent(fg_hook);
                }
                if let Ok(mut guard) = HOOK_CTX.lock() {
                    *guard = None;
                }
            })
            .map_err(|e| format!("Failed spawning input hook thread: {e}"))?;

        let tid = ready_rx
            .recv()
            .map_err(|_| "Input hook thread failed to initialize.".to_string())??;

        Ok(HookHandle {
            thread_id: tid,
            join: Some(join),
        })
    }
}

#[cfg(not(windows))]
mod win32_hooks {
    use super::CaptureWorkerMsg;
    use tokio::sync::mpsc::UnboundedSender;

    pub struct HookHandle;
    impl HookHandle {
        pub fn stop(self) {}
    }
    pub fn is_pid_foreground(_pid: u32) -> bool {
        false
    }
    pub fn start_capture_hook(
        _mirror_pid: Option<u32>,
        _tx: UnboundedSender<CaptureWorkerMsg>,
    ) -> Result<HookHandle, String> {
        Ok(HookHandle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn profile_crud_and_disconnect_cleanup_reset_input_state() {
        let cap = InputCaptureManager::default();
        let profiles = cap.list_profiles().await.unwrap();
        assert!(!profiles.is_empty());

        // Cannot enter Interaction Mode when control session is disconnected
        let mirror = MirrorManager::default();
        let err = cap.set_mode(ControlMode::Interact, &mirror).await.unwrap_err();
        assert!(err.contains("Connect the Android control channel"));

        // Stop session cleans up safely even when idle
        let stopped = cap.stop_control_session().await;
        assert!(!stopped.active);
        assert_eq!(stopped.mode, ControlMode::Edit);
        assert_eq!(stopped.active_pointers, 0);
    }

    #[tokio::test]
    #[ignore = "Requires a live ADB-authorized Android device or emulator"]
    async fn live_adb_scrcpy_control_delivery_multitouch_and_cleanup() {
        let adb = AdbManager::new(SystemCommandRunner);
        let settings = DesktopSettings::default();
        let devices = adb.list_devices(&settings).await.expect("adb devices");
        let target = devices
            .into_iter()
            .find(|d| d.state == crate::models::AdbDeviceState::Device)
            .expect("no authorized ADB device/emulator attached");

        let mirror = MirrorManager::default();
        let cap = InputCaptureManager::default();

        let status = cap
            .start_control_session(&adb, &settings, &mirror, target.serial.clone())
            .await
            .expect("start_control_session should connect to scrcpy-server");
        assert!(status.active);
        assert!(status.display_width.is_some());
        assert!(status.display_height.is_some());
        println!(
            "CONTROL CONNECTED: {:?}x{:?} ({})",
            status.display_width, status.display_height, status.orientation
        );

        let interact = cap
            .set_mode(ControlMode::Interact, &mirror)
            .await
            .expect("enter interact mode");
        assert_eq!(interact.mode, ControlMode::Interact);

        // Simultaneous hold + directional multi-touch + release
        assert!(cap
            .dispatch_input_event(InputTriggerKind::Key, "KeyE".to_string(), true)
            .await
            .unwrap());
        assert!(cap
            .dispatch_input_event(InputTriggerKind::Key, "KeyW".to_string(), true)
            .await
            .unwrap());
        assert!(cap
            .dispatch_input_event(InputTriggerKind::Key, "KeyD".to_string(), true)
            .await
            .unwrap());
        assert_eq!(cap.get_status(&mirror).await.active_pointers, 2);

        // Tap Space + MouseRight + Drag KeyJ
        assert!(cap
            .dispatch_input_event(InputTriggerKind::Key, "Space".to_string(), true)
            .await
            .unwrap());
        assert!(cap
            .dispatch_input_event(InputTriggerKind::Mouse, "MouseRight".to_string(), true)
            .await
            .unwrap());
        assert!(cap
            .dispatch_input_event(InputTriggerKind::Key, "KeyJ".to_string(), true)
            .await
            .unwrap());

        // Orientation change releases held pointers and updates dimensions
        cap.sync_orientation("landscape").await;
        let ls = cap.get_status(&mirror).await;
        assert_eq!(ls.orientation, "landscape");
        assert_eq!(ls.active_pointers, 0);
        assert!(ls.display_width.unwrap() >= ls.display_height.unwrap());

        // Disconnect cleans up socket, server child, and ADB forward
        let stopped = cap.stop_control_session().await;
        assert!(!stopped.active);
        assert_eq!(stopped.mode, ControlMode::Edit);
        assert_eq!(stopped.active_pointers, 0);

        // Subsequent events after disconnect must be ignored
        assert!(!cap
            .dispatch_input_event(InputTriggerKind::Key, "Space".to_string(), true)
            .await
            .unwrap());
    }
}
