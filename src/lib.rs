//! Garay - WebRTC Signaling Server with Dioxus Frontend

pub mod error_logging;
pub mod metrics;
pub mod shared;
pub mod signaling;
pub mod ui;

#[cfg(feature = "native")]
pub mod app;

#[cfg(feature = "native")]
pub mod config;

#[cfg(feature = "native")]
pub mod error;

#[cfg(feature = "native")]
pub mod webrtc;
