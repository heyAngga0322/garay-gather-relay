//! Entry View Component - Create or Join Room

use dioxus::prelude::*;
use dioxus_router::prelude::*;
use uuid::Uuid;
use web_sys::window;

use crate::shared::types::{validate_display_name, validate_room_id};

#[component]
pub fn EntryView() -> Element {
    let mut room_id = use_signal(|| String::new());
    let mut display_name = use_signal(|| String::new());
    let mut error_message = use_signal(|| Option::<String>::None);
    let mut is_loading = use_signal(|| false);

    let navigator = use_navigator();

    // Load display name from localStorage on mount
    use_effect(move || {
        if let Some(window) = window() {
            if let Ok(Some(storage)) = window.local_storage() {
                if let Ok(Some(name)) = storage.get_item("garay_display_name") {
                    display_name.set(name);
                }
            }
        }
    });

    let handle_create_room = move |_| {
        if !validate_display_name(&display_name.read()).is_ok() {
            error_message.set(Some("Please enter a valid display name".to_string()));
            return;
        }

        is_loading.set(true);
        error_message.set(None);

        // Save display name to localStorage
        if let Some(window) = window() {
            if let Ok(Some(storage)) = window.local_storage() {
                let _ = storage.set_item("garay_display_name", &display_name.read());
            }
        }

        // Generate a random room ID
        let room = format!("room-{}", Uuid::new_v4().simple());
        navigator.push(format!(
            "/meeting/{}?display_name={}",
            room,
            display_name.read()
        ));
    };

    let handle_join_room = move |_| {
        if !validate_display_name(&display_name.read()).is_ok() {
            error_message.set(Some("Please enter a valid display name".to_string()));
            return;
        }

        if !validate_room_id(&room_id.read()).is_ok() {
            error_message.set(Some("Please enter a valid room ID".to_string()));
            return;
        }

        is_loading.set(true);
        error_message.set(None);

        // Save display name to localStorage
        if let Some(window) = window() {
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
