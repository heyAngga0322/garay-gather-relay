//! Meeting View Component - Video Grid, Controls, Chat

use dioxus::prelude::*;
use web_sys::UrlSearchParams;

use crate::ui::components::{
    video_grid::VideoGrid,
    control_bar::ControlBar,
    roster_sidebar::RosterSidebar,
    chat_panel::ChatPanel,
};

#[component]
pub fn MeetingView() -> Element {
    // Parse room_id and display_name from URL
    let room_id = use_memo(move || {
        if let Some(window) = web_sys::window() {
            if let Ok(href) = window.location().href() {
                if let Ok(url) = web_sys::Url::new(&href) {
                    let pathname = url.pathname();
                    // Path is "/meeting/:room"
                    if let Some(room) = pathname.strip_prefix("/meeting/") {
                        return room.to_string();
                    }
                }
            }
        }
        String::new()
    });

    let _display_name = use_memo(move || {
        if let Some(window) = web_sys::window() {
            if let Ok(href) = window.location().href() {
                if let Ok(url) = web_sys::Url::new(&href) {
                    let search_params = UrlSearchParams::new_with_str(&url.search()).ok();
                    if let Some(params) = search_params {
                        return params.get("display_name").unwrap_or_default();
                    }
                }
            }
        }
        String::new()
    });

    rsx! {
        div { class: "meeting-view",
            header { class: "meeting-header",
                div { class: "header-left",
                    h1 { "Room: {room_id}" }
                }
                div { class: "header-right",
                    button { class: "btn btn-danger", "Leave" }
                }
            }

            main { class: "meeting-main",
                section { class: "video-grid-section",
                    VideoGrid {}
                }

                aside { class: "roster-sidebar",
                    RosterSidebar {}
                }
            }

            footer { class: "control-bar",
                ControlBar {}
            }

            ChatPanel {}
        }
    }
}