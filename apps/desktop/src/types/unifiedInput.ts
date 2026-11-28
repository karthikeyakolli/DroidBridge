export type InputSourceKind =
  | "windows_keyboard"
  | "windows_mouse"
  | "windows_gamepad"
  | "android_gamepad"
  | "phone_controller"
  | "virtual_overlay";

export type InputTransportKind = "local" | "usb" | "wifi" | "bluetooth";

export type InputDeviceConnectionState =
  | "connected"
  | "disconnected"
  | "reconnecting";

export interface InputDeviceCapabilities {
  buttons: boolean;
  axes: boolean;
  triggers: boolean;
  dpad: boolean;
  touch: boolean;
  maxPointers: number;
}

export interface InputDeviceInfo {
  deviceId: string;
  name: string;
  source: InputSourceKind;
  transport: InputTransportKind;
  state: InputDeviceConnectionState;
  capabilities: InputDeviceCapabilities;
  activeProfileId: string | null;
  deadzone: number;
  sensitivity: number;
  lastSeenMs: number;
}

export interface InputDevicePreference {
  deviceId: string;
  name: string;
  source: InputSourceKind;
  activeProfileId: string | null;
  deadzone: number;
  sensitivity: number;
  updatedAtMs: number;
}

export type ControllerMappingTargetKind =
  | "android_key"
  | "touch_tap"
  | "touch_hold"
  | "analog_stick"
  | "trigger_touch";

export interface ControllerControlMapping {
  control: string;
  targetKind: ControllerMappingTargetKind;
  androidKeycode: number | null;
  normX: number | null;
  normY: number | null;
  radius: number | null;
  enabled: boolean;
}

export interface ControllerMappingConfig {
  id: string;
  name: string;
  presetKind: string;
  category: string;
  deviceId: string | null;
  targetAppId: string | null;
  deadzone: number;
  sensitivity: number;
  invertLeftY: boolean;
  invertRightY: boolean;
  triggerThreshold: number;
  mouseSensitivity: number;
  showOverlays: boolean;
  overlayOpacity: number;
  touchLayoutProfileId: string | null;
  priority: number;
  schemaVersion: number;
  createdAtMs: number;
  mappings: ControllerControlMapping[];
  updatedAtMs: number;
}

export interface MappingValidationResult {
  valid: boolean;
  conflicts: string[];
  errors: string[];
}

export interface UnifiedInputSummary {
  totalDevices: number;
  connectedDevices: number;
  totalEventsProcessed: number;
  deduplicatedEvents: number;
  rejectedEvents: number;
  devices: InputDeviceInfo[];
}

export interface ControllerLiveState {
  deviceId: string;
  pressedButtons: string[];
  axes: Record<string, number>;
  rawAxes: Record<string, number>;
  triggers: Record<string, number>;
  rawTriggers: Record<string, number>;
}

export interface InputSourceToggleState {
  windowsGamepad: boolean;
  androidGamepad: boolean;
  phoneController: boolean;
  desktopKeyboardMouse: boolean;
}
