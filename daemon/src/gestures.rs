use common::{Config, GestureId, key_name_to_code};

/// Resolve a gesture to its mapped key code based on config.
/// Returns None if the gesture is disabled or not configured.
pub fn resolve_key(gesture: GestureId, config: &Config) -> Option<u16> {
    let mapping = config.gesture(gesture)?;
    if !mapping.enabled {
        return None;
    }
    key_name_to_code(&mapping.key)
}
