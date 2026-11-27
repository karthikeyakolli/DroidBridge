import { useEffect, useState, type FormEvent } from "react";
import { RotateCcw, Save } from "lucide-react";
import { DEFAULT_COMPANION_PORT, type DesktopSettings } from "@droidbridge/shared-types";

interface SettingsViewProps {
  settings: DesktopSettings;
  busy: boolean;
  onSave: (next: DesktopSettings) => void;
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
};

export function SettingsView({
  settings,
  busy,
  onSave,
  onOpenDiagnostics,
}: SettingsViewProps) {
  const [form, setForm] = useState<DesktopSettings>(settings);
  const [savedNotice, setSavedNotice] = useState(false);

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
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-subtitle">
            Configure ADB paths, companion APK resolution, and local TCP forwarding
            ports.
          </p>
        </div>
      </header>

      <form className="card" onSubmit={handleSubmit}>
        <div className="card-header">
          <div>
            <h2 className="card-title">Connection &amp; Toolchain Preferences</h2>
            <p className="card-desc">
              Leave overrides blank to use automatic SDK and workspace detection.
            </p>
          </div>
          {savedNotice && <span className="badge ok">Saved</span>}
        </div>

        <div className="grid-2">
          <div className="field-group">
            <label className="field-label" htmlFor="adb-override">
              ADB Executable Override (optional)
            </label>
            <input
              id="adb-override"
              className="input mono"
              type="text"
              placeholder="Auto-detect (PATH / Android SDK)"
              value={form.adbPathOverride ?? ""}
              onChange={(e) =>
                setForm({
                  ...form,
                  adbPathOverride: e.target.value.trim() || null,
                })
              }
            />
          </div>

          <div className="field-group">
            <label className="field-label" htmlFor="apk-override">
              Companion APK Path Override (optional)
            </label>
            <input
              id="apk-override"
              className="input mono"
              type="text"
              placeholder="Auto-detect (debug APK)"
              value={form.companionApkPathOverride ?? ""}
              onChange={(e) =>
                setForm({
                  ...form,
                  companionApkPathOverride: e.target.value.trim() || null,
                })
              }
            />
          </div>

          <div className="field-group">
            <label className="field-label" htmlFor="scrcpy-override">
              scrcpy Bundle / Executable Override (optional)
            </label>
            <input
              id="scrcpy-override"
              className="input mono"
              type="text"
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

          <div className="field-group">
            <label className="field-label" htmlFor="local-port">
              Desktop Forwarded Port (127.0.0.1)
            </label>
            <input
              id="local-port"
              className="input mono"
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
          </div>

          <div className="field-group">
            <label className="field-label" htmlFor="remote-port">
              Android Companion TCP Port
            </label>
            <input
              id="remote-port"
              className="input mono"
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
        </div>

        <div
          style={{
            marginTop: 16,
            paddingTop: 14,
            borderTop: "1px solid var(--border-subtle)",
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
            flexWrap: "wrap",
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 14, flexWrap: "wrap" }}>
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={form.autoRefreshDevices}
                onChange={(e) =>
                  setForm({ ...form, autoRefreshDevices: e.target.checked })
                }
              />
              <span>Auto-refresh USB &amp; Wi-Fi devices</span>
            </label>

            <label
              style={{
                display: "flex",
                alignItems: "center",
                gap: 6,
                fontSize: 12,
                color: "var(--text-secondary)",
              }}
            >
              <span>Interval (s):</span>
              <input
                className="input mono"
                style={{ width: 68, padding: "4px 8px" }}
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
            </label>
          </div>

          <div className="toolbar">
            <button
              type="button"
              className="btn"
              disabled={busy}
              onClick={() => {
                setForm(DEFAULT_SETTINGS);
                onSave(DEFAULT_SETTINGS);
                setSavedNotice(true);
                setTimeout(() => setSavedNotice(false), 2000);
              }}
            >
              <RotateCcw size={14} />
              <span>Reset Defaults</span>
            </button>
            <button type="submit" className="btn btn-primary" disabled={busy}>
              <Save size={14} />
              <span>Save Settings</span>
            </button>
          </div>
        </div>
      </form>

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">Transport &amp; Storage Architecture</h2>
            <p className="card-desc">
              DroidBridge V1 supports USB ADB forwarding and Android 11+ / legacy
              Wireless ADB with local SQLite persistence.
            </p>
          </div>
          <span className="badge ok">USB &amp; Wi-Fi Ready</span>
        </div>
        {onOpenDiagnostics && (
          <div style={{ marginBottom: 14 }}>
            <button type="button" className="btn" onClick={onOpenDiagnostics}>
              Open Advanced Diagnostics
            </button>
          </div>
        )}
        <div className="kv-grid">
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
      </section>
    </>
  );
}
