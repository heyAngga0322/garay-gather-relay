//! Roster Sidebar Component - Participant list with roles and status

use dioxus::prelude::*;
use crate::shared::types::ParticipantState;
use crate::ui::state::meeting::MeetingState;

#[component]
fn ParticipantItem(
    participant: ParticipantState,
    is_local: bool,
    is_host: bool,
    my_role: String,
) -> Element {
    rsx! {
        li { class: "participant-item", class: if is_local { "local" },
            div { class: "participant-avatar",
                span { class: "avatar-initial", "{participant.display_name.chars().next().unwrap_or('?').to_uppercase()}" }
                if participant.camera_on {
                    span { class: "camera-indicator on" }
                } else {
                    span { class: "camera-indicator off" }
                }
            }
            div { class: "participant-info",
                div { class: "participant-name-row",
                    span { class: "participant-name", "{participant.display_name}" }
                    if is_local {
                        span { class: "you-badge", "(You)" }
                    }
                    if is_host {
                        span { class: "role-badge host", "Host" }
                    }
                }
                div { class: "participant-status",
                    if participant.muted {
                        span { class: "status-muted", "Muted" }
                    } else {
                        span { class: "status-active", "Active" }
                    }
                    if participant.screen_share {
                        span { class: "status-screen-share", "Sharing screen" }
                    }
                }
            }

            // Host controls (only for host viewing other participants)
            if my_role == "host" && !is_local {
                div { class: "participant-actions",
                    button {
                        class: "action-btn",
                        title: if participant.muted { "Unmute" } else { "Mute" },
                        svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                            if participant.muted {
                                path { d: "M1 1l22 22" }
                                path { d: "M12 2C6.477 2 2 6.477 2 12c0 4.42 2.87 8.17 6.84 9.5.27.1.54.12.82 0C13.82 19.5 17 16.07 17 12c0-4.42-2.87-8.17-6.84-9.5-.27-.1-.54-.12-.82 0z" }
                            } else {
                                path { d: "M12 2C6.477 2 2 6.477 2 12c0 4.42 2.87 8.17 6.84 9.5.27.1.54.12.82 0C13.82 19.5 17 16.07 17 12c0-4.42-2.87-8.17-6.84-9.5-.27-.1-.54-.12-.82 0z" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn RosterSidebar() -> Element {
    let meeting_state = use_context::<MeetingState>();
    let participants = meeting_state.participants.read().clone();
    let my_peer_id = meeting_state.peer_id.read().clone();
    let my_role = meeting_state.role.read().clone();

    let mut is_open = use_signal(|| true);

    let toggle_sidebar = move |_| {
        is_open.set(!is_open());
    };

    // Pre-compute participant data to avoid let in rsx
    let participant_data: Vec<(ParticipantState, bool, bool)> = participants.iter().map(|p| {
        (
            p.clone(),
            p.peer_id == my_peer_id,
            p.role == "host",
        )
    }).collect();

    rsx! {
        aside { class: "roster-sidebar", class: if !is_open.read().clone() { "collapsed" },
            div { class: "sidebar-header",
                h3 { "Participants" }
                button {
                    class: "sidebar-toggle",
                    onclick: toggle_sidebar,
                    svg { width: "20", height: "20", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        if is_open.read().clone() {
                            polyline { points: "15 18 9 12 15 6" }
                        } else {
                            polyline { points: "9 18 15 12 9 6" }
                        }
                    }
                }
            }

            if is_open.read().clone() {
                div { class: "sidebar-content",
                    ul { class: "participant-list",
                        for (participant, is_local, is_host) in participant_data {
                            ParticipantItem {
                                participant: participant,
                                is_local: is_local,
                                is_host: is_host,
                                my_role: my_role.clone(),
                            }
                        }
                    }
                }
            }
        }
    }
}