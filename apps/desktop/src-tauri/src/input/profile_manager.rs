use crate::input::config_store::{build_default_profile, InputConfigStore};
use crate::input::models::{
    ControlActionType, ControlBinding, ControlProfile, CURRENT_PROFILE_VERSION,
};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn validate_profile(profile: &ControlProfile) -> Result<(), String> {
    if profile.id.trim().is_empty() {
        return Err("Profile ID must not be empty.".to_string());
    }
    if profile.name.trim().is_empty() {
        return Err("Profile name must not be empty.".to_string());
    }
    if profile.profile_version == 0 || profile.profile_version > CURRENT_PROFILE_VERSION {
        return Err(format!(
            "Unsupported profile version `{}` (expected 1..={CURRENT_PROFILE_VERSION}).",
            profile.profile_version
        ));
    }
    if profile.reference_width < 240 || profile.reference_height < 240 {
        return Err("Reference screen dimensions must be at least 240x240.".to_string());
    }

    let mut seen_ids = HashSet::new();
    for b in &profile.bindings {
        validate_binding(b)?;
        if !seen_ids.insert(b.id.as_str()) {
            return Err(format!("Duplicate binding ID `{}` in profile.", b.id));
        }
    }
    Ok(())
}

pub fn validate_binding(binding: &ControlBinding) -> Result<(), String> {
    if binding.id.trim().is_empty() {
        return Err("Binding ID must not be empty.".to_string());
    }
    if binding.label.trim().is_empty() {
        return Err(format!("Binding `{}` must have a non-empty label.", binding.id));
    }
    if !(0.0..=1.0).contains(&binding.x) || !(0.0..=1.0).contains(&binding.y) {
        return Err(format!(
            "Binding `{}` coordinates ({:.3}, {:.3}) must be normalized within 0.0..=1.0.",
            binding.label, binding.x, binding.y
        ));
    }
    if !(0.02..=1.0).contains(&binding.width) || !(0.02..=1.0).contains(&binding.height) {
        return Err(format!(
            "Binding `{}` size ({:.3}x{:.3}) must be within 0.02..=1.0.",
            binding.label, binding.width, binding.height
        ));
    }

    if binding.action_type == ControlActionType::Drag {
        let sx = binding.secondary_x.ok_or_else(|| {
            format!(
                "Drag binding `{}` requires a target secondaryX coordinate.",
                binding.label
            )
        })?;
        let sy = binding.secondary_y.ok_or_else(|| {
            format!(
                "Drag binding `{}` requires a target secondaryY coordinate.",
                binding.label
            )
        })?;
        if !(0.0..=1.0).contains(&sx) || !(0.0..=1.0).contains(&sy) {
            return Err(format!(
                "Drag binding `{}` target ({sx:.3}, {sy:.3}) must be within 0.0..=1.0.",
                binding.label
            ));
        }
        if binding.drag_duration_ms < 20 || binding.drag_duration_ms > 5000 {
            return Err(format!(
                "Drag duration `{}` ms must be between 20 and 5000 ms.",
                binding.drag_duration_ms
            ));
        }
    }

    if binding.action_type == ControlActionType::Directional {
        let keys = binding.direction_keys.as_ref().ok_or_else(|| {
            format!(
                "Directional binding `{}` requires up/down/left/right key assignments.",
                binding.label
            )
        })?;
        let set = [&keys.up, &keys.down, &keys.left, &keys.right];
        if set.iter().any(|k| k.trim().is_empty()) {
            return Err(format!(
                "Directional binding `{}` must define all four direction keys.",
                binding.label
            ));
        }
        let uniq: HashSet<&str> = set.iter().map(|s| s.trim()).collect();
        if uniq.len() != 4 {
            return Err(format!(
                "Directional binding `{}` direction keys must be distinct.",
                binding.label
            ));
        }
    } else if binding.trigger.code.trim().is_empty() {
        return Err(format!(
            "Binding `{}` requires an assigned key or mouse trigger.",
            binding.label
        ));
    }

    if binding.action_type == ControlActionType::Key && binding.android_keycode.is_none() {
        return Err(format!(
            "Key binding `{}` requires an Android keycode.",
            binding.label
        ));
    }

    Ok(())
}

pub struct ControlProfileManager {
    store: Arc<InputConfigStore>,
}

impl ControlProfileManager {
    pub fn new(store: Arc<InputConfigStore>) -> Self {
        Self { store }
    }

    pub fn list_profiles(&self) -> Result<Vec<ControlProfile>, String> {
        self.store.list_profiles()
    }

    pub fn get_profile(&self, id: &str) -> Result<Option<ControlProfile>, String> {
        self.store.get_profile(id)
    }

    pub fn create_profile(
        &self,
        name: String,
        target_app_id: Option<String>,
        reference_width: u32,
        reference_height: u32,
    ) -> Result<ControlProfile, String> {
        let ts = now_ms();
        let mut profile = build_default_profile();
        profile.id = format!("profile-{}", Uuid::new_v4());
        profile.name = name.trim().to_string();
        profile.target_app_id = target_app_id.filter(|s| !s.trim().is_empty());
        profile.reference_width = reference_width.max(240);
        profile.reference_height = reference_height.max(240);
        profile.created_at_ms = ts;
        profile.updated_at_ms = ts;
        validate_profile(&profile)?;
        self.store.save_profile(&profile)?;
        Ok(profile)
    }

    pub fn save_profile(&self, mut profile: ControlProfile) -> Result<ControlProfile, String> {
        profile.updated_at_ms = now_ms();
        validate_profile(&profile)?;
        self.store.save_profile(&profile)?;
        Ok(profile)
    }

    pub fn delete_profile(&self, id: &str) -> Result<Vec<ControlProfile>, String> {
        self.store.delete_profile(id)?;
        self.store.list_profiles()
    }

    pub fn rename_profile(
        &self,
        id: &str,
        new_name: String,
        target_app_id: Option<String>,
    ) -> Result<ControlProfile, String> {
        let mut existing = self
            .store
            .get_profile(id)?
            .ok_or_else(|| format!("Control profile `{id}` not found."))?;
        existing.name = new_name.trim().to_string();
        if let Some(pkg) = target_app_id {
            existing.target_app_id = Some(pkg.trim().to_string()).filter(|s| !s.is_empty());
        }
        existing.updated_at_ms = now_ms();
        validate_profile(&existing)?;
        self.store.save_profile(&existing)?;
        Ok(existing)
    }

    pub fn duplicate_profile(&self, id: &str, new_name: Option<String>) -> Result<ControlProfile, String> {
        let source = self
            .store
            .get_profile(id)?
            .ok_or_else(|| format!("Control profile `{id}` not found."))?;
        let ts = now_ms();
        let copy = ControlProfile {
            id: format!("profile-{}", Uuid::new_v4()),
            name: new_name
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("{} (Copy)", source.name)),
            target_app_id: source.target_app_id,
            reference_width: source.reference_width,
            reference_height: source.reference_height,
            profile_version: source.profile_version,
            created_at_ms: ts,
            updated_at_ms: ts,
            bindings: source.bindings,
        };
        validate_profile(&copy)?;
        self.store.save_profile(&copy)?;
        Ok(copy)
    }

    pub fn restore_defaults(&self) -> Result<ControlProfile, String> {
        self.store.restore_default_profile()
    }

    pub fn export_profile_json(&self, id: &str) -> Result<String, String> {
        let profile = self
            .store
            .get_profile(id)?
            .ok_or_else(|| format!("Profile `{id}` was not found."))?;
        serde_json::to_string_pretty(&profile)
            .map_err(|e| format!("Failed exporting profile JSON: {e}"))
    }

    pub fn import_profile_json(&self, raw_json: &str) -> Result<ControlProfile, String> {
        let mut profile: ControlProfile = serde_json::from_str(raw_json)
            .map_err(|e| format!("Invalid profile JSON: {e}"))?;
        let ts = now_ms();
        if profile.id.trim().is_empty() {
            profile.id = format!("profile-{}", Uuid::new_v4());
        }
        profile.updated_at_ms = ts;
        validate_profile(&profile)?;
        self.store.save_profile(&profile)?;
        Ok(profile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::models::{InputTrigger, InputTriggerKind};

    #[test]
    fn rejects_out_of_bounds_and_invalid_profile_configs() {
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let mgr = ControlProfileManager::new(store);

        let mut bad = build_default_profile();
        bad.bindings[1].x = 1.45;
        let err = mgr.save_profile(bad).unwrap_err();
        assert!(err.contains("normalized within 0.0..=1.0"));

        let mut bad_drag = build_default_profile();
        bad_drag.bindings.push(ControlBinding {
            id: "drag-invalid".to_string(),
            label: "Bad Drag".to_string(),
            action_type: ControlActionType::Drag,
            enabled: true,
            trigger: InputTrigger {
                kind: InputTriggerKind::Key,
                code: "KeyK".to_string(),
            },
            x: 0.5,
            y: 0.5,
            width: 0.08,
            height: 0.06,
            secondary_x: None,
            secondary_y: None,
            direction_keys: None,
            android_keycode: None,
            drag_duration_ms: 150,
        });
        assert!(mgr.save_profile(bad_drag).is_err());
    }

    #[test]
    fn imports_exports_and_restores_defaults() {
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let mgr = ControlProfileManager::new(store);

        let created = mgr
            .create_profile("Reader Layout".to_string(), Some("org.reader".to_string()), 1080, 2400)
            .unwrap();
        let json = mgr.export_profile_json(&created.id).unwrap();
        let mut parsed: ControlProfile = serde_json::from_str(&json).unwrap();
        parsed.id = "imported-layout".to_string();
        parsed.name = "Imported Reader".to_string();
        let imported = mgr
            .import_profile_json(&serde_json::to_string(&parsed).unwrap())
            .unwrap();
        assert_eq!(imported.name, "Imported Reader");
        assert!(mgr.get_profile("imported-layout").unwrap().is_some());

        let restored = mgr.restore_defaults().unwrap();
        assert_eq!(restored.name, "Generic Navigation & Touch");
    }
}
