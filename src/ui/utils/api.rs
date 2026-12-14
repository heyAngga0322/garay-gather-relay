//! API Client

use dioxus::prelude::*;

pub async fn create_meeting(display_name: &str) -> Result<serde_json::Value, String> {
    // TODO: Implement API call
    Ok(serde_json::json!({}))
}

pub async fn join_meeting(room_id: &str, display_name: &str) -> Result<serde_json::Value, String> {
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
