/**
 * PlayerApp — entry point for the #/player hash route.
 *
 * This component is loaded inside the independent Player WebviewWindow.
 * It has no sidebar, no nav shell. It owns its own WebSocket connection
 * to the existing ws_port broadcast by MirrorManager — zero change to the
 * Rust decode pipeline.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type {
  ControlBinding,
  ControlProfile,
  ControlSessionStatus,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";
import { bridgeApi, isTauriRuntime } from "./types/ipc";
import {
  createPlayerEvent,
  isValidDashboardCommand,
} from "./types/playerIpc";
import { PlayerWindow } from "./components/player/PlayerWindow";

const INITIAL_MIRROR: MirrorSessionInfo = {
  phase: "idle",
  deviceSerial: null,
  transport: "usb-adb",
  config: { maxSize: 1280, maxFps: 30, videoBitRate: "4M", fullscreen: false },
  pid: null,
  windowFound: false,
  fullscreen: false,
  streamWidth: null,
  streamHeight: null,
  orientation: "unknown",
  startedAtMs: null,
  lastError: null,
  recentLogs: [],
  wsPort: null,
  packetsReceived: 0,
  framesDecoded: 0,
  nonBlackFrames: 0,
  decoderName: null,
  diagnosticReason: null,
};

const INITIAL_CONTROL: ControlSessionStatus = {
  active: false,
  mode: "edit",
  deviceSerial: null,
  profileId: null,
  profileName: null,
  displayWidth: null,
  displayHeight: null,
  orientation: "portrait",
  simultaneousTouchSupported: true,
  maxSimultaneousPointers: 8,
  activePointers: 0,
  activeKeys: [],
  mirrorWindowFocused: false,
  lastError: null,
};

export function PlayerApp() {
  const [mirror, setMirror] = useState<MirrorSessionInfo>(INITIAL_MIRROR);
  const [controlStatus, setControlStatus] =
    useState<ControlSessionStatus>(INITIAL_CONTROL);
  const [profiles, setProfiles] = useState<ControlProfile[]>([]);
  const [showOverlays, setShowOverlays] = useState(true);
  const [overlayOpacity, setOverlayOpacity] = useState(0.78);
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const pollRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const seenMsgIdsRef = useRef<Set<string>>(new Set());

  const syncMirror = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [m, c, p, s] = await Promise.all([
        bridgeApi.getMirrorStatus(),
        bridgeApi.getControlStatus(),
        bridgeApi.listControlProfiles(),
        bridgeApi.getSettings().catch(() => null),
      ]);
      setMirror(m);
      setControlStatus(c);
      setProfiles(p);
      if (s) {
        if (typeof s.showOverlays === "boolean") setShowOverlays(s.showOverlays);
        if (typeof s.overlayOpacity === "number") setOverlayOpacity(s.overlayOpacity);
        if (typeof s.playerSidebarOpen === "boolean") setSidebarOpen(s.playerSidebarOpen);
      }
    } catch {
      /* ignore — stream may not be active yet */
    }
  }, []);

  // Initial load + emit PLAYER_READY
  useEffect(() => {
    void (async () => {
      await syncMirror();
      if (isTauriRuntime()) {
        const m = await bridgeApi.getMirrorStatus().catch(() => INITIAL_MIRROR);
        await bridgeApi
          .sendPlayerToDashboardEvent(
            createPlayerEvent("PLAYER_READY", m.deviceSerial ?? "none", {
              wsPort: m.wsPort,
            }),
          )
          .catch(() => {});
      }
    })();
  }, [syncMirror]);

  // Listen to typed Dashboard -> Player IPC commands
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    void listen<unknown>("player://command", (event) => {
      const msg = event.payload;
      if (!isValidDashboardCommand(msg)) return;
      if (seenMsgIdsRef.current.has(msg.messageId)) return;
      seenMsgIdsRef.current.add(msg.messageId);
      if (seenMsgIdsRef.current.size > 256) {
        const first = seenMsgIdsRef.current.values().next().value;
        if (first) seenMsgIdsRef.current.delete(first);
      }

      switch (msg.kind) {
        case "PLAYER_FULLSCREEN":
          void bridgeApi.setPlayerFullscreen(true).then(() => setIsFullscreen(true)).catch(() => {});
          break;
        case "PLAYER_EXIT_FULLSCREEN":
          void bridgeApi.setPlayerFullscreen(false).then(() => setIsFullscreen(false)).catch(() => {});
          break;
        case "PLAYER_SET_OVERLAY_VISIBILITY":
          if (typeof msg.payload.visible === "boolean") {
            setShowOverlays(msg.payload.visible);
          }
          break;
        case "PLAYER_SET_OVERLAY_OPACITY":
          if (typeof msg.payload.opacity === "number") {
            setOverlayOpacity(msg.payload.opacity);
          }
          break;
        case "PLAYER_SELECT_PROFILE":
          if (typeof msg.payload.profileId === "string") {
            void bridgeApi
              .selectControlProfile(msg.payload.profileId)
              .then(() => syncMirror())
              .catch(() => {});
          }
          break;
        case "PLAYER_SESSION_AVAILABLE":
        case "PLAYER_SESSION_ENDED":
        case "PLAYER_START":
          void syncMirror();
          break;
        case "PLAYER_CLOSE":
          void bridgeApi.closePlayerWindow().catch(() => {});
          break;
        default:
          break;
      }
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      unlisten?.();
    };
  }, [syncMirror]);

  // Poll mirror status every 800 ms so the player reacts to ws_port appearing
  useEffect(() => {
    if (pollRef.current) clearInterval(pollRef.current);
    pollRef.current = setInterval(() => {
      void syncMirror();
    }, 800);
    return () => {
      if (pollRef.current) clearInterval(pollRef.current);
    };
  }, [syncMirror]);

  const activeProfile =
    profiles.find((p) => p.id === controlStatus.profileId) ??
    profiles[0] ??
    null;

  const handleSaveProfile = useCallback(
    async (profile: ControlProfile) => {
      await bridgeApi.saveControlProfile(profile).catch(() => {});
      await syncMirror();
    },
    [syncMirror],
  );

  const handleUpdateBinding = useCallback(
    async (id: string, patch: Partial<ControlBinding>) => {
      if (!activeProfile) return;
      const updated: ControlProfile = {
        ...activeProfile,
        bindings: activeProfile.bindings.map((b) =>
          b.id === id ? { ...b, ...patch } : b,
        ),
      };
      await handleSaveProfile(updated);
    },
    [activeProfile, handleSaveProfile],
  );

  const persistSettingPatch = useCallback(async (patch: Record<string, unknown>) => {
    if (!isTauriRuntime()) return;
    try {
      const cur = await bridgeApi.getSettings();
      await bridgeApi.updateSettings({ ...cur, ...patch });
    } catch {
      /* ignore */
    }
  }, []);

  return (
    <PlayerWindow
      mirror={mirror}
      controlStatus={controlStatus}
      profiles={profiles}
      activeProfile={activeProfile}
      showOverlays={showOverlays}
      overlayOpacity={overlayOpacity}
      sidebarOpen={sidebarOpen}
      isFullscreen={isFullscreen}
      onChangeFullscreen={setIsFullscreen}
      onChangeSidebarOpen={(open) => {
        setSidebarOpen(open);
        void persistSettingPatch({ playerSidebarOpen: open });
      }}
      onToggleOverlays={() => {
        setShowOverlays((v) => {
          const next = !v;
          void persistSettingPatch({ showOverlays: next });
          return next;
        });
      }}
      onChangeOverlayOpacity={(val) => {
        setOverlayOpacity(val);
        void persistSettingPatch({ overlayOpacity: val });
      }}
      onDispatchInput={(kind, code, pressed) => {
        void bridgeApi.dispatchInputEvent(kind, code, pressed).catch(() => {});
      }}
      onDirectTouch={(normX, normY, action) => {
        void bridgeApi.injectDirectTouch(normX, normY, action).catch(() => {});
      }}
      onReleaseAll={() => {
        void bridgeApi.releaseAllInputs().catch(() => {});
      }}
      onSelectProfile={async (id) => {
        await bridgeApi.selectControlProfile(id).catch(() => {});
        await syncMirror();
      }}
      onUpdateBinding={handleUpdateBinding}
      onSaveProfile={handleSaveProfile}
      onSetControlMode={async (mode) => {
        const next = await bridgeApi.setControlMode(mode).catch(() => controlStatus);
        setControlStatus(next);
      }}
      onSyncMirror={syncMirror}
    />
  );
}
