//! Video Grid Component - Displays video tiles in a responsive grid

use crate::ui::components::video_tile::VideoTile;
use crate::ui::hooks::use_speaker_detection::SpeakerDetectionHandle;
use crate::ui::state::meeting::MeetingState;
use dioxus::prelude::*;

#[derive(Clone)]
struct ParticipantViewData {
    participant: crate::shared::types::ParticipantState,
    is_local: bool,
    is_active_speaker: bool,
    stream: Option<web_sys::MediaStream>,
}

#[component]
pub fn VideoGrid() -> Element {
    let meeting_state = use_context::<MeetingState>();
    let speaker_detection = use_context::<SpeakerDetectionHandle>();

    let participants = meeting_state.participants.read().clone();
    let local_stream = meeting_state.local_stream.read().clone();
    let remote_streams = meeting_state.remote_streams.read().clone();
    let my_peer_id = meeting_state.peer_id.read().clone();
    let active_speaker = speaker_detection.active_speaker();

    // Combine local and remote participants for display
    let mut all_participants = Vec::new();

    // Add local participant first
    if let Some(local_participant) = participants.iter().find(|p| p.peer_id == my_peer_id) {
        all_participants.push(ParticipantViewData {
            participant: local_participant.clone(),
            is_local: true,
            is_active_speaker: active_speaker.as_ref() == Some(&my_peer_id),
            stream: local_stream.clone(),
        });
    }

    // Add remote participants
    for participant in participants.iter().filter(|p| p.peer_id != my_peer_id) {
        let peer_id = &participant.peer_id;
        all_participants.push(ParticipantViewData {
            participant: participant.clone(),
            is_local: false,
            is_active_speaker: active_speaker.as_ref() == Some(peer_id),
            stream: remote_streams.get(peer_id).cloned(),
        });
    }

    rsx! {
        div { class: "video-grid",
            if all_participants.is_empty() {
                div { class: "video-grid-empty",
                    p { "Waiting for participants..." }
                }
            } else {
                for data in all_participants {
                    VideoTile {
                        participant: data.participant,
                        stream: data.stream,
                        is_local: data.is_local,
                        is_active_speaker: data.is_active_speaker,
                    }
                }
            }
        }
    }
}
