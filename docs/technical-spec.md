# Technical Specification: Dioxus WASM Migration

## Overview

This document provides detailed technical specifications for migrating the Vue.js frontend to a Dioxus WASM application served by the Axum server.

---

## 1. Project Structure

```
webrtc-axum/
├── Cargo.toml                          # Updated with Dioxus deps
├── config.toml                         # Add [ui] section
├── src/
│   ├── main.rs                         # Server entry, serves Dioxus WASM
│   ├── lib.rs                          # Library root (new)
│   ├── shared/
│   │   ├── mod.rs                      # Shared module exports
│   │   ├── types.rs                    # Shared signaling types
│   │   └── config.rs                   # Shared config types
│   ├── ui/
│   │   ├── mod.rs                      # Dioxus app module
│   │   ├── main.rs                     # WASM entry point
│   │   ├── app.rs                      # App component + router
│   │   ├── components/
│   │   │   ├── mod.rs
│   │   │   ├── entry_view.rs
│   │   │   ├── meeting_view.rs
│   │   │   ├── video_grid.rs
│   │   │   ├── video_tile.rs
│   │   │   ├── control_bar.rs
│   │   │   ├── roster_sidebar.rs
│   │   │   └── chat_panel.rs
│   │   ├── hooks/
│   │   │   ├── mod.rs
│   │   │   ├── use_websocket.rs
│   │   │   ├── use_webrtc.rs
│   │   │   ├── use_media_devices.rs
│   │   │   ├── use_speaker_detection.rs
│   │   │   └── use_reconnect.rs
│   │   ├── state/
│   │   │   ├── mod.rs
│   │   │   ├── signaling.rs
│   │   │   ├── media.rs
│   │   │   ├── meeting.rs
│   │   │   └── devices.rs
│   │   └── utils/
│   │       ├── mod.rs
│   │       ├── api.rs
│   │       └── validation.rs
│   ├── app.rs                          # Server router creation
│   ├── config.rs                       # Server config
│   ├── signaling.rs                    # Server signaling (uses shared types)
│   ├── webrtc.rs                       # Server WebRTC agent
│   ├── metrics.rs                      # Metrics
│   ├── error.rs                        # Error types
│   └── error_logging.rs                # Logging helpers
├── frontend/                           # Vue app (TO BE REMOVED)
├── docs/
│   ├── migration-plan.md
│   └── technical-spec.md               # This file
├── tests/
│   ├── signaling_integration.rs
│   └── ui_integration.rs               # New WASM tests
└── target/
    └── wasm32-unknown-unknown/         # WASM build output
```

---

## 2. Shared Types Module (`src/shared/types.rs`)

```rust
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// WebSocket signaling message types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalMessage {
    #[serde(rename = "type")]
    pub kind: SignalKind,
    pub room: String,
    pub peer_id: String,
    pub from: String,
    pub to: String,
    pub display_name: String,
    pub role: ParticipantRole,
    pub muted: bool,
    pub camera_on: bool,
    pub screen_share: bool,
    pub sdp: String,
    pub candidate: Option<CandidateMessage>,
    pub participants: Vec<ParticipantState>,
    // Chat fields
    pub chat_message: String,
    pub chat_timestamp: u64,
    pub chat_sender: String,
    pub chat_sender_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SignalKind {
    Offer,
    Answer,
    Candidate,
    Welcome,
    Roster,
    PeerJoined,
    PeerLeft,
    ChatMessage,
    State,
    ParticipantState,
    RelayError,
    Error,
    ServerShutdown,
}

impl std::fmt::Display for SignalKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            SignalKind::Offer => "offer",
            SignalKind::Answer => "answer",
            SignalKind::Candidate => "candidate",
            SignalKind::Welcome => "welcome",
            SignalKind::Roster => "roster",
            SignalKind::PeerJoined => "peer-joined",
            SignalKind::PeerLeft => "peer-left",
            SignalKind::ChatMessage => "chat-message",
            SignalKind::State => "state",
            SignalKind::ParticipantState => "participant-state",
            SignalKind::RelayError => "relay-error",
            SignalKind::Error => "error",
            SignalKind::ServerShutdown => "server-shutdown",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ParticipantRole {
    Host,
    Guest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateMessage {
    pub candidate: String,
    #[serde(rename = "sdpMid")]
    pub sdp_mid: Option<String>,
    #[serde(rename = "sdpMLineIndex")]
    pub sdp_mline_index: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParticipantState {
    pub peer_id: String,
    pub display_name: String,
    pub role: ParticipantRole,
    pub muted: bool,
    pub camera_on: bool,
    pub screen_share: bool,
    pub admitted: bool,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub sender_role: ParticipantRole,
    pub content: String,
    pub timestamp: u64,
}

#[derive(Debug, Deserialize)]
pub struct RoomQuery {
    pub room: Option<String>,
    pub ticket: Option<String>,
    pub display_name: Option<String>,
}

/// REST API types
#[derive(Debug, Serialize, Deserialize)]
pub struct CreateMeetingRequest {
    pub display_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateMeetingResponse {
    pub room_id: String,
    pub invite_url: String,
    pub host_ticket: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GuestTicketRequest {
    pub display_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GuestTicketResponse {
    pub room_id: String,
    pub ticket: String,
    pub invite_url: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IceConfigResponse {
    pub ice_servers: Vec<IceServer>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IceServer {
    pub urls: Vec<String>,
    pub username: Option<String>,
    pub credential: Option<String>,
}

/// Health check responses
#[derive(Debug, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub uptime_seconds: u64,
}
```

---

## 3. Server Integration (`src/main.rs`)

### WASM Asset Serving

```rust
use axum::{
    body::Body,
    extract::Path,
    http::{HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};

// Embedded WASM assets (generated by dioxus build)
static DIOXUS_ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/target/dioxus/garay/wasm32-unknown-unknown/release");

// HTML template for the Dioxus app
const INDEX_HTML: &str = include_str!("../../target/dioxus/garay/wasm32-unknown-unknown/release/index.html");

async fn serve_index() -> impl IntoResponse {
    Html(INDEX_HTML)
}

async fn serve_asset(Path(path): Path<String>) -> Response {
    let asset_path = format!("{}/{}", DIOXUS_ASSETS, path);
    
    match tokio::fs::read(&asset_path).await {
        Ok(content) => {
            let mime = mime_guess::from_path(&path).first_or_octet_stream();
            Response::builder()
                .status(StatusCode::OK)
                .header("Content-Type", mime.as_ref())
                .header("Cache-Control", "public, max-age=31536000, immutable")
                .body(Body::from(content))
                .unwrap()
        }
        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap(),
    }
}

// In create_app():
let router = Router::new()
    // ... existing API routes ...
    .route("/", get(serve_index))
    .route("/assets/*path", get(serve_asset))
    .fallback_service(
        ServeDir::new(&static_dir)
            .not_found_service(ServeFile::new(format!("{static_dir}/index.html"))),
    );
```

---

## 4. Dioxus App Structure (`src/ui/`)

### `src/ui/main.rs` - WASM Entry Point

```rust
use dioxus::prelude::*;
use garay_ui::App;

fn main() {
    // Initialize panic hook for better error messages in browser console
    console_error_panic_hook::set_once();
    
    // Initialize tracing for WASM
    tracing_wasm::set_as_global_default();
    
    dioxus::web::launch(App);
}
```

### `src/ui/app.rs` - App Component & Router

```rust
use dioxus::prelude::*;
use dioxus_router::prelude::*;

use crate::components::{EntryView, MeetingView};

#[derive(Routable, Clone, Debug, PartialEq)]
#[rustfmt::skip]
enum Route {
    #[route("/")]
    EntryView {},
    #[route("/meeting/:room")]
    MeetingView { room: String },
}

#[component]
fn App() -> Element {
    rsx! {
        // Global styles
        document::Link { rel: "stylesheet", href: "/assets/main.css" }
        document::Link { rel: "icon", href: "/assets/favicon.svg" }
        
        Router::<Route> {}
    }
}
```

---

## 5. Key Components

### 5.1 EntryView (`src/ui/components/entry_view.rs`)

```rust
use dioxus::prelude::*;
use dioxus_router::prelude::*;
use garay_shared::{CreateMeetingRequest, GuestTicketRequest};
use crate::{hooks::*, state::*, utils::*};

#[component]
fn EntryView() -> Element {
    let navigator = use_navigator();
    let mut display_name = use_signal(|| get_stored_display_name());
    let mut room_input = use_signal(String::new);
    let mut status = use_signal(String::new);
    let mut is_error = use_signal(|| false);
    let mut is_loading = use_signal(|| false);

    let create_meeting = move |_| {
        if !validate_display_name(display_name()) {
            set_status("Display name must be 1-64 characters", true);
            return;
        }
        
        store_display_name(display_name());
        is_loading.set(true);
        set_status("Creating room...", false);
        
        spawn(async move {
            match api::create_meeting(display_name()).await {
                Ok(response) => {
                    set_meeting_config(MeetingConfig {
                        room_id: response.room_id.clone(),
                        ticket: response.host_ticket,
                        display_name: display_name(),
                        role: ParticipantRole::Host,
                    });
                    navigator.push(Route::MeetingView { room: response.room_id });
                }
                Err(e) => set_status(&e, true),
            }
            is_loading.set(false);
        });
    };

    let join_meeting = move |_| {
        // ... similar pattern
    };

    rsx! {
        header { class: "topbar",
            div { class: "brand",
                span { class: "brand-mark", aria_hidden: "true" }
                "Garay"
            }
            span { class: "eyebrow", "Small rooms, together" }
        }
        main {
            section { class: "entry animate-arrive", aria_labelledby: "entryTitle",
                p { class: "eyebrow", "A quiet place to meet" }
                h1 { id: "entryTitle", "Join the conversation" }
                p { class: "entry-copy", "Start a room or enter with an invite from your host." }
                
                form { class: "form-grid", onsubmit: move |_| join_meeting(()),
                    label { r#for: "displayName", "Your name"
                        input {
                            id: "displayName",
                            value: display_name(),
                            oninput: move |e| display_name.set(e.value()),
                            maxlength: 64,
                            autocomplete: "name",
                            placeholder: "Alex Morgan",
                            required: true,
                        }
                    }
                    label { r#for: "roomInput", "Room code or invite link"
                        input {
                            id: "roomInput",
                            value: room_input(),
                            oninput: move |e| room_input.set(e.value()),
                            autocomplete: "url",
                            placeholder: "Paste an invite link or room code",
                        }
                    }
                    div { class: "actions",
                        button {
                            class: "button",
                            disabled: is_loading(),
                            onclick: create_meeting,
                            "Create room"
                        }
                        button {
                            class: "button secondary",
                            r#type: "submit",
                            disabled: is_loading(),
                            "Join room"
                        }
                    }
                }
                p { id: "entryStatus", class: "notice", role: "status", aria_live: "polite", data_error: is_error(),
                    "{status()}"
                }
            }
        }
    }
}
```

### 5.2 MeetingView (`src/ui/components/meeting_view.rs`)

```rust
use dioxus::prelude::*;
use dioxus_router::prelude::*;
use garay_shared::*;
use crate::{hooks::*, state::*, components::*, utils::*};

#[component]
fn MeetingView(room: String) -> Element {
    let navigator = use_navigator();
    let meeting_config = use_context::<Signal<MeetingConfig>>();
    let signaling = use_context::<SignalingState>();
    let media = use_context::<MediaState>();
    let devices = use_context::<DevicesState>();
    let meeting = use_context::<MeetingState>();

    let ws = use_websocket();
    let webrtc = use_webrtc();
    let media_devices = use_media_devices();
    let speaker = use_speaker_detection();
    let reconnect = use_reconnect();

    // Initialize on mount
    use_effect(move || {
        if !init_meeting_config(room.clone()) {
            navigator.replace(Route::EntryView {});
            return;
        }
        setup_signal_handlers();
        setup_webrtc_handlers();
        spawn(async move {
            await enumerate_devices();
            connect_websocket().await;
        });
    });

    rsx! {
        div { class: "meeting",
            header { class: "meeting-head",
                div { class: "meeting-title",
                    h1 { id: "meetingTitle", "{meeting_config().display_name}'s meeting" }
                    span { id: "roomCode", class: "room-code", "{meeting_config().room_id}" }
                }
                button {
                    id: "copyInvite",
                    class: "button secondary has-tooltip",
                    onclick: copy_invite,
                    data_tooltip: "Copy invite",
                    "Copy invite"
                }
            }
            div { class: "workspace",
                section { class: "stage", aria_label: "Participant videos",
                    VideoGrid {
                        local_stream: media.local_stream(),
                        remote_streams: media.remote_streams(),
                        participants: signaling.connected_participants(),
                        current_peer_id: meeting_config().peer_id,
                        pinned_peer_id: meeting.pinned_peer_id(),
                        active_speaker_id: speaker.active_speaker_id(),
                        layout: meeting.layout(),
                        screen_share_active: media.screen_share_active(),
                        on_pin: handle_pin,
                    }
                }
                aside { class: "roster", aria_labelledby: "rosterTitle",
                    RosterSidebar {
                        participants: signaling.connected_participants(),
                        current_peer_id: meeting_config().peer_id,
                        chat_messages: meeting.chat_messages(),
                        is_chat_open: meeting.is_chat_open(),
                        unread_count: meeting.unread_chat_count(),
                        has_scrolled_up: meeting.has_scrolled_up(),
                        on_toggle_chat: move |_| meeting.toggle_chat(),
                        on_send_chat: send_chat_message,
                        on_scroll: move |_| meeting.set_has_scrolled_up(true),
                        on_mark_read: move |_| meeting.mark_chat_read(),
                    }
                }
            }
            ControlBar {
                audio_enabled: media.audio_enabled(),
                video_enabled: media.video_enabled(),
                screen_share_active: media.screen_share_active(),
                layout: meeting.layout(),
                audio_devices: devices.audio_devices(),
                video_devices: devices.video_devices(),
                selected_audio_device: media.microphone_device_id(),
                selected_video_device: media.camera_device_id(),
                on_toggle_audio: toggle_audio,
                on_toggle_video: toggle_video,
                on_toggle_screen_share: toggle_screen_share,
                on_switch_microphone: switch_microphone,
                on_switch_camera: switch_camera,
                on_change_layout: handle_layout_change,
                on_leave: leave_meeting,
            }
            p { id: "meetingStatus", class: "notice", role: "status", aria_live: "polite", data_error: meeting.is_error(),
                "{meeting.status()}"
            }
        }
    }
}
```

---

## 6. Hooks Implementation

### 6.1 `use_websocket` (`src/ui/hooks/use_websocket.rs`)

```rust
use dioxus::prelude::*;
use futures::channel::mpsc;
use futures::{SinkExt, StreamExt};
use garay_shared::*;
use wasm_bindgen::prelude::*;
use web_sys::{WebSocket, MessageEvent, CloseEvent, BinaryType};
use crate::utils::api;

pub fn use_websocket() -> WebSocketHandle {
    let ws = use_signal(|| None::<WebSocket>);
    let status = use_signal(|| WsStatus::Closed);
    let message_handlers = use_signal(|| Vec::<Callback<SignalMessage>>::new());
    let (tx, mut rx) = mpsc::unbounded::<String>();

    let connect = move |url: String| {
        let ws_clone = ws.clone();
        let status_clone = status.clone();
        let handlers_clone = message_handlers.clone();
        
        spawn(async move {
            status_clone.set(WsStatus::Connecting);
            
            match WebSocket::new(&url) {
                Ok(socket) => {
                    socket.set_binary_type(BinaryType::ArrayBuffer);
                    
                    let onopen = Closure::wrap(Box::new(move |_| {
                        status_clone.set(WsStatus::Open);
                    }) as Box<dyn FnMut(JsValue)>);
                    socket.set_onopen(Some(onopen.as_ref().unchecked_ref()));
                    onopen.forget();

                    let onmessage = Closure::wrap(Box::new(move |e: MessageEvent| {
                        if let Ok(text) = e.data().dyn_into::<js_sys::JsString>() {
                            let msg_str = text.into();
                            if let Ok(signal) = serde_json::from_str::<SignalMessage>(&msg_str) {
                                for handler in handlers_clone.read().iter() {
                                    handler.call(signal.clone());
                                }
                            }
                        }
                    }) as Box<dyn FnMut(MessageEvent)>);
                    socket.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
                    onmessage.forget();

                    let onclose = Closure::wrap(Box::new(move |_: CloseEvent| {
                        status_clone.set(WsStatus::Closed);
                    }) as Box<dyn FnMut(CloseEvent)>);
                    socket.set_onclose(Some(onclose.as_ref().unchecked_ref()));
                    onclose.forget();

                    ws_clone.set(Some(socket));
                }
                Err(e) => {
                    log::error!("WebSocket connection failed: {:?}", e);
                    status_clone.set(WsStatus::Error);
                }
            }
        });
    };

    let send = move |msg: SignalMessage| {
        if let Some(socket) = ws.read().as_ref() {
            if let Ok(json) = serde_json::to_string(&msg) {
                let _ = socket.send_with_str(&json);
            }
        }
    };

    let on_message = move |handler: Callback<SignalMessage>| {
        message_handlers.write().push(handler);
    };

    WebSocketHandle { connect, send, on_message, status }
}

#[derive(Clone, Copy, PartialEq)]
pub enum WsStatus { Connecting, Open, Closed, Error }

pub struct WebSocketHandle {
    pub connect: Callback<String>,
    pub send: Callback<SignalMessage>,
    pub on_message: Callback<Callback<SignalMessage>>,
    pub status: Signal<WsStatus>,
}
```

### 6.2 `use_webrtc` (`src/ui/hooks/use_webrtc.rs`)

```rust
use dioxus::prelude::*;
use garay_shared::*;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    RTCPeerConnection, RTCSessionDescription, RTCIceCandidateInit,
    RTCConfiguration, RTCIceServer, MediaStream, MediaStreamTrack,
    RTCTrackEvent, RTCPeerConnectionIceEvent, RTCSessionDescriptionInit,
    RTCSignalingState,
};
use crate::hooks::use_websocket::WebSocketHandle;

pub fn use_webrtc() -> WebRtcHandle {
    let pc = use_signal(|| None::<RTCPeerConnection>);
    let local_stream = use_signal(|| None::<MediaStream>);
    let remote_streams = use_signal(|| std::collections::HashMap::<String, MediaStream>::new());
    let connection_state = use_signal(|| RTCSignalingState::New);
    let ws = use_context::<WebSocketHandle>();

    let create_peer_connection = move |ice_servers: Vec<IceServer>, stream: MediaStream| {
        let config = RTCConfiguration::new();
        let ice_servers_js: Vec<RTCIceServer> = ice_servers.into_iter().map(|s| {
            let server = RTCIceServer::new(&s.urls.into_iter().collect::<js_sys::Array>());
            if let Some(user) = s.username { server.set_username(&user); }
            if let Some(cred) = s.credential { server.set_credential(&cred); }
            server
        }).collect();
        config.set_ice_servers(&ice_servers_js.into_iter().collect::<js_sys::Array>());

        let pc_new = RTCPeerConnection::new_with_configuration(&config).unwrap();
        
        // Add local tracks
        for track in stream.get_tracks().iter() {
            let _ = pc_new.add_track_with_stream(&track.dyn_into::<MediaStreamTrack>().unwrap(), &stream);
        }

        // ontrack handler
        let remote_streams_clone = remote_streams.clone();
        let ontrack = Closure::wrap(Box::new(move |e: RTCTrackEvent| {
            let streams = e.streams();
            if streams.length() > 0 {
                let stream = streams.get(0).dyn_into::<MediaStream>().unwrap();
                // Peer ID would come from signaling message context
                // For now, store with a placeholder - will be updated on welcome
                remote_streams_clone.write().insert("remote".to_string(), stream);
            }
        }) as Box<dyn FnMut(RTCTrackEvent)>);
        pc_new.set_ontrack(Some(ontrack.as_ref().unchecked_ref()));
        ontrack.forget();

        // onicecandidate handler
        let ws_clone = ws.clone();
        let onicecandidate = Closure::wrap(Box::new(move |e: RTCPeerConnectionIceEvent| {
            if let Some(candidate) = e.candidate() {
                let init = candidate.to_json().unwrap();
                let candidate_msg = SignalMessage {
                    kind: SignalKind::Candidate,
                    room: String::new(), // filled by signaling
                    peer_id: String::new(),
                    from: String::new(),
                    to: String::new(),
                    display_name: String::new(),
                    role: ParticipantRole::Guest,
                    muted: false,
                    camera_on: false,
                    screen_share: false,
                    sdp: String::new(),
                    candidate: Some(CandidateMessage {
                        candidate: init.get("candidate").and_then(|v| v.as_string()).unwrap_or_default(),
                        sdp_mid: init.get("sdpMid").and_then(|v| v.as_string()),
                        sdp_mline_index: init.get("sdpMLineIndex").and_then(|v| v.as_f64()).map(|v| v as u16),
                    }),
                    participants: vec![],
                    chat_message: String::new(),
                    chat_timestamp: 0,
                    chat_sender: String::new(),
                    chat_sender_role: String::new(),
                };
                ws_clone.send.call(candidate_msg);
            }
        }) as Box<dyn FnMut(RTCPeerConnectionIceEvent)>);
        pc_new.set_onicecandidate(Some(onicecandidate.as_ref().unchecked_ref()));
        onicecandidate.forget();

        // connection state change
        let state_clone = connection_state.clone();
        let onstatechange = Closure::wrap(Box::new(move || {
            state_clone.set(pc_new.signaling_state());
        }) as Box<dyn FnMut()>);
        pc_new.set_onconnectionstatechange(Some(onstatechange.as_ref().unchecked_ref()));
        onstatechange.forget();

        pc.set(Some(pc_new));
        local_stream.set(Some(stream));
    };

    let create_offer = move || {
        let pc = pc.read().clone();
        spawn(async move {
            if let Some(pc) = pc {
                let offer = JsFuture::from(pc.create_offer()).await.unwrap();
                let desc = RTCSessionDescription::from(offer);
                JsFuture::from(pc.set_local_description(&desc)).await.unwrap();
                
                let sdp = desc.sdp().unwrap_or_default();
                SignalMessage {
                    kind: SignalKind::Offer,
                    room: String::new(),
                    peer_id: String::new(),
                    from: String::new(),
                    to: String::new(),
                    display_name: String::new(),
                    role: ParticipantRole::Guest,
                    muted: false,
                    camera_on: false,
                    screen_share: false,
                    sdp,
                    candidate: None,
                    participants: vec![],
                    chat_message: String::new(),
                    chat_timestamp: 0,
                    chat_sender: String::new(),
                    chat_sender_role: String::new(),
                }
            } else { SignalMessage::default() }
        })
    };

    // ... create_answer, set_local_description, set_remote_description, add_ice_candidate, close

    WebRtcHandle { 
        pc, 
        local_stream, 
        remote_streams, 
        connection_state,
        create_peer_connection,
        create_offer,
        // ...
    }
}
```

---

## 7. State Management

### 7.1 Context Providers (`src/ui/state/mod.rs`)

```rust
use dioxus::prelude::*;
use garay_shared::*;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct MeetingConfig {
    pub room_id: String,
    pub ticket: String,
    pub display_name: String,
    pub role: ParticipantRole,
    pub peer_id: String,
}

impl MeetingConfig {
    pub fn new() -> Self { Self::default() }
}

#[derive(Clone)]
pub struct SignalingState {
    pub peer_id: Signal<String>,
    pub role: Signal<ParticipantRole>,
    pub room_id: Signal<String>,
    pub display_name: Signal<String>,
    pub participants: Signal<HashMap<String, ParticipantState>>,
    pub handlers: Signal<Vec<Callback<SignalMessage>>>,
}

impl SignalingState {
    pub fn connected_participants(&self) -> Vec<ParticipantState> {
        self.participants.read().values()
            .filter(|p| p.connected)
            .cloned()
            .collect()
    }
}

#[derive(Clone)]
pub struct MediaState {
    pub local_stream: Signal<Option<MediaStream>>,
    pub remote_streams: Signal<HashMap<String, MediaStream>>,
    pub audio_enabled: Signal<bool>,
    pub video_enabled: Signal<bool>,
    pub screen_share_active: Signal<bool>,
    pub microphone_device_id: Signal<String>,
    pub camera_device_id: Signal<String>,
    pub audio_devices: Signal<Vec<MediaDeviceInfo>>,
    pub video_devices: Signal<Vec<MediaDeviceInfo>>,
}

#[derive(Clone)]
pub struct MeetingState {
    pub chat_messages: Signal<Vec<ChatMessage>>,
    pub is_chat_open: Signal<bool>,
    pub unread_chat_count: Signal<usize>,
    pub has_scrolled_up: Signal<bool>,
    pub layout: Signal<Layout>,
    pub pinned_peer_id: Signal<Option<String>>,
    pub status: Signal<String>,
    pub is_error: Signal<bool>,
    pub is_leaving: Signal<bool>,
    pub is_reconnecting: Signal<bool>,
    pub reconnect_attempts: Signal<u32>,
    pub peer_rebuild_in_progress: Signal<bool>,
}

#[derive(Clone, PartialEq)]
pub enum Layout { Grid, Speaker }

#[derive(Clone)]
pub struct DevicesState {
    pub audio_devices: Signal<Vec<MediaDeviceInfo>>,
    pub video_devices: Signal<Vec<MediaDeviceInfo>>,
    pub selected_audio: Signal<String>,
    pub selected_video: Signal<String>,
}

#[derive(Clone, Debug)]
pub struct MediaDeviceInfo {
    pub device_id: String,
    pub label: String,
    pub kind: MediaDeviceKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MediaDeviceKind { AudioInput, VideoInput, AudioOutput }

// Provider component
#[component]
pub fn StateProvider(children: Element) -> Element {
    let meeting_config = use_signal(MeetingConfig::new);
    let signaling = use_signal(SignalingState::default);
    let media = use_signal(MediaState::default);
    let meeting = use_signal(MeetingState::default);
    let devices = use_signal(DevicesState::default);

    use_context_provider(|| meeting_config);
    use_context_provider(|| signaling);
    use_context_provider(|| media);
    use_context_provider(|| meeting);
    use_context_provider(|| devices);

    children
}
```

---

## 8. Build Configuration

### 8.1 Dioxus.toml

```toml
[application]
name = "garay"
out_dir = "target/dioxus/garay"

[build]
target = "wasm32-unknown-unknown"
profile = "release"

[bundle]
format = "wasm"
split = false

[assets]
dir = "assets"
include = ["**/*"]

[dev]
port = 3000
hot_reload = true
```

### 8.2 Cargo.toml additions for WASM

```toml
# In Cargo.toml, add:
[target.wasm32-unknown-unknown]
rustflags = [
    "-C", "target-feature=+bulk-memory",
    "-C", "link-arg=--max-memory=67108864",
]

[workspace]
members = ["."]
resolver = "2"
```

---

## 9. CSS Migration Strategy

### 9.1 Global Styles (`src/ui/assets/main.css`)

```css
/* Import CSS custom properties from Vue variables.css */
@import './variables.css';

/* Base styles */
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; height: 100%; font-family: var(--font-family); }
body { background: var(--bg-primary); color: var(--text-primary); }

/* Layout utilities */
.flex { display: flex; }
.flex-col { flex-direction: column; }
.items-center { align-items: center; }
.justify-between { justify-content: space-between; }
.gap-2 { gap: var(--space-2); }
.gap-4 { gap: var(--space-4); }

/* Components */
/* ... port from frontend/src/styles/components.css ... */
```

---

## 10. Testing Strategy

### 10.1 Unit Tests (`tests/ui_integration.rs`)

```rust
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::*;

#[wasm_bindgen_test]
async fn test_entry_view_renders() {
    // Test Dioxus component rendering
}

#[wasm_bindgen_test]
async fn test_signal_serialization() {
    let msg = SignalMessage { /* ... */ };
    let json = serde_json::to_string(&msg).unwrap();
    let parsed: SignalMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(msg.kind, parsed.kind);
}
```

### 10.2 E2E Tests (Playwright)

```typescript
// tests/e2e/meeting.spec.ts
import { test, expect } from '@playwright/test';

test('create room and join', async ({ page, context }) => {
  await page.goto('http://localhost:3000');
  await page.fill('#displayName', 'Alice');
  await page.click('#createMeeting');
  await expect(page).toHaveURL(/\/meeting\//);
  
  const page2 = await context.newPage();
  await page2.goto(page.url());
  await page2.fill('#displayName', 'Bob');
  await page2.click('#joinMeeting');
  
  // Verify video elements appear
  await expect(page.locator('video')).toHaveCount(2);
});
```

---

## 11. Deployment

### 11.1 Build Script

```bash
#!/bin/bash
# build.sh

# 1. Build WASM
cargo build --release --target wasm32-unknown-unknown

# 2. Build server (includes embedded WASM)
cargo build --release

# 3. Run
./target/release/garay
```

### 11.2 Dockerfile

```dockerfile
FROM rust:1.82 as builder
WORKDIR /app
COPY . .
RUN rustup target add wasm32-unknown-unknown
RUN cargo build --release --target wasm32-unknown-unknown
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/garay /usr/local/bin/garay
COPY --from=builder /app/config.toml /etc/garay/config.toml
EXPOSE 3000
CMD ["garay"]
```

---

## 12. Migration Checklist

- [ ] Add Dioxus dependencies to Cargo.toml
- [ ] Create `src/shared/types.rs` with all signaling types
- [ ] Update `src/signaling.rs` to use shared types
- [ ] Create `src/ui/` directory structure
- [ ] Implement `src/ui/main.rs` (WASM entry)
- [ ] Implement `src/ui/app.rs` (router + app)
- [ ] Port EntryView component
- [ ] Port MeetingView component
- [ ] Port VideoGrid, VideoTile components
- [ ] Port ControlBar component
- [ ] Port RosterSidebar + ChatPanel components
- [ ] Implement use_websocket hook
- [ ] Implement use_webrtc hook
- [ ] Implement use_media_devices hook
- [ ] Implement use_speaker_detection hook
- [ ] Implement use_reconnect hook
- [ ] Create state management (context providers)
- [ ] Update src/main.rs to serve WASM assets
- [ ] Migrate CSS to assets/main.css
- [ ] Copy favicon/icon assets to Dioxus public folder
- [ ] Add Dioxus.toml configuration
- [ ] Test WASM build: `cargo build --target wasm32-unknown-unknown`
- [ ] Test full stack: `cargo run --release`
- [ ] Run E2E tests
- [ ] Remove `frontend/` directory
- [ ] Update README with new build instructions