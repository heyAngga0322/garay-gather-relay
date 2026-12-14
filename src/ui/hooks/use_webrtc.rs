//! WebRTC Hook - Manages RTCPeerConnection for WebRTC communication

use dioxus::prelude::*;
use js_sys::{Array, Object, Promise, Reflect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    MediaStream, MediaStreamTrack, RtcConfiguration, RtcIceCandidate, RtcIceCandidateInit,
    RtcIceServer, RtcPeerConnection, RtcPeerConnectionState, RtcRtpSender, RtcSessionDescription,
};

use crate::shared::types::{CandidateMessage, SignalMessage};
use crate::ui::hooks::use_websocket::WebSocketHandle;
use crate::ui::state::meeting::MeetingState;

/// WebRTC peer connection state
#[derive(Debug)]
pub struct PeerConnectionState {
    pub peer_id: String,
    pub pc: Rc<RefCell<Option<RtcPeerConnection>>>,
    pub remote_stream: Option<MediaStream>,
    pub connection_state: String,
}

impl Clone for PeerConnectionState {
    fn clone(&self) -> Self {
        Self {
            peer_id: self.peer_id.clone(),
            pc: self.pc.clone(),
            remote_stream: self.remote_stream.clone(),
            connection_state: self.connection_state.clone(),
        }
    }
}

/// Hook for managing WebRTC peer connections
pub fn use_webrtc() -> WebRtcHandle {
    let meeting_state = use_context::<MeetingState>();
    let ws_handle = use_context::<WebSocketHandle>();

    // Store peer connections: peer_id -> PeerConnectionState
    let peer_connections = use_signal(HashMap::<String, PeerConnectionState>::new);

    // ICE configuration (STUN/TURN servers)
    let ice_config = use_signal(Vec::<RtcIceServer>::new);

    WebRtcHandle {
        meeting_state,
        peer_connections,
        ice_config,
        ws_handle,
    }
}

#[derive(Clone)]
pub struct WebRtcHandle {
    meeting_state: MeetingState,
    peer_connections: Signal<HashMap<String, PeerConnectionState>>,
    ice_config: Signal<Vec<RtcIceServer>>,
    ws_handle: WebSocketHandle,
}

impl WebRtcHandle {
    pub fn init(&self) {
        let mut meeting_state = self.meeting_state.clone();
        let mut peer_connections = self.peer_connections.clone();
        let mut ice_config = self.ice_config.clone();
        let ws_handle = self.ws_handle.clone();

        spawn_local(async move {
            // Fetch ICE configuration from server
            if let Ok(config) = fetch_ice_config().await {
                let servers = parse_ice_servers(&config);
                ice_config.set(servers);
            }

            // Set up signal handler
            setup_signal_handler(meeting_state, peer_connections, ice_config, ws_handle).await;
        });
    }

    pub fn create_peer_connection(&self, peer_id: String) {
        let mut meeting_state = self.meeting_state.clone();
        let mut peer_connections = self.peer_connections.clone();
        let ice_config = self.ice_config.clone();
        let ws_handle = self.ws_handle.clone();

        spawn_local(async move {
            if peer_connections.read().contains_key(&peer_id) {
                return;
            }

            let pc = create_peer_connection_internal(&peer_id, &ice_config.read()).await;
            if let Ok(pc) = pc {
                let pc_rc = Rc::new(RefCell::new(Some(pc)));

                // Set up event handlers
                setup_peer_connection_handlers(
                    &peer_id,
                    pc_rc.clone(),
                    &meeting_state,
                    &peer_connections,
                    &ws_handle,
                )
                .await;

                peer_connections.write().insert(
                    peer_id.clone(),
                    PeerConnectionState {
                        peer_id: peer_id.clone(),
                        pc: pc_rc,
                        remote_stream: None,
                        connection_state: "new".to_string(),
                    },
                );

                // Create offer if we're the initiator (lower peer ID)
                let my_peer_id = meeting_state.peer_id.read().clone();
                if my_peer_id < peer_id {
                    create_offer(&peer_id, &peer_connections, &ws_handle, &meeting_state).await;
                }
            }
        });
    }

    pub fn toggle_mute(&self) {
        let meeting_state = self.meeting_state.clone();
        let peer_connections = self.peer_connections.clone();
        let ws_handle = self.ws_handle.clone();

        spawn_local(async move {
            let mut meeting_state = meeting_state;
            let new_muted = !meeting_state.is_muted.read().clone();
            meeting_state.is_muted.set(new_muted);

            // Update local audio tracks
            if let Some(stream) = &meeting_state.local_stream.read().clone() {
                let tracks = stream.get_audio_tracks();
                for i in 0..tracks.length() {
                    if let Some(track) = tracks.get(i).dyn_into::<MediaStreamTrack>().ok() {
                        track.set_enabled(!new_muted);
                    }
                }
            }

            // Send state update via WebSocket
            let signal = SignalMessage {
                kind: "state".to_string(),
                room: meeting_state.room_id.read().clone(),
                peer_id: meeting_state.peer_id.read().clone(),
                from: meeting_state.peer_id.read().clone(),
                to: "".to_string(),
                display_name: "".to_string(),
                role: meeting_state.role.read().clone(),
                muted: new_muted,
                camera_on: meeting_state.camera_on.read().clone(),
                screen_share: meeting_state.screen_sharing.read().clone(),
                sdp: "".to_string(),
                candidate: None,
                participants: vec![],
                chat_message: "".to_string(),
                chat_timestamp: 0,
                chat_sender: "".to_string(),
                chat_sender_role: "".to_string(),
            };
            ws_handle.send(signal);
        });
    }

    pub fn toggle_camera(&self) {
        let meeting_state = self.meeting_state.clone();
        let ws_handle = self.ws_handle.clone();

        spawn_local(async move {
            let mut meeting_state = meeting_state;
            let new_camera_on = !meeting_state.camera_on.read().clone();
            meeting_state.camera_on.set(new_camera_on);

            // Update local video tracks
            if let Some(stream) = &meeting_state.local_stream.read().clone() {
                let tracks = stream.get_video_tracks();
                for i in 0..tracks.length() {
                    if let Some(track) = tracks.get(i).dyn_into::<MediaStreamTrack>().ok() {
                        track.set_enabled(new_camera_on);
                    }
                }
            }

            // Send state update
            let signal = SignalMessage {
                kind: "state".to_string(),
                room: meeting_state.room_id.read().clone(),
                peer_id: meeting_state.peer_id.read().clone(),
                from: meeting_state.peer_id.read().clone(),
                to: "".to_string(),
                display_name: "".to_string(),
                role: meeting_state.role.read().clone(),
                muted: meeting_state.is_muted.read().clone(),
                camera_on: new_camera_on,
                screen_share: meeting_state.screen_sharing.read().clone(),
                sdp: "".to_string(),
                candidate: None,
                participants: vec![],
                chat_message: "".to_string(),
                chat_timestamp: 0,
                chat_sender: "".to_string(),
                chat_sender_role: "".to_string(),
            };
            ws_handle.send(signal);
        });
    }

    pub fn toggle_screen_share(&self) {
        let meeting_state = self.meeting_state.clone();
        let peer_connections = self.peer_connections.clone();
        let ws_handle = self.ws_handle.clone();

        spawn_local(async move {
            let mut meeting_state = meeting_state;
            let new_screen_share = !meeting_state.screen_sharing.read().clone();
            meeting_state.screen_sharing.set(new_screen_share);

            if new_screen_share {
                start_screen_share(meeting_state, peer_connections, ws_handle).await;
            } else {
                stop_screen_share(meeting_state, peer_connections, ws_handle).await;
            }
        });
    }

    pub fn leave(&self) {
        let meeting_state = self.meeting_state.clone();
        let mut peer_connections = self.peer_connections.clone();
        let ws_handle = self.ws_handle.clone();

        spawn_local(async move {
            // Close all peer connections
            for (_, pc_state) in peer_connections.read().iter() {
                if let Some(pc) = pc_state.pc.borrow_mut().take() {
                    let _ = pc.close();
                }
            }
            peer_connections.write().clear();

            // Stop local stream
            if let Some(stream) = meeting_state.local_stream.read().clone() {
                let tracks = stream.get_tracks();
                for i in 0..tracks.length() {
                    if let Some(track) = tracks.get(i).dyn_into::<MediaStreamTrack>().ok() {
                        track.stop();
                    }
                }
            }

            // Disconnect WebSocket
            ws_handle.disconnect();
        });
    }

    /// Process pending signals from the WebSocket (offer, answer, candidate)
    pub fn process_pending_signal(&self) {
        let mut meeting_state = self.meeting_state.clone();
        let peer_connections = self.peer_connections.clone();
        let ws_handle = self.ws_handle.clone();

        // Take the pending signal
        let signal = meeting_state.pending_signal.read().clone();
        if signal.is_none() {
            return;
        }
        meeting_state.pending_signal.set(None);

        if let Some(signal) = signal {
            let kind = signal.kind.as_str();
            let peer_id = signal.from.clone();

            match kind {
                "offer" => {
                    if !signal.sdp.is_empty() {
                        let pc = peer_connections.clone();
                        let ms = meeting_state.clone();
                        let ws = ws_handle.clone();
                        spawn_local(async move {
                            handle_offer(&peer_id, &signal.sdp, &pc, &ms, &ws).await;
                        });
                    }
                }
                "answer" => {
                    if !signal.sdp.is_empty() {
                        let pc = peer_connections.clone();
                        spawn_local(async move {
                            handle_answer(&peer_id, &signal.sdp, &pc).await;
                        });
                    }
                }
                "candidate" => {
                    if let Some(candidate) = signal.candidate {
                        let pc = peer_connections.clone();
                        spawn_local(async move {
                            handle_candidate(&peer_id, &candidate, &pc).await;
                        });
                    }
                }
                _ => {}
            }
        }
    }

    pub fn peer_connections(&self) -> Signal<HashMap<String, PeerConnectionState>> {
        self.peer_connections.clone()
    }

    pub fn is_muted(&self) -> bool {
        self.meeting_state.is_muted.read().clone()
    }

    pub fn camera_on(&self) -> bool {
        self.meeting_state.camera_on.read().clone()
    }

    pub fn screen_sharing(&self) -> bool {
        self.meeting_state.screen_sharing.read().clone()
    }
}

async fn fetch_ice_config() -> Result<serde_json::Value, String> {
    let window = web_sys::window().unwrap();
    let location = window.location();
    let origin = location.origin().unwrap();
    let url = format!("{}/api/ice-config", origin);

    let response = gloo_net::http::Request::get(&url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch ICE config: {:?}", e))?;

    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse ICE config: {:?}", e))?;

    Ok(json)
}

fn parse_ice_servers(config: &serde_json::Value) -> Vec<RtcIceServer> {
    let mut servers = Vec::new();

    if let Some(ice_servers) = config.get("iceServers").and_then(|v| v.as_array()) {
        for server in ice_servers {
            let mut ice_server = RtcIceServer::new();

            if let Some(urls) = server.get("urls").and_then(|v| v.as_array()) {
                let urls_array = Array::new();
                for url in urls {
                    if let Some(url_str) = url.as_str() {
                        urls_array.push(&JsValue::from_str(url_str));
                    }
                }
                ice_server.set_urls(&urls_array);
            } else if let Some(url) = server.get("urls").and_then(|v| v.as_str()) {
                let urls_array = Array::new();
                urls_array.push(&JsValue::from_str(url));
                ice_server.set_urls(&urls_array);
            }

            if let Some(username) = server.get("username").and_then(|v| v.as_str()) {
                ice_server.set_username(username);
            }

            if let Some(credential) = server.get("credential").and_then(|v| v.as_str()) {
                ice_server.set_credential(credential);
            }

            servers.push(ice_server);
        }
    }

    // Default STUN server if none configured
    if servers.is_empty() {
        let mut ice_server = RtcIceServer::new();
        let urls_array = Array::new();
        urls_array.push(&JsValue::from_str("stun:stun.l.google.com:19302"));
        ice_server.set_urls(&urls_array);
        servers.push(ice_server);
    }

    servers
}

async fn create_peer_connection_internal(
    peer_id: &str,
    ice_servers: &[RtcIceServer],
) -> Result<RtcPeerConnection, String> {
    let mut config = RtcConfiguration::new();
    let servers_array = Array::new();
    for server in ice_servers {
        servers_array.push(server);
    }
    config.set_ice_servers(&servers_array);

    RtcPeerConnection::new_with_configuration(&config)
        .map_err(|e| format!("Failed to create peer connection: {:?}", e))
}

async fn setup_peer_connection_handlers(
    peer_id: &str,
    pc_rc: Rc<RefCell<Option<RtcPeerConnection>>>,
    meeting_state: &MeetingState,
    peer_connections: &Signal<HashMap<String, PeerConnectionState>>,
    ws_handle: &WebSocketHandle,
) {
    let peer_id = peer_id.to_string();
    let peer_id_for_ice = peer_id.clone();
    let peer_id_for_ontrack = peer_id.clone();
    let peer_id_for_state = peer_id.clone();
    let meeting_state = meeting_state.clone();
    let peer_connections = peer_connections.clone();
    let ws_handle = ws_handle.clone();
    let pc_rc_clone = pc_rc.clone();

    // onicecandidate handler
    let onicecandidate = Closure::wrap(Box::new(move |event: web_sys::RtcPeerConnectionIceEvent| {
        if let Some(candidate) = event.candidate() {
            let candidate_msg = CandidateMessage {
                candidate: candidate.candidate(),
                sdp_mid: candidate.sdp_mid(),
                sdp_mline_index: candidate.sdp_m_line_index(),
            };

            let signal = SignalMessage {
                kind: "candidate".to_string(),
                room: meeting_state.room_id.read().clone(),
                peer_id: meeting_state.peer_id.read().clone(),
                from: meeting_state.peer_id.read().clone(),
                to: peer_id_for_ice.clone(),
                display_name: "".to_string(),
                role: "".to_string(),
                muted: false,
                camera_on: false,
                screen_share: false,
                sdp: "".to_string(),
                candidate: Some(candidate_msg),
                participants: vec![],
                chat_message: "".to_string(),
                chat_timestamp: 0,
                chat_sender: "".to_string(),
                chat_sender_role: "".to_string(),
            };

            ws_handle.send(signal);
        }
    }) as Box<dyn FnMut(_)>);

    if let Some(pc) = pc_rc.borrow().as_ref() {
        pc.set_onicecandidate(Some(onicecandidate.as_ref().unchecked_ref()));
    }
    onicecandidate.forget();

    // ontrack handler
    let mut meeting_state_clone = meeting_state.clone();
    let mut peer_connections_clone = peer_connections.clone();

    let ontrack = Closure::wrap(Box::new(move |event: web_sys::RtcTrackEvent| {
        let streams = event.streams();
        if streams.length() > 0 {
            let stream = streams.get(0);
            let media_stream = stream.dyn_into::<MediaStream>().unwrap();

            // Update peer connection state with remote stream
            if let Some(mut pc_state) = peer_connections_clone.write().get_mut(&peer_id_for_ontrack)
            {
                pc_state.remote_stream = Some(media_stream.clone());
            }

            // Update meeting state remote streams
            meeting_state_clone
                .remote_streams
                .write()
                .insert(peer_id_for_ontrack.clone(), media_stream);
        }
    }) as Box<dyn FnMut(_)>);

    if let Some(pc) = pc_rc.borrow().as_ref() {
        pc.set_ontrack(Some(ontrack.as_ref().unchecked_ref()));
    }
    ontrack.forget();

    // onconnectionstatechange handler
    let mut peer_connections_clone = peer_connections.clone();
    let pc_rc_clone2 = pc_rc_clone.clone();

    let onconnectionstatechange = Closure::wrap(Box::new(move || {
        if let Some(pc) = pc_rc_clone2.borrow().as_ref() {
            let state = pc.connection_state();
            let state_str = format!("{:?}", state);
            if let Some(mut pc_state) = peer_connections_clone.write().get_mut(&peer_id_for_state) {
                pc_state.connection_state = state_str.clone();
            }

            // If connected, update remote streams
            if state == web_sys::RtcPeerConnectionState::Connected {
                tracing::info!("Peer {} connected", peer_id_for_state);
            } else if state == web_sys::RtcPeerConnectionState::Failed
                || state == web_sys::RtcPeerConnectionState::Disconnected
                || state == web_sys::RtcPeerConnectionState::Closed
            {
                tracing::warn!("Peer {} connection state: {:?}", peer_id_for_state, state);
            }
        }
    }) as Box<dyn FnMut()>);

    if let Some(pc) = pc_rc_clone.borrow().as_ref() {
        pc.set_onconnectionstatechange(Some(onconnectionstatechange.as_ref().unchecked_ref()));
    }
    onconnectionstatechange.forget();
}

async fn setup_signal_handler(
    meeting_state: MeetingState,
    peer_connections: Signal<HashMap<String, PeerConnectionState>>,
    ice_config: Signal<Vec<RtcIceServer>>,
    ws_handle: WebSocketHandle,
) {
    // This would be called when we receive signals from the WebSocket
    // The actual handling is done in use_websocket's handle_message
    // which sets meeting_state.pending_signal
}

async fn create_offer(
    peer_id: &str,
    peer_connections: &Signal<HashMap<String, PeerConnectionState>>,
    ws_handle: &WebSocketHandle,
    meeting_state: &MeetingState,
) {
    if let Some(pc_state) = peer_connections.read().get(peer_id) {
        if let Some(pc) = pc_state.pc.borrow().as_ref() {
            // Add local tracks to peer connection
            if let Some(local_stream) = &meeting_state.local_stream.read().clone() {
                let tracks = local_stream.get_tracks();
                for i in 0..tracks.length() {
                    if let Ok(track) = tracks.get(i).dyn_into::<MediaStreamTrack>() {
                        // add_track takes 3 args: track, stream, senders array (optional)
                        let senders = Array::new();
                        let _ = pc.add_track(&track, local_stream, &senders);
                    }
                }
            }

            // Create offer
            let offer_promise = pc.create_offer();
            let offer = JsFuture::from(offer_promise).await.unwrap();
            let offer_desc = offer.dyn_into::<RtcSessionDescription>().unwrap();

            // Set local description using Reflect since method might not be directly exposed
            let mut init = Object::new();
            Reflect::set(&init, &"type".into(), &JsValue::from_str("offer")).unwrap();
            let sdp = offer_desc.sdp();
            Reflect::set(&init, &"sdp".into(), &JsValue::from_str(&sdp)).unwrap();

            // Use Reflect to call setLocalDescription
            let set_local_desc = Reflect::get(&pc, &"setLocalDescription".into()).unwrap();
            let set_local_fn = set_local_desc.dyn_into::<js_sys::Function>().unwrap();
            let promise = set_local_fn.call1(&pc, &init).unwrap();
            let promise = promise.dyn_into::<Promise>().unwrap();
            JsFuture::from(promise).await.unwrap();

            // Send offer via WebSocket
            let sdp_str = offer_desc.sdp();
            let signal = SignalMessage {
                kind: "offer".to_string(),
                room: meeting_state.room_id.read().clone(),
                peer_id: meeting_state.peer_id.read().clone(),
                from: meeting_state.peer_id.read().clone(),
                to: peer_id.to_string(),
                display_name: "".to_string(),
                role: "".to_string(),
                muted: false,
                camera_on: false,
                screen_share: false,
                sdp: sdp_str,
                candidate: None,
                participants: vec![],
                chat_message: "".to_string(),
                chat_timestamp: 0,
                chat_sender: "".to_string(),
                chat_sender_role: "".to_string(),
            };
            ws_handle.send(signal);
        }
    }
}

async fn handle_offer(
    peer_id: &str,
    sdp: &str,
    peer_connections: &Signal<HashMap<String, PeerConnectionState>>,
    meeting_state: &MeetingState,
    ws_handle: &WebSocketHandle,
) {
    if let Some(pc_state) = peer_connections.read().get(peer_id) {
        if let Some(pc) = pc_state.pc.borrow().as_ref() {
            // Add local tracks
            if let Some(local_stream) = &meeting_state.local_stream.read().clone() {
                let tracks = local_stream.get_tracks();
                for i in 0..tracks.length() {
                    if let Ok(track) = tracks.get(i).dyn_into::<MediaStreamTrack>() {
                        let senders = Array::new();
                        let _ = pc.add_track(&track, local_stream, &senders);
                    }
                }
            }

            // Set remote description using Reflect
            let mut offer_init = Object::new();
            Reflect::set(&offer_init, &"type".into(), &JsValue::from_str("offer")).unwrap();
            Reflect::set(&offer_init, &"sdp".into(), &JsValue::from_str(sdp)).unwrap();

            let set_remote_desc = Reflect::get(&pc, &"setRemoteDescription".into()).unwrap();
            let set_remote_fn = set_remote_desc.dyn_into::<js_sys::Function>().unwrap();
            let promise = set_remote_fn.call1(&pc, &offer_init).unwrap();
            let promise = promise.dyn_into::<Promise>().unwrap();
            JsFuture::from(promise).await.unwrap();

            // Create answer
            let answer_promise = pc.create_answer();
            let answer = JsFuture::from(answer_promise).await.unwrap();
            let answer_desc = answer.dyn_into::<RtcSessionDescription>().unwrap();

            // Set local description using Reflect
            let mut answer_init = Object::new();
            Reflect::set(&answer_init, &"type".into(), &JsValue::from_str("answer")).unwrap();
            let answer_sdp = answer_desc.sdp();
            Reflect::set(&answer_init, &"sdp".into(), &JsValue::from_str(&answer_sdp)).unwrap();

            let set_local_desc = Reflect::get(&pc, &"setLocalDescription".into()).unwrap();
            let set_local_fn = set_local_desc.dyn_into::<js_sys::Function>().unwrap();
            let promise = set_local_fn.call1(&pc, &answer_init).unwrap();
            let promise = promise.dyn_into::<Promise>().unwrap();
            JsFuture::from(promise).await.unwrap();

            // Send answer via WebSocket
            let sdp_str = answer_desc.sdp();
            let signal = SignalMessage {
                kind: "answer".to_string(),
                room: meeting_state.room_id.read().clone(),
                peer_id: meeting_state.peer_id.read().clone(),
                from: meeting_state.peer_id.read().clone(),
                to: peer_id.to_string(),
                display_name: "".to_string(),
                role: "".to_string(),
                muted: false,
                camera_on: false,
                screen_share: false,
                sdp: sdp_str,
                candidate: None,
                participants: vec![],
                chat_message: "".to_string(),
                chat_timestamp: 0,
                chat_sender: "".to_string(),
                chat_sender_role: "".to_string(),
            };
            ws_handle.send(signal);
        }
    }
}

async fn handle_answer(
    peer_id: &str,
    sdp: &str,
    peer_connections: &Signal<HashMap<String, PeerConnectionState>>,
) {
    if let Some(pc_state) = peer_connections.read().get(peer_id) {
        if let Some(pc) = pc_state.pc.borrow().as_ref() {
            let mut answer_init = Object::new();
            Reflect::set(&answer_init, &"type".into(), &JsValue::from_str("answer")).unwrap();
            Reflect::set(&answer_init, &"sdp".into(), &JsValue::from_str(sdp)).unwrap();

            let set_remote_desc = Reflect::get(&pc, &"setRemoteDescription".into()).unwrap();
            let set_remote_fn = set_remote_desc.dyn_into::<js_sys::Function>().unwrap();
            let promise = set_remote_fn.call1(&pc, &answer_init).unwrap();
            let promise = promise.dyn_into::<Promise>().unwrap();
            JsFuture::from(promise).await.unwrap();
        }
    }
}

async fn handle_candidate(
    peer_id: &str,
    candidate: &CandidateMessage,
    peer_connections: &Signal<HashMap<String, PeerConnectionState>>,
) {
    if let Some(pc_state) = peer_connections.read().get(peer_id) {
        if let Some(pc) = pc_state.pc.borrow().as_ref() {
            let mut ice_candidate_init = web_sys::RtcIceCandidateInit::new(&candidate.candidate);
            if let Some(sdp_mid) = &candidate.sdp_mid {
                ice_candidate_init.set_sdp_mid(Some(sdp_mid));
            }
            if let Some(sdp_mline_index) = candidate.sdp_mline_index {
                ice_candidate_init.set_sdp_m_line_index(Some(sdp_mline_index));
            }

            let ice_candidate = web_sys::RtcIceCandidate::new(&ice_candidate_init).unwrap();
            let add_ice_promise =
                pc.add_ice_candidate_with_opt_rtc_ice_candidate(Some(&ice_candidate));
            let _ = JsFuture::from(add_ice_promise).await;
        }
    }
}

async fn start_screen_share(
    mut meeting_state: MeetingState,
    peer_connections: Signal<HashMap<String, PeerConnectionState>>,
    ws_handle: WebSocketHandle,
) {
    let window = web_sys::window().unwrap();
    let navigator = window.navigator();
    let media_devices = navigator.media_devices().unwrap();

    // Get display media
    let mut constraints = web_sys::MediaStreamConstraints::new();
    constraints.set_video(&JsValue::from(true));
    constraints.set_audio(&JsValue::from(true));

    let get_display_media =
        js_sys::Reflect::get(&media_devices, &"getDisplayMedia".into()).unwrap();
    let get_display_media_fn = get_display_media.dyn_into::<js_sys::Function>().unwrap();
    let promise_val = get_display_media_fn
        .call1(&media_devices, &constraints)
        .unwrap();
    let promise = promise_val.dyn_into::<Promise>().unwrap();
    let stream = JsFuture::from(promise).await.unwrap();
    let media_stream = stream.dyn_into::<MediaStream>().unwrap();

    // Replace video track in all peer connections
    let video_tracks = media_stream.get_video_tracks();
    if video_tracks.length() > 0 {
        let video_track = video_tracks.get(0).dyn_into::<MediaStreamTrack>().unwrap();

        for (_, pc_state) in peer_connections.read().iter() {
            if let Some(pc) = pc_state.pc.borrow().as_ref() {
                let senders = pc.get_senders();
                for i in 0..senders.length() {
                    let sender = senders.get(i).dyn_into::<web_sys::RtcRtpSender>().unwrap();
                    if let Some(track) = sender.track() {
                        if track.kind() == "video" {
                            let _ = sender.replace_track(Some(&video_track));
                        }
                    }
                }
            }
        }
    }

    // Update local stream
    meeting_state.local_stream.set(Some(media_stream));

    // Send state update
    let signal = SignalMessage {
        kind: "state".to_string(),
        room: meeting_state.room_id.read().clone(),
        peer_id: meeting_state.peer_id.read().clone(),
        from: meeting_state.peer_id.read().clone(),
        to: "".to_string(),
        display_name: "".to_string(),
        role: meeting_state.role.read().clone(),
        muted: meeting_state.is_muted.read().clone(),
        camera_on: meeting_state.camera_on.read().clone(),
        screen_share: true,
        sdp: "".to_string(),
        candidate: None,
        participants: vec![],
        chat_message: "".to_string(),
        chat_timestamp: 0,
        chat_sender: "".to_string(),
        chat_sender_role: "".to_string(),
    };
    ws_handle.send(signal);
}

async fn stop_screen_share(
    mut meeting_state: MeetingState,
    peer_connections: Signal<HashMap<String, PeerConnectionState>>,
    ws_handle: WebSocketHandle,
) {
    // Re-get user media (camera)
    let window = web_sys::window().unwrap();
    let navigator = window.navigator();
    let media_devices = navigator.media_devices().unwrap();

    let mut constraints = web_sys::MediaStreamConstraints::new();
    constraints.set_video(&JsValue::from(true));
    constraints.set_audio(&JsValue::from(true));

    let get_user_media = media_devices
        .get_user_media_with_constraints(&constraints)
        .unwrap();
    let stream = JsFuture::from(get_user_media).await.unwrap();
    let media_stream = stream.dyn_into::<MediaStream>().unwrap();

    // Replace video track in all peer connections
    let video_tracks = media_stream.get_video_tracks();
    if video_tracks.length() > 0 {
        let video_track = video_tracks.get(0).dyn_into::<MediaStreamTrack>().unwrap();

        for (_, pc_state) in peer_connections.read().iter() {
            if let Some(pc) = pc_state.pc.borrow().as_ref() {
                let senders = pc.get_senders();
                for i in 0..senders.length() {
                    let sender = senders.get(i).dyn_into::<web_sys::RtcRtpSender>().unwrap();
                    if let Some(track) = sender.track() {
                        if track.kind() == "video" {
                            let _ = sender.replace_track(Some(&video_track));
                        }
                    }
                }
            }
        }
    }

    // Update local stream
    meeting_state.local_stream.set(Some(media_stream));

    // Send state update
    let signal = SignalMessage {
        kind: "state".to_string(),
        room: meeting_state.room_id.read().clone(),
        peer_id: meeting_state.peer_id.read().clone(),
        from: meeting_state.peer_id.read().clone(),
        to: "".to_string(),
        display_name: "".to_string(),
        role: meeting_state.role.read().clone(),
        muted: meeting_state.is_muted.read().clone(),
        camera_on: meeting_state.camera_on.read().clone(),
        screen_share: false,
        sdp: "".to_string(),
        candidate: None,
        participants: vec![],
        chat_message: "".to_string(),
        chat_timestamp: 0,
        chat_sender: "".to_string(),
        chat_sender_role: "".to_string(),
    };
    ws_handle.send(signal);
}
