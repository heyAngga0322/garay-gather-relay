//! Speaker Detection Hook - Detects active speaker using AudioContext and AnalyserNode

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AnalyserNode, AudioContext, AudioContextState, MediaStreamAudioSourceNode};

use crate::ui::state::meeting::MeetingState;

#[derive(Clone, Debug)]
pub struct SpeakerInfo {
    pub peer_id: String,
    pub volume: f32, // 0.0 to 1.0
}

pub fn use_speaker_detection() -> SpeakerDetectionHandle {
    let meeting_state = use_context::<MeetingState>();

    let active_speaker = use_signal(|| Option::<String>::None);
    let speaker_volumes = use_signal(|| std::collections::HashMap::<String, f32>::new());
    let is_detecting = use_signal(|| false);

    SpeakerDetectionHandle {
        meeting_state: meeting_state.clone(),
        active_speaker: active_speaker.clone(),
        speaker_volumes: speaker_volumes.clone(),
        is_detecting: is_detecting.clone(),
    }
}

#[derive(Clone)]
pub struct SpeakerDetectionHandle {
    meeting_state: MeetingState,
    active_speaker: Signal<Option<String>>,
    speaker_volumes: Signal<std::collections::HashMap<String, f32>>,
    is_detecting: Signal<bool>,
}

impl SpeakerDetectionHandle {
    pub fn start(&self) {
        let meeting_state = self.meeting_state.clone();
        let active_speaker = self.active_speaker.clone();
        let speaker_volumes = self.speaker_volumes.clone();
        let is_detecting = self.is_detecting.clone();

        // Signal::set takes &self (interior mutability), but we need mut for the binding
        let mut is_detecting = is_detecting;
        is_detecting.set(true);

        spawn_local(async move {
            detect_speakers(meeting_state, active_speaker, speaker_volumes, is_detecting).await;
        });
    }

    pub fn stop(&self) {
        // Signal::set takes &mut self in Dioxus 0.6
        let mut is_detecting = self.is_detecting.clone();
        is_detecting.set(false);
    }

    pub fn active_speaker(&self) -> Option<String> {
        self.active_speaker.read().clone()
    }

    pub fn speaker_volumes(&self) -> std::collections::HashMap<String, f32> {
        self.speaker_volumes.read().clone()
    }

    pub fn is_detecting(&self) -> bool {
        *self.is_detecting.read()
    }
}

async fn detect_speakers(
    meeting_state: MeetingState,
    mut active_speaker: Signal<Option<String>>,
    mut speaker_volumes: Signal<std::collections::HashMap<String, f32>>,
    mut is_detecting: Signal<bool>,
) {
    // Create AudioContext
    let audio_context = match AudioContext::new() {
        Ok(ctx) => ctx,
        Err(e) => {
            tracing::error!("Failed to create AudioContext: {:?}", e);
            return;
        }
    };

    // Resume audio context if suspended (browser policy)
    let state = audio_context.state();
    if state == AudioContextState::Suspended {
        if let Ok(promise) = audio_context.resume() {
            let _ = JsFuture::from(promise).await;
        }
    }

    let mut analysers =
        std::collections::HashMap::<String, (AnalyserNode, MediaStreamAudioSourceNode)>::new();

    // Set up analysers for each remote stream
    let remote_streams = meeting_state.remote_streams.read().clone();
    for (peer_id, stream) in remote_streams {
        if let Ok(source) = audio_context.create_media_stream_source(&stream) {
            if let Ok(analyser) = audio_context.create_analyser() {
                analyser.set_fft_size(256);
                analyser.set_smoothing_time_constant(0.8);

                let _ = source.connect_with_audio_node(&analyser);

                analysers.insert(peer_id, (analyser, source));
            }
        }
    }

    // Also monitor local stream if not muted
    if !meeting_state.is_muted.read().clone() {
        if let Some(local_stream) = &meeting_state.local_stream.read().clone() {
            if let Ok(source) = audio_context.create_media_stream_source(local_stream) {
                if let Ok(analyser) = audio_context.create_analyser() {
                    analyser.set_fft_size(256);
                    analyser.set_smoothing_time_constant(0.8);

                    let _ = source.connect_with_audio_node(&analyser);

                    analysers.insert("local".to_string(), (analyser, source));
                }
            }
        }
    }

    // Detection loop
    let mut data = vec![0u8; 128];

    while is_detecting.read().clone() {
        let mut max_volume: f32 = 0.0;
        let mut loudest_peer: Option<String> = None;

        for (peer_id, (analyser, _)) in &analysers {
            analyser.get_byte_frequency_data(&mut data);

            // Calculate average volume
            let mut sum: f32 = 0.0;
            for i in 0..data.len() {
                sum += data[i] as f32;
            }
            let avg_volume = sum / data.len() as f32 / 255.0; // Normalize to 0-1

            speaker_volumes.write().insert(peer_id.clone(), avg_volume);

            if avg_volume > max_volume {
                max_volume = avg_volume;
                loudest_peer = Some(peer_id.clone());
            }
        }

        // Update active speaker if volume is above threshold
        if max_volume > 0.05 {
            // Threshold for "speaking"
            active_speaker.set(loudest_peer);
        } else {
            active_speaker.set(None);
        }

        // Small delay to avoid busy loop
        TimeoutFuture::new(100).await;
    }

    // Cleanup
    for (_, (analyser, source)) in analysers {
        let _ = source.disconnect();
        let _ = analyser.disconnect();
    }

    if let Ok(promise) = audio_context.close() {
        let _ = JsFuture::from(promise).await;
    }
}
