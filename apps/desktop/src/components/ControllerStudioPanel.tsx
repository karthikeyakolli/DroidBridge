import { useCallback, useEffect, useState } from "react";
import { Gamepad2, Plus, RefreshCw, Save, Trash2 } from "lucide-react";
import { bridgeApi, isTauriRuntime } from "../types/ipc";
import type {
  ControllerControlMapping,
  ControllerLiveState,
  ControllerMappingConfig,
  ControllerMappingTargetKind,
  InputDeviceInfo,
  InputSourceToggleState,
  UnifiedInputSummary,
} from "../types/unifiedInput";
import {
  GlassButton,
  GlassInput,
  GlassSelect,
  GlassSlider,
  GlassSurface,
  GlassSwitch,
  StatusIndicator,
} from "./ui";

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
  "LeftStickX",
  "LeftStickY",
  "RightStickX",
  "RightStickY",
  "LeftTrigger",
  "RightTrigger",
];

export function ControllerStudioPanel() {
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
  const [deadzone, setDeadzone] = useState<number>(0.12);
  const [sensitivity, setSensitivity] = useState<number>(1.0);
  const [statusNote, setStatusNote] = useState<string | null>(null);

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
    } catch {
      /* ignore */
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  // Throttled live tester polling (~8 Hz) — never runs when panel is unmounted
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

  useEffect(() => {
    if (activeDevice) {
      setDeadzone(activeDevice.deadzone);
      setSensitivity(activeDevice.sensitivity);
    }
  }, [activeDevice?.deviceId]);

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

  const handleSaveDevicePrefs = async () => {
    if (!activeDevice || !isTauriRuntime()) return;
    await bridgeApi.updateInputDevicePreferences(
      activeDevice.deviceId,
      deadzone,
      sensitivity,
      activeMapping?.id ?? null,
    );
    setStatusNote(`Saved preferences for ${activeDevice.name}`);
    await loadAll();
  };

  const handleAddMappingRule = async () => {
    if (!activeMapping || !isTauriRuntime()) return;
    const newRule: ControllerControlMapping = {
      control: "ButtonSouth",
      targetKind: "touch_tap",
      androidKeycode: 96,
      normX: 0.8,
      normY: 0.78,
      radius: 0.08,
      enabled: true,
    };
    const updated: ControllerMappingConfig = {
      ...activeMapping,
      mappings: [...activeMapping.mappings, newRule],
    };
    await bridgeApi.saveControllerMapping(updated);
    setStatusNote("Added mapping rule");
    await loadAll();
  };

  const handleUpdateRule = async (
    index: number,
    patch: Partial<ControllerControlMapping>,
  ) => {
    if (!activeMapping || !isTauriRuntime()) return;
    const updated: ControllerMappingConfig = {
      ...activeMapping,
      mappings: activeMapping.mappings.map((r, i) =>
        i === index ? { ...r, ...patch } : r,
      ),
    };
    await bridgeApi.saveControllerMapping(updated);
    await loadAll();
  };

  const handleRemoveRule = async (index: number) => {
    if (!activeMapping || !isTauriRuntime()) return;
    const updated: ControllerMappingConfig = {
      ...activeMapping,
      mappings: activeMapping.mappings.filter((_, i) => i !== index),
    };
    await bridgeApi.saveControllerMapping(updated);
    await loadAll();
  };

  const handleCreateMappingProfile = async () => {
    if (!isTauriRuntime()) return;
    const cfg: ControllerMappingConfig = {
      id: `ctrl-custom-${Date.now()}`,
      name: `Custom Controller ${mappings.length + 1}`,
      presetKind: "custom",
      deviceId: activeDevice?.deviceId ?? null,
      targetAppId: null,
      deadzone,
      sensitivity,
      mappings: [],
      updatedAtMs: Date.now(),
    };
    const saved = await bridgeApi.saveControllerMapping(cfg);
    setSelectedMappingId(saved.id);
    setStatusNote(`Created profile ${saved.name}`);
    await loadAll();
  };

  const lx = activeLive?.axes["LeftStickX"] ?? 0;
  const ly = activeLive?.axes["LeftStickY"] ?? 0;
  const rx = activeLive?.axes["RightStickX"] ?? 0;
  const ry = activeLive?.axes["RightStickY"] ?? 0;
  const lt = activeLive?.triggers["LeftTrigger"] ?? 0;
  const rt = activeLive?.triggers["RightTrigger"] ?? 0;
  const pressed = activeLive?.pressedButtons ?? [];

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      {statusNote && (
        <div className="alert ok">
          <div className="alert-body">{statusNote}</div>
        </div>
      )}

      {/* Top row: Input Sources + Connected Controllers */}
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
              label="Windows Physical Controllers (XInput)"
              checked={toggles.windowsGamepad}
              onChange={(v) => void handleToggleSource("windowsGamepad", v)}
            />
            <GlassSwitch
              label="Android Physical Controllers (USB / BT)"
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
              No physical or phone controllers detected yet. Plug in an Xbox/XInput
              controller on Windows, connect a gamepad to Android, or open the
              Controller tab in DroidBridge Mobile.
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
                      {d.source} · {d.transport.toUpperCase()}
                    </div>
                  </div>
                  <StatusIndicator
                    tone={d.state === "connected" ? "ok" : "idle"}
                    showDot
                    label={d.state}
                  />
                </div>
              ))}
            </div>
          )}
        </GlassSurface>
      </div>

      {/* Bottom row: Live Controller Tester + Mapping Studio */}
      <div className="grid-2" style={{ gap: 14 }}>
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

          <div style={{ display: "flex", gap: 18, alignItems: "center", flexWrap: "wrap" }}>
            {/* Left stick */}
            <div style={{ textAlign: "center" }}>
              <div
                style={{
                  width: 84,
                  height: 84,
                  borderRadius: "50%",
                  border: "1px solid rgba(255,255,255,0.18)",
                  background: "rgba(0,0,0,0.3)",
                  position: "relative",
                }}
              >
                <div
                  style={{
                    width: 22,
                    height: 22,
                    borderRadius: "50%",
                    background: "#60a5fa",
                    position: "absolute",
                    left: `${(0.5 + lx * 0.35) * 100}%`,
                    top: `${(0.5 - ly * 0.35) * 100}%`,
                    transform: "translate(-50%, -50%)",
                  }}
                />
              </div>
              <div className="mono" style={{ fontSize: 10.5, marginTop: 4 }}>
                L ({lx.toFixed(2)}, {ly.toFixed(2)})
              </div>
            </div>

            {/* Right stick */}
            <div style={{ textAlign: "center" }}>
              <div
                style={{
                  width: 84,
                  height: 84,
                  borderRadius: "50%",
                  border: "1px solid rgba(255,255,255,0.18)",
                  background: "rgba(0,0,0,0.3)",
                  position: "relative",
                }}
              >
                <div
                  style={{
                    width: 22,
                    height: 22,
                    borderRadius: "50%",
                    background: "#34d399",
                    position: "absolute",
                    left: `${(0.5 + rx * 0.35) * 100}%`,
                    top: `${(0.5 - ry * 0.35) * 100}%`,
                    transform: "translate(-50%, -50%)",
                  }}
                />
              </div>
              <div className="mono" style={{ fontSize: 10.5, marginTop: 4 }}>
                R ({rx.toFixed(2)}, {ry.toFixed(2)})
              </div>
            </div>

            {/* Triggers & Active buttons */}
            <div style={{ flex: 1, minWidth: 160 }}>
              <div className="mono" style={{ fontSize: 11, marginBottom: 4 }}>
                LT: {(lt * 100).toFixed(0)}% · RT: {(rt * 100).toFixed(0)}%
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                {pressed.length === 0 ? (
                  <span className="card-desc" style={{ fontSize: 11.5 }}>
                    Press any button on your controller…
                  </span>
                ) : (
                  pressed.map((b) => (
                    <StatusIndicator key={b} tone="ok" label={b} mono />
                  ))
                )}
              </div>
            </div>
          </div>

          {activeDevice && (
            <div className="field-stack" style={{ marginTop: 14 }}>
              <GlassSlider
                id="ctrl-deadzone"
                label="Stick Deadzone"
                valueDisplay={`${Math.round(deadzone * 100)}%`}
                min={0}
                max={0.45}
                step={0.01}
                value={deadzone}
                onChange={setDeadzone}
              />
              <GlassSlider
                id="ctrl-sensitivity"
                label="Stick Sensitivity"
                valueDisplay={`${sensitivity.toFixed(2)}×`}
                min={0.3}
                max={2.5}
                step={0.05}
                value={sensitivity}
                onChange={setSensitivity}
              />
              <GlassButton
                variant="primary"
                icon={<Save size={14} />}
                onClick={() => void handleSaveDevicePrefs()}
              >
                Save Device Tuning
              </GlassButton>
            </div>
          )}
        </GlassSurface>

        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Controller Mapping Studio</h2>
              <p className="card-desc">Per-device &amp; per-game controller profiles</p>
            </div>
            <div style={{ display: "flex", gap: 6 }}>
              <GlassButton
                variant="secondary"
                icon={<Plus size={14} />}
                onClick={() => void handleCreateMappingProfile()}
              >
                New
              </GlassButton>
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

          <div className="field-stack">
            <GlassSelect
              id="ctrl-profile-select"
              label="Controller Profile"
              value={activeMapping?.id ?? ""}
              onChange={(e) => setSelectedMappingId(e.target.value)}
            >
              {mappings.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.presetKind})
                </option>
              ))}
            </GlassSelect>

            {activeMapping && activeMapping.mappings.length === 0 && (
              <p className="card-desc" style={{ fontSize: 12 }}>
                Using standard Android gamepad keycodes out of the box. Click{" "}
                <strong>Add Rule</strong> to map a button/stick/trigger to a touch
                point or custom key.
              </p>
            )}

            {activeMapping?.mappings.map((rule, idx) => (
              <div
                key={`${rule.control}-${idx}`}
                style={{
                  display: "grid",
                  gridTemplateColumns: "1fr 1fr 70px 70px auto",
                  gap: 6,
                  alignItems: "center",
                }}
              >
                <GlassSelect
                  id={`rule-ctrl-${idx}`}
                  label=""
                  value={rule.control}
                  onChange={(e) =>
                    void handleUpdateRule(idx, { control: e.target.value })
                  }
                >
                  {STANDARD_CONTROLS.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </GlassSelect>
                <GlassSelect
                  id={`rule-target-${idx}`}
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
      </div>
    </div>
  );
}
