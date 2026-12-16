//! Chat Panel Component - In-meeting chat

use crate::shared::types::ChatMessage;
use crate::ui::state::meeting::MeetingState;
use chrono::DateTime;
use dioxus::prelude::*;

#[component]
fn ChatMessageItem(message: ChatMessage, is_own: bool) -> Element {
    rsx! {
        div { class: "chat-message", class: if is_own { "own" },
            div { class: "message-header",
                span { class: "message-sender", "{message.sender_name}" }
                if message.sender_role == "host" {
                    span { class: "role-badge host", "Host" }
                }
                span { class: "message-time", "{format_timestamp(message.timestamp)}" }
            }
            div { class: "message-content", "{message.content}" }
        }
    }
}

fn format_timestamp(timestamp: u64) -> String {
    // Convert milliseconds to local time string
    let secs = (timestamp / 1000) as i64;
    DateTime::from_timestamp(secs, 0)
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default()
}

#[component]
pub fn ChatPanel() -> Element {
    let meeting_state = use_context::<MeetingState>();
    let chat_messages = meeting_state.chat_messages.read().clone();
    let my_peer_id = meeting_state.peer_id.read().clone();
    let _my_name = meeting_state
        .participants
        .read()
        .iter()
        .find(|p| p.peer_id == my_peer_id)
        .map(|p| p.display_name.clone())
        .unwrap_or_default();

    let mut is_open = use_signal(|| false);
    let mut new_message = use_signal(String::new);

    let toggle_chat = move |_| {
        is_open.set(!is_open());
    };

    let mut send_message = move |_| {
        let msg = new_message().trim().to_string();
        if !msg.is_empty() {
            // Send via WebRTC hook (would be implemented there)
            new_message.set(String::new());
        }
    };

    let handle_key_down = move |e: dioxus::events::KeyboardEvent| {
        if e.key() == Key::Enter && !e.modifiers().shift() {
            send_message(());
        }
    };

    // Pre-compute message data
    let message_data: Vec<(ChatMessage, bool)> = chat_messages
        .iter()
        .map(|msg| (msg.clone(), msg.sender_id == my_peer_id))
        .collect();

    let chat_panel_class = if is_open() {
        "chat-panel"
    } else {
        "chat-panel collapsed"
    };

    rsx! {
        aside { class: chat_panel_class,
            div { class: "chat-header",
                h3 { "Chat" }
                button {
                    class: "chat-toggle",
                    onclick: toggle_chat,
                    svg { width: "20", height: "20", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        if is_open() {
                            polyline { points: "15 18 9 12 15 6" }
                        } else {
                            polyline { points: "9 18 15 12 9 6" }
                        }
                    }
                }
            }

            if is_open() {
                div { class: "chat-content",
                    div { class: "chat-messages",
                        if message_data.is_empty() {
                            div { class: "chat-empty", "No messages yet. Start the conversation!" }
                        } else {
                            for (message, is_own) in message_data {
                                ChatMessageItem {
                                    message: message,
                                    is_own: is_own,
                                }
                            }
                        }
                    }

                    div { class: "chat-input",
                        input {
                            class: "chat-input-field",
                            r#type: "text",
                            placeholder: "Type a message...",
                            value: "{new_message}",
                            oninput: move |e| new_message.set(e.value()),
                            onkeydown: handle_key_down,
                        }
                        button {
                            class: "chat-send-btn",
                            onclick: move |_| send_message(()),
                            disabled: new_message.read().trim().is_empty(),
                            svg { width: "20", height: "20", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                                line { x1: "22", y1: "2", x2: "11", y2: "13" }
                                polygon { points: "22 2 15 22 11 13 2 9 22 2" }
                            }
                        }
                    }
                }
            }
        }
    }
}
