pub mod app;
pub mod config;
pub mod error_logging;
pub mod metrics;
pub mod signaling;
pub mod webrtc;

use config::ServerConfig;
use metrics_exporter_prometheus::PrometheusBuilder;
use tokio::signal::ctrl_c;

use crate::error_logging::{log_server_shutdown, log_server_starting};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration
    let config = ServerConfig::load()?;

    // Initialize structured logging
    if config.log_format == "json" {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(tracing_subscriber::EnvFilter::new(&config.log_level))
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::new(&config.log_level))
            .init();
    }

    // Initialize Prometheus metrics exporter
    let (recorder, exporter) = PrometheusBuilder::new()
        .build()
        .expect("failed to build Prometheus exporter");
    let metrics_handle = recorder.handle();

    // Spawn the exporter task
    tokio::spawn(exporter);

    let turn_config = config.turn_config_json();
    let api_keys = config.api_keys;
    let app = app::create_app(metrics_handle, config.max_peers_per_room, turn_config, api_keys).await;

    let listener = tokio::net::TcpListener::bind(config.bind_address)
        .await
        .expect("failed to bind to address");

    log_server_starting(&listener.local_addr().unwrap().to_string());

    // Graceful shutdown with connection draining
    let shutdown = async {
        ctrl_c().await.expect("failed to install Ctrl+C handler");
        log_server_shutdown();
    };

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
        .expect("server failed");

    Ok(())
}
