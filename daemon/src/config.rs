use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use inotify::{Inotify, WatchMask};
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use common::Config;

/// Load config from a TOML file.
pub fn load(path: &Path) -> Result<Config> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read config from {}", path.display()))?;
    let config: Config =
        toml::from_str(&content).with_context(|| format!("failed to parse {}", path.display()))?;

    // Validate
    if config.device.sensitivity > 1 {
        warn!(
            sensitivity = config.device.sensitivity,
            "sensitivity should be 0 or 1, clamping to 1"
        );
    }
    if config.device.vibration > 2 {
        warn!(
            vibration = config.device.vibration,
            "vibration should be 0-2, clamping to 2"
        );
    }

    info!(path = %path.display(), "loaded config");
    Ok(config)
}

/// Watch a config file for changes (IN_CLOSE_WRITE) and send new configs through the channel.
pub async fn watch_config(path: PathBuf, tx: mpsc::Sender<Config>) -> Result<()> {
    let ino = Inotify::init().context("failed to init inotify")?;

    // Watch the parent directory so we catch file replacements (atomic writes)
    let parent = path.parent().unwrap_or(Path::new("/etc"));
    let file_name = path
        .file_name()
        .context("config path has no filename")?
        .to_owned();

    ino.watches()
        .add(parent, WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO)
        .with_context(|| format!("failed to add inotify watch on {}", parent.display()))?;

    info!(path = %path.display(), "watching config for changes");

    let mut buf = [0u8; 4096];
    let mut stream = ino.into_event_stream(&mut buf)?;

    use tokio_stream::StreamExt;
    while let Some(event) = stream.next().await {
        let event = match event {
            Ok(e) => e,
            Err(e) => {
                error!(error = %e, "inotify event error");
                continue;
            }
        };

        // Only react to events on our specific config file
        if event.name.as_deref() != Some(&*file_name) {
            continue;
        }

        info!("config file changed, reloading");
        match load(&path) {
            Ok(config) => {
                if tx.send(config).await.is_err() {
                    break; // receiver dropped
                }
            }
            Err(e) => {
                error!(error = %e, "failed to reload config, keeping previous");
            }
        }
    }

    Ok(())
}
