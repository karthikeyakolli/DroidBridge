import { useEffect, useState, type FormEvent } from "react";
import { RotateCcw, Save } from "lucide-react";
import {
  DEFAULT_COMPANION_PORT,
  type DesktopSettings,
  type MirrorConfig,
  type ThemePreference,
} from "@droidbridge/shared-types";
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

interface SettingsViewProps {
  settings: DesktopSettings;
  mirrorConfig: MirrorConfig;
  showOverlays: boolean;
  overlayOpacity: number;
  busy: boolean;
  onSave: (next: DesktopSettings) => void;
  onChangeMirrorConfig: (next: MirrorConfig) => void;
  onToggleOverlays: () => void;
  onChangeOverlayOpacity: (val: number) => void;
  onOpenControls: () => void;
  onOpenDiagnostics?: () => void;
}

const DEFAULT_SETTINGS: DesktopSettings = {
  adbPathOverride: null,
  preferredLocalPort: DEFAULT_COMPANION_PORT,
  remoteCompanionPort: DEFAULT_COMPANION_PORT,
  autoRefreshDevices: true,
  refreshIntervalSeconds: 4,
  companionApkPathOverride: null,
  scrcpyPathOverride: null,
  theme: "dark",
  reducedVisualEffects: false,
};

export function SettingsView({
  settings,
  mirrorConfig,
  showOverlays,
  overlayOpacity,
  busy,
  onSave,
  onChangeMirrorConfig,
  onToggleOverlays,
  onChangeOverlayOpacity,
  onOpenControls,
  onOpenDiagnostics,
}: SettingsViewProps) {
  const [form, setForm] = useState<DesktopSettings>(settings);
  const [savedNotice, setSavedNotice] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);

  useEffect(() => {
    setForm(settings);
  }, [settings]);

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    onSave(form);
    setSavedNotice(true);
    setTimeout(() => setSavedNotice(false), 2000);
  };

  return (
    <form className="field-stack" style={{ gap: 16 }} onSubmit={handleSubmit}>
      <div className="page-action-bar">
        <div className="toolbar">
          {savedNotice && <StatusIndicator tone="ok" label="Saved" />}
          <StatusIndicator tone="ok" label="USB & Wi-Fi Ready" />
        </div>
        <div className="toolbar">
          <GlassButton
            variant="secondary"
            disabled={busy}
            icon={<RotateCcw size={14} />}
            onClick={() => setConfirmReset(true)}
          >
            Reset Defaults
          </GlassButton>
          <GlassButton
            type="submit"
            variant="primary"
            disabled={busy}
            icon={<Save size={15} />}
          >
            Save Settings
          </GlassButton>
        </div>
      </div>

      <div className="grid-2">
        {/* 1. Appearance */}
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Appearance</h2>
              <p className="card-desc">
                Choose Dark, Light, or System theme and glass transparency intensity.
              </p>
            </div>
          </div>
          <div className="field-stack">
            <div className="field-group">
              <span className="field-label">Theme Mode</span>
              <SegmentedControl<ThemePreference>
                ariaLabel="Application theme"
                value={form.theme ?? "dark"}
                options={[
                  { value: "dark", label: "Dark" },
                  { value: "light", label: "Light" },
                  { value: "system", label: "System" },
                ]}
                onChange={(theme) => {
                  setForm((prev) => {
                    const next = { ...prev, theme };
                    onSave(next);
                    return next;
                  });
                }}
              />
            </div>

            <GlassSwitch
              id="reduced-effects-switch"
              label="Reduced Visual Effects"
              description="Disables glass blur and transitions for maximum battery life or lower-RAM PCs."
              checked={Boolean(form.reducedVisualEffects)}
              onChange={(checked) => {
                setForm((prev) => {
                  const next = { ...prev, reducedVisualEffects: checked };
                  onSave(next);
                  return next;
                });
              }}
            />
          </div>
        </GlassSurface>

        {/* 2. Connection */}
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Connection</h2>
              <p className="card-desc">
                Local TCP forwarding ports and automatic USB / Wi-Fi discovery interval.
              </p>
            </div>
          </div>
          <div className="field-stack">
            <div className="grid-2" style={{ gap: 10 }}>
              <GlassInput
                id="local-port"
                label="Desktop Forwarded Port (127.0.0.1)"
                mono
                type="number"
                min={1024}
                max={65535}
                value={form.preferredLocalPort}
                onChange={(e) =>
                  setForm({
                    ...form,
                    preferredLocalPort: Number(e.target.value) || 38271,
                  })
                }
              />
              <GlassInput
                id="remote-port"
                label="Android Companion TCP Port"
                mono
                type="number"
                min={1024}
                max={65535}
                value={form.remoteCompanionPort}
                onChange={(e) =>
                  setForm({
                    ...form,
                    remoteCompanionPort: Number(e.target.value) || 38271,
                  })
                }
              />
            </div>

            <GlassSwitch
              id="auto-refresh-switch"
              label="Auto-refresh USB & Wi-Fi devices"
              checked={form.autoRefreshDevices}
              onChange={(checked) => setForm({ ...form, autoRefreshDevices: checked })}
            />

            <div style={{ maxWidth: 180 }}>
              <GlassInput
                id="refresh-interval"
                label="Interval (seconds)"
                mono
                type="number"
                min={2}
                max={60}
                disabled={!form.autoRefreshDevices}
                value={form.refreshIntervalSeconds}
                onChange={(e) =>
                  setForm({
                    ...form,
                    refreshIntervalSeconds: Math.min(
                      60,
                      Math.max(2, Number(e.target.value) || 4),
                    ),
                  })
                }
              />
            </div>
          </div>
        </GlassSurface>

        {/* 3. Streaming */}
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Streaming</h2>
              <p className="card-desc">
                Default Smooth, Balanced, and High parameters used when starting Play.
              </p>
            </div>
          </div>
          <div className="field-stack">
            <div className="field-group">
              <span className="field-label">Streaming Preset</span>
              <SegmentedControl
                ariaLabel="Default streaming preset"
                value={
                  mirrorConfig.maxSize === 720 &&
                  mirrorConfig.maxFps === 30 &&
                  mirrorConfig.videoBitRate === "2M"
                    ? "smooth"
                    : mirrorConfig.maxSize === 1280 &&
                        mirrorConfig.maxFps === 60 &&
                        mirrorConfig.videoBitRate === "8M"
                      ? "high"
                      : "balanced"
                }
                options={[
                  { value: "smooth", label: "Smooth (720p · 30)" },
                  { value: "balanced", label: "Balanced (1280 · 30)" },
                  { value: "high", label: "High (1280 · 60)" },
                ]}
                onChange={(mode) => {
                  const presets = {
                    smooth: { maxSize: 720, maxFps: 30, videoBitRate: "2M" },
                    balanced: { maxSize: 1280, maxFps: 30, videoBitRate: "4M" },
                    high: { maxSize: 1280, maxFps: 60, videoBitRate: "8M" },
                  };
                  onChangeMirrorConfig({ ...mirrorConfig, ...presets[mode] });
                }}
              />
            </div>

            <div className="grid-3">
              <GlassSelect
                label="Resolution"
                value={mirrorConfig.maxSize}
                onChange={(e) =>
                  onChangeMirrorConfig({
                    ...mirrorConfig,
                    maxSize: Number(e.target.value),
                  })
                }
              >
                <option value={720}>720p</option>
                <option value={1080}>1080px</option>
                <option value={1280}>1280px</option>
                <option value={1600}>1600px</option>
                <option value={1920}>1920px</option>
                <option value={0}>Native</option>
              </GlassSelect>
              <GlassSelect
                label="Target FPS"
                value={mirrorConfig.maxFps}
                onChange={(e) =>
                  onChangeMirrorConfig({
                    ...mirrorConfig,
                    maxFps: Number(e.target.value),
                  })
                }
              >
                <option value={24}>24 FPS</option>
                <option value={30}>30 FPS</option>
                <option value={45}>45 FPS</option>
                <option value={60}>60 FPS</option>
              </GlassSelect>
              <GlassSelect
                label="Bitrate"
                value={mirrorConfig.videoBitRate}
                onChange={(e) =>
                  onChangeMirrorConfig({
                    ...mirrorConfig,
                    videoBitRate: e.target.value,
                  })
                }
              >
                <option value="2M">2 Mbps</option>
                <option value="4M">4 Mbps</option>
                <option value="8M">8 Mbps</option>
                <option value="12M">12 Mbps</option>
              </GlassSelect>
            </div>
          </div>
        </GlassSurface>

        {/* 4. Controls & 5. Performance */}
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">Controls &amp; Performance</h2>
              <p className="card-desc">
                Key overlay display defaults and zero-overhead pipeline protections.
              </p>
            </div>
          </div>
          <div className="field-stack">
            <GlassSwitch
              id="settings-show-overlays"
              label="Show Key Mapping Overlays in Play"
              checked={showOverlays}
              onChange={() => onToggleOverlays()}
            />

            <GlassSlider
              id="settings-overlay-opacity"
              label="Overlay Transparency"
              valueDisplay={`${Math.round(overlayOpacity * 100)}%`}
              min={0.2}
              max={1}
              step={0.05}
              value={overlayOpacity}
              onChange={onChangeOverlayOpacity}
            />

            <div className="kv-grid">
              <div className="kv-item">
                <div className="kv-label">Decoder &amp; Transport</div>
                <div className="kv-value">Zero-copy Arc + Vectored WS</div>
              </div>
              <div className="kv-item">
                <div className="kv-label">Canvas Surface</div>
                <div className="kv-value">Direct WebGL2 (No blur filter)</div>
              </div>
            </div>

            <div>
              <GlassButton variant="secondary" onClick={onOpenControls}>
                Open Game Controls Studio
              </GlassButton>
            </div>
          </div>
        </GlassSurface>
      </div>

      {/* 6. Advanced */}
      <GlassSurface as="section" material="regular" padding="standard" radius="standard">
        <div className="card-header">
          <div>
            <h2 className="card-title">Advanced</h2>
            <p className="card-desc">
              Optional executable/APK overrides and local SQLite storage diagnostics. Leave blanks to use auto-detection.
            </p>
          </div>
          {onOpenDiagnostics && (
            <GlassButton variant="secondary" onClick={onOpenDiagnostics}>
              Open Advanced Diagnostics
            </GlassButton>
          )}
        </div>

        <div className="grid-3">
          <GlassInput
            id="adb-override"
            label="ADB Executable Override (optional)"
            mono
            placeholder="Auto-detect (PATH / Android SDK)"
            value={form.adbPathOverride ?? ""}
            onChange={(e) =>
              setForm({
                ...form,
                adbPathOverride: e.target.value.trim() || null,
              })
            }
          />
          <GlassInput
            id="apk-override"
            label="Companion APK Path Override (optional)"
            mono
            placeholder="Auto-detect (bundled APK)"
            value={form.companionApkPathOverride ?? ""}
            onChange={(e) =>
              setForm({
                ...form,
                companionApkPathOverride: e.target.value.trim() || null,
              })
            }
          />
          <GlassInput
            id="scrcpy-override"
            label="scrcpy Bundle / Executable Override (optional)"
            mono
            placeholder="Auto-detect (bundled scrcpy v5.0.1)"
            value={form.scrcpyPathOverride ?? ""}
            onChange={(e) =>
              setForm({
                ...form,
                scrcpyPathOverride: e.target.value.trim() || null,
              })
            }
          />
        </div>

        <div className="kv-grid" style={{ marginTop: 14 }}>
          <div className="kv-item">
            <div className="kv-label">Wire Protocol</div>
            <div className="kv-value mono">NDJSON v1.0 (Loopback TCP)</div>
          </div>
          <div className="kv-item">
            <div className="kv-label">Credential Storage</div>
            <div className="kv-value">RAM only (ephemeral 6-digit PIN)</div>
          </div>
          <div className="kv-item">
            <div className="kv-label">Local Data Store</div>
            <div className="kv-value">SQLite WAL (Profiles, Known Devices, Settings)</div>
          </div>
        </div>
      </GlassSurface>

      <GlassDialog
        open={confirmReset}
        title="Reset Settings to Defaults?"
        description="Restore default theme, ports, device polling interval, and clear custom ADB/APK/scrcpy path overrides."
        onClose={() => setConfirmReset(false)}
        footer={
          <>
            <GlassButton variant="secondary" onClick={() => setConfirmReset(false)}>
              Cancel
            </GlassButton>
            <GlassButton
              variant="danger"
              onClick={() => {
                setForm(DEFAULT_SETTINGS);
                onSave(DEFAULT_SETTINGS);
                setSavedNotice(true);
                setTimeout(() => setSavedNotice(false), 2000);
                setConfirmReset(false);
              }}
            >
              Reset Defaults
            </GlassButton>
          </>
        }
      />
    </form>
  );
}
