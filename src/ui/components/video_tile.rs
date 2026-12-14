//! Video Tile Component - Individual video display with controls

use crate::shared::types::ParticipantState;
use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub struct VideoTileProps {
    pub participant: ParticipantState,
    pub stream: Option<web_sys::MediaStream>,
    pub is_local: bool,
    pub is_active_speaker: bool,
}

#[component]
pub fn VideoTile(props: VideoTileProps) -> Element {
    let mut video_ref = use_signal(|| None::<web_sys::HtmlVideoElement>);
    let stream = props.stream.clone();
    let is_local = props.is_local;
    let is_active_speaker = props.is_active_speaker;
    let participant = props.participant.clone();

    // Attach stream to video element when it changes
    let stream_for_effect = stream.clone();
    use_effect(move || {
        if let Some(video) = video_ref.read().as_ref() {
            if let Some(stream) = &stream_for_effect {
                video.set_src_object(Some(stream));
                video.set_muted(is_local); // Mute local video to avoid echo
                let _ = video.play();
            } else {
                video.set_src_object(None);
            }
        }
    });

    // Also update when stream changes
    let stream_for_effect2 = stream.clone();
    use_effect(move || {
        if let Some(video) = video_ref.read().as_ref() {
            if let Some(stream) = &stream_for_effect2 {
                video.set_src_object(Some(stream));
                video.set_muted(is_local);
                let _ = video.play();
            } else {
                video.set_src_object(None);
            }
        }
    });

    rsx! {
        div {
            class: "video-tile",
            class: if is_local { "video-tile-local" },
            class: if is_active_speaker { "video-tile-active-speaker" },
            class: if participant.muted { "video-tile-muted" },
            class: if !participant.camera_on { "video-tile-camera-off" },
            class: if participant.screen_share { "video-tile-screen-share" },

            video {
                onmounted: move |e| {
                    if let Some(element) = e.data().downcast::<web_sys::HtmlVideoElement>() {
                        video_ref.set(Some((*element).clone()));
                    }
                },
                class: "video-element",
                autoplay: true,
                playsinline: true,
                "data-peer-id": "{participant.peer_id}",
            }

            div { class: "video-overlay",
                div { class: "video-info",
                    span { class: "participant-name", "{participant.display_name}" }
                    if participant.role == "host" {
                        span { class: "role-badge host", "Host" }
                    }
                }

                div { class: "video-status",
                    if participant.muted {
                        span { class: "status-icon muted", title: "Muted",
                            svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                                path { d: "M1 1l22 22" }
                                path { d: "M12 2C6.477 2 2 6.477 2 12c0 4.42 2.87 8.17 6.84 9.5.27.1.54.12.82 0C13.82 19.5 17 16.07 17 12c0-4.42-2.87-8.17-6.84-9.5-.27-.1-.54-.12-.82 0z" }
                            }
                        }
                    }
                    if !participant.camera_on {
                        span { class: "status-icon camera-off", title: "Camera Off",
                            svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                                line { x1: "1", y1: "1", x2: "23", y2: "23" }
                                path { d: "M21 21v-2a2 2 0 0 0-2-2H7a2 2 0 0 0-2 2v2" }
                                path { d: "M3 15V9a2 2 0 0 1 2-2h2" }
                            }
                        }
                    }
                    if participant.screen_share {
                        span { class: "status-icon screen-share", title: "Screen Sharing",
                            svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                                path { d: "M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7" }
                                path { d: "M7 2v13" }
                                path { d: "M17 2v13" }
                                path { d: "M21 12h-9" }
                                path { d: "M15 5l-3 3 3 3" }
                            }
                        }
                    }
                }
            }

            if is_local {
                div { class: "local-indicator", "You" }
            }
        }
    }
}
