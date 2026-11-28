use crate::input::models::{
    ControlActionType, ControlBinding, ControlProfile, DirectionKeySet, InputTrigger,
    InputTriggerKind, CURRENT_PROFILE_VERSION,
};
use crate::input::unified_manager::{
    ControllerMappingConfig, InputDevicePreference, DEFAULT_AXIS_DEADZONE, DEFAULT_SENSITIVITY,
};
use crate::models::{DesktopSettings, KnownDevicePreference, TransportKind};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_PROFILE_ID: &str = "default-generic-touch";
pub const SQLITE_SCHEMA_VERSION: i32 = 3;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn default_sqlite_path() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local_app_data)
            .join("DroidBridge")
            .join("droidbridge.db")
    } else {
        std::env::temp_dir()
            .join("DroidBridge")
            .join("droidbridge.db")
    }
}

pub fn build_default_profile() -> ControlProfile {
    let ts = now_ms();
    ControlProfile {
        id: DEFAULT_PROFILE_ID.to_string(),
        name: "Generic Navigation & Touch".to_string(),
        target_app_id: None,
        reference_width: 1080,
        reference_height: 2400,
        profile_version: CURRENT_PROFILE_VERSION,
        created_at_ms: ts,
        updated_at_ms: ts,
        bindings: vec![
            ControlBinding {
                id: "bind-dpad".to_string(),
                label: "Directional Pad".to_string(),
                action_type: ControlActionType::Directional,
                enabled: true,
                trigger: InputTrigger {
                    kind: InputTriggerKind::Key,
                    code: "KeyW".to_string(),
                },
                x: 0.24,
                y: 0.72,
                width: 0.22,
                height: 0.14,
                secondary_x: None,
                secondary_y: None,
                direction_keys: Some(DirectionKeySet {
                    up: "KeyW".to_string(),
                    down: "KeyS".to_string(),
                    left: "KeyA".to_string(),
                    right: "KeyD".to_string(),
                }),
                android_keycode: None,
                drag_duration_ms: 180,
            },
            ControlBinding {
                id: "bind-primary-tap".to_string(),
                label: "Center Tap".to_string(),
                action_type: ControlActionType::Tap,
                enabled: true,
                trigger: InputTrigger {
                    kind: InputTriggerKind::Key,
                    code: "Space".to_string(),
                },
                x: 0.50,
                y: 0.50,
                width: 0.09,
                height: 0.06,
                secondary_x: None,
                secondary_y: None,
                direction_keys: None,
                android_keycode: None,
                drag_duration_ms: 150,
            },
            ControlBinding {
                id: "bind-hold-action".to_string(),
                label: "Hold Action".to_string(),
                action_type: ControlActionType::Hold,
                enabled: true,
                trigger: InputTrigger {
                    kind: InputTriggerKind::Key,
                    code: "KeyE".to_string(),
                },
                x: 0.78,
                y: 0.68,
                width: 0.09,
                height: 0.06,
                secondary_x: None,
                secondary_y: None,
                direction_keys: None,
                android_keycode: None,
                drag_duration_ms: 150,
            },
            ControlBinding {
                id: "bind-scroll-drag".to_string(),
                label: "Swipe Scroll Up".to_string(),
                action_type: ControlActionType::Drag,
                enabled: true,
                trigger: InputTrigger {
                    kind: InputTriggerKind::Key,
                    code: "KeyJ".to_string(),
                },
                x: 0.50,
                y: 0.66,
                width: 0.09,
                height: 0.06,
                secondary_x: Some(0.50),
                secondary_y: Some(0.36),
                direction_keys: None,
                android_keycode: None,
                drag_duration_ms: 180,
            },
            ControlBinding {
                id: "bind-mouse-right".to_string(),
                label: "Secondary Click Tap".to_string(),
                action_type: ControlActionType::Tap,
                enabled: true,
                trigger: InputTrigger {
                    kind: InputTriggerKind::Mouse,
                    code: "MouseRight".to_string(),
                },
                x: 0.84,
                y: 0.82,
                width: 0.09,
                height: 0.06,
                secondary_x: None,
                secondary_y: None,
                direction_keys: None,
                android_keycode: None,
                drag_duration_ms: 150,
            },
        ],
    }
}

pub struct InputConfigStore {
    conn: Mutex<Connection>,
}

impl InputConfigStore {
    pub fn open_file(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create SQLite directory: {e}"))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("Failed to open SQLite profile database: {e}"))?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.verify_integrity()?;
        store.init_schema()?;
        store.ensure_default_profile()?;
        Ok(store)
    }

    pub fn open_file_with_recovery(path: &Path) -> Result<(Self, Option<String>), String> {
        match Self::open_file(path) {
            Ok(store) => Ok((store, None)),
            Err(first_err) => {
                let mut notice = format!(
                    "Local configuration database `{}` could not be verified ({first_err}).",
                    path.display()
                );
                if path.exists() {
                    let backup = path.with_file_name(format!(
                        "{}.corrupt-{}",
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("droidbridge.db"),
                        now_ms()
                    ));
                    match std::fs::rename(path, &backup) {
                        Ok(()) => {
                            notice.push_str(&format!(
                                " Moved the damaged file to `{}` and initialized a fresh database.",
                                backup.display()
                            ));
                        }
                        Err(rename_err) => {
                            return Err(format!(
                                "{notice} Failed to back up damaged database: {rename_err}"
                            ));
                        }
                    }
                }
                let store = Self::open_file(path)?;
                Ok((store, Some(notice)))
            }
        }
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("Failed to open in-memory SQLite store: {e}"))?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init_schema()?;
        store.ensure_default_profile()?;
        Ok(store)
    }

    fn verify_integrity(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        let result: String = conn
            .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
            .map_err(|e| format!("SQLite integrity check failed: {e}"))?;
        if result.trim().eq_ignore_ascii_case("ok") {
            Ok(())
        } else {
            Err(format!("SQLite quick_check reported: {result}"))
        }
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA busy_timeout = 5000;
            ",
        )
        .map_err(|e| format!("Failed to apply SQLite pragmas: {e}"))?;

        let current_version: i32 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(|e| format!("Failed reading SQLite user_version: {e}"))?;

        if current_version < 1 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS control_profiles (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    target_app_id TEXT,
                    reference_width INTEGER NOT NULL,
                    reference_height INTEGER NOT NULL,
                    profile_version INTEGER NOT NULL,
                    data_json TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS known_devices (
                    serial TEXT PRIMARY KEY,
                    label TEXT NOT NULL,
                    preferred_transport TEXT NOT NULL,
                    last_host TEXT,
                    last_port INTEGER,
                    last_connected_at_ms INTEGER NOT NULL
                );
                PRAGMA user_version = 1;
                ",
            )
            .map_err(|e| format!("Failed applying SQLite v1 migration: {e}"))?;
        }

        if current_version < 2 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS app_settings (
                    id INTEGER PRIMARY KEY CHECK (id = 1),
                    settings_json TEXT NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                PRAGMA user_version = 2;
                ",
            )
            .map_err(|e| format!("Failed applying SQLite v2 migration: {e}"))?;
        }

        if current_version < 3 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS input_device_preferences (
                    device_id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    source TEXT NOT NULL,
                    active_profile_id TEXT,
                    deadzone REAL NOT NULL,
                    sensitivity REAL NOT NULL,
                    data_json TEXT NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS controller_mappings (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    preset_kind TEXT NOT NULL,
                    device_id TEXT,
                    target_app_id TEXT,
                    data_json TEXT NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                PRAGMA user_version = 3;
                ",
            )
            .map_err(|e| format!("Failed applying SQLite v3 migration: {e}"))?;
        }

        Ok(())
    }

    fn ensure_default_profile(&self) -> Result<(), String> {
        if self.list_profiles()?.is_empty() {
            self.save_profile(&build_default_profile())?;
        }
        if self.list_controller_mappings()?.is_empty() {
            let ts = now_ms();
            for preset in [
                ("preset-classic-gamepad", "Classic Gamepad", "generic", "classic"),
                ("preset-fps-shooting", "FPS / Shooting", "xbox", "fps"),
                ("preset-arcade", "Arcade", "generic", "arcade"),
                ("preset-racing", "Racing", "playstation", "racing"),
                ("preset-custom", "Custom Layout", "custom", "custom"),
            ] {
                self.save_controller_mapping(&ControllerMappingConfig {
                    id: preset.0.to_string(),
                    name: preset.1.to_string(),
                    preset_kind: preset.2.to_string(),
                    category: preset.3.to_string(),
                    deadzone: DEFAULT_AXIS_DEADZONE,
                    sensitivity: DEFAULT_SENSITIVITY,
                    created_at_ms: ts,
                    updated_at_ms: ts,
                    ..Default::default()
                })?;
            }
        }
        Ok(())
    }

    pub fn list_profiles(&self) -> Result<Vec<ControlProfile>, String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT data_json FROM control_profiles ORDER BY updated_at_ms DESC, name ASC",
            )
            .map_err(|e| format!("Failed to prepare profile query: {e}"))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| format!("Failed to query control profiles: {e}"))?;

        let mut profiles = Vec::new();
        for row in rows {
            let json_str = row.map_err(|e| format!("Failed reading profile row: {e}"))?;
            let profile: ControlProfile = serde_json::from_str(&json_str)
                .map_err(|e| format!("Corrupt profile JSON in SQLite: {e}"))?;
            profiles.push(profile);
        }
        Ok(profiles)
    }

    pub fn get_profile(&self, id: &str) -> Result<Option<ControlProfile>, String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        let mut stmt = conn
            .prepare("SELECT data_json FROM control_profiles WHERE id = ?1")
            .map_err(|e| format!("Failed preparing get_profile query: {e}"))?;
        let mut rows = stmt
            .query(params![id])
            .map_err(|e| format!("Failed querying profile `{id}`: {e}"))?;

        if let Some(row) = rows.next().map_err(|e| format!("SQLite row error: {e}"))? {
            let json_str: String = row.get(0).map_err(|e| format!("Column error: {e}"))?;
            let profile: ControlProfile = serde_json::from_str(&json_str)
                .map_err(|e| format!("Corrupt profile JSON: {e}"))?;
            Ok(Some(profile))
        } else {
            Ok(None)
        }
    }

    pub fn save_profile(&self, profile: &ControlProfile) -> Result<(), String> {
        let json_str = serde_json::to_string(profile)
            .map_err(|e| format!("Failed serializing profile: {e}"))?;
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute(
            "
            INSERT INTO control_profiles (
                id, name, target_app_id, reference_width, reference_height,
                profile_version, data_json, created_at_ms, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                target_app_id = excluded.target_app_id,
                reference_width = excluded.reference_width,
                reference_height = excluded.reference_height,
                profile_version = excluded.profile_version,
                data_json = excluded.data_json,
                updated_at_ms = excluded.updated_at_ms
            ",
            params![
                profile.id,
                profile.name,
                profile.target_app_id,
                profile.reference_width as i64,
                profile.reference_height as i64,
                profile.profile_version as i64,
                json_str,
                profile.created_at_ms as i64,
                profile.updated_at_ms as i64,
            ],
        )
        .map_err(|e| format!("Failed saving profile `{}`: {e}", profile.id))?;
        Ok(())
    }

    pub fn delete_profile(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute("DELETE FROM control_profiles WHERE id = ?1", params![id])
            .map_err(|e| format!("Failed deleting profile `{id}`: {e}"))?;
        drop(conn);
        self.ensure_default_profile()?;
        Ok(())
    }

    pub fn restore_default_profile(&self) -> Result<ControlProfile, String> {
        let default = build_default_profile();
        self.save_profile(&default)?;
        Ok(default)
    }

    pub fn save_device_preference(&self, pref: &KnownDevicePreference) -> Result<(), String> {
        let transport_str = match pref.preferred_transport {
            TransportKind::UsbAdb => "usb-adb",
            TransportKind::WifiAdb => "wifi-adb",
            TransportKind::WifiTcp => "wifi-tcp",
        };
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute(
            "
            INSERT INTO known_devices (
                serial, label, preferred_transport, last_host, last_port, last_connected_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(serial) DO UPDATE SET
                label = excluded.label,
                preferred_transport = excluded.preferred_transport,
                last_host = excluded.last_host,
                last_port = excluded.last_port,
                last_connected_at_ms = excluded.last_connected_at_ms
            ",
            params![
                pref.serial,
                pref.label,
                transport_str,
                pref.last_host,
                pref.last_port.map(|p| p as i64),
                pref.last_connected_at_ms as i64,
            ],
        )
        .map_err(|e| format!("Failed saving device preference: {e}"))?;
        Ok(())
    }

    pub fn list_device_preferences(&self) -> Result<Vec<KnownDevicePreference>, String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT serial, label, preferred_transport, last_host, last_port, last_connected_at_ms
                 FROM known_devices ORDER BY last_connected_at_ms DESC",
            )
            .map_err(|e| format!("Failed preparing known_devices query: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                let t_str: String = row.get(2)?;
                let transport = match t_str.as_str() {
                    "wifi-adb" => TransportKind::WifiAdb,
                    "wifi-tcp" => TransportKind::WifiTcp,
                    _ => TransportKind::UsbAdb,
                };
                let port_i: Option<i64> = row.get(4)?;
                let ts_i: i64 = row.get(5)?;
                Ok(KnownDevicePreference {
                    serial: row.get(0)?,
                    label: row.get(1)?,
                    preferred_transport: transport,
                    last_host: row.get(3)?,
                    last_port: port_i.map(|v| v as u16),
                    last_connected_at_ms: ts_i.max(0) as u64,
                })
            })
            .map_err(|e| format!("Failed reading known_devices: {e}"))?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(|e| format!("Row decode error: {e}"))?);
        }
        Ok(list)
    }

    pub fn delete_device_preference(&self, serial: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute("DELETE FROM known_devices WHERE serial = ?1", params![serial])
            .map_err(|e| format!("Failed deleting device preference `{serial}`: {e}"))?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<Option<DesktopSettings>, String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        let mut stmt = conn
            .prepare("SELECT settings_json FROM app_settings WHERE id = 1")
            .map_err(|e| format!("Failed preparing settings query: {e}"))?;
        let mut rows = stmt
            .query([])
            .map_err(|e| format!("Failed querying app_settings: {e}"))?;
        if let Some(row) = rows.next().map_err(|e| format!("SQLite row error: {e}"))? {
            let json_str: String = row.get(0).map_err(|e| format!("Column error: {e}"))?;
            let parsed: DesktopSettings = serde_json::from_str(&json_str)
                .map_err(|e| format!("Corrupt settings JSON in SQLite: {e}"))?;
            Ok(Some(parsed))
        } else {
            Ok(None)
        }
    }

    pub fn save_settings(&self, settings: &DesktopSettings) -> Result<(), String> {
        let json_str = serde_json::to_string(settings)
            .map_err(|e| format!("Failed serializing desktop settings: {e}"))?;
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute(
            "
            INSERT INTO app_settings (id, settings_json, updated_at_ms)
            VALUES (1, ?1, ?2)
            ON CONFLICT(id) DO UPDATE SET
                settings_json = excluded.settings_json,
                updated_at_ms = excluded.updated_at_ms
            ",
            params![json_str, now_ms() as i64],
        )
        .map_err(|e| format!("Failed saving desktop settings: {e}"))?;
        Ok(())
    }

    pub fn get_input_device_preference(
        &self,
        device_id: &str,
    ) -> Result<Option<InputDevicePreference>, String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        let mut stmt = conn
            .prepare("SELECT data_json FROM input_device_preferences WHERE device_id = ?1")
            .map_err(|e| format!("Failed preparing device preference query: {e}"))?;
        let mut rows = stmt
            .query(params![device_id])
            .map_err(|e| format!("Failed querying device preference `{device_id}`: {e}"))?;
        if let Some(row) = rows.next().map_err(|e| format!("SQLite row error: {e}"))? {
            let json_str: String = row.get(0).map_err(|e| format!("Column error: {e}"))?;
            let pref: InputDevicePreference = serde_json::from_str(&json_str)
                .map_err(|e| format!("Corrupt input_device_preference JSON: {e}"))?;
            Ok(Some(pref))
        } else {
            Ok(None)
        }
    }

    pub fn save_input_device_preference(&self, pref: &InputDevicePreference) -> Result<(), String> {
        let json_str = serde_json::to_string(pref)
            .map_err(|e| format!("Failed serializing device preference: {e}"))?;
        let source_str = serde_json::to_string(&pref.source).unwrap_or_else(|_| "\"unknown\"".to_string());
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute(
            "
            INSERT INTO input_device_preferences (
                device_id, name, source, active_profile_id, deadzone, sensitivity, data_json, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(device_id) DO UPDATE SET
                name = excluded.name,
                source = excluded.source,
                active_profile_id = excluded.active_profile_id,
                deadzone = excluded.deadzone,
                sensitivity = excluded.sensitivity,
                data_json = excluded.data_json,
                updated_at_ms = excluded.updated_at_ms
            ",
            params![
                pref.device_id,
                pref.name,
                source_str,
                pref.active_profile_id,
                pref.deadzone,
                pref.sensitivity,
                json_str,
                pref.updated_at_ms as i64,
            ],
        )
        .map_err(|e| format!("Failed saving device preference: {e}"))?;
        Ok(())
    }

    pub fn list_controller_mappings(&self) -> Result<Vec<ControllerMappingConfig>, String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        let mut stmt = conn
            .prepare("SELECT data_json FROM controller_mappings ORDER BY updated_at_ms DESC, name ASC")
            .map_err(|e| format!("Failed preparing controller_mappings query: {e}"))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| format!("Failed querying controller_mappings: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            let json_str = r.map_err(|e| format!("Row error: {e}"))?;
            let cfg: ControllerMappingConfig = serde_json::from_str(&json_str)
                .map_err(|e| format!("Corrupt controller_mapping JSON: {e}"))?;
            out.push(cfg);
        }
        Ok(out)
    }

    pub fn save_controller_mapping(&self, cfg: &ControllerMappingConfig) -> Result<(), String> {
        let json_str = serde_json::to_string(cfg)
            .map_err(|e| format!("Failed serializing controller mapping: {e}"))?;
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute(
            "
            INSERT INTO controller_mappings (
                id, name, preset_kind, device_id, target_app_id, data_json, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                preset_kind = excluded.preset_kind,
                device_id = excluded.device_id,
                target_app_id = excluded.target_app_id,
                data_json = excluded.data_json,
                updated_at_ms = excluded.updated_at_ms
            ",
            params![
                cfg.id,
                cfg.name,
                cfg.preset_kind,
                cfg.device_id,
                cfg.target_app_id,
                json_str,
                cfg.updated_at_ms as i64,
            ],
        )
        .map_err(|e| format!("Failed saving controller mapping: {e}"))?;
        Ok(())
    }

    pub fn delete_controller_mapping(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "SQLite mutex poisoned")?;
        conn.execute("DELETE FROM controller_mappings WHERE id = ?1", params![id])
            .map_err(|e| format!("Failed deleting controller mapping `{id}`: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_saves_loads_and_restores_profiles_in_sqlite() {
        let store = InputConfigStore::open_in_memory().unwrap();
        let initial = store.list_profiles().unwrap();
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].id, DEFAULT_PROFILE_ID);

        let mut custom = initial[0].clone();
        custom.id = "custom-1".to_string();
        custom.name = "Custom Test".to_string();
        custom.target_app_id = Some("com.example.reader".to_string());
        store.save_profile(&custom).unwrap();

        let fetched = store.get_profile("custom-1").unwrap().unwrap();
        assert_eq!(fetched.name, "Custom Test");
        assert_eq!(fetched.target_app_id.as_deref(), Some("com.example.reader"));

        store.delete_profile("custom-1").unwrap();
        assert!(store.get_profile("custom-1").unwrap().is_none());

        // Deleting last profile automatically ensures default profile exists
        store.delete_profile(DEFAULT_PROFILE_ID).unwrap();
        assert_eq!(store.list_profiles().unwrap().len(), 1);
    }

    #[test]
    fn persists_settings_migrates_legacy_db_and_recovers_from_corruption() {
        let base_dir = std::env::temp_dir().join(format!("droidbridge_sqlite_test_{}", now_ms()));
        let _ = std::fs::create_dir_all(&base_dir);
        let db_path = base_dir.join("droidbridge.db");

        // Create legacy pre-migration DB (user_version = 0) with custom profile + known device
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "
                CREATE TABLE control_profiles (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    target_app_id TEXT,
                    reference_width INTEGER NOT NULL,
                    reference_height INTEGER NOT NULL,
                    profile_version INTEGER NOT NULL,
                    data_json TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE TABLE known_devices (
                    serial TEXT PRIMARY KEY,
                    label TEXT NOT NULL,
                    preferred_transport TEXT NOT NULL,
                    last_host TEXT,
                    last_port INTEGER,
                    last_connected_at_ms INTEGER NOT NULL
                );
                ",
            )
            .unwrap();
            let mut p = build_default_profile();
            p.id = "legacy-profile".to_string();
            p.name = "Preserved Legacy Profile".to_string();
            conn.execute(
                "INSERT INTO control_profiles VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    p.id,
                    p.name,
                    p.target_app_id,
                    p.reference_width as i64,
                    p.reference_height as i64,
                    p.profile_version as i64,
                    serde_json::to_string(&p).unwrap(),
                    100i64,
                    100i64
                ],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO known_devices VALUES ('192.168.1.99:5555', 'Test Phone', 'wifi-adb', '192.168.1.99', 5555, 200)",
                [],
            )
            .unwrap();
        }

        // Open through upgrade path: legacy data preserved, settings persisted
        let (store, notice) = InputConfigStore::open_file_with_recovery(&db_path).unwrap();
        assert!(notice.is_none());
        assert!(store.get_profile("legacy-profile").unwrap().is_some());
        assert_eq!(store.list_device_preferences().unwrap().len(), 1);

        let custom_settings = DesktopSettings {
            preferred_local_port: 39001,
            refresh_interval_seconds: 7,
            auto_refresh_devices: false,
            ..Default::default()
        };
        store.save_settings(&custom_settings).unwrap();
        drop(store);

        let (reopened, notice2) = InputConfigStore::open_file_with_recovery(&db_path).unwrap();
        assert!(notice2.is_none());
        let loaded = reopened.load_settings().unwrap().unwrap();
        assert_eq!(loaded.preferred_local_port, 39001);
        assert_eq!(loaded.refresh_interval_seconds, 7);
        assert!(!loaded.auto_refresh_devices);
        drop(reopened);

        // Simulate corrupt DB file and verify backup + recovery
        std::fs::write(&db_path, b"not-a-valid-sqlite-header-or-file").unwrap();
        let (recovered, rec_notice) = InputConfigStore::open_file_with_recovery(&db_path).unwrap();
        assert!(rec_notice.is_some());
        assert_eq!(recovered.list_profiles().unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn backward_compatible_settings_persist_overlay_and_sidebar_prefs() {
        let store = InputConfigStore::open_in_memory().unwrap();
        // Legacy JSON lacking showOverlays, overlayOpacity, playerSidebarOpen
        let legacy_json = r#"{
            "adbPathOverride": null,
            "preferredLocalPort": 38420,
            "remoteCompanionPort": 38420,
            "autoRefreshDevices": true,
            "refreshIntervalSeconds": 4,
            "companionApkPathOverride": null
        }"#;
        let parsed: DesktopSettings = serde_json::from_str(legacy_json).unwrap();
        assert!(parsed.show_overlays);
        assert!((parsed.overlay_opacity - 0.78).abs() < 1e-6);
        assert!(parsed.player_sidebar_open);

        let updated = DesktopSettings {
            show_overlays: false,
            overlay_opacity: 0.45,
            player_sidebar_open: false,
            ..parsed
        };
        store.save_settings(&updated).unwrap();
        let loaded = store.load_settings().unwrap().unwrap();
        assert!(!loaded.show_overlays);
        assert!((loaded.overlay_opacity - 0.45).abs() < 1e-6);
        assert!(!loaded.player_sidebar_open);
    }

    #[test]
    fn seeds_and_persists_controller_mappings_and_device_preferences() {
        use crate::input::unified_manager::{
            ControllerControlMapping, ControllerMappingConfig, ControllerMappingTargetKind,
            InputDevicePreference, InputSourceKind,
        };

        let store = InputConfigStore::open_in_memory().unwrap();
        let presets = store.list_controller_mappings().unwrap();
        assert_eq!(presets.len(), 5);

        let custom_cfg = ControllerMappingConfig {
            id: "custom-xbox-1".to_string(),
            name: "Xbox Custom".to_string(),
            preset_kind: "xbox".to_string(),
            category: "fps".to_string(),
            device_id: Some("win-pad-1".to_string()),
            target_app_id: Some("com.example.game".to_string()),
            deadzone: 0.18,
            sensitivity: 1.25,
            mappings: vec![ControllerControlMapping {
                control: "ButtonSouth".to_string(),
                target_kind: ControllerMappingTargetKind::TouchTap,
                android_keycode: None,
                norm_x: Some(0.8),
                norm_y: Some(0.75),
                radius: None,
                enabled: true,
            }],
            updated_at_ms: 12345,
            ..Default::default()
        };
        store.save_controller_mapping(&custom_cfg).unwrap();
        let listed = store.list_controller_mappings().unwrap();
        assert_eq!(listed.len(), 6);
        assert!(listed.iter().any(|c| c.id == "custom-xbox-1" && c.mappings.len() == 1));

        let pref = InputDevicePreference {
            device_id: "win-pad-1".to_string(),
            name: "Xbox Wireless".to_string(),
            source: InputSourceKind::WindowsGamepad,
            active_profile_id: Some("custom-xbox-1".to_string()),
            deadzone: 0.18,
            sensitivity: 1.25,
            updated_at_ms: 12345,
        };
        store.save_input_device_preference(&pref).unwrap();
        let loaded_pref = store.get_input_device_preference("win-pad-1").unwrap().unwrap();
        assert_eq!(loaded_pref.active_profile_id.as_deref(), Some("custom-xbox-1"));
        assert!((loaded_pref.deadzone - 0.18).abs() < 1e-6);
    }
}
