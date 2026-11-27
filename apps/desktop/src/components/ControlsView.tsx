import { useEffect, useRef, useState } from "react";
import {
  Copy,
  Download,
  Eye,
  EyeOff,
  Gamepad2,
  MousePointerClick,
  Pencil,
  Plus,
  RotateCcw,
  Save,
  Trash2,
  Upload,
} from "lucide-react";
import type {
  AdbDevice,
  ControlActionType,
  ControlBinding,
  ControlMode,
  ControlProfile,
  ControlSessionStatus,
  InputTriggerKind,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";
import { EmbeddedPhoneScreen } from "./EmbeddedPhoneScreen";

interface ControlsViewProps {
  devices: AdbDevice[];
  selectedSerial: string | null;
  mirror: MirrorSessionInfo;
  profiles: ControlProfile[];
  activeProfile: ControlProfile | null;
  controlStatus: ControlSessionStatus;
  showOverlays: boolean;
  overlayOpacity: number;
  busy: boolean;
  errorMessage: string | null;
  onSelectProfile: (id: string) => void;
  onCreateProfile: (
    name: string,
    targetAppId: string | null,
    refW: number,
    refH: number,
  ) => void;
  onSaveProfile: (profile: ControlProfile) => void;
  onRenameProfile: (
    id: string,
    newName: string,
    targetAppId: string | null,
  ) => void;
  onDuplicateProfile: (id: string, newName: string | null) => void;
  onDeleteProfile: (id: string) => void;
  onRestoreDefaults: () => void;
  onExportProfile: (id: string) => Promise<string>;
  onImportProfile: (rawJson: string) => void;
  onStartControlSession: (serial: string) => void;
  onStopControlSession: () => void;
  onSetMode: (mode: ControlMode) => void;
  onToggleOverlays: () => void;
  onChangeOverlayOpacity: (val: number) => void;
  onDispatchInput: (
    kind: InputTriggerKind,
    code: string,
    pressed: boolean,
  ) => void;
  onDirectTouch: (
    normX: number,
    normY: number,
    action: "down" | "move" | "up",
  ) => void;
  onReleaseAll: () => void;
}

type DragOp =
  | {
      kind: "move";
      bindingId: string;
      startX: number;
      startY: number;
      origX: number;
      origY: number;
    }
  | {
      kind: "move_secondary";
      bindingId: string;
      startX: number;
      startY: number;
      origX: number;
      origY: number;
    }
  | {
      kind: "resize";
      bindingId: string;
      startX: number;
      startY: number;
      origW: number;
      origH: number;
    };

const ANDROID_KEYCODES: Array<{ label: string; code: number }> = [
  { label: "Back (4)", code: 4 },
  { label: "Home (3)", code: 3 },
  { label: "Enter (66)", code: 66 },
  { label: "Space (62)", code: 62 },
  { label: "Volume Up (24)", code: 24 },
  { label: "Volume Down (25)", code: 25 },
  { label: "Tab (61)", code: 61 },
];

export function ControlsView({
  devices,
  selectedSerial,
  mirror,
  profiles,
  activeProfile,
  controlStatus,
  showOverlays,
  overlayOpacity,
  busy,
  errorMessage,
  onSelectProfile,
  onCreateProfile,
  onSaveProfile,
  onRenameProfile,
  onDuplicateProfile,
  onDeleteProfile,
  onRestoreDefaults,
  onExportProfile,
  onImportProfile,
  onStartControlSession,
  onStopControlSession,
  onSetMode,
  onToggleOverlays,
  onChangeOverlayOpacity,
  onDispatchInput,
  onDirectTouch,
  onReleaseAll,
}: ControlsViewProps) {
  const [draft, setDraft] = useState<ControlProfile | null>(activeProfile);
  const [selectedBindingId, setSelectedBindingId] = useState<string | null>(
    activeProfile?.bindings[0]?.id ?? null,
  );
  const [dirty, setDirty] = useState(false);
  const [capturingField, setCapturingField] = useState<
    "trigger" | "up" | "down" | "left" | "right" | null
  >(null);
  const [showNewProfile, setShowNewProfile] = useState(false);
  const [showRenameProfile, setShowRenameProfile] = useState(false);
  const [newName, setNewName] = useState("");
  const [newAppId, setNewAppId] = useState("");
  const [renameName, setRenameName] = useState("");
  const [renameAppId, setRenameAppId] = useState("");
  const [importOpen, setImportOpen] = useState(false);
  const [importText, setImportText] = useState("");
  const [exportText, setExportText] = useState<string | null>(null);
  const [dragOp, setDragOp] = useState<DragOp | null>(null);

  const canvasRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setDraft(activeProfile);
    setDirty(false);
    setCapturingField(null);
    if (activeProfile && !activeProfile.bindings.some((b) => b.id === selectedBindingId)) {
      setSelectedBindingId(activeProfile.bindings[0]?.id ?? null);
    }
  }, [activeProfile]);

  const authorizedDevices = devices.filter((d) => d.state === "device");
  const targetDevice =
    devices.find(
      (d) =>
        d.serial ===
        (controlStatus.deviceSerial ?? mirror.deviceSerial ?? selectedSerial),
    ) ??
    authorizedDevices[0] ??
    null;

  const isEditMode = controlStatus.mode === "edit";
  const orientation =
    controlStatus.orientation ||
    (mirror.orientation !== "unknown" ? mirror.orientation : "portrait");
  const isLandscape = orientation === "landscape" || orientation === "reverse_landscape";

  const selectedBinding =
    draft?.bindings.find((b) => b.id === selectedBindingId) ?? null;

  useEffect(() => {
    if (!dragOp || !isEditMode) return;

    const handleMove = (ev: MouseEvent) => {
      const box = canvasRef.current?.getBoundingClientRect();
      if (!box || box.width <= 0 || box.height <= 0) return;
      const dx = (ev.clientX - dragOp.startX) / box.width;
      const dy = (ev.clientY - dragOp.startY) / box.height;

      setDraft((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          bindings: prev.bindings.map((b) => {
            if (b.id !== dragOp.bindingId) return b;
            if (dragOp.kind === "move") {
              return {
                ...b,
                x: Number(Math.min(1, Math.max(0, dragOp.origX + dx)).toFixed(4)),
                y: Number(Math.min(1, Math.max(0, dragOp.origY + dy)).toFixed(4)),
              };
            }
            if (dragOp.kind === "move_secondary") {
              return {
                ...b,
                secondaryX: Number(
                  Math.min(1, Math.max(0, dragOp.origX + dx)).toFixed(4),
                ),
                secondaryY: Number(
                  Math.min(1, Math.max(0, dragOp.origY + dy)).toFixed(4),
                ),
              };
            }
            return {
              ...b,
              width: Number(Math.min(0.8, Math.max(0.04, dragOp.origW + dx)).toFixed(4)),
              height: Number(
                Math.min(0.8, Math.max(0.04, dragOp.origH + dy)).toFixed(4),
              ),
            };
          }),
        };
      });
      setDirty(true);
    };

    const handleUp = () => setDragOp(null);
    window.addEventListener("mousemove", handleMove);
    window.addEventListener("mouseup", handleUp);
    return () => {
      window.removeEventListener("mousemove", handleMove);
      window.removeEventListener("mouseup", handleUp);
    };
  }, [dragOp, isEditMode]);

  useEffect(() => {
    if (!capturingField || !selectedBinding) return;

    const onKeyDown = (ev: KeyboardEvent) => {
      ev.preventDefault();
      ev.stopPropagation();
      const code = ev.code;
      if (!code) return;

      updateSelectedBinding((b) => {
        if (capturingField === "trigger") {
          return { ...b, trigger: { kind: "key", code } };
        }
        const dirs = b.directionKeys ?? {
          up: "KeyW",
          down: "KeyS",
          left: "KeyA",
          right: "KeyD",
        };
        return {
          ...b,
          directionKeys: { ...dirs, [capturingField]: code },
          trigger: capturingField === "up" ? { kind: "key", code } : b.trigger,
        };
      });
      setCapturingField(null);
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [capturingField, selectedBinding]);

  const updateBindingPatch = (
    bindingId: string,
    patch: Partial<ControlBinding>,
  ) => {
    if (!draft) return;
    setDraft({
      ...draft,
      bindings: draft.bindings.map((b) =>
        b.id === bindingId ? { ...b, ...patch } : b,
      ),
    });
    setDirty(true);
  };

  const updateSelectedBinding = (
    updater: (binding: ControlBinding) => ControlBinding,
  ) => {
    if (!draft || !selectedBindingId) return;
    setDraft({
      ...draft,
      bindings: draft.bindings.map((b) =>
        b.id === selectedBindingId ? updater(b) : b,
      ),
    });
    setDirty(true);
  };

  const addBinding = (actionType: ControlActionType) => {
    if (!draft) return;
    const id = `bind-${Date.now().toString(36)}`;
    const next: ControlBinding = {
      id,
      label:
        actionType === "directional"
          ? "Directional Pad"
          : actionType === "drag"
            ? "Drag Action"
            : actionType === "hold"
              ? "Hold Action"
              : actionType === "key"
                ? "Android Key"
                : "Tap Action",
      actionType,
      enabled: true,
      trigger: { kind: "key", code: actionType === "directional" ? "KeyW" : "KeyF" },
      x: 0.5,
      y: 0.5,
      width: actionType === "directional" ? 0.22 : 0.1,
      height: actionType === "directional" ? 0.14 : 0.065,
      secondaryX: actionType === "drag" ? 0.5 : null,
      secondaryY: actionType === "drag" ? 0.3 : null,
      directionKeys:
        actionType === "directional"
          ? { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }
          : null,
      androidKeycode: actionType === "key" ? 4 : null,
      dragDurationMs: 180,
    };
    setDraft({ ...draft, bindings: [...draft.bindings, next] });
    setSelectedBindingId(id);
    setDirty(true);
  };

  const removeSelectedBinding = () => {
    if (!draft || !selectedBindingId) return;
    const nextBindings = draft.bindings.filter((b) => b.id !== selectedBindingId);
    setDraft({ ...draft, bindings: nextBindings });
    setSelectedBindingId(nextBindings[0]?.id ?? null);
    setDirty(true);
  };

  const handlePreviewKey = (ev: React.KeyboardEvent, pressed: boolean) => {
    if (isEditMode || !controlStatus.active) return;
    ev.preventDefault();
    if (ev.repeat && pressed) return;
    onDispatchInput("key", ev.code, pressed);
  };

  const handlePreviewMouse = (ev: React.MouseEvent, pressed: boolean) => {
    if (isEditMode || !controlStatus.active) return;
    const btnMap: Record<number, string> = {
      0: "MouseLeft",
      1: "MouseMiddle",
      2: "MouseRight",
      3: "MouseBack",
      4: "MouseForward",
    };
    const code = btnMap[ev.button];
    if (code) {
      onDispatchInput("mouse", code, pressed);
    }
  };

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Game Controls Studio</h1>
          <p className="page-subtitle">
            Place key buttons, movement pads, and drag actions directly over your
            phone screen. Profiles save automatically for each game.
          </p>
        </div>
        <div className="toolbar">
          {controlStatus.active ? (
            <>
              <button
                type="button"
                className={`btn ${controlStatus.mode === "edit" ? "btn-primary" : ""}`}
                disabled={busy}
                onClick={() => onSetMode("edit")}
              >
                <span>Edit Layout</span>
              </button>
              <button
                type="button"
                className={`btn ${controlStatus.mode === "interact" ? "btn-primary" : ""}`}
                disabled={busy}
                onClick={() => onSetMode("interact")}
              >
                <MousePointerClick size={14} />
                <span>Test Live Controls</span>
              </button>
              <button
                type="button"
                className="btn btn-danger"
                disabled={busy}
                onClick={onStopControlSession}
              >
                <span>Pause Controls</span>
              </button>
            </>
          ) : (
            <button
              type="button"
              className="btn btn-primary"
              disabled={busy || !targetDevice}
              onClick={() => targetDevice && onStartControlSession(targetDevice.serial)}
            >
              <Gamepad2 size={14} />
              <span>
                {targetDevice
                  ? `Enable Controls (${targetDevice.model ?? targetDevice.serial})`
                  : "No Phone Ready"}
              </span>
            </button>
          )}
        </div>
      </header>

      {(errorMessage || controlStatus.lastError) && (
        <div className="alert err">
          <div>
            <div className="alert-title">Control Notice</div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              {errorMessage ?? controlStatus.lastError}
            </div>
          </div>
        </div>
      )}

      <section className="card">
        <div className="card-header" style={{ marginBottom: 10 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
            <select
              aria-label="Select control profile"
              className="input"
              style={{ minWidth: 230 }}
              disabled={busy || !isEditMode}
              value={draft?.id ?? ""}
              onChange={(e) => onSelectProfile(e.target.value)}
            >
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                  {p.targetAppId ? ` (${p.targetAppId})` : ""}
                </option>
              ))}
            </select>

            <button
              type="button"
              className="btn"
              disabled={busy || !isEditMode}
              onClick={() => setShowNewProfile((v) => !v)}
            >
              <Plus size={13} />
              <span>New Profile</span>
            </button>

            <button
              type="button"
              className="btn btn-primary"
              disabled={busy || !draft || !dirty}
              onClick={() => draft && onSaveProfile(draft)}
            >
              <Save size={13} />
              <span>{dirty ? "Save Profile*" : "Saved"}</span>
            </button>

            <button
              type="button"
              className="btn"
              disabled={busy || !draft || !isEditMode}
              onClick={() => {
                if (!draft) return;
                setRenameName(draft.name);
                setRenameAppId(draft.targetAppId ?? "");
                setShowRenameProfile((v) => !v);
                setShowNewProfile(false);
              }}
            >
              <Pencil size={13} />
              <span>Rename</span>
            </button>

            <button
              type="button"
              className="btn"
              disabled={busy || !draft || !isEditMode}
              onClick={() =>
                draft && onDuplicateProfile(draft.id, `${draft.name} Copy`)
              }
            >
              <Copy size={13} />
              <span>Duplicate</span>
            </button>

            <button
              type="button"
              className="btn"
              disabled={busy || !draft || !isEditMode}
              onClick={() => {
                if (draft) {
                  void onExportProfile(draft.id).then((json) => setExportText(json));
                }
              }}
            >
              <Download size={13} />
              <span>Export</span>
            </button>

            <button
              type="button"
              className="btn"
              disabled={busy || !isEditMode}
              onClick={() => setImportOpen((v) => !v)}
            >
              <Upload size={13} />
              <span>Import</span>
            </button>

            <button
              type="button"
              className="btn"
              disabled={busy || !isEditMode}
              onClick={onRestoreDefaults}
            >
              <RotateCcw size={13} />
              <span>Reset Layout</span>
            </button>

            <button
              type="button"
              className="btn btn-danger"
              disabled={busy || !draft || profiles.length <= 1 || !isEditMode}
              onClick={() => draft && onDeleteProfile(draft.id)}
            >
              <Trash2 size={13} />
              <span>Delete</span>
            </button>
          </div>
        </div>

        {showRenameProfile && draft && (
          <div className="inline-form-row">
            <input
              className="input"
              placeholder="Profile name"
              value={renameName}
              onChange={(e) => setRenameName(e.target.value)}
            />
            <input
              className="input mono"
              placeholder="Target game package (optional)"
              value={renameAppId}
              onChange={(e) => setRenameAppId(e.target.value)}
            />
            <button
              type="button"
              className="btn btn-primary"
              disabled={!renameName.trim() || busy}
              onClick={() => {
                onRenameProfile(
                  draft.id,
                  renameName.trim(),
                  renameAppId.trim() || null,
                );
                setShowRenameProfile(false);
              }}
            >
              Save Name
            </button>
          </div>
        )}

        {showNewProfile && (
          <div className="inline-form-row">
            <input
              className="input"
              placeholder="Profile name (e.g. Media / Browser)"
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
            />
            <input
              className="input mono"
              placeholder="Target Android package (optional)"
              value={newAppId}
              onChange={(e) => setNewAppId(e.target.value)}
            />
            <button
              type="button"
              className="btn btn-primary"
              disabled={!newName.trim()}
              onClick={() => {
                onCreateProfile(
                  newName.trim(),
                  newAppId.trim() || null,
                  controlStatus.displayWidth ?? 1080,
                  controlStatus.displayHeight ?? 2400,
                );
                setNewName("");
                setNewAppId("");
                setShowNewProfile(false);
              }}
            >
              Create
            </button>
          </div>
        )}

        {importOpen && (
          <div style={{ marginTop: 10, display: "flex", flexDirection: "column", gap: 8 }}>
            <textarea
              className="input mono"
              style={{ height: 96, padding: 8 }}
              placeholder="Paste exported DroidBridge control profile JSON..."
              value={importText}
              onChange={(e) => setImportText(e.target.value)}
            />
            <div style={{ display: "flex", gap: 8 }}>
              <button
                type="button"
                className="btn btn-primary"
                disabled={!importText.trim()}
                onClick={() => {
                  onImportProfile(importText);
                  setImportText("");
                  setImportOpen(false);
                }}
              >
                Import JSON
              </button>
              <button type="button" className="btn" onClick={() => setImportOpen(false)}>
                Cancel
              </button>
            </div>
          </div>
        )}

        {exportText && (
          <div style={{ marginTop: 10, display: "flex", flexDirection: "column", gap: 8 }}>
            <textarea
              className="input mono"
              style={{ height: 96, padding: 8 }}
              readOnly
              value={exportText}
            />
            <div>
              <button type="button" className="btn" onClick={() => setExportText(null)}>
                Close Export
              </button>
            </div>
          </div>
        )}
      </section>

      <div className="controls-layout">
        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                {isEditMode
                  ? "Normalized Control Layout Editor"
                  : "Interaction Mode (Live Capture Active)"}
              </h2>
              <p className="card-desc">
                {isEditMode
                  ? "Drag markers to reposition, drag bottom-right corner to resize, or click a marker to edit."
                  : "Focus this pad or the DroidBridge Mirror window to send real-time mapped inputs to Android."}
              </p>
            </div>
            <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
              <button type="button" className="btn" onClick={onToggleOverlays}>
                {showOverlays ? <Eye size={13} /> : <EyeOff size={13} />}
                <span>{showOverlays ? "Hide Key Badges" : "Show Key Badges"}</span>
              </button>
              <label
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 6,
                  fontSize: 12,
                  color: "var(--text-secondary)",
                }}
              >
                <span>Opacity</span>
                <input
                  type="range"
                  min={0.15}
                  max={1}
                  step={0.05}
                  value={overlayOpacity}
                  onChange={(e) => onChangeOverlayOpacity(Number(e.target.value))}
                  style={{ width: 78 }}
                />
              </label>
              <span className={`badge ${mirror.phase === "streaming" ? "ok" : ""}`}>
                {mirror.phase === "streaming"
                  ? `Live Screen ${mirror.streamWidth ?? "?"}×${mirror.streamHeight ?? "?"}`
                  : `${controlStatus.displayWidth ?? draft?.referenceWidth ?? 1080}×${controlStatus.displayHeight ?? draft?.referenceHeight ?? 2400}`}
              </span>
            </div>
          </div>

          {isEditMode && (
            <div className="toolbar" style={{ marginBottom: 12, flexWrap: "wrap" }}>
              <button type="button" className="btn" onClick={() => addBinding("tap")}>
                + Tap Button
              </button>
              <button type="button" className="btn" onClick={() => addBinding("hold")}>
                + Hold Button
              </button>
              <button
                type="button"
                className="btn"
                onClick={() => addBinding("directional")}
              >
                + Movement D-Pad
              </button>
              <button type="button" className="btn" onClick={() => addBinding("drag")}>
                + Swipe / Drag
              </button>
              <button type="button" className="btn" onClick={() => addBinding("key")}>
                + Android Key
              </button>
            </div>
          )}

          {mirror.phase === "streaming" && mirror.wsPort ? (
            <div className="play-stage" style={{ minHeight: 520, height: 560 }}>
              <EmbeddedPhoneScreen
                mirror={mirror}
                controlStatus={controlStatus}
                activeProfile={draft}
                showOverlays={showOverlays}
                overlayOpacity={overlayOpacity}
                allowEditOnStream={isEditMode}
                selectedBindingId={selectedBindingId}
                onSelectBinding={setSelectedBindingId}
                onUpdateBinding={updateBindingPatch}
                onDispatchInput={onDispatchInput}
                onDirectTouch={onDirectTouch}
                onReleaseAll={onReleaseAll}
              />
            </div>
          ) : (
            <div className="preview-stage">
              <div
                ref={canvasRef}
                tabIndex={0}
                className={`phone-canvas ${isLandscape ? "landscape" : "portrait"} ${
                  !isEditMode ? "interactive" : ""
                }`}
                onKeyDown={(e) => handlePreviewKey(e, true)}
                onKeyUp={(e) => handlePreviewKey(e, false)}
                onMouseDown={(e) => handlePreviewMouse(e, true)}
                onMouseUp={(e) => handlePreviewMouse(e, false)}
                onContextMenu={(e) => {
                  if (!isEditMode) e.preventDefault();
                }}
                onBlur={() => {
                  if (!isEditMode && controlStatus.active) onReleaseAll();
                }}
              >
              {(draft?.bindings ?? []).map((b) => {
                const isSelected = b.id === selectedBindingId;
                const isTriggered =
                  controlStatus.activeKeys.includes(b.trigger.code) ||
                  (b.directionKeys &&
                    [
                      b.directionKeys.up,
                      b.directionKeys.down,
                      b.directionKeys.left,
                      b.directionKeys.right,
                    ].some((k) => controlStatus.activeKeys.includes(k)));

                return (
                  <div key={b.id}>
                    {b.actionType === "drag" &&
                      b.secondaryX !== null &&
                      b.secondaryY !== null && (
                        <div
                          className={`control-marker secondary ${isSelected ? "selected" : ""}`}
                          style={{
                            left: `${b.secondaryX * 100}%`,
                            top: `${b.secondaryY * 100}%`,
                            width: "7%",
                            height: "5%",
                          }}
                          onMouseDown={(e) => {
                            e.stopPropagation();
                            setSelectedBindingId(b.id);
                            if (isEditMode) {
                              setDragOp({
                                kind: "move_secondary",
                                bindingId: b.id,
                                startX: e.clientX,
                                startY: e.clientY,
                                origX: b.secondaryX ?? b.x,
                                origY: b.secondaryY ?? b.y,
                              });
                            }
                          }}
                        >
                          <span className="mono" style={{ fontSize: 10 }}>
                            End
                          </span>
                        </div>
                      )}

                    <div
                      className={`control-marker ${b.actionType} ${
                        isSelected ? "selected" : ""
                      } ${!b.enabled ? "disabled" : ""} ${
                        isTriggered ? "active-press" : ""
                      }`}
                      style={{
                        left: `${b.x * 100}%`,
                        top: `${b.y * 100}%`,
                        width: `${b.width * 100}%`,
                        height: `${b.height * 100}%`,
                      }}
                      onMouseDown={(e) => {
                        if (!isEditMode) return;
                        e.stopPropagation();
                        setSelectedBindingId(b.id);
                        setDragOp({
                          kind: "move",
                          bindingId: b.id,
                          startX: e.clientX,
                          startY: e.clientY,
                          origX: b.x,
                          origY: b.y,
                        });
                      }}
                    >
                      <div className="marker-title">{b.label}</div>
                      <div className="marker-key mono">
                        {b.actionType === "directional" && b.directionKeys
                          ? `${b.directionKeys.up.replace("Key", "")}/${b.directionKeys.left.replace("Key", "")}/${b.directionKeys.down.replace("Key", "")}/${b.directionKeys.right.replace("Key", "")}`
                          : b.trigger.code.replace("Key", "")}
                      </div>

                      {isEditMode && (
                        <div
                          className="marker-resize"
                          title="Resize marker"
                          onMouseDown={(e) => {
                            e.stopPropagation();
                            setSelectedBindingId(b.id);
                            setDragOp({
                              kind: "resize",
                              bindingId: b.id,
                              startX: e.clientX,
                              startY: e.clientY,
                              origW: b.width,
                              origH: b.height,
                            });
                          }}
                        />
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
          )}
        </section>

        <aside className="mirror-sidebar-panel">
          <section className="card">
            <div className="card-header">
              <div>
                <h2 className="card-title">Binding Inspector</h2>
                <p className="card-desc">
                  {selectedBinding
                    ? `Editing ${selectedBinding.actionType}`
                    : "Select a marker on the screen preview"}
                </p>
              </div>
              {selectedBinding && isEditMode && (
                <button
                  type="button"
                  className="btn btn-danger"
                  onClick={removeSelectedBinding}
                >
                  <Trash2 size={12} />
                </button>
              )}
            </div>

            {selectedBinding ? (
              <div className="field-stack">
                <div className="field-group">
                  <label className="field-label" htmlFor="bind-label">
                    Label
                  </label>
                  <input
                    id="bind-label"
                    className="input"
                    disabled={!isEditMode}
                    value={selectedBinding.label}
                    onChange={(e) =>
                      updateSelectedBinding((b) => ({ ...b, label: e.target.value }))
                    }
                  />
                </div>

                <label className="checkbox-row">
                  <input
                    type="checkbox"
                    disabled={!isEditMode}
                    checked={selectedBinding.enabled}
                    onChange={(e) =>
                      updateSelectedBinding((b) => ({
                        ...b,
                        enabled: e.target.checked,
                      }))
                    }
                  />
                  <span>Mapping enabled</span>
                </label>

                {selectedBinding.actionType === "directional" ? (
                  <div className="grid-2" style={{ gap: 8 }}>
                    {(["up", "down", "left", "right"] as const).map((dir) => (
                      <button
                        key={dir}
                        type="button"
                        className="btn mono"
                        disabled={!isEditMode}
                        onClick={() => setCapturingField(dir)}
                      >
                        {capturingField === dir
                          ? "Press key..."
                          : `${dir.toUpperCase()}: ${selectedBinding.directionKeys?.[dir] ?? ""}`}
                      </button>
                    ))}
                  </div>
                ) : (
                  <div className="field-group">
                    <span className="field-label">Input Trigger</span>
                    <div style={{ display: "flex", gap: 6 }}>
                      <button
                        type="button"
                        className="btn mono"
                        style={{ flex: 1 }}
                        disabled={!isEditMode}
                        onClick={() => setCapturingField("trigger")}
                      >
                        {capturingField === "trigger"
                          ? "Press any key..."
                          : selectedBinding.trigger.code}
                      </button>
                      <select
                        className="input"
                        disabled={!isEditMode}
                        value={
                          selectedBinding.trigger.kind === "mouse"
                            ? selectedBinding.trigger.code
                            : ""
                        }
                        onChange={(e) => {
                          if (!e.target.value) return;
                          updateSelectedBinding((b) => ({
                            ...b,
                            trigger: { kind: "mouse", code: e.target.value },
                          }));
                        }}
                      >
                        <option value="">Mouse...</option>
                        <option value="MouseLeft">MouseLeft</option>
                        <option value="MouseRight">MouseRight</option>
                        <option value="MouseMiddle">MouseMiddle</option>
                        <option value="MouseBack">MouseBack</option>
                        <option value="MouseForward">MouseForward</option>
                      </select>
                    </div>
                  </div>
                )}

                {selectedBinding.actionType === "key" && (
                  <div className="field-group">
                    <label className="field-label" htmlFor="android-keycode">
                      Android KeyEvent Code
                    </label>
                    <select
                      id="android-keycode"
                      className="input"
                      disabled={!isEditMode}
                      value={selectedBinding.androidKeycode ?? 4}
                      onChange={(e) =>
                        updateSelectedBinding((b) => ({
                          ...b,
                          androidKeycode: Number(e.target.value),
                        }))
                      }
                    >
                      {ANDROID_KEYCODES.map((k) => (
                        <option key={k.code} value={k.code}>
                          {k.label}
                        </option>
                      ))}
                    </select>
                  </div>
                )}

                <div className="kv-grid">
                  <div className="kv-item">
                    <div className="kv-label">Norm X / Y</div>
                    <div className="kv-value mono">
                      {selectedBinding.x.toFixed(2)}, {selectedBinding.y.toFixed(2)}
                    </div>
                  </div>
                  <div className="kv-item">
                    <div className="kv-label">Size W × H</div>
                    <div className="kv-value mono">
                      {selectedBinding.width.toFixed(2)} × {selectedBinding.height.toFixed(2)}
                    </div>
                  </div>
                </div>
              </div>
            ) : (
              <div className="empty-state">
                Click any marker on the phone layout to inspect or edit its binding.
              </div>
            )}
          </section>

          <section className="card">
            <div className="card-header">
              <div>
                <h2 className="card-title">Delivery Architecture</h2>
                <p className="card-desc">Pinned scrcpy v5.0.1 control channel</p>
              </div>
              <span className="badge ok">Zero ADB-per-event</span>
            </div>
            <div className="kv-grid">
              <div className="kv-item">
                <div className="kv-label">Multi-touch Cap</div>
                <div className="kv-value mono">
                  {controlStatus.maxSimultaneousPointers} pointers
                </div>
              </div>
              <div className="kv-item">
                <div className="kv-label">Active Keys</div>
                <div className="kv-value mono">
                  {controlStatus.activeKeys.length > 0
                    ? controlStatus.activeKeys.join(", ")
                    : "None"}
                </div>
              </div>
            </div>
          </section>
        </aside>
      </div>
    </>
  );
}
