mod config;
mod gestures;
mod hidraw;
mod protocol;
mod uinput;

use std::os::fd::AsFd;
use std::path::PathBuf;

use anyhow::{Context, Result};
use tokio::io::unix::AsyncFd;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use common::{Config, DEFAULT_CONFIG_PATH};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing: try journald first, fall back to stderr
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "magicbook_touchpad=info".parse().unwrap()),
        );

    if let Ok(journald_layer) = tracing_journald::layer() {
        use tracing_subscriber::Layer;
        use tracing_subscriber::layer::SubscriberExt;
        use tracing_subscriber::util::SubscriberInitExt;
        tracing_subscriber::registry()
            .with(journald_layer)
            .with(
                tracing_subscriber::fmt::layer()
                    .with_writer(std::io::stderr)
                    .with_filter(
                        tracing_subscriber::EnvFilter::try_from_default_env()
                            .unwrap_or_else(|_| "magicbook_touchpad=info".parse().unwrap()),
                    ),
            )
            .init();
    } else {
        subscriber.init();
    }

    // Parse CLI args (minimal: just --config)
    let config_path = std::env::args()
        .skip_while(|a| a != "--config")
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH));

    info!(config = %config_path.display(), "starting magicbook-touchpad daemon");

    // Load initial config
    let mut current_config = config::load(&config_path).unwrap_or_else(|e| {
        warn!(error = %e, "failed to load config, using defaults");
        Config::default()
    });

    // Discover and open hidraw device
    let dev_path = hidraw::discover_device()?;
    let hidraw_fd = hidraw::open_device(&dev_path)?;

    // Initialize hardware
    hidraw::init_device(hidraw_fd.as_fd(), &current_config)?;

    // Create uinput virtual device
    let mut uinput_fd = uinput::create_virtual_device(&current_config)?;

    // Setup async fd for hidraw reading
    let async_hidraw = AsyncFd::new(hidraw_fd).context("failed to create AsyncFd for hidraw")?;

    // Start config watcher
    let (config_tx, mut config_rx) = mpsc::channel::<Config>(4);
    tokio::spawn(async move {
        if let Err(e) = config::watch_config(config_path, config_tx).await {
            error!(error = %e, "config watcher exited");
        }
    });

    // Signal handling
    let mut sigterm = signal(SignalKind::terminate())?;
    let mut sigint = signal(SignalKind::interrupt())?;

    // Notify systemd we're ready
    let _ = sd_notify::notify(true, &[sd_notify::NotifyState::Ready]);
    info!("daemon ready");

    // Main loop
    loop {
        tokio::select! {
            result = hidraw::read_packet(&async_hidraw) => {
                match result {
                    Ok(packet) => {
                        if let Some(gesture_id) = protocol::decode_gesture(&packet)
                            && let Some(key_code) = gestures::resolve_key(gesture_id, &current_config)
                            && let Err(e) = uinput::emit_key(uinput_fd.as_fd(), key_code)
                        {
                            error!(error = %e, gesture = gesture_id.name(), "failed to emit key");
                        }
                    }
                    Err(e) => {
                        error!(error = %e, "hidraw read error, exiting");
                        break;
                    }
                }
            }

            Some(new_config) = config_rx.recv() => {
                info!("applying new config");

                // Re-initialize hardware with new settings
                if let Err(e) = hidraw::init_device(async_hidraw.get_ref().as_fd(), &new_config) {
                    error!(error = %e, "failed to re-init hardware");
                }

                // Rebuild uinput device (key set may have changed)
                if let Err(e) = uinput::destroy_device(&uinput_fd) {
                    warn!(error = %e, "failed to destroy old uinput device");
                }
                match uinput::create_virtual_device(&new_config) {
                    Ok(new_fd) => {
                        uinput_fd = new_fd;
                        info!("uinput device rebuilt");
                    }
                    Err(e) => {
                        error!(error = %e, "failed to recreate uinput device");
                        break;
                    }
                }

                current_config = new_config;
            }

            _ = sigterm.recv() => {
                info!("received SIGTERM, shutting down");
                break;
            }

            _ = sigint.recv() => {
                info!("received SIGINT, shutting down");
                break;
            }
        }
    }

    // Cleanup
    let _ = uinput::destroy_device(&uinput_fd);
    let _ = sd_notify::notify(true, &[sd_notify::NotifyState::Stopping]);
    info!("daemon stopped");
    Ok(())
}
