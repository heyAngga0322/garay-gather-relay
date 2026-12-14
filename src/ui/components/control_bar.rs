//! Control Bar Component - Meeting controls (mute, camera, screen share, leave)

use crate::ui::hooks::use_media_devices::MediaDevicesHandle;
use crate::ui::state::devices::DevicesState;
use crate::ui::state::meeting::MeetingState;
use dioxus::prelude::*;

#[component]
pub fn ControlBar() -> Element {
    let mut meeting_state = use_context::<MeetingState>();
    let devices_state = use_context::<DevicesState>();

    let is_muted = meeting_state.is_muted.read().clone();
    let camera_on = meeting_state.camera_on.read().clone();
    let screen_sharing = meeting_state.screen_sharing.read().clone();

    // Toggle handlers - these will be connected to the WebRTC hook
    let toggle_mute = move |_| {
        // This will be handled by the WebRTC hook
        // For now, just toggle the state
        meeting_state.is_muted.set(!is_muted);
    };

    let toggle_camera = move |_| {
        meeting_state.camera_on.set(!camera_on);
    };

    let toggle_screen_share = move |_| {
        meeting_state.screen_sharing.set(!screen_sharing);
    };

    let handle_leave = move |_| {
        // Navigate back to entry
        let navigator = use_navigator();
        navigator.push("/");
    };

    rsx! {
        div { class: "control-bar",
            div { class: "control-group control-group-left",
                // Mute button
                button {
                    class: "control-btn",
                    class: if is_muted { "active" },
                    onclick: toggle_mute,
                    title: if is_muted { "Unmute" } else { "Mute" },
                    svg { width: "24", height: "24", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        if is_muted {
                            path { d: "M1 1l22 22" }
                            path { d: "M12 2C6.477 2 2 6.477 2 12c0 4.42 2.87 8.17 6.84 9.5.27.1.54.12.82 0C13.82 19.5 17 16.07 17 12c0-4.42-2.87-8.17-6.84-9.5-.27-.1-.54-.12-.82 0z" }
                        } else {
                            path { d: "M12 2C6.477 2 2 6.477 2 12c0 4.42 2.87 8.17 6.84 9.5.27.1.54.12.82 0C13.82 19.5 17 16.07 17 12c0-4.42-2.87-8.17-6.84-9.5-.27-.1-.54-.12-.82 0z" }
                        }
                    }
                }

                // Camera button
                button {
                    class: "control-btn",
                    class: if !camera_on { "active" },
                    onclick: toggle_camera,
                    title: if camera_on { "Turn off camera" } else { "Turn on camera" },
                    svg { width: "24", height: "24", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        if camera_on {
                            path { d: "M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z" }
                            circle { cx: "12", cy: "12", r: "4" }
                        } else {
                            line { x1: "1", y1: "1", x2: "23", y2: "23" }
                            path { d: "M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z" }
                        }
                    }
                }

                // Screen share button
                button {
                    class: "control-btn",
                    class: if screen_sharing { "active" },
                    onclick: toggle_screen_share,
                    title: if screen_sharing { "Stop sharing" } else { "Share screen" },
                    svg { width: "24", height: "24", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        path { d: "M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7" }
                        path { d: "M7 2v13" }
                        path { d: "M17 2v13" }
                        path { d: "M21 12h-9" }
                        path { d: "M15 5l-3 3 3 3" }
                    }
                }
            }

            div { class: "control-group control-group-center",
                // Meeting info
                div { class: "meeting-info",
                    span { class: "meeting-status", "● Live" }
                    span { class: "participant-count", "3 participants" }
                }
            }

            div { class: "control-group control-group-right",
                // Chat toggle
                button {
                    class: "control-btn",
                    title: "Chat",
                    svg { width: "24", height: "24", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        path { d: "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" }
                    }
                }

                // Participants toggle
                button {
                    class: "control-btn",
                    title: "Participants",
                    svg { width: "24", height: "24", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        path { d: "M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2" }
                        circle { cx: "9", cy: "7", r: "4" }
                        path { d: "M23 21v-2a4 4 0 0 0-3-3.87" }
                        path { d: "M16 3.13a4 4 0 0 1 0 7.75" }
                    }
                }

                // Leave button
                button {
                    class: "control-btn control-btn-leave",
                    onclick: handle_leave,
                    title: "Leave meeting",
                    svg { width: "24", height: "24", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
                        path { d: "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" }
                        polyline { points: "16 17 21 12 16 7" }
                        line { x1: "21", y1: "12", x2: "9", y2: "12" }
                    }
                }
            }
        }
    }
}
