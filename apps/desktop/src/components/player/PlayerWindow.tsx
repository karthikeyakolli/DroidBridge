/**
 * PlayerWindow — independent gaming player window.
 *
 * Layout:
 *   ┌──────────────────────────────────────────────┐
 *   │  TopBar  (device name, status, controls)     │
 *   │                                              │
 *   │  ┌──────────────────────┐  ┌────────────┐   │
 *   │  │  Android screen      │  │  Gaming    │   │
 *   │  │  (WebGL2 canvas)     │  │  Sidebar   │   │
 *   │  └──────────────────────┘  └────────────┘   │
 *   │                                              │
 *   └──────────────────────────────────────────────┘
 *
 * The sidebar is a collapsible BlueStacks-inspired vertical toolbar.
 */
import { useState, useCallback, useEffect, useRef } from "react";
import type {
  ControlBinding,
  ControlMode,
  ControlProfile,
  ControlSessionStatus,
  InputTriggerKind,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";
import { EmbeddedPhoneScreen, type RenderTelemetry } from "../EmbeddedPhoneScreen";
import { PlayerTopBar } from "./PlayerTopBar";
import { PlayerSidebar } from "./PlayerSidebar";
import { bridgeApi, isTauriRuntime } from "../../types/ipc";
import { createPlayerEvent } from "../../types/playerIpc";

interface PlayerWindowProps {
  mirror: MirrorSessionInfo;
  controlStatus: ControlSessionStatus;
  profiles: ControlProfile[];
  activeProfile: ControlProfile | null;
  showOverlays: boolean;
  overlayOpacity: number;
  sidebarOpen: boolean;
  isFullscreen: boolean;
  onChangeFullscreen: (val: boolean) => void;
  onChangeSidebarOpen: (val: boolean) => void;
  onToggleOverlays: () => void;
  onChangeOverlayOpacity: (val: number) => void;
  onDispatchInput: (kind: InputTriggerKind, code: string, pressed: boolean) => void;
  onDirectTouch: (normX: number, normY: number, action: "down" | "move" | "up") => void;
  onReleaseAll: () => void;
  onSelectProfile: (id: string) => void;
  onUpdateBinding: (id: string, patch: Partial<ControlBinding>) => void;
  onSaveProfile: (profile: ControlProfile) => void;
  onSetControlMode: (mode: ControlMode) => void;
  onSyncMirror: () => void;
}

export function PlayerWindow({
  mirror,
  controlStatus,
  profiles,
  activeProfile,
  showOverlays,
  overlayOpacity,
  sidebarOpen,
  isFullscreen,
  onChangeFullscreen,
  onChangeSidebarOpen,
  onToggleOverlays,
  onChangeOverlayOpacity,
  onDispatchInput,
  onDirectTouch,
  onReleaseAll,
  onSelectProfile,
  onUpdateBinding,
  onSaveProfile,
  onSetControlMode,
  onSyncMirror,
}: PlayerWindowProps) {
  const [alwaysOnTop, setAlwaysOnTop] = useState(false);
  const [cursorLocked, setCursorLocked] = useState(false);
  const [editMode, setEditMode] = useState(false);
  const [selectedBindingId, setSelectedBindingId] = useState<string | null>(
    activeProfile?.bindings[0]?.id ?? null,
  );
  const [screenshotSeq, setScreenshotSeq] = useState(0);
  const [notice, setNotice] = useState<string | null>(null);
  const screenAreaRef = useRef<HTMLDivElement | null>(null);
  const [renderTelemetry, setRenderTelemetry] = useState<RenderTelemetry>({
    wsConnected: false,
    renderedFrames: 0,
    fps: 0,
    videoWidth: null,
    videoHeight: null,
    renderError: null,
  });

  // Track pointer lock state changes
  useEffect(() => {
    const onLockChange = () => {
      setCursorLocked(document.pointerLockElement !== null);
    };
    document.addEventListener("pointerlockchange", onLockChange);
    return () => document.removeEventListener("pointerlockchange", onLockChange);
  }, []);

  // Report FPS telemetry periodically to dashboard via typed IPC
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const timer = setInterval(() => {
      void bridgeApi
        .sendPlayerToDashboardEvent(
          createPlayerEvent("PLAYER_FPS_REPORT", mirror.deviceSerial ?? "none", {
            fps: renderTelemetry.fps,
            renderedFrames: renderTelemetry.renderedFrames,
            wsConnected: renderTelemetry.wsConnected,
          }),
        )
        .catch(() => {});
    }, 1500);
    return () => clearInterval(timer);
  }, [
    mirror.deviceSerial,
    renderTelemetry.fps,
    renderTelemetry.renderedFrames,
    renderTelemetry.wsConnected,
  ]);

  const showTempNotice = useCallback((msg: string) => {
    setNotice(msg);
    setTimeout(() => setNotice((cur) => (cur === msg ? null : cur)), 3500);
  }, []);

  const handleToggleFullscreen = useCallback(async () => {
    if (!isTauriRuntime()) {
      if (!document.fullscreenElement) {
        await document.documentElement.requestFullscreen().catch(() => {});
        onChangeFullscreen(true);
      } else {
        await document.exitFullscreen().catch(() => {});
        onChangeFullscreen(false);
      }
      return;
    }
    const next = !isFullscreen;
    await bridgeApi.setPlayerFullscreen(next).catch(() => {});
    onChangeFullscreen(next);
  }, [isFullscreen, onChangeFullscreen]);

  const handleToggleAlwaysOnTop = useCallback(async () => {
    const next = !alwaysOnTop;
    if (isTauriRuntime()) {
      await bridgeApi.setPlayerAlwaysOnTop(next).catch(() => {});
    }
    setAlwaysOnTop(next);
  }, [alwaysOnTop]);

  const handleToggleCursorLock = useCallback(() => {
    if (document.pointerLockElement) {
      document.exitPointerLock();
    } else {
      screenAreaRef.current?.requestPointerLock?.();
    }
  }, []);

  const handleToggleEditMode = useCallback(() => {
    const next = !editMode;
    setEditMode(next);
    if (controlStatus.active) {
      onSetControlMode(next ? "edit" : "interact");
    }
  }, [editMode, controlStatus.active, onSetControlMode]);

  const handleAddTapPoint = useCallback(() => {
    if (!activeProfile) return;
    const newId = `tap-${Date.now()}`;
    const newBinding: ControlBinding = {
      id: newId,
      label: `Tap ${activeProfile.bindings.length + 1}`,
      actionType: "tap",
      trigger: { kind: "key", code: "KeyF" },
      x: 0.5,
      y: 0.5,
      width: 0.08,
      height: 0.08,
      secondaryX: null,
      secondaryY: null,
      directionKeys: null,
      androidKeycode: null,
      dragDurationMs: 180,
      enabled: true,
    };
    onSaveProfile({
      ...activeProfile,
      bindings: [...activeProfile.bindings, newBinding],
    });
    setSelectedBindingId(newId);
    setEditMode(true);
    showTempNotice("Added Tap binding (KeyF) — drag on screen to position.");
  }, [activeProfile, onSaveProfile, showTempNotice]);

  const handleScreenshotCaptured = useCallback(
    async (dataUrl: string) => {
      if (isTauriRuntime()) {
        try {
          const savedPath = await bridgeApi.savePlayerScreenshot(dataUrl);
          showTempNotice(`Screenshot saved: ${savedPath}`);
          return;
        } catch {
          // fallback to browser download
        }
      }
      const a = document.createElement("a");
      a.href = dataUrl;
      a.download = `droidbridge-player-${Date.now()}.png`;
      a.click();
      showTempNotice("Screenshot downloaded.");
    },
    [showTempNotice],
  );

  // Escape to exit fullscreen
  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === "Escape" && isFullscreen) {
        void handleToggleFullscreen();
      }
    },
    [isFullscreen, handleToggleFullscreen],
  );

  const isActive =
    mirror.phase === "streaming" ||
    mirror.phase === "starting" ||
    mirror.phase === "receiving_video" ||
    mirror.phase === "reconnecting";

  return (
    <div
      className={`player-root ${isFullscreen ? "player-fullscreen" : ""} ${sidebarOpen ? "" : "player-sidebar-hidden"}`}
      onKeyDown={handleKeyDown}
    >
      {/* Top chrome */}
      {!isFullscreen && (
        <PlayerTopBar
          mirror={mirror}
          renderTelemetry={renderTelemetry}
          isFullscreen={isFullscreen}
          sidebarOpen={sidebarOpen}
          onToggleSidebar={() => onChangeSidebarOpen(!sidebarOpen)}
          onToggleFullscreen={handleToggleFullscreen}
          onSync={onSyncMirror}
        />
      )}

      {/* Fullscreen hover bar */}
      {isFullscreen && (
        <div className="player-fullscreen-hoverbar">
          <PlayerTopBar
            mirror={mirror}
            renderTelemetry={renderTelemetry}
            isFullscreen={isFullscreen}
            sidebarOpen={sidebarOpen}
            onToggleSidebar={() => onChangeSidebarOpen(!sidebarOpen)}
            onToggleFullscreen={handleToggleFullscreen}
            onSync={onSyncMirror}
          />
        </div>
      )}

      {/* Main content area */}
      <div className="player-body">
        {/* Android screen */}
        <div ref={screenAreaRef} className="player-screen-area">
          {notice && (
            <div
              style={{
                position: "absolute",
                top: 12,
                left: "50%",
                transform: "translateX(-50%)",
                zIndex: 40,
                background: "rgba(15, 23, 42, 0.92)",
                border: "1px solid rgba(96, 165, 250, 0.45)",
                color: "#e2e8f0",
                padding: "6px 14px",
                borderRadius: 999,
                fontSize: 11.5,
                pointerEvents: "none",
              }}
            >
              {notice}
            </div>
          )}
          <EmbeddedPhoneScreen
            mirror={mirror}
            controlStatus={controlStatus}
            activeProfile={activeProfile}
            showOverlays={showOverlays}
            overlayOpacity={overlayOpacity}
            allowEditOnStream={editMode}
            selectedBindingId={selectedBindingId}
            onSelectBinding={setSelectedBindingId}
            onUpdateBinding={onUpdateBinding}
            onDispatchInput={onDispatchInput}
            onDirectTouch={onDirectTouch}
            onReleaseAll={onReleaseAll}
            onRenderTelemetry={setRenderTelemetry}
            captureScreenshotSeq={screenshotSeq}
            onScreenshotCaptured={(url) => void handleScreenshotCaptured(url)}
          />
        </div>

        {/* Gaming sidebar */}
        {sidebarOpen && (
          <PlayerSidebar
            mirror={mirror}
            controlStatus={controlStatus}
            profiles={profiles}
            activeProfile={activeProfile}
            renderTelemetry={renderTelemetry}
            showOverlays={showOverlays}
            overlayOpacity={overlayOpacity}
            isActive={isActive}
            alwaysOnTop={alwaysOnTop}
            cursorLocked={cursorLocked}
            editMode={editMode}
            onToggleOverlays={onToggleOverlays}
            onChangeOverlayOpacity={onChangeOverlayOpacity}
            onSelectProfile={onSelectProfile}
            onReleaseAll={onReleaseAll}
            onToggleFullscreen={handleToggleFullscreen}
            onToggleAlwaysOnTop={handleToggleAlwaysOnTop}
            onToggleCursorLock={handleToggleCursorLock}
            onToggleEditMode={handleToggleEditMode}
            onAddTapPoint={handleAddTapPoint}
            onCaptureScreenshot={() => setScreenshotSeq((s) => s + 1)}
            onSync={onSyncMirror}
            onCollapse={() => onChangeSidebarOpen(false)}
          />
        )}
      </div>
    </div>
  );
}
