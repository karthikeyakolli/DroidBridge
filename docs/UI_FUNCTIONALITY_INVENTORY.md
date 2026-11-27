# DroidBridge V1 — Pre-Redesign UI Functionality Inventory

**Purpose**: Complete authoritative audit of every interactive control, navigation destination, form, slider, selector, keyboard shortcut, drag operation, callback, and Tauri IPC command in `apps/desktop/src/` prior to the Liquid Glass UI/UX transformation. Every item below MUST remain accessible and functional after the redesign.

---

## 1. Global Application Shell & Navigation ([`App.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/App.tsx), [`Sidebar.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/Sidebar.tsx))

| Element | Location | Purpose | Callback & State | Backend IPC | Loading / Success / Error |
| --- | --- | --- | --- | --- | --- |
| Primary Nav: `Home` | `Sidebar` | Switch active view to `home` | `onSelectTab("home")` (`handleSelectTab` clears `errorMessage`, updates `tab`) | — | Immediate tab switch |
| Primary Nav: `Play` | `Sidebar` | Switch active view to `play` | `onSelectTab("play")` | — | Immediate tab switch |
| Primary Nav: `Game Controls` | `Sidebar` | Switch active view to `controls` | `onSelectTab("controls")` | — | Immediate tab switch |
| Primary Nav: `Devices` | `Sidebar` | Switch active view to `devices` | `onSelectTab("devices")` | — | Immediate tab switch |
| Primary Nav: `Settings` | `Sidebar` | Switch active view to `settings` | `onSelectTab("settings")` | — | Immediate tab switch |
| Secondary Nav: `Advanced Diagnostics` | `Sidebar` footer | Switch active view to `diagnostics` | `onSelectTab("diagnostics")` | — | Immediate tab switch |
| Live Status Box | `Sidebar` footer | Display live status (`Playing Live`, `Starting Screen`, `Receiving Video`, `Setup Needed`, `Phone Linked`, `Enter PIN`, `Connecting`, `Connection Issue`, `Not Connected`) | Derived from `session`, `mirror`, `controlStatus`, `env?.available` | Polled via `get_mirror_status`, `get_control_status`, `get_session_state` | Updates dynamically at `600 ms` while active or `settings.refreshIntervalSeconds` |
| Startup Storage Notice + `Dismiss` button | `App.tsx` main area | Display SQLite recovery message if DB backed up on launch; dismiss alert | `setStartupNotice(null)` | `get_startup_notice` | Renders when non-null; clears locally on click |
| Auto-connect & Polling Loops | `App.tsx` effects | Auto-reconnect saved Wi-Fi devices once at launch; auto-poll device list and subsystem state | `autoConnectKnownWireless`, `syncAll`, `600 ms` active mirror/control poller | `auto_connect_known_wireless`, `list_devices`, `get_session_state`, `get_mirror_status`, `get_control_status`, `get_wireless_state` | Respects `settings.autoRefreshDevices` & `refreshIntervalSeconds` |

---

## 2. Home View ([`HomeView.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/HomeView.tsx), [`DeviceStatusPanel.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/DeviceStatusPanel.tsx))

| Element | Purpose | Callback & State | Backend IPC | Loading / Success / Error |
| --- | --- | --- | --- | --- |
| `Check for Phones` button | Re-scan ADB devices & sync states | `onRefresh` (`runAction(syncAll)`) | `check_environment`, `list_devices`, etc. | Disabled while `busy`; updates devices/error |
| `Pair Over Wi-Fi` button | Navigate to `devices` wireless setup | `onGoToDevices` | — | Opens `Devices` view |
| Hero CTA: `Open Play Screen` / `Find My Phone` | Launch Play view & auto-start stream (`handleGoToPlay`), or refresh device scan when none ready | `onGoToPlay` / `onRefresh` | `start_mirroring`, `start_control_session`, `set_control_mode("interact")` | Switches to `Play` and starts mirroring when ready |
| Environment Alert `Diagnostics` button | Open diagnostics when ADB unavailable | `onGoToDiagnostics` | — | Opens `Advanced Diagnostics` |
| Error Alert `Details` button | Inspect failure details on `errorMessage` or `wireless.lastError` | `onGoToDiagnostics` | — | Opens `Advanced Diagnostics` |
| 6-Digit Pairing Code Form (`#pairing-code-input`, `Link Phone`, `Cancel`) | Numeric PIN entry (`maxLength=6`, digits filtered) during `awaiting_pairing` / `authenticating` | `onSubmitPairingCode(code)`, `onDisconnect` | `submit_pairing_code`, `disconnect_session` | `Link Phone` disabled if `busy || len < 4`; transitions to `connected` or error |
| Connected Device Status Panel (`Ping`, `Refresh`, `Disconnect`) | Shows `deviceName`, manufacturer/model, Android/API version, battery `%` & charging source, orientation, companion version, ping RTT, transport endpoint, `sessionId`; loopback `TEST MODE` badge | `onPing`, `onRefreshStatus`, `onDisconnect` | `ping_companion`, `refresh_device_status`, `disconnect_session` | `Disconnect` prompts `window.confirm` when stream or controls active |
| Phone Cards (`Connect`, `Play`, `Disconnect`) | Per-device status (`USB`/`Wi-Fi`, `Connected`/`Available`/`Needs Phone Approval`/`Offline`) and 1-click connect/play/disconnect | `onBeginConnection(serial)`, `onGoToPlay`, `onDisconnect` | `smart_connect_device`, `disconnect_session` | Disables `Connect` while `busy`, unauthorized, or `awaiting_pairing` |
| Saved Wi-Fi Card `Reconnect Wi-Fi` button | Reconnect known `wifi-adb` device when offline/hidden | `onReconnectKnownWifi(host, port)` | `reconnect_wireless_device`, `smart_connect_device` | Disabled while `busy`; syncs state |

---

## 3. Play View ([`MirrorView.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/MirrorView.tsx), [`EmbeddedPhoneScreen.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/EmbeddedPhoneScreen.tsx))

| Element | Purpose | Callback & State | Backend IPC | Loading / Success / Error |
| --- | --- | --- | --- | --- |
| Status & Orientation Badges | Shows `Disconnected / Discovering Phone / Connecting / Starting Screen / Receiving Video / Streaming Live / Reconnecting / Streaming Failed` and `Portrait / Landscape` | Derived from `mirror.phase`, `renderedFrames`, `mirror.orientation` | `get_mirror_status` | Live updates |
| Toolbar Refresh icon button | Re-sync device & session state | `onRefresh` | `syncAll` | Disabled while `busy` |
| `Overlays On` / `Overlays Hidden` button | Toggle key mapping badges over video canvas | `onToggleOverlays` (`showOverlays`) | — | Instant UI state |
| `Edit Controls` button | Switch to Game Controls Studio | `onGoToControls` | — | Opens `controls` tab |
| `Fullscreen` / minimize toggle button | Enter/exit HTML5 fullscreen on stage container & notify backend | `handleFullscreen` (`requestFullscreen` + `onToggleFullscreen`) | `toggle_mirror_fullscreen` | Disabled unless stream active |
| `Hide Panel` / `Show Panel` button | Collapse/expand Play right-side inspector | `setShowSidebar` | — | Responsive grid toggle |
| `Start Play` / `Stop` button | Start or stop embedded mirroring + `interact` control session | `onStartMirroring(serial)` / `onStopMirroring` | `start_mirroring` / `stop_mirroring`, `start_control_session` | `Start Play` disabled when busy/active/no ready device |
| Stream Notice `Diagnostics` button | Shown on `errorMessage`, `mirror.lastError`, `renderError`, or `all_black_frames` | `onGoToDiagnostics` | — | Opens `diagnostics` |
| Stage Topbar `Controls: Play` / `Controls: Edit` toggle & `Enable Touch & Key Input` button | Switch between live gameplay interaction (`interact`) and on-stream marker editing (`edit`), or attach control channel manually | `onSetControlMode`, `onStartControlSession` | `set_control_mode`, `start_control_session` | Shown dynamically per `controlStatus.active` |
| Embedded Video Canvas (`<canvas class="embedded-video-canvas">`) | WebGL2 YUV420p (`DBV1`) hardware-accelerated frame renderer via WebSocket (`ws://127.0.0.1:wsPort`); maintains exact `dims.w / dims.h` aspect ratio | `onRenderTelemetry`, `onDirectTouch` (left mouse down/move/up normalized `[0,1]`), `onDispatchInput` (right click + keyboard down/up when focused in `interact`), `onReleaseAll` (`onBlur`), draggable/resizable overlay markers when `allowEditOnStream` | Direct WebSocket (`wsPort`), `inject_direct_touch`, `dispatch_input_event`, `release_all_inputs`, `save_control_profile` | Placeholder shows idle/starting/receiving/reconnecting/error copy + quick `Start Play View` CTA |
| `Control Profile` selector (`#play-profile-select`) | Switch active control mapping profile | `onSelectProfile(id)` | `select_control_profile`, `get_control_status` | Disabled? No — updates immediately |
| `Key Overlay Transparency` slider (`#play-overlay-opacity`) | Adjust badge opacity (`0.20..1.00`, step `0.05`) | `onChangeOverlayOpacity` | — | Live visual update |
| `Customize Keys` & `Release Stuck Keys` buttons | Open Controls view; clear held pointers/keys | `onGoToControls`, `onReleaseAll` | `release_all_inputs` | Instant execution |
| Video Quality Card: `Phone` (`#play-device-select`), `Resolution` (`#play-res-select`: `720, 1080, 1280, 1600, 1920, 0`), `Frame Rate` (`#play-fps-select`: `24, 30, 45, 60`), `Bitrate` (`#play-bitrate-select`: `2M, 4M, 8M, 12M`) | Configure target device and scrcpy parameters (with Smooth/Balanced/High alignment) | `onSelectSerial`, `onChangeConfig` | Passed to `start_mirroring` | Locked (`disabled`) while stream active (`isActive`) |

---

## 4. Game Controls Studio ([`ControlsView.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/ControlsView.tsx))

| Element | Purpose | Callback & State | Backend IPC | Loading / Success / Error |
| --- | --- | --- | --- | --- |
| Session Header Controls (`Edit Layout`, `Test Live Controls`, `Pause Controls`, `Enable Controls (...)`) | Attach/detach scrcpy control channel and switch `edit` vs `interact` | `onSetMode("edit"\|"interact")`, `onStopControlSession`, `onStartControlSession` | `start_control_session`, `stop_control_session`, `set_control_mode` | Disabled while `busy` or no ready device |
| Profile Selector `<select>` | Choose active profile (`name` + optional `targetAppId`) | `onSelectProfile` | `select_control_profile`, `get_control_status` | Disabled while `busy` or `!isEditMode` |
| Profile CRUD Bar (`New Profile`, `Save Profile*`/`Saved`, `Rename`, `Duplicate`, `Export`, `Import`, `Reset Layout`, `Delete`) | Full SQLite profile lifecycle + inline forms (`showNewProfile`, `showRenameProfile`, `importOpen` JSON textarea, `exportText` readOnly textarea + `Close Export`) | `onCreateProfile`, `onSaveProfile`, `onRenameProfile`, `onDuplicateProfile`, `onExportProfile`, `onImportProfile`, `onRestoreDefaults`, `onDeleteProfile` | Corresponding `*_control_profile` Tauri commands | `Delete` disabled if `profiles.length <= 1`; `Save` enabled when `dirty` |
| Toolbar Overlay Controls (`Hide Key Badges` / `Show Key Badges`, `Opacity` range `0.15..1.00`, resolution badge) | Toggle preview overlays & transparency | `onToggleOverlays`, `onChangeOverlayOpacity` | — | Instant update |
| Add Binding Bar (`+ Tap Button`, `+ Hold Button`, `+ Movement D-Pad`, `+ Swipe / Drag`, `+ Android Key`) | Append new `ControlBinding` onto normalized canvas | `addBinding(actionType)` | Saved on `Save Profile*` | Only shown in `Edit Layout` (`isEditMode`) |
| Editor / Live Preview Stage | Shows `EmbeddedPhoneScreen` when stream active (`mirror.phase === "streaming" && mirror.wsPort`), otherwise `.phone-canvas` (`portrait` / `landscape`) supporting drag-to-move, `End` secondary handle drag for `drag`, bottom-right resize handle, and live keyboard/mouse test capture (`keydown/keyup/mousedown/mouseup/onBlur`) | `setDragOp`, `setSelectedBindingId`, `onDispatchInput`, `onDirectTouch`, `onReleaseAll` | `dispatch_input_event`, `inject_direct_touch`, `release_all_inputs` | Normalized `0..1` coordinates rounded to 4 decimals |
| Binding Inspector (`Delete` button, `Label` input, `Mapping enabled` checkbox, directional `UP/DOWN/LEFT/RIGHT` key capture buttons, `Input Trigger` key capture + Mouse `<select>` [`MouseLeft..MouseForward`], `Android KeyEvent Code` `<select>` [`4,3,66,62,24,25,61`], `Norm X/Y` & `Size W×H` readouts) | Edit selected binding attributes and key/mouse triggers | `removeSelectedBinding`, `updateSelectedBinding`, window `keydown` capture listener (`setCapturingField`) | Persisted on `Save Profile*` | Disabled when `!isEditMode` |
| Delivery Architecture Card | Displays `maxSimultaneousPointers` and live `activeKeys` | Read-only from `controlStatus` | `get_control_status` | Real-time update |

---

## 5. Devices View ([`DevicesView.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/DevicesView.tsx))

| Element | Purpose | Callback & State | Backend IPC | Loading / Success / Error |
| --- | --- | --- | --- | --- |
| `Scan for Phones` button | Refresh ADB devices & state | `onRefresh` | `syncAll` | Disabled while `busy` |
| Device List Card (`Install App`/`Update App`, `Open App`, `Disconnect`, `Connect`, row click select) | Select device, manually install/launch `DroidBridge-Mobile.apk`, connect/disconnect USB or Wi-Fi device | `onSelectSerial`, `onInstallCompanion`, `onLaunchCompanion`, `onDisconnect`, `onBeginConnection` | `install_companion`, `launch_companion`, `disconnect_session`, `smart_connect_device` | Install disabled if `!env?.bundledApkExists`; Connect navigates to `home` |
| `Pair Phone Over Wi-Fi (Android 11+)`: `Scan Wi-Fi`, discovered mDNS list + `Use` button | Discover `_adb-tls-pairing._tcp` / `_adb-tls-connect._tcp` via mDNS and auto-fill pairing or connect fields | `onDiscoverMdns`, populate `pairHost/Port` or `connHost/Port` | `discover_wireless_mdns` | Appends discovered endpoints |
| Step 1 Pairing Inputs (`pairHost`, `pairPort`, 6-digit `pairCode`) + `Pair This Phone` button | Execute `adb pair` for Android 11+ wireless debugging | `onPairWireless` | `pair_wireless_device` | Disabled unless host, port & 6 digits set; clears PIN on submit |
| Step 2 Connect Inputs (`connHost`, `connPort`) + `Connect Over Wi-Fi`, `Reconnect`, `Disconnect Wi-Fi` buttons | Connect/reconnect/disconnect Android wireless ADB endpoint | `onConnectWireless`, `onReconnectWireless`, `onDisconnectWireless` | `connect_wireless_device`, `reconnect_wireless_device`, `disconnect_wireless_device` | Disabled while `busy` or missing fields |
| `Previously Paired Phones` List (`Reconnect`, `Trash2` Forget buttons) | Reconnect saved known devices or remove local SQLite record | `onConnectWireless`, `onForgetKnownDevice` | `connect_wireless_device`, `forget_known_device` | Saved locally without credentials |
| `Older Android (8–10) Wi-Fi Helper` (`Show`/`Hide` toggle, `Enable Wi-Fi Mode on ...` button) | Bootstrap `adb tcpip 5555` over USB for Android 8–10 | `setShowLegacyWifi`, `onBootstrapLegacy(serial, 5555)` | `bootstrap_legacy_wireless` | Enabled only when an authorized USB device is connected |

---

## 6. Settings View ([`SettingsView.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/SettingsView.tsx))

| Element | Purpose | Callback & State | Backend IPC | Loading / Success / Error |
| --- | --- | --- | --- | --- |
| `#adb-override` text input | Optional custom ADB executable path | `setForm` (`adbPathOverride`) | `update_settings` | Persisted on Save |
| `#apk-override` text input | Optional custom Companion APK path | `setForm` (`companionApkPathOverride`) | `update_settings` | Persisted on Save |
| `#scrcpy-override` text input | Optional custom `scrcpy` directory/executable override | `setForm` (`scrcpyPathOverride`) | `update_settings` | Persisted on Save |
| `#local-port` number input (`1024..65535`) | Desktop local forwarded TCP port | `setForm` (`preferredLocalPort`) | `update_settings` | Persisted on Save |
| `#remote-port` number input (`1024..65535`) | Android companion TCP port | `setForm` (`remoteCompanionPort`) | `update_settings` | Persisted on Save |
| `Auto-refresh USB & Wi-Fi devices` checkbox + `Interval (s)` number (`2..60`) | Toggle & pace device background polling | `setForm` (`autoRefreshDevices`, `refreshIntervalSeconds`) | `update_settings` | Interval disabled when unchecked |
| `Reset Defaults` & `Save Settings` buttons | Restore default settings or save form + show `Saved` badge | `onSave(DEFAULT_SETTINGS)`, `onSave(form)` | `update_settings` | Disabled while `busy` |
| `Open Advanced Diagnostics` button | Navigate to `diagnostics` | `onOpenDiagnostics` (`handleSelectTab("diagnostics")`) | — | Opens Diagnostics page |
| Transport & Storage Architecture KV cards | Displays wire protocol (`NDJSON v1.0`), RAM-only credentials, SQLite WAL storage | Read-only informational | — | Always rendered |

---

## 7. Advanced Diagnostics View ([`DiagnosticsView.tsx`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/DiagnosticsView.tsx))

| Element | Purpose | Callback & State | Backend IPC | Loading / Success / Error |
| --- | --- | --- | --- | --- |
| `Refresh` button | Full subsystem state sync | `onRefresh` (`syncAll`) | All status IPC commands | Disabled while `busy` |
| `Copy Diagnostics` / `Copied Snapshot` button | Copy JSON telemetry snapshot (`adb`, `devices`, `companionSession`, `wireless`, `videoEngine` + `pipelineMetrics`, `renderer`, `inputChannel`, `recentLogs`) to clipboard | `navigator.clipboard.writeText(...)` | — | Shows confirmation for 2s |
| ADB & Companion Link Card | Shows ADB version, device serials/states, companion phase & transport, wireless phase & mDNS support | Read-only | `check_environment`, `list_devices`, `get_session_state`, `get_wireless_state` | Live state |
| Video Stream, Decoder & Input Card | Shows `scrcpyVersion`, packets/frames/visible count, decoder (`avcodec-63`), WebGL2 rendered frames & FPS, input mode & active pointers | Read-only | `check_mirror_environment`, `get_mirror_status`, `renderTelemetry`, `get_control_status` | Live state |
| Last Technical Error Details Alert | Renders `mirror.lastError ?? renderTelemetry.renderError ?? controlStatus.lastError ?? session.lastError` | Conditional alert | — | Visible on error |
| Recent Stream & Engine Logs box | Displays last sanitized `mirror.recentLogs` | Read-only scrollable mono log | `get_mirror_status` | Always rendered |
| Developer Loopback Companion Test (Port input + `Connect Mock Loopback` button) | Connect to a mock companion on `127.0.0.1:port` | `onBeginDirectConnection("127.0.0.1", port)` | `begin_direct_connection` | Disabled while `busy` or connected |
