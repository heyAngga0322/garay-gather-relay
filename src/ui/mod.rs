//! Dioxus UI Application
//!
//! This module contains the Dioxus application for the WebRTC meeting frontend.

pub mod components;
pub mod hooks;
pub mod state;
pub mod utils;

use dioxus::prelude::*;
use dioxus_router::prelude::*;

use crate::ui::components::meeting_view::MeetingView;
use crate::ui::hooks::{
    use_media_devices::{MediaDevicesHandle, use_media_devices},
    use_reconnect::{ReconnectHandle, use_reconnect},
    use_speaker_detection::{SpeakerDetectionHandle, use_speaker_detection},
    use_webrtc::{WebRtcHandle, use_webrtc},
    use_websocket::{WebSocketHandle, use_websocket},
};
use crate::ui::state::{devices::DevicesState, meeting::MeetingState, signaling::SignalingState};

/// Main App component with routing and state providers
#[component]
pub fn App() -> Element {
    // Provide global state
    let signaling_state = use_signal(|| SignalingState::new());
    let meeting_state = use_signal(|| MeetingState::new(String::new()));
    let devices_state = use_signal(|| DevicesState::new());

    provide_context(signaling_state);
    provide_context(meeting_state);
    provide_context(devices_state);

    rsx! {
        Router::<Route> {}
    }
}

/// Routable enum for Dioxus 0.6 router
#[derive(Clone, Routable, Debug, PartialEq)]
enum Route {
    #[route("/")]
    EntryView {},
    #[route("/meeting/:room")]
    MeetingWrapper { room: String },
}

/// Wrapper for MeetingView that initializes hooks
#[component]
fn MeetingWrapper(room: String) -> Element {
    let meeting_state = use_context::<Signal<MeetingState>>();

    // Parse display_name from URL query params
    let display_name = use_memo(move || {
        if let Some(window) = web_sys::window() {
            if let Ok(href) = window.location().href() {
                if let Ok(url) = web_sys::Url::new(&href) {
                    let search_params = url.search_params();
                    return search_params.get("display_name").unwrap_or_default();
                }
            }
        }
        String::new()
    });

    // Initialize meeting state with room ID
    let room_for_effect = room.clone();
    let mut meeting_state = meeting_state;
    use_effect(move || {
        meeting_state.write().room_id.set(room_for_effect.clone());
    });

    // Initialize hooks
    let ws_handle = use_websocket();
    let webrtc_handle = use_webrtc();
    let media_devices_handle = use_media_devices();
    let speaker_detection = use_speaker_detection();
    let reconnect_handle = use_reconnect(ws_handle.clone());

    // Provide hook handles to context (clones for context)
    provide_context(ws_handle.clone());
    provide_context(webrtc_handle.clone());
    provide_context(media_devices_handle.clone());
    provide_context(speaker_detection.clone());
    provide_context(reconnect_handle.clone());

    // Clone handles for use in closures
    let ws_handle_for_effect = ws_handle.clone();
    let webrtc_handle_for_effect = webrtc_handle.clone();
    let media_devices_handle_for_effect = media_devices_handle.clone();
    let speaker_detection_for_effect = speaker_detection.clone();

    let webrtc_handle_for_drop = webrtc_handle.clone();
    let speaker_detection_for_drop = speaker_detection.clone();

    // Initialize WebSocket connection
    let display_name_clone = display_name();
    let room_clone = room.clone();
    use_effect(move || {
        if !room_clone.is_empty() && !display_name_clone.is_empty() {
            ws_handle_for_effect.connect(room_clone.clone(), display_name_clone.clone());
            webrtc_handle_for_effect.init();
            media_devices_handle_for_effect.request_permissions();
            speaker_detection_for_effect.start();
        }
    });

    // Process pending WebRTC signals (offer, answer, candidate)
    let webrtc_handle_for_signal = webrtc_handle.clone();
    let meeting_state_for_signal = meeting_state.clone();
    use_effect(move || {
        // Check for pending signals on every render
        if meeting_state_for_signal
            .read()
            .pending_signal
            .read()
            .is_some()
        {
            webrtc_handle_for_signal.process_pending_signal();
        }
    });

    // Cleanup on unmount
    use_drop(move || {
        webrtc_handle_for_drop.leave();
        speaker_detection_for_drop.stop();
    });

    rsx! {
        MeetingView {}
    }
}

/// Entry view - create or join a room
#[component]
fn EntryView() -> Element {
    let mut room_id = use_signal(|| String::new());
    let mut display_name = use_signal(|| String::new());
    let mut error_message = use_signal(|| Option::<String>::None);
    let mut is_loading = use_signal(|| false);

    let navigator = use_navigator();

    // Load display name from localStorage on mount
    use_effect(move || {
        if let Some(window) = web_sys::window() {
            if let Ok(Some(storage)) = window.local_storage() {
                if let Ok(Some(name)) = storage.get_item("garay_display_name") {
                    display_name.set(name);
                }
            }
        }
    });

    let handle_create_room = move |_| {
        if crate::shared::types::validate_display_name(&display_name.read()).is_err() {
            error_message.set(Some("Please enter a valid display name".to_string()));
            return;
        }

        is_loading.set(true);
        error_message.set(None);

        // Save display name to localStorage
        if let Some(window) = web_sys::window() {
            if let Ok(Some(storage)) = window.local_storage() {
                let _ = storage.set_item("garay_display_name", &display_name.read());
            }
        }

        // Generate a random room ID
        let room = format!("room-{}", uuid::Uuid::new_v4().simple());
        navigator.push(format!(
            "/meeting/{}?display_name={}",
            room,
            display_name.read()
        ));
    };

    let handle_join_room = move |_| {
        if crate::shared::types::validate_display_name(&display_name.read()).is_err() {
            error_message.set(Some("Please enter a valid display name".to_string()));
            return;
        }

        if crate::shared::types::validate_room_id(&room_id.read()).is_err() {
            error_message.set(Some("Please enter a valid room ID".to_string()));
            return;
        }

        is_loading.set(true);
        error_message.set(None);

        // Save display name to localStorage
        if let Some(window) = web_sys::window() {
            if let Ok(Some(storage)) = window.local_storage() {
                let _ = storage.set_item("garay_display_name", &display_name.read());
            }
        }

        navigator.push(format!(
            "/meeting/{}?display_name={}",
            room_id.read(),
            display_name.read()
        ));
    };

    rsx! {
        div { class: "entry-view",
            div { class: "entry-card",
                div { class: "logo",
                    svg {
                        width: "48",
                        height: "48",
                        view_box: "0 0 48 48",
                        fill: "none",
                        xmlns: "http://www.w3.org/2000/svg",
                        rect { x: "4", y: "4", width: "40", height: "40", rx: "8", fill: "var(--color-primary)" }
                        path { d: "M14 24L20 30L34 18", stroke: "white", stroke_width: "3", stroke_linecap: "round", stroke_linejoin: "round" }
                    }
                }
                h1 { "Garay" }
                p { class: "subtitle", "Create or join a meeting room" }

                if let Some(error) = error_message.read().as_ref() {
                    div { class: "error-message", "{error}" }
                }

                div { class: "form-group",
                    label { "Display Name" }
                    input {
                        class: "form-input",
                        r#type: "text",
                        placeholder: "Enter your name",
                        value: "{display_name}",
                        oninput: move |e| {
                            display_name.set(e.value());
                            error_message.set(None);
                        },
                        disabled: is_loading.read().clone(),
                    }
                }

                div { class: "divider",
                    span { "or" }
                }

                div { class: "form-group",
                    label { "Room ID (optional)" }
                    input {
                        class: "form-input",
                        r#type: "text",
                        placeholder: "Enter room ID to join",
                        value: "{room_id}",
                        oninput: move |e| {
                            room_id.set(e.value());
                            error_message.set(None);
                        },
                        disabled: is_loading.read().clone(),
                    }
                }

                div { class: "button-group",
                    button {
                        class: "btn btn-primary",
                        onclick: handle_create_room,
                        disabled: display_name.read().trim().is_empty() || is_loading.read().clone(),
                        if is_loading.read().clone() {
                            span { class: "btn-spinner" }
                            "Creating..."
                        } else {
                            "Create Room"
                        }
                    }
                    button {
                        class: "btn btn-secondary",
                        onclick: handle_join_room,
                        disabled: room_id.read().trim().is_empty() || display_name.read().trim().is_empty() || is_loading.read().clone(),
                        if is_loading.read().clone() {
                            span { class: "btn-spinner" }
                            "Joining..."
                        } else {
                            "Join Room"
                        }
                    }
                }

                p { class: "hint", "Room ID is optional. Leave empty to create a new room." }
            }
        }
    }
}
