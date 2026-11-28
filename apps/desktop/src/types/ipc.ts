import { invoke } from "@tauri-apps/api/core";
import type {
  DashboardToPlayerMessage,
  PlayerManagerStatus,
  PlayerToDashboardMessage,
} from "./playerIpc";
import type {
  ControllerLiveState,
  ControllerMappingConfig,
  InputDeviceInfo,
  InputDevicePreference,
  InputSourceToggleState,
  MappingValidationResult,
  UnifiedInputSummary,
} from "./unifiedInput";
import type {
  AdbDevice,
  AdbEnvironmentStatus,
  ConnectionSessionInfo,
  ControlMode,
  ControlProfile,
  ControlSessionStatus,
  DesktopSettings,
  DeviceStatusPayload,
  InputTriggerKind,
  KnownDevicePreference,
  MirrorConfig,
  MirrorEnvironmentStatus,
  MirrorSessionInfo,
  WirelessStateInfo,
} from "@droidbridge/shared-types";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in (window as unknown as Record<string, unknown>)
  );
}

async function callBackend<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Tauri desktop backend is not attached. Launch DroidBridge using `npm run tauri dev` or the compiled desktop binary.",
    );
  }
  return await invoke<T>(command, args);
}

export const bridgeApi = {
  getStartupNotice: () => callBackend<string | null>("get_startup_notice"),
  checkEnvironment: () => callBackend<AdbEnvironmentStatus>("check_environment"),
  listDevices: () => callBackend<AdbDevice[]>("list_devices"),
  installCompanion: (serial: string) =>
    callBackend<string>("install_companion", { serial }),
  launchCompanion: (serial: string) =>
    callBackend<string>("launch_companion", { serial }),
  beginUsbConnection: (serial: string) =>
    callBackend<ConnectionSessionInfo>("begin_usb_connection", { serial }),
  smartConnectDevice: (serial: string) =>
    callBackend<ConnectionSessionInfo>("smart_connect_device", { serial }),
  autoConnectKnownWireless: () =>
    callBackend<WirelessStateInfo>("auto_connect_known_wireless"),
  beginDirectConnection: (host: string, port: number) =>
    callBackend<ConnectionSessionInfo>("begin_direct_connection", { host, port }),
  submitPairingCode: (pairingCode: string) =>
    callBackend<ConnectionSessionInfo>("submit_pairing_code", { pairingCode }),
  refreshDeviceStatus: () =>
    callBackend<DeviceStatusPayload>("refresh_device_status"),
  pingCompanion: () => callBackend<number>("ping_companion"),
  disconnectSession: () =>
    callBackend<ConnectionSessionInfo>("disconnect_session"),
  getSessionState: () =>
    callBackend<ConnectionSessionInfo>("get_session_state"),
  getSettings: () => callBackend<DesktopSettings>("get_settings"),
  updateSettings: (settings: DesktopSettings) =>
    callBackend<DesktopSettings>("update_settings", { settings }),
  checkMirrorEnvironment: () =>
    callBackend<MirrorEnvironmentStatus>("check_mirror_environment"),
  getMirrorStatus: () => callBackend<MirrorSessionInfo>("get_mirror_status"),
  startMirroring: (serial: string, config: MirrorConfig) =>
    callBackend<MirrorSessionInfo>("start_mirroring", { serial, config }),
  stopMirroring: () => callBackend<MirrorSessionInfo>("stop_mirroring"),
  focusMirrorWindow: () => callBackend<void>("focus_mirror_window"),
  toggleMirrorFullscreen: () =>
    callBackend<MirrorSessionInfo>("toggle_mirror_fullscreen"),
  listControlProfiles: () =>
    callBackend<ControlProfile[]>("list_control_profiles"),
  createControlProfile: (
    name: string,
    targetAppId: string | null,
    referenceWidth: number,
    referenceHeight: number,
  ) =>
    callBackend<ControlProfile>("create_control_profile", {
      name,
      targetAppId,
      referenceWidth,
      referenceHeight,
    }),
  saveControlProfile: (profile: ControlProfile) =>
    callBackend<ControlProfile>("save_control_profile", { profile }),
  deleteControlProfile: (id: string) =>
    callBackend<ControlProfile[]>("delete_control_profile", { id }),
  renameControlProfile: (id: string, newName: string, targetAppId: string | null) =>
    callBackend<ControlProfile>("rename_control_profile", {
      id,
      newName,
      targetAppId,
    }),
  duplicateControlProfile: (id: string, newName: string | null) =>
    callBackend<ControlProfile>("duplicate_control_profile", { id, newName }),
  restoreDefaultControlProfile: () =>
    callBackend<ControlProfile>("restore_default_control_profile"),
  selectControlProfile: (id: string) =>
    callBackend<ControlProfile>("select_control_profile", { id }),
  exportControlProfile: (id: string) =>
    callBackend<string>("export_control_profile", { id }),
  importControlProfile: (rawJson: string) =>
    callBackend<ControlProfile>("import_control_profile", { rawJson }),
  getControlStatus: () =>
    callBackend<ControlSessionStatus>("get_control_status"),
  startControlSession: (serial: string) =>
    callBackend<ControlSessionStatus>("start_control_session", { serial }),
  stopControlSession: () =>
    callBackend<ControlSessionStatus>("stop_control_session"),
  setControlMode: (mode: ControlMode) =>
    callBackend<ControlSessionStatus>("set_control_mode", { mode }),
  dispatchInputEvent: (
    triggerKind: InputTriggerKind,
    code: string,
    pressed: boolean,
  ) =>
    callBackend<boolean>("dispatch_input_event", {
      triggerKind,
      code,
      pressed,
    }),
  releaseAllInputs: () => callBackend<void>("release_all_inputs"),
  injectDirectTouch: (normX: number, normY: number, action: "down" | "move" | "up") =>
    callBackend<void>("inject_direct_touch", { normX, normY, action }),
  getWirelessState: () => callBackend<WirelessStateInfo>("get_wireless_state"),
  setSelectedTransport: (transport: "usb" | "wifi") =>
    callBackend<WirelessStateInfo>("set_selected_transport", { transport }),
  discoverWirelessMdns: () =>
    callBackend<WirelessStateInfo>("discover_wireless_mdns"),
  pairWirelessDevice: (host: string, port: number, pairingCode: string) =>
    callBackend<WirelessStateInfo>("pair_wireless_device", {
      host,
      port,
      pairingCode,
    }),
  connectWirelessDevice: (host: string, port: number) =>
    callBackend<WirelessStateInfo>("connect_wireless_device", { host, port }),
  bootstrapLegacyWireless: (usbSerial: string, port: number) =>
    callBackend<WirelessStateInfo>("bootstrap_legacy_wireless", {
      usbSerial,
      port,
    }),
  disconnectWirelessDevice: () =>
    callBackend<WirelessStateInfo>("disconnect_wireless_device"),
  reconnectWirelessDevice: (host?: string, port?: number) =>
    callBackend<WirelessStateInfo>("reconnect_wireless_device", {
      host: host ?? null,
      port: port ?? null,
    }),
  listKnownDevices: () =>
    callBackend<KnownDevicePreference[]>("list_known_devices"),
  forgetKnownDevice: (serial: string) =>
    callBackend<KnownDevicePreference[]>("forget_known_device", { serial }),
  // ── Player Window IPC ──────────────────────────────────────────────────────
  openPlayerWindow: () => callBackend<number | null>("open_player_window"),
  closePlayerWindow: () => callBackend<void>("close_player_window"),
  getPlayerWindowState: () => callBackend<boolean>("get_player_window_state"),
  getPlayerManagerStatus: () =>
    callBackend<PlayerManagerStatus>("get_player_manager_status"),
  setPlayerFullscreen: (fullscreen: boolean) =>
    callBackend<void>("set_player_fullscreen", { fullscreen }),
  setPlayerAlwaysOnTop: (alwaysOnTop: boolean) =>
    callBackend<void>("set_player_always_on_top", { alwaysOnTop }),
  sendDashboardToPlayerCommand: (message: DashboardToPlayerMessage) =>
    callBackend<boolean>("send_dashboard_to_player_command", { message }),
  sendPlayerToDashboardEvent: (message: PlayerToDashboardMessage) =>
    callBackend<boolean>("send_player_to_dashboard_event", { message }),
  sendAndroidKeyevent: (keycode: number) =>
    callBackend<void>("send_android_keyevent", { keycode }),
  savePlayerScreenshot: (pngBase64: string) =>
    callBackend<string>("save_player_screenshot", { pngBase64 }),
  // ── Unified Input Manager IPC (Phase 3.1) ──────────────────────────────────
  listUnifiedInputDevices: () =>
    callBackend<InputDeviceInfo[]>("list_unified_input_devices"),
  registerUnifiedInputDevice: (device: InputDeviceInfo) =>
    callBackend<InputDeviceInfo>("register_unified_input_device", { device }),
  disconnectUnifiedInputDevice: (deviceId: string) =>
    callBackend<InputDeviceInfo | null>("disconnect_unified_input_device", {
      deviceId,
    }),
  updateInputDevicePreferences: (
    deviceId: string,
    deadzone: number,
    sensitivity: number,
    activeProfileId: string | null,
  ) =>
    callBackend<InputDevicePreference>("update_input_device_preferences", {
      deviceId,
      deadzone,
      sensitivity,
      activeProfileId,
    }),
  listControllerMappings: () =>
    callBackend<ControllerMappingConfig[]>("list_controller_mappings"),
  saveControllerMapping: (config: ControllerMappingConfig) =>
    callBackend<ControllerMappingConfig>("save_controller_mapping", { config }),
  deleteControllerMapping: (id: string) =>
    callBackend<ControllerMappingConfig[]>("delete_controller_mapping", { id }),
  duplicateControllerMapping: (id: string, newName: string | null) =>
    callBackend<ControllerMappingConfig>("duplicate_controller_mapping", {
      id,
      newName,
    }),
  renameControllerMapping: (id: string, newName: string) =>
    callBackend<ControllerMappingConfig>("rename_controller_mapping", {
      id,
      newName,
    }),
  exportControllerMapping: (id: string) =>
    callBackend<string>("export_controller_mapping", { id }),
  importControllerMapping: (rawJson: string) =>
    callBackend<ControllerMappingConfig>("import_controller_mapping", {
      rawJson,
    }),
  validateControllerMapping: (config: ControllerMappingConfig) =>
    callBackend<MappingValidationResult>("validate_controller_mapping_cmd", {
      config,
    }),
  selectActiveControllerMapping: (deviceId: string, mappingId: string) =>
    callBackend<InputDevicePreference>("select_active_controller_mapping", {
      deviceId,
      mappingId,
    }),
  getUnifiedInputSummary: () =>
    callBackend<UnifiedInputSummary>("get_unified_input_summary"),
  getControllerLiveStates: () =>
    callBackend<ControllerLiveState[]>("get_controller_live_states"),
  getInputSourceToggles: () =>
    callBackend<InputSourceToggleState>("get_input_source_toggles"),
  setInputSourceToggles: (toggles: InputSourceToggleState) =>
    callBackend<InputSourceToggleState>("set_input_source_toggles", { toggles }),
};
