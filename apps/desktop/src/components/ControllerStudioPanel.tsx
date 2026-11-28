import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  Copy,
  Download,
  Gamepad2,
  Pencil,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Trash2,
  Upload,
} from "lucide-react";
import { bridgeApi, isTauriRuntime } from "../types/ipc";
import type {
  ControllerControlMapping,
  ControllerLiveState,
  ControllerMappingConfig,
  ControllerMappingTargetKind,
  InputDeviceInfo,
  InputSourceToggleState,
  MappingValidationResult,
  UnifiedInputSummary,
} from "../types/unifiedInput";
import {
  GlassButton,
  GlassDialog,
  GlassInput,
  GlassSelect,
  GlassSlider,
  GlassSurface,
  GlassSwitch,
  SegmentedControl,
  StatusIndicator,
} from "./ui";

interface ControllerStudioPanelProps {
  onOpenTouchLayoutEditor?: () => void;
}

type StudioSubTab =
  | "devices"
  | "profiles"
  | "mapping"
  | "touch"
  | "calibration"
  | "tester";

const STANDARD_CONTROLS = [
  "ButtonSouth",
  "ButtonEast",
  "ButtonWest",
  "ButtonNorth",
  "LeftShoulder",
  "RightShoulder",
  "LeftTriggerBtn",
  "RightTriggerBtn",
  "LeftStick",
  "RightStick",
  "Start",
  "Select",
  "DpadUp",
  "DpadDown",
  "DpadLeft",
  "DpadRight",
  "LeftStick",
  "RightStick",
  "LeftStickX",
  "LeftStickY",
  "RightStickX",
  "RightStickY",
  "LeftTrigger",
  "RightTrigger",
];

const CATEGORIES = [
  { value: "fps", label: "FPS / Shooting" },
  { value: "arcade", label: "Arcade" },
  { value: "racing", label: "Racing" },
  { value: "classic", label: "Classic" },
  { value: "custom", label: "Custom" },
];

export function ControllerStudioPanel({
  onOpenTouchLayoutEditor,
}: ControllerStudioPanelProps) {
  const [subTab, setSubTab] = useState<StudioSubTab>("devices");
  const [summary, setSummary] = useState<UnifiedInputSummary | null>(null);
  const [liveStates, setLiveStates] = useState<ControllerLiveState[]>([]);
  const [toggles, setToggles] = useState<InputSourceToggleState>({
    windowsGamepad: true,
    androidGamepad: true,
    phoneController: true,
    desktopKeyboardMouse: true,
  });
  const [mappings, setMappings] = useState<ControllerMappingConfig[]>([]);
  const [selectedMappingId, setSelectedMappingId] = useState<string>("");
  const [selectedDeviceId, setSelectedDeviceId] = useState<string>("");
  const [validation, setValidation] = useState<MappingValidationResult | null>(null);

  // Profile dialogs
  const [renameOpen, setRenameOpen] = useState(false);
  const [renameValue, setRenameValue] = useState("");
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [importJson, setImportJson] = useState("");

  // Input detection state
  const [detectingRuleIdx, setDetectingRuleIdx] = useState<number | null>(null);
  const [detectCountdown, setDetectCountdown] = useState<number>(0);

  // Feedback
  const [statusNote, setStatusNote] = useState<string | null>(null);
  const [errorNote, setErrorNote] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [sum, tog, maps] = await Promise.all([
        bridgeApi.getUnifiedInputSummary(),
        bridgeApi.getInputSourceToggles(),
        bridgeApi.listControllerMappings(),
      ]);
      setSummary(sum);
      setToggles(tog);
      setMappings(maps);
      setSelectedMappingId((prev) =>
        prev && maps.some((m) => m.id === prev) ? prev : (maps[0]?.id ?? ""),
      );
      setSelectedDeviceId((prev) =>
        prev && sum.devices.some((d) => d.deviceId === prev)
          ? prev
          : (sum.devices[0]?.deviceId ?? ""),
      );
    } catch (err) {
      setErrorNote(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  // Throttled live tester polling (~6.7 Hz)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const timer = setInterval(() => {
      void bridgeApi
        .getControllerLiveStates()
        .then(setLiveStates)
        .catch(() => {});
      void bridgeApi
        .getUnifiedInputSummary()
        .then(setSummary)
        .catch(() => {});
    }, 150);
    return () => clearInterval(timer);
  }, []);

  const devices: InputDeviceInfo[] = summary?.devices ?? [];
  const activeDevice =
    devices.find((d) => d.deviceId === selectedDeviceId) ?? devices[0] ?? null;
  const activeLive =
    liveStates.find((s) => s.deviceId === activeDevice?.deviceId) ??
    liveStates[0] ??
    null;
  const activeMapping =
    mappings.find((m) => m.id === selectedMappingId) ?? mappings[0] ?? null;

  // Validate active mapping whenever it changes
  useEffect(() => {
    if (!activeMapping || !isTauriRuntime()) {
      setValidation(null);
      return;
    }
    void bridgeApi
      .validateControllerMapping(activeMapping)
      .then(setValidation)
      .catch(() => {});
  }, [activeMapping]);

  // Input detection countdown & capture
  useEffect(() => {
    if (detectingRuleIdx === null) return;
    if (detectCountdown <= 0) {
      setDetectingRuleIdx(null);
      setStatusNote("Input detection timed out.");
      return;
    }
    const pressedBtn = activeLive?.pressedButtons[0];
    if (pressedBtn && activeMapping) {
      const idx = detectingRuleIdx;
      setDetectingRuleIdx(null);
      void handleUpdateRule(idx, { control: pressedBtn });
      setStatusNote(`Detected input: ${pressedBtn}`);
      return;
    }
    const t = setTimeout(() => setDetectCountdown((c) => c - 1), 1000);
    return () => clearTimeout(t);
  }, [detectingRuleIdx, detectCountdown, activeLive?.pressedButtons]);

  const handleToggleSource = async (
    key: keyof InputSourceToggleState,
    val: boolean,
  ) => {
    const next = { ...toggles, [key]: val };
    setToggles(next);
    if (isTauriRuntime()) {
      await bridgeApi.setInputSourceToggles(next).catch(() => {});
    }
  };

  const handleSaveMapping = async (next: ControllerMappingConfig, msg?: string) => {
    if (!isTauriRuntime()) return;
    setErrorNote(null);
    try {
      await bridgeApi.saveControllerMapping(next);
      if (msg) setStatusNote(msg);
      await loadAll();
    } catch (err) {
      setErrorNote(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCreateProfile = async (category = "custom") => {
    if (!isTauriRuntime()) return;
    const now = Date.now();
    const cfg: ControllerMappingConfig = {
      id: `ctrl-${category}-${now}`,
      name: `New ${category.toUpperCase()} Profile`,
      presetKind: "custom",
      category,
      deviceId: activeDevice?.deviceId ?? null,
      targetAppId: null,
      deadzone: 0.12,
      sensitivity: 1.0,
      invertLeftY: false,
      invertRightY: false,
      triggerThreshold: 0.15,
      mouseSensitivity: 1.0,
      showOverlays: true,
      overlayOpacity: 0.78,
      touchLayoutProfileId: null,
      priority: 0,
      schemaVersion: 1,
      createdAtMs: now,
      mappings: [],
      updatedAtMs: now,
    };
    await handleSaveMapping(cfg, `Created ${cfg.name}`);
    setSelectedMappingId(cfg.id);
  };

  const handleDuplicateProfile = async () => {
    if (!activeMapping || !isTauriRuntime()) return;
    const copy = await bridgeApi.duplicateControllerMapping(activeMapping.id, null);
    setSelectedMappingId(copy.id);
    setStatusNote(`Duplicated as ${copy.name}`);
    await loadAll();
  };

  const handleRenameProfile = async () => {
    if (!activeMapping || !isTauriRuntime() || !renameValue.trim()) return;
    await bridgeApi.renameControllerMapping(activeMapping.id, renameValue.trim());
    setRenameOpen(false);
    setStatusNote(`Renamed to ${renameValue.trim()}`);
    await loadAll();
  };

  const handleDeleteProfile = async () => {
    if (!activeMapping || !isTauriRuntime()) return;
    try {
      const next = await bridgeApi.deleteControllerMapping(activeMapping.id);
      setDeleteConfirmOpen(false);
      setSelectedMappingId(next[0]?.id ?? "");
      setStatusNote("Profile deleted");
      await loadAll();
    } catch (err) {
      setDeleteConfirmOpen(false);
      setErrorNote(err instanceof Error ? err.message : String(err));
    }
  };

  const handleExportProfile = async () => {
    if (!activeMapping || !isTauriRuntime()) return;
    const json = await bridgeApi.exportControllerMapping(activeMapping.id);
    await navigator.clipboard?.writeText(json).catch(() => {});
    setStatusNote(`Exported ${activeMapping.name} JSON to clipboard.`);
  };

  const handleImportProfile = async () => {
    if (!isTauriRuntime() || !importJson.trim()) return;
    try {
      const imported = await bridgeApi.importControllerMapping(importJson);
      setImportOpen(false);
      setImportJson("");
      setSelectedMappingId(imported.id);
      setStatusNote(`Imported ${imported.name}`);
      await loadAll();
    } catch (err) {
      setErrorNote(err instanceof Error ? err.message : String(err));
    }
  };

  const handleApplyToDevice = async () => {
    if (!activeDevice || !activeMapping || !isTauriRuntime()) return;
    try {
      await bridgeApi.selectActiveControllerMapping(
        activeDevice.deviceId,
        activeMapping.id,
      );
      setStatusNote(
        `Applied "${activeMapping.name}" to ${activeDevice.name} without interrupting stream.`,
      );
      await loadAll();
    } catch (err) {
      setErrorNote(err instanceof Error ? err.message : String(err));
    }
  };

  const handleAddMappingRule = async () => {
    if (!activeMapping) return;
    const newRule: ControllerControlMapping = {
      control: "ButtonSouth",
      targetKind: "touch_tap",
      androidKeycode: 96,
      normX: 0.8,
      normY: 0.78,
      radius: 0.08,
      enabled: true,
    };
    await handleSaveMapping(
      { ...activeMapping, mappings: [...activeMapping.mappings, newRule] },
      "Added mapping rule",
    );
  };

  const handleUpdateRule = async (
    index: number,
    patch: Partial<ControllerControlMapping>,
  ) => {
    if (!activeMapping) return;
    await handleSaveMapping({
      ...activeMapping,
      mappings: activeMapping.mappings.map((r, i) =>
        i === index ? { ...r, ...patch } : r,
      ),
    });
  };

  const handleRemoveRule = async (index: number) => {
    if (!activeMapping) return;
    await handleSaveMapping(
      {
        ...activeMapping,
        mappings: activeMapping.mappings.filter((_, i) => i !== index),
      },
      "Removed mapping rule",
    );
  };

  const handleRestoreCalibrationDefaults = async () => {
    if (!activeMapping) return;
    await handleSaveMapping(
      {
        ...activeMapping,
        deadzone: 0.12,
        sensitivity: 1.0,
        invertLeftY: false,
        invertRightY: false,
        triggerThreshold: 0.15,
      },
      "Restored default calibration",
    );
  };

  const lx = activeLive?.axes["LeftStickX"] ?? 0;
  const ly = activeLive?.axes["LeftStickY"] ?? 0;
  const rx = activeLive?.axes["RightStickX"] ?? 0;
  const ry = activeLive?.axes["RightStickY"] ?? 0;
  const rawLx = activeLive?.rawAxes["LeftStickX"] ?? 0;
  const rawLy = activeLive?.rawAxes["LeftStickY"] ?? 0;
  const lt = activeLive?.triggers["LeftTrigger"] ?? 0;
  const rt = activeLive?.triggers["RightTrigger"] ?? 0;
  const pressed = activeLive?.pressedButtons ?? [];

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <SegmentedControl
        ariaLabel="Controller studio section"
        value={subTab}
        options={[
          { value: "devices", label: "1. Devices" },
          { value: "profiles", label: "2. Profiles" },
          { value: "mapping", label: "3. Mapping" },
          { value: "touch", label: "4. Touch Layout" },
          { value: "calibration", label: "5. Calibration" },
          { value: "tester", label: "6. Live Tester" },
        ]}
        onChange={setSubTab}
      />

      {errorNote && (
        <div className="alert err">
          <div className="alert-title">
            <AlertTriangle size={14} />
            <span>Controller Notice</span>
          </div>
          <div className="alert-body">{errorNote}</div>
        </div>
      )}

      {statusNote && !errorNote && (
        <div className="alert ok">
          <div className="alert-body">{statusNote}</div>
        </div>
      )}

      {/* 1. CONNECTED DEVICES & MULTI-CONTROLLER */}
      {subTab === "devices" && (
        <div className="grid-2" style={{ gap: 14 }}>
          <GlassSurface as="section" material="regular" padding="standard" radius="standard">
            <div className="card-header">
              <div>
                <h2 className="card-title">Input Sources</h2>
                <p className="card-desc">Enable or isolate simultaneous input sources</p>
              </div>
              <StatusIndicator
                mono
                tone="ok"
                label={`${summary?.connectedDevices ?? 0} active`}
              />
            </div>
            <div className="field-stack">
              <GlassSwitch
                label="Windows Physical Controllers (XInput 4-slot)"
                checked={toggles.windowsGamepad}
                onChange={(v) => void handleToggleSource("windowsGamepad", v)}
              />
              <GlassSwitch
                label="Android Physical Controllers (USB / BT HID)"
                checked={toggles.androidGamepad}
                onChange={(v) => void handleToggleSource("androidGamepad", v)}
              />
              <GlassSwitch
                label="DroidBridge Phone Controller (USB / Wi-Fi)"
                checked={toggles.phoneController}
                onChange={(v) => void handleToggleSource("phoneController", v)}
              />
              <GlassSwitch
                label="Desktop Keyboard & Mouse"
                checked={toggles.desktopKeyboardMouse}
                onChange={(v) => void handleToggleSource("desktopKeyboardMouse", v)}
              />
            </div>
          </GlassSurface>

          <GlassSurface as="section" material="regular" padding="standard" radius="standard">
            <div className="card-header">
              <div>
                <h2 className="card-title">Connected Controllers</h2>
                <p className="card-desc">
                  Events: {summary?.totalEventsProcessed ?? 0} · Dedup:{" "}
                  {summary?.deduplicatedEvents ?? 0}
                </p>
              </div>
              <GlassButton
                variant="secondary"
                icon={<RefreshCw size={14} />}
                onClick={() => void loadAll()}
              >
                Refresh
              </GlassButton>
            </div>
            {devices.length === 0 ? (
              <p className="card-desc" style={{ opacity: 0.7 }}>
                No controllers connected. Plug in an Xbox/XInput gamepad on Windows,
                connect a gamepad to Android, or open the Controller tab in DroidBridge
                Mobile.
              </p>
            ) : (
              <div className="field-stack">
                {devices.map((d) => (
                  <div
                    key={d.deviceId}
                    onClick={() => setSelectedDeviceId(d.deviceId)}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      padding: "8px 12px",
                      borderRadius: 10,
                      cursor: "pointer",
                      background:
                        d.deviceId === activeDevice?.deviceId
                          ? "rgba(96, 165, 250, 0.14)"
                          : "rgba(255,255,255,0.04)",
                      border: "1px solid rgba(255,255,255,0.08)",
                    }}
                  >
                    <div>
                      <div style={{ fontWeight: 600, fontSize: 13 }}>
                        <Gamepad2 size={13} style={{ marginRight: 6 }} />
                        {d.name}
                      </div>
                      <div className="card-desc" style={{ fontSize: 11 }}>
                        {d.source} · {d.transport.toUpperCase()} · Profile:{" "}
                        {d.activeProfileId ?? "Default"}
                      </div>
                    </div>
                    <StatusIndicator
                      tone={d.state === "connected" ? "ok" : "idle"}
                      showDot
                      label={d.state}
                    />
                  </div>
                ))}
                {activeDevice && activeMapping && (
                  <GlassButton variant="primary" onClick={() => void handleApplyToDevice()}>
                    Assign "{activeMapping.name}" to {activeDevice.name}
                  </GlassButton>
                )}
              </div>
            )}
          </GlassSurface>
        </div>
      )}

      {/* 2. GAME PROFILES */}
      {subTab === "profiles" && (
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Game Profiles</h2>
              <p className="card-desc">
                Switch profiles atomically without restarting Android mirroring
              </p>
            </div>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              <GlassButton
                variant="primary"
                icon={<Plus size={14} />}
                onClick={() => void handleCreateProfile("fps")}
              >
                New Profile
              </GlassButton>
              <GlassButton
                variant="secondary"
                icon={<Copy size={14} />}
                disabled={!activeMapping}
                onClick={() => void handleDuplicateProfile()}
              >
                Duplicate
              </GlassButton>
              <GlassButton
                variant="secondary"
                icon={<Pencil size={14} />}
                disabled={!activeMapping}
                onClick={() => {
                  setRenameValue(activeMapping?.name ?? "");
                  setRenameOpen(true);
                }}
              >
                Rename
              </GlassButton>
              <GlassButton
                variant="secondary"
                icon={<Download size={14} />}
                disabled={!activeMapping}
                onClick={() => void handleExportProfile()}
              >
                Export
              </GlassButton>
              <GlassButton
                variant="secondary"
                icon={<Upload size={14} />}
                onClick={() => setImportOpen(true)}
              >
                Import
              </GlassButton>
              <GlassButton
                variant="danger"
                icon={<Trash2 size={14} />}
                disabled={!activeMapping || mappings.length <= 1}
                onClick={() => setDeleteConfirmOpen(true)}
              >
                Delete
              </GlassButton>
            </div>
          </div>

          <div className="grid-2" style={{ gap: 14 }}>
            <div className="field-stack">
              <GlassSelect
                id="p5-profile-select"
                label="Active Controller Profile"
                value={activeMapping?.id ?? ""}
                onChange={(e) => setSelectedMappingId(e.target.value)}
              >
                {mappings.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name} [{m.category.toUpperCase()}]
                  </option>
                ))}
              </GlassSelect>

              {activeMapping && (
                <>
                  <GlassSelect
                    id="p5-profile-cat"
                    label="Category"
                    value={activeMapping.category}
                    onChange={(e) =>
                      void handleSaveMapping(
                        { ...activeMapping, category: e.target.value },
                        "Updated category",
                      )
                    }
                  >
                    {CATEGORIES.map((c) => (
                      <option key={c.value} value={c.value}>
                        {c.label}
                      </option>
                    ))}
                  </GlassSelect>
                  <GlassInput
                    label="Target Android Package (optional)"
                    value={activeMapping.targetAppId ?? ""}
                    placeholder="e.g. com.tencent.ig"
                    onChange={(e) =>
                      void handleSaveMapping({
                        ...activeMapping,
                        targetAppId: e.target.value || null,
                      })
                    }
                  />
                </>
              )}
            </div>

            <div className="field-stack">
              <div className="card-desc">
                <strong>Category Presets:</strong> Classic, FPS / Shooting, Arcade,
                Racing, Custom. All profiles persist in SQLite v3 across restarts.
              </div>
              {activeDevice && activeMapping && (
                <GlassButton variant="primary" onClick={() => void handleApplyToDevice()}>
                  Apply to {activeDevice.name} Now
                </GlassButton>
              )}
            </div>
          </div>
        </GlassSurface>
      )}

      {/* 3. MAPPING STUDIO */}
      {subTab === "mapping" && (
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                Mapping Studio — {activeMapping?.name ?? "None"}
              </h2>
              <p className="card-desc">
                Map physical buttons, sticks, and triggers to Android keys or normalized
                touch actions
              </p>
            </div>
            <div style={{ display: "flex", gap: 6 }}>
              <GlassButton
                variant="primary"
                icon={<Plus size={14} />}
                disabled={!activeMapping}
                onClick={() => void handleAddMappingRule()}
              >
                Add Rule
              </GlassButton>
            </div>
          </div>

          {validation && validation.conflicts.length > 0 && (
            <div className="alert err" style={{ marginBottom: 10 }}>
              <div className="alert-title">Mapping Conflict Detected</div>
              <div className="alert-body">{validation.conflicts.join(" ")}</div>
            </div>
          )}

          <div className="field-stack">
            {activeMapping?.mappings.map((rule, idx) => (
              <div
                key={`${rule.control}-${idx}`}
                style={{
                  display: "grid",
                  gridTemplateColumns: "1fr 110px 1fr 70px 70px auto",
                  gap: 6,
                  alignItems: "center",
                }}
              >
                <GlassSelect
                  id={`p5-rule-ctrl-${idx}`}
                  label=""
                  value={rule.control}
                  onChange={(e) =>
                    void handleUpdateRule(idx, { control: e.target.value })
                  }
                >
                  {STANDARD_CONTROLS.map((c, ci) => (
                    <option key={`${c}-${ci}`} value={c}>
                      {c}
                    </option>
                  ))}
                </GlassSelect>
                <GlassButton
                  variant={detectingRuleIdx === idx ? "primary" : "secondary"}
                  onClick={() => {
                    if (detectingRuleIdx === idx) {
                      setDetectingRuleIdx(null);
                    } else {
                      setDetectingRuleIdx(idx);
                      setDetectCountdown(8);
                    }
                  }}
                >
                  {detectingRuleIdx === idx ? `Cancel (${detectCountdown}s)` : "Detect"}
                </GlassButton>
                <GlassSelect
                  id={`p5-rule-target-${idx}`}
                  label=""
                  value={rule.targetKind}
                  onChange={(e) =>
                    void handleUpdateRule(idx, {
                      targetKind: e.target.value as ControllerMappingTargetKind,
                    })
                  }
                >
                  <option value="touch_tap">Touch Tap</option>
                  <option value="touch_hold">Touch Hold</option>
                  <option value="android_key">Android Key</option>
                  <option value="analog_stick">Analog Stick</option>
                  <option value="trigger_touch">Trigger Touch</option>
                </GlassSelect>
                <GlassInput
                  type="number"
                  step={0.05}
                  value={String(rule.normX ?? 0.5)}
                  onChange={(e) =>
                    void handleUpdateRule(idx, { normX: Number(e.target.value) })
                  }
                />
                <GlassInput
                  type="number"
                  step={0.05}
                  value={String(rule.normY ?? 0.5)}
                  onChange={(e) =>
                    void handleUpdateRule(idx, { normY: Number(e.target.value) })
                  }
                />
                <GlassButton
                  variant="danger"
                  icon={<Trash2 size={13} />}
                  onClick={() => void handleRemoveRule(idx)}
                />
              </div>
            ))}
          </div>
        </GlassSurface>
      )}

      {/* 4. TOUCH LAYOUT EDITOR */}
      {subTab === "touch" && (
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Virtual Touch Layout Editor</h2>
              <p className="card-desc">
                Normalized [0.0..1.0] touch layouts aligned to the Android video surface
              </p>
            </div>
            {onOpenTouchLayoutEditor && (
              <GlassButton variant="primary" onClick={onOpenTouchLayoutEditor}>
                Open Interactive Screen Editor
              </GlassButton>
            )}
          </div>
          {activeMapping && (
            <div className="field-stack">
              <GlassSwitch
                label="Show On-Screen Overlays in Player"
                checked={activeMapping.showOverlays}
                onChange={(v) =>
                  void handleSaveMapping(
                    { ...activeMapping, showOverlays: v },
                    "Updated overlay visibility",
                  )
                }
              />
              <GlassSlider
                id="p5-touch-opacity"
                label="Layout Overlay Opacity"
                valueDisplay={`${Math.round(activeMapping.overlayOpacity * 100)}%`}
                min={0.2}
                max={1.0}
                step={0.05}
                value={activeMapping.overlayOpacity}
                onChange={(v) =>
                  void handleSaveMapping({ ...activeMapping, overlayOpacity: v })
                }
              />
            </div>
          )}
        </GlassSurface>
      )}

      {/* 5. CALIBRATION */}
      {subTab === "calibration" && activeMapping && (
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Controller Calibration — {activeMapping.name}</h2>
              <p className="card-desc">
                Deadzone, sensitivity, Y-axis inversion, and trigger threshold
              </p>
            </div>
            <GlassButton
              variant="secondary"
              icon={<RotateCcw size={14} />}
              onClick={() => void handleRestoreCalibrationDefaults()}
            >
              Restore Defaults
            </GlassButton>
          </div>
          <div className="field-stack">
            <GlassSlider
              id="p5-cal-dz"
              label="Stick Deadzone"
              valueDisplay={`${Math.round(activeMapping.deadzone * 100)}%`}
              min={0}
              max={0.45}
              step={0.01}
              value={activeMapping.deadzone}
              onChange={(v) =>
                void handleSaveMapping({ ...activeMapping, deadzone: v })
              }
            />
            <GlassSlider
              id="p5-cal-sens"
              label="Stick Sensitivity"
              valueDisplay={`${activeMapping.sensitivity.toFixed(2)}×`}
              min={0.3}
              max={2.5}
              step={0.05}
              value={activeMapping.sensitivity}
              onChange={(v) =>
                void handleSaveMapping({ ...activeMapping, sensitivity: v })
              }
            />
            <GlassSlider
              id="p5-cal-trig"
              label="Trigger Activation Threshold"
              valueDisplay={`${Math.round(activeMapping.triggerThreshold * 100)}%`}
              min={0.05}
              max={0.9}
              step={0.05}
              value={activeMapping.triggerThreshold}
              onChange={(v) =>
                void handleSaveMapping({ ...activeMapping, triggerThreshold: v })
              }
            />
            <GlassSwitch
              label="Invert Left Stick Y-Axis"
              checked={activeMapping.invertLeftY}
              onChange={(v) =>
                void handleSaveMapping({ ...activeMapping, invertLeftY: v })
              }
            />
            <GlassSwitch
              label="Invert Right Stick Y-Axis"
              checked={activeMapping.invertRightY}
              onChange={(v) =>
                void handleSaveMapping({ ...activeMapping, invertRightY: v })
              }
            />
            <div className="mono" style={{ fontSize: 11.5, opacity: 0.8 }}>
              Raw L: ({rawLx.toFixed(2)}, {rawLy.toFixed(2)}) → Normalized L: (
              {lx.toFixed(2)}, {ly.toFixed(2)})
            </div>
          </div>
        </GlassSurface>
      )}

      {/* 6. LIVE CONTROLLER TESTER */}
      {subTab === "tester" && (
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Interactive Controller Tester</h2>
              <p className="card-desc">
                {activeDevice ? activeDevice.name : "Waiting for controller input"}
              </p>
            </div>
            <StatusIndicator
              mono
              tone={pressed.length > 0 ? "ok" : "idle"}
              label={`${pressed.length} pressed`}
            />
          </div>
          <div style={{ display: "flex", gap: 20, alignItems: "center", flexWrap: "wrap" }}>
            <div style={{ textAlign: "center" }}>
              <div
                style={{
                  width: 96,
                  height: 96,
                  borderRadius: "50%",
                  border: "1px solid rgba(255,255,255,0.2)",
                  background: "rgba(0,0,0,0.35)",
                  position: "relative",
                }}
              >
                <div
                  style={{
                    width: 24,
                    height: 24,
                    borderRadius: "50%",
                    background: "#60a5fa",
                    position: "absolute",
                    left: `${(0.5 + lx * 0.36) * 100}%`,
                    top: `${(0.5 - ly * 0.36) * 100}%`,
                    transform: "translate(-50%, -50%)",
                  }}
                />
              </div>
              <div className="mono" style={{ fontSize: 11, marginTop: 4 }}>
                L ({lx.toFixed(2)}, {ly.toFixed(2)})
              </div>
            </div>
            <div style={{ textAlign: "center" }}>
              <div
                style={{
                  width: 96,
                  height: 96,
                  borderRadius: "50%",
                  border: "1px solid rgba(255,255,255,0.2)",
                  background: "rgba(0,0,0,0.35)",
                  position: "relative",
                }}
              >
                <div
                  style={{
                    width: 24,
                    height: 24,
                    borderRadius: "50%",
                    background: "#34d399",
                    position: "absolute",
                    left: `${(0.5 + rx * 0.36) * 100}%`,
                    top: `${(0.5 - ry * 0.36) * 100}%`,
                    transform: "translate(-50%, -50%)",
                  }}
                />
              </div>
              <div className="mono" style={{ fontSize: 11, marginTop: 4 }}>
                R ({rx.toFixed(2)}, {ry.toFixed(2)})
              </div>
            </div>
            <div style={{ flex: 1, minWidth: 180 }}>
              <div className="mono" style={{ fontSize: 12, marginBottom: 6 }}>
                LT: {(lt * 100).toFixed(0)}% · RT: {(rt * 100).toFixed(0)}%
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                {pressed.length === 0 ? (
                  <span className="card-desc">Press buttons on any connected controller…</span>
                ) : (
                  pressed.map((b) => <StatusIndicator key={b} tone="ok" label={b} mono />)
                )}
              </div>
            </div>
          </div>
        </GlassSurface>
      )}

      {/* Dialogs */}
      <GlassDialog
        open={renameOpen}
        title="Rename Controller Profile"
        onClose={() => setRenameOpen(false)}
        footer={
          <>
            <GlassButton variant="secondary" onClick={() => setRenameOpen(false)}>
              Cancel
            </GlassButton>
            <GlassButton variant="primary" icon={<Save size={14} />} onClick={() => void handleRenameProfile()}>
              Save Name
            </GlassButton>
          </>
        }
      >
        <GlassInput
          label="New Profile Name"
          value={renameValue}
          onChange={(e) => setRenameValue(e.target.value)}
        />
      </GlassDialog>

      <GlassDialog
        open={deleteConfirmOpen}
        title="Delete Controller Profile?"
        description={`Delete "${activeMapping?.name ?? ""}"? This cannot be undone.`}
        onClose={() => setDeleteConfirmOpen(false)}
        footer={
          <>
            <GlassButton variant="secondary" onClick={() => setDeleteConfirmOpen(false)}>
              Cancel
            </GlassButton>
            <GlassButton variant="danger" onClick={() => void handleDeleteProfile()}>
              Delete
            </GlassButton>
          </>
        }
      />

      <GlassDialog
        open={importOpen}
        title="Import Controller Profile JSON"
        onClose={() => setImportOpen(false)}
        footer={
          <>
            <GlassButton variant="secondary" onClick={() => setImportOpen(false)}>
              Cancel
            </GlassButton>
            <GlassButton variant="primary" onClick={() => void handleImportProfile()}>
              Import
            </GlassButton>
          </>
        }
      >
        <GlassInput
          label="Paste Profile JSON"
          value={importJson}
          onChange={(e) => setImportJson(e.target.value)}
        />
      </GlassDialog>
    </div>
  );
}
