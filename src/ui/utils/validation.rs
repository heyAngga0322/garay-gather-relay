//! Validation Utilities

use crate::shared::types::validate_room_id;

pub fn validate_display_name(name: &str) -> Result<(), String> {
    crate::shared::types::validate_display_name(name)
}

pub fn validate_room_id_local(room_id: &str) -> Result<(), String> {
    validate_room_id(room_id)
}

pub fn validate_chat_message(message: &str) -> Result<(), String> {
    crate::shared::types::validate_chat_message(message)
}
