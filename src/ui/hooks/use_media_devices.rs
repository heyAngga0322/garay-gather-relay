//! Media Devices Hook - Handles getUserMedia, device enumeration, and device switching

use dioxus::prelude::*;
use js_sys::{Array, Object, Promise, Reflect};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{MediaStream, MediaStreamConstraints, MediaStreamTrack};

use crate::ui::state::devices::DevicesState;
use crate::ui::state::meeting::MeetingState;

#[derive(Clone, Debug)]
pub struct MediaDevice {
    pub device_id: String,
    pub label: String,
    pub kind: String, // "audioinput", "videoinput", "audiooutput"
}

/// Hook for managing media devices
pub fn use_media_devices() -> MediaDevicesHandle {
    let devices_state = use_context::<DevicesState>();
    let meeting_state = use_context::<MeetingState>();

    MediaDevicesHandle {
        devices_state: devices_state.clone(),
        meeting_state: meeting_state.clone(),
    }
}

#[derive(Clone)]
pub struct MediaDevicesHandle {
    devices_state: DevicesState,
    meeting_state: MeetingState,
}

impl MediaDevicesHandle {
    pub fn request_permissions(&self) {
        let devices_state = self.devices_state.clone();
        let meeting_state = self.meeting_state.clone();

        spawn_local(async move {
            let window = web_sys::window().unwrap();
            let navigator = window.navigator();
            let media_devices = navigator.media_devices().unwrap();

            let mut constraints = MediaStreamConstraints::new();
            let mut video_constraints = Object::new();
            Reflect::set(
                &video_constraints,
                &"facingMode".into(),
                &JsValue::from_str("user"),
            )
            .unwrap();
            constraints.video(&video_constraints.into());
            constraints.audio(&JsValue::from(true));

            // Need mut to call .set() on Signal fields (interior mutability via Rc<RefCell>)
            let mut devices_state = devices_state;
            let mut meeting_state = meeting_state;

            match media_devices.get_user_media_with_constraints(&constraints) {
                Ok(promise) => {
                    let promise: Promise = promise.dyn_into().unwrap();
                    match JsFuture::from(promise).await {
                        Ok(stream) => {
                            let media_stream = stream.dyn_into::<MediaStream>().unwrap();
                            meeting_state.local_stream.set(Some(media_stream.clone()));

                            // Store the stream in devices state for device switching
                            devices_state.current_stream.set(Some(media_stream));

                            // Enumerate devices after getting permission
                            enumerate_devices_internal(devices_state.clone()).await;
                        }
                        Err(e) => {
                            tracing::error!("getUserMedia failed: {:?}", e);
                            devices_state
                                .error
                                .set(Some(format!("Failed to access media devices: {:?}", e)));
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("getUserMedia error: {:?}", e);
                    devices_state
                        .error
                        .set(Some(format!("Media devices error: {:?}", e)));
                }
            }
        });
    }

    pub fn enumerate_devices(&self) {
        let devices_state = self.devices_state.clone();

        spawn_local(async move {
            enumerate_devices_internal(devices_state).await;
        });
    }

    pub fn switch_camera(&self, device_id: String) {
        let devices_state = self.devices_state.clone();
        let meeting_state = self.meeting_state.clone();

        spawn_local(async move {
            let mut devices_state = devices_state;
            let mut meeting_state = meeting_state;
            if let Err(e) =
                switch_camera_internal(&device_id, devices_state.clone(), meeting_state.clone())
                    .await
            {
                tracing::error!("Failed to switch camera: {:?}", e);
                devices_state
                    .error
                    .set(Some(format!("Failed to switch camera: {:?}", e)));
            }
        });
    }

    pub fn switch_microphone(&self, device_id: String) {
        let devices_state = self.devices_state.clone();
        let meeting_state = self.meeting_state.clone();

        spawn_local(async move {
            let mut devices_state = devices_state;
            let mut meeting_state = meeting_state;
            if let Err(e) =
                switch_microphone_internal(&device_id, devices_state.clone(), meeting_state.clone())
                    .await
            {
                tracing::error!("Failed to switch microphone: {:?}", e);
                devices_state
                    .error
                    .set(Some(format!("Failed to switch microphone: {:?}", e)));
            }
        });
    }

    pub fn get_current_stream(&self) -> Option<web_sys::MediaStream> {
        self.meeting_state.local_stream.read().clone()
    }

    // Direct access to device state
    pub fn audio_inputs(&self) -> Vec<MediaDevice> {
        self.devices_state.audio_inputs.read().clone()
    }

    pub fn video_inputs(&self) -> Vec<MediaDevice> {
        self.devices_state.video_inputs.read().clone()
    }

    pub fn audio_outputs(&self) -> Vec<MediaDevice> {
        self.devices_state.audio_outputs.read().clone()
    }

    pub fn selected_audio_input(&self) -> String {
        self.devices_state.selected_audio_input.read().clone()
    }

    pub fn selected_video_input(&self) -> String {
        self.devices_state.selected_video_input.read().clone()
    }

    pub fn selected_audio_output(&self) -> String {
        self.devices_state.selected_audio_output.read().clone()
    }

    pub fn error(&self) -> Option<String> {
        self.devices_state.error.read().clone()
    }
}

async fn enumerate_devices_internal(devices_state: DevicesState) {
    // Need mut to call .set() on Signal fields
    let mut devices_state = devices_state;
    let window = web_sys::window().unwrap();
    let navigator = window.navigator();
    let media_devices = navigator.media_devices().unwrap();

    let enumerate_promise = media_devices.enumerate_devices();
    let promise: Promise = enumerate_promise.unwrap().dyn_into().unwrap();
    let devices = JsFuture::from(promise).await.unwrap();
    let device_array = devices.dyn_into::<Array>().unwrap();

    let mut audio_inputs = Vec::new();
    let mut video_inputs = Vec::new();
    let mut audio_outputs = Vec::new();

    for i in 0..device_array.length() {
        let device = device_array.get(i);
        let device_obj = device.dyn_into::<Object>().unwrap();

        let kind = Reflect::get(&device_obj, &"kind".into()).unwrap();
        let kind_str = kind.as_string().unwrap_or_default();

        let device_id = Reflect::get(&device_obj, &"deviceId".into()).unwrap();
        let device_id_str = device_id.as_string().unwrap_or_default();

        let label = Reflect::get(&device_obj, &"label".into()).unwrap();
        let label_str = label
            .as_string()
            .unwrap_or_else(|| match kind_str.as_str() {
                "audioinput" => "Microphone".to_string(),
                "videoinput" => "Camera".to_string(),
                "audiooutput" => "Speaker".to_string(),
                _ => "Unknown Device".to_string(),
            });

        let media_device = MediaDevice {
            device_id: device_id_str,
            label: label_str,
            kind: kind_str.clone(),
        };

        match kind_str.as_str() {
            "audioinput" => audio_inputs.push(media_device),
            "videoinput" => video_inputs.push(media_device),
            "audiooutput" => audio_outputs.push(media_device),
            _ => {}
        }
    }

    devices_state.audio_inputs.set(audio_inputs);
    devices_state.video_inputs.set(video_inputs);
    devices_state.audio_outputs.set(audio_outputs);

    // Set defaults if not already selected
    if devices_state.selected_audio_input.read().is_empty() {
        if let Some(first) = devices_state.audio_inputs.read().first() {
            devices_state
                .selected_audio_input
                .set(first.device_id.clone());
        }
    }
    if devices_state.selected_video_input.read().is_empty() {
        if let Some(first) = devices_state.video_inputs.read().first() {
            devices_state
                .selected_video_input
                .set(first.device_id.clone());
        }
    }
    if devices_state.selected_audio_output.read().is_empty() {
        if let Some(first) = devices_state.audio_outputs.read().first() {
            devices_state
                .selected_audio_output
                .set(first.device_id.clone());
        }
    }
}

async fn switch_camera_internal(
    device_id: &str,
    devices_state: DevicesState,
    meeting_state: MeetingState,
) -> Result<(), String> {
    let mut devices_state = devices_state;
    let mut meeting_state = meeting_state;
    let window = web_sys::window().unwrap();
    let navigator = window.navigator();
    let media_devices = navigator.media_devices().unwrap();

    // Create constraints with specific device ID
    let mut video_constraints = Object::new();
    Reflect::set(
        &video_constraints,
        &"deviceId".into(),
        &JsValue::from_str(device_id),
    )
    .unwrap();
    Reflect::set(
        &video_constraints,
        &"facingMode".into(),
        &JsValue::from_str("user"),
    )
    .unwrap();

    let mut constraints = MediaStreamConstraints::new();
    constraints.video(&video_constraints.into());
    constraints.audio(&JsValue::from(false));

    // Get new video stream
    let promise = media_devices
        .get_user_media_with_constraints(&constraints)
        .unwrap();
    let promise: Promise = promise.dyn_into().unwrap();
    let stream = JsFuture::from(promise)
        .await
        .map_err(|e| format!("Failed to get video stream: {:?}", e))?;
    let new_stream = stream.dyn_into::<MediaStream>().unwrap();

    // Get the new video track
    let video_tracks = new_stream.get_video_tracks();
    if video_tracks.length() == 0 {
        return Err("No video track in new stream".to_string());
    }
    let new_video_track = video_tracks.get(0).dyn_into::<MediaStreamTrack>().unwrap();

    // Replace video track in existing stream
    if let Some(current_stream) = &meeting_state.local_stream.read().clone() {
        let current_video_tracks = current_stream.get_video_tracks();
        for i in 0..current_video_tracks.length() {
            let old_track = current_video_tracks
                .get(i)
                .dyn_into::<MediaStreamTrack>()
                .unwrap();
            current_stream.remove_track(&old_track);
            old_track.stop();
        }
        current_stream.add_track(&new_video_track);
    }

    // Update selected device
    devices_state
        .selected_video_input
        .set(device_id.to_string());

    Ok(())
}

async fn switch_microphone_internal(
    device_id: &str,
    devices_state: DevicesState,
    meeting_state: MeetingState,
) -> Result<(), String> {
    let mut devices_state = devices_state;
    let mut meeting_state = meeting_state;
    let window = web_sys::window().unwrap();
    let navigator = window.navigator();
    let media_devices = navigator.media_devices().unwrap();

    // Create constraints with specific device ID
    let mut audio_constraints = Object::new();
    Reflect::set(
        &audio_constraints,
        &"deviceId".into(),
        &JsValue::from_str(device_id),
    )
    .unwrap();

    let mut constraints = MediaStreamConstraints::new();
    constraints.video(&JsValue::from(false));
    constraints.audio(&audio_constraints.into());

    // Get new audio stream
    let promise = media_devices
        .get_user_media_with_constraints(&constraints)
        .unwrap();
    let promise: Promise = promise.dyn_into().unwrap();
    let stream = JsFuture::from(promise)
        .await
        .map_err(|e| format!("Failed to get audio stream: {:?}", e))?;
    let new_stream = stream.dyn_into::<MediaStream>().unwrap();

    // Get the new audio track
    let audio_tracks = new_stream.get_audio_tracks();
    if audio_tracks.length() == 0 {
        return Err("No audio track in new stream".to_string());
    }
    let new_audio_track = audio_tracks.get(0).dyn_into::<MediaStreamTrack>().unwrap();

    // Replace audio track in existing stream
    if let Some(current_stream) = &meeting_state.local_stream.read().clone() {
        let current_audio_tracks = current_stream.get_audio_tracks();
        for i in 0..current_audio_tracks.length() {
            let old_track = current_audio_tracks
                .get(i)
                .dyn_into::<MediaStreamTrack>()
                .unwrap();
            current_stream.remove_track(&old_track);
            old_track.stop();
        }
        current_stream.add_track(&new_audio_track);
    }

    // Update selected device
    devices_state
        .selected_audio_input
        .set(device_id.to_string());

    Ok(())
}
