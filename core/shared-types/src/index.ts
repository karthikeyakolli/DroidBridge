export const PROTOCOL_VERSION = "1.0" as const;
export const DEFAULT_COMPANION_PORT = 38271;
export const COMPANION_PACKAGE_ID = "com.droidbridge.mobile";
export const COMPANION_MAIN_ACTIVITY = "com.droidbridge.mobile.MainActivity";
export const PAIRING_CODE_LENGTH = 6;
export const PAIRING_CODE_TTL_SECONDS = 180;
export const MAX_AUTH_ATTEMPTS = 5;

export type TransportKind = "usb-adb" | "wifi-adb" | "wifi-tcp";

export type AdbDeviceState =
  | "device"
  | "unauthorized"
  | "offline"
  | "bootloader"
  | "recovery"
  | "unknown";

export interface AdbDevice {
  serial: string;
  state: AdbDeviceState;
  model: string | null;
  product: string | null;
  deviceName: string | null;
  transportId: string | null;
  companionInstalled: boolean;
  companionVersion: string | null;
}

export interface AdbEnvironmentStatus {
  available: boolean;
  executablePath: string | null;
  version: string | null;
  bundledApkPath: string | null;
  bundledApkExists: boolean;
  error: string | null;
  installGuidance: string[];
}

export type SessionPhase =
  | "idle"
  | "discovering"
  | "forwarding"
  | "connecting"
  | "awaiting_pairing"
  | "authenticating"
  | "connected"
  | "error";

export interface BatteryStatus {
  levelPercent: number;
  isCharging: boolean;
  chargeSource: "usb" | "ac" | "wireless" | "none" | "unknown";
  temperatureCelsius: number | null;
}

export type DeviceOrientation = "portrait" | "landscape" | "reverse_portrait" | "reverse_landscape" | "unknown";

export interface DeviceStatusPayload {
  deviceName: string;
  manufacturer: string;
  model: string;
  androidVersion: string;
  sdkInt: number;
  companionVersion: string;
  battery: BatteryStatus;
  orientation: DeviceOrientation;
  sessionStartedAtMs: number;
  localEndpoint: string;
}

export interface ConnectionSessionInfo {
  phase: SessionPhase;
  transport: TransportKind;
  deviceSerial: string | null;
  localPort: number | null;
  remotePort: number;
  sessionId: string | null;
  connectedAtMs: number | null;
  lastPingRttMs: number | null;
  remainingAuthAttempts: number | null;
  deviceStatus: DeviceStatusPayload | null;
  lastError: string | null;
}

export type ThemePreference = "dark" | "light" | "system";

export interface DesktopSettings {
  adbPathOverride: string | null;
  preferredLocalPort: number;
  remoteCompanionPort: number;
  autoRefreshDevices: boolean;
  refreshIntervalSeconds: number;
  companionApkPathOverride: string | null;
  scrcpyPathOverride: string | null;
  theme?: ThemePreference;
  reducedVisualEffects?: boolean;
  showOverlays?: boolean;
  overlayOpacity?: number;
  playerSidebarOpen?: boolean;
}

export type MirrorPhase =
  | "idle"
  | "discovering"
  | "connecting"
  | "starting"
  | "receiving_video"
  | "streaming"
  | "reconnecting"
  | "stopping"
  | "error";

export type MirrorResolutionPreset = 720 | 1080 | 1280 | 1600 | 1920 | 0;
export type MirrorFpsPreset = 24 | 30 | 45 | 60;
export type MirrorBitratePreset = "2M" | "4M" | "8M" | "12M";

export interface MirrorConfig {
  maxSize: number;
  maxFps: number;
  videoBitRate: string;
  fullscreen: boolean;
}

export interface MirrorEnvironmentStatus {
  available: boolean;
  scrcpyVersion: string | null;
  executablePath: string | null;
  bundleDirectory: string | null;
  missingDependencies: string[];
  licensePresent: boolean;
  error: string | null;
}

export interface PipelineMetrics {
  bytesReceived: number;
  bitrateKbps: number;
  avgPacketIntervalUs: number;
  maxPacketIntervalUs: number;
  packetDelaysOver100ms: number;
  packetsSubmitted: number;
  avgDecodeUs: number;
  maxDecodeUs: number;
  decoderErrors: number;
  resolutionChanges: number;
  lastResetDurationUs: number;
  wsFramesSerialized: number;
  wsFramesSent: number;
  wsBytesSent: number;
  wsCoalescedFrames: number;
  wsErrors: number;
  wsQueueDepth: number;
  avgWsSendUs: number;
  maxWsSendUs: number;
  avgFrameIntervalUs: number;
  p50FrameIntervalUs: number;
  p95FrameIntervalUs: number;
  maxFrameIntervalUs: number;
  lastOrientationTransitionUs: number;
}

export interface MirrorSessionInfo {
  phase: MirrorPhase;
  deviceSerial: string | null;
  transport: TransportKind;
  config: MirrorConfig;
  pid: number | null;
  windowFound: boolean;
  fullscreen: boolean;
  streamWidth: number | null;
  streamHeight: number | null;
  orientation: DeviceOrientation;
  startedAtMs: number | null;
  lastError: string | null;
  recentLogs: string[];
  wsPort: number | null;
  packetsReceived: number;
  framesDecoded: number;
  nonBlackFrames: number;
  decoderName: string | null;
  diagnosticReason: string | null;
  pipelineMetrics?: PipelineMetrics;
}

export type ControlActionType = "tap" | "hold" | "directional" | "drag" | "key";
export type InputTriggerKind = "key" | "mouse";
export type ControlMode = "edit" | "interact";

export interface InputTrigger {
  kind: InputTriggerKind;
  code: string;
}

export interface DirectionKeySet {
  up: string;
  down: string;
  left: string;
  right: string;
}

export interface ControlBinding {
  id: string;
  label: string;
  actionType: ControlActionType;
  enabled: boolean;
  trigger: InputTrigger;
  x: number;
  y: number;
  width: number;
  height: number;
  secondaryX: number | null;
  secondaryY: number | null;
  directionKeys: DirectionKeySet | null;
  androidKeycode: number | null;
  dragDurationMs: number;
}

export interface ControlProfile {
  id: string;
  name: string;
  targetAppId: string | null;
  referenceWidth: number;
  referenceHeight: number;
  profileVersion: number;
  createdAtMs: number;
  updatedAtMs: number;
  bindings: ControlBinding[];
}

export interface ControlSessionStatus {
  active: boolean;
  mode: ControlMode;
  deviceSerial: string | null;
  profileId: string | null;
  profileName: string | null;
  displayWidth: number | null;
  displayHeight: number | null;
  orientation: DeviceOrientation;
  simultaneousTouchSupported: boolean;
  maxSimultaneousPointers: number;
  activePointers: number;
  activeKeys: string[];
  mirrorWindowFocused: boolean;
  lastError: string | null;
}

export type WirelessPhase =
  | "disconnected"
  | "discovering"
  | "pairing_required"
  | "pairing"
  | "connecting"
  | "connected"
  | "reconnecting"
  | "authorization_required"
  | "connection_failed";

export interface WirelessMdnsService {
  instanceName: string;
  serviceType: string;
  host: string;
  port: number;
  address: string;
  isPairingService: boolean;
}

export interface WirelessStateInfo {
  phase: WirelessPhase;
  selectedTransport: "usb" | "wifi";
  mdnsSupported: boolean;
  mdnsMessage: string | null;
  discoveredServices: WirelessMdnsService[];
  activeSerial: string | null;
  activeHost: string | null;
  activePort: number | null;
  legacyTcpipActive: boolean;
  lastError: string | null;
  troubleshootingHint: string | null;
}

export interface KnownDevicePreference {
  serial: string;
  label: string;
  preferredTransport: TransportKind;
  lastHost: string | null;
  lastPort: number | null;
  lastConnectedAtMs: number;
}
