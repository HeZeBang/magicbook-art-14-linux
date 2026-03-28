use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

use common::{Config, DEFAULT_CONFIG_PATH, GestureId, key_name_to_code};

#[derive(Parser)]
#[command(name = "magicbook-touchpad-ctl", about = "MagicBook touchpad gesture configuration tool")]
struct Cli {
    /// Path to config file
    #[arg(long, default_value = DEFAULT_CONFIG_PATH)]
    config: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print current configuration
    Get,
    /// Set a device parameter
    Set {
        /// Parameter name (sensitivity, vibration)
        param: String,
        /// Parameter value
        value: u8,
    },
    /// Enable a gesture
    Enable {
        /// Gesture name
        gesture: String,
    },
    /// Disable a gesture
    Disable {
        /// Gesture name
        gesture: String,
    },
    /// Remap a gesture to a different key
    Map {
        /// Gesture name
        gesture: String,
        /// Key name (e.g. KEY_F20)
        key: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Get => {
            let config = load_config(&cli.config)?;
            let toml_str = toml::to_string_pretty(&config).context("failed to serialize config")?;
            print!("{toml_str}");
        }
        Command::Set { param, value } => {
            let mut config = load_config(&cli.config)?;
            match param.as_str() {
                "sensitivity" => {
                    if value > 1 {
                        bail!("sensitivity must be 0 or 1");
                    }
                    config.device.sensitivity = value;
                }
                "vibration" => {
                    if value > 2 {
                        bail!("vibration must be 0, 1, or 2");
                    }
                    config.device.vibration = value;
                }
                _ => bail!("unknown parameter: {param} (expected: sensitivity, vibration)"),
            }
            save_config(&cli.config, &config)?;
            println!("set {param} = {value}");
        }
        Command::Enable { gesture } => {
            let id = parse_gesture(&gesture)?;
            let mut config = load_config(&cli.config)?;
            config
                .gestures
                .entry(id.name().to_string())
                .and_modify(|m| m.enabled = true);
            save_config(&cli.config, &config)?;
            println!("enabled {gesture}");
        }
        Command::Disable { gesture } => {
            let id = parse_gesture(&gesture)?;
            let mut config = load_config(&cli.config)?;
            config
                .gestures
                .entry(id.name().to_string())
                .and_modify(|m| m.enabled = false);
            save_config(&cli.config, &config)?;
            println!("disabled {gesture}");
        }
        Command::Map { gesture, key } => {
            let id = parse_gesture(&gesture)?;
            if key_name_to_code(&key).is_none() {
                bail!("unknown key name: {key}");
            }
            let mut config = load_config(&cli.config)?;
            config
                .gestures
                .entry(id.name().to_string())
                .and_modify(|m| m.key = key.clone());
            save_config(&cli.config, &config)?;
            println!("mapped {gesture} → {key}");
        }
    }

    Ok(())
}

fn load_config(path: &PathBuf) -> Result<Config> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    toml::from_str(&content).with_context(|| format!("failed to parse {}", path.display()))
}

fn save_config(path: &PathBuf, config: &Config) -> Result<()> {
    let content = toml::to_string_pretty(config).context("failed to serialize config")?;
    std::fs::write(path, content)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

fn parse_gesture(name: &str) -> Result<GestureId> {
    GestureId::from_name(name)
        .with_context(|| format!("unknown gesture: {name}. Valid: brightness_up, brightness_down, volume_up, volume_down, knuckle_screenshot, knuckle_screenrecord, corner_left, corner_right, two_finger_swipe"))
}
