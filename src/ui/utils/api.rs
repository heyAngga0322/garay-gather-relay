//! API Client

pub async fn create_meeting(_display_name: &str) -> Result<serde_json::Value, String> {
    // TODO: Implement API call
    Ok(serde_json::json!({}))
}

pub async fn join_meeting(
    _room_id: &str,
    _display_name: &str,
) -> Result<serde_json::Value, String> {
    // TODO: Implement API call
    Ok(serde_json::json!({}))
}

pub async fn get_ice_config() -> Result<serde_json::Value, String> {
    // TODO: Implement API call
    Ok(serde_json::json!({}))
}

pub async fn get_turn_credentials() -> Result<serde_json::Value, String> {
    // TODO: Implement API call
    Ok(serde_json::json!({}))
}
