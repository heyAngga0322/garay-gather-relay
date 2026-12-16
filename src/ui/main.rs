//! Dioxus WASM Entry Point
//!
//! This is the entry point for the Dioxus WebAssembly application.

use garay::ui::App;

fn main() {
    // Initialize the Dioxus application
    dioxus::launch(App);
}
