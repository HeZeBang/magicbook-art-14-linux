use std::os::fd::{BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use nix::fcntl::{OFlag, open};
use nix::sys::stat::Mode;
use nix::unistd::{read, write};
use tokio::io::unix::AsyncFd;
use tracing::{debug, info};

use common::{Config, GestureId, PACKET_SIZE, REPORT_ID, TARGET_HWID};

/// Scan /sys/class/hidraw/ to find the TOPS0102 device.
pub fn discover_device() -> Result<PathBuf> {
    let hidraw_dir = Path::new("/sys/class/hidraw");
    for entry in std::fs::read_dir(hidraw_dir).context("failed to read /sys/class/hidraw")? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with("hidraw") {
            continue;
        }

        // Check the device uevent or walk up the device tree for TOPS0102
        let device_path = entry.path().join("device");
        if let Ok(uevent) = std::fs::read_to_string(device_path.join("uevent"))
            && uevent.contains(TARGET_HWID)
        {
            let dev_path = PathBuf::from(format!("/dev/{}", name_str));
            info!(path = %dev_path.display(), "discovered TOPS0102 hidraw device");
            return Ok(dev_path);
        }

        // Also try the HID device name
        let hid_path = device_path.join("hid");
        if hid_path.is_dir()
            && let Ok(entries) = std::fs::read_dir(&hid_path)
        {
            for hid_entry in entries.flatten() {
                let hid_name_path = hid_entry.path().join("name");
                if let Ok(hid_name) = std::fs::read_to_string(hid_name_path)
                    && hid_name.contains(TARGET_HWID)
                {
                    let dev_path = PathBuf::from(format!("/dev/{}", name_str));
                    info!(path = %dev_path.display(), "discovered TOPS0102 hidraw device via HID name");
                    return Ok(dev_path);
                }
            }
        }
    }

    bail!("TOPS0102 hidraw device not found — is the touchpad connected?")
}

/// Open the hidraw device for read/write.
pub fn open_device(path: &Path) -> Result<OwnedFd> {
    let fd = open(path, OFlag::O_RDWR, Mode::empty())
        .with_context(|| format!("failed to open {}", path.display()))?;
    info!(path = %path.display(), "opened hidraw device");
    Ok(fd)
}

/// Send a 9-byte HID command to the device.
pub fn send_command(fd: BorrowedFd<'_>, cmd: u8, value: u8) -> Result<()> {
    let mut buf = [0u8; PACKET_SIZE];
    buf[0] = REPORT_ID;
    buf[1] = cmd;
    buf[2] = value;
    write(fd, &buf).context("failed to write HID command")?;
    debug!(cmd, value, "sent HID command");
    Ok(())
}

/// Initialize the device with the current config: sensitivity, vibration, gesture enables.
pub fn init_device(fd: BorrowedFd<'_>, config: &Config) -> Result<()> {
    // Sensitivity: cmd=0x01
    send_command(fd, 0x01, config.device.sensitivity)?;
    // Vibration: cmd=0x02
    send_command(fd, 0x02, config.device.vibration)?;

    // Enable/disable each gesture group
    // Track which HID command bytes we've already set to avoid duplicates
    // (brightness_up and brightness_down share cmd 0x03, etc.)
    let mut seen_cmds = std::collections::HashSet::new();
    for gesture_id in GestureId::ALL {
        let cmd = gesture_id.hid_cmd_byte();
        if !seen_cmds.insert(cmd) {
            continue;
        }
        let enabled = config
            .gesture(*gesture_id)
            .is_some_and(|m| m.enabled);
        send_command(fd, cmd, if enabled { 0x01 } else { 0x00 })?;
    }

    info!("device initialized");
    Ok(())
}

/// Asynchronously read a single HID packet from the device.
pub async fn read_packet(afd: &AsyncFd<OwnedFd>) -> Result<[u8; PACKET_SIZE]> {
    loop {
        let mut guard = afd.readable().await?;
        let mut buf = [0u8; PACKET_SIZE];
        match read(afd.get_ref(), &mut buf) {
            Ok(n) if n == PACKET_SIZE => return Ok(buf),
            Ok(n) => {
                debug!(bytes = n, "short read, ignoring");
                guard.clear_ready();
            }
            Err(nix::errno::Errno::EAGAIN) => {
                guard.clear_ready();
            }
            Err(e) => return Err(e).context("hidraw read failed"),
        }
    }
}
