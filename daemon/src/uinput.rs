use std::mem;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::os::unix::io::AsRawFd;

use anyhow::{Context, Result};
use nix::fcntl::{OFlag, open};
use nix::sys::stat::Mode;
use nix::unistd::write;
use tracing::{debug, info};

use common::Config;

// Linux input event types
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const SYN_REPORT: u16 = 0x00;

// uinput ioctl numbers
// Based on linux/uinput.h
const UINPUT_IOCTL_BASE: u8 = b'U';

nix::ioctl_write_int_bad!(ui_set_evbit, request_code_write!(UINPUT_IOCTL_BASE, 100, mem::size_of::<i32>()));
nix::ioctl_write_int_bad!(ui_set_keybit, request_code_write!(UINPUT_IOCTL_BASE, 101, mem::size_of::<i32>()));
nix::ioctl_none_bad!(ui_dev_create, request_code_none!(UINPUT_IOCTL_BASE, 1));
nix::ioctl_none_bad!(ui_dev_destroy, request_code_none!(UINPUT_IOCTL_BASE, 2));

macro_rules! request_code_write {
    ($ty:expr, $nr:expr, $sz:expr) => {
        (1u32 << 30) | (($ty as u32) << 8) | ($nr as u32) | (($sz as u32) << 16)
    };
}

macro_rules! request_code_none {
    ($ty:expr, $nr:expr) => {
        (0u32 << 30) | (($ty as u32) << 8) | ($nr as u32)
    };
}

// Re-export the macros for the ioctl definitions above
use request_code_none;
use request_code_write;

/// uinput_setup struct matching the kernel definition.
#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

nix::ioctl_write_ptr_bad!(ui_dev_setup, request_code_write!(UINPUT_IOCTL_BASE, 3, mem::size_of::<UinputSetup>()), UinputSetup);

/// input_event struct matching the kernel definition.
#[repr(C)]
#[derive(Clone, Copy)]
struct InputEvent {
    time: Timeval,
    r#type: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

/// Create the uinput virtual device with all enabled key codes registered.
pub fn create_virtual_device(config: &Config) -> Result<OwnedFd> {
    let fd = open(
        c"/dev/uinput",
        OFlag::O_WRONLY | OFlag::O_NONBLOCK,
        Mode::empty(),
    )
    .context("failed to open /dev/uinput")?;

    let raw_fd = fd.as_raw_fd();

    // Enable EV_KEY and EV_SYN
    unsafe {
        ui_set_evbit(raw_fd, EV_SYN as _).context("UI_SET_EVBIT EV_SYN")?;
        ui_set_evbit(raw_fd, EV_KEY as _).context("UI_SET_EVBIT EV_KEY")?;
    }

    // Register all enabled key codes
    let key_codes = config.enabled_key_codes();
    for code in &key_codes {
        unsafe {
            ui_set_keybit(raw_fd, *code as _).context("UI_SET_KEYBIT")?;
        }
    }
    debug!(count = key_codes.len(), "registered key codes");

    // Setup device identity
    let mut setup = UinputSetup {
        id: InputId {
            bustype: 0x06, // BUS_VIRTUAL
            vendor: 0x0001,
            product: 0x0001,
            version: 1,
        },
        name: [0u8; 80],
        ff_effects_max: 0,
    };
    let dev_name = b"MagicBook Touchpad Gestures";
    setup.name[..dev_name.len()].copy_from_slice(dev_name);

    unsafe {
        ui_dev_setup(raw_fd, &setup).context("UI_DEV_SETUP")?;
        ui_dev_create(raw_fd).context("UI_DEV_CREATE")?;
    }

    info!("created uinput virtual device");
    Ok(fd)
}

/// Emit a key press+release event.
pub fn emit_key(fd: BorrowedFd<'_>, key_code: u16) -> Result<()> {
    let zero_time = Timeval { tv_sec: 0, tv_usec: 0 };

    let events = [
        // Key press
        InputEvent { time: zero_time, r#type: EV_KEY, code: key_code, value: 1 },
        // Key release
        InputEvent { time: zero_time, r#type: EV_KEY, code: key_code, value: 0 },
        // Sync
        InputEvent { time: zero_time, r#type: EV_SYN, code: SYN_REPORT, value: 0 },
    ];

    for event in &events {
        let bytes = unsafe {
            std::slice::from_raw_parts(event as *const _ as *const u8, mem::size_of::<InputEvent>())
        };
        write(fd, bytes).context("failed to write input_event")?;
    }

    debug!(key_code, "emitted key event");
    Ok(())
}

/// Destroy the uinput virtual device.
pub fn destroy_device(fd: &OwnedFd) -> Result<()> {
    unsafe {
        ui_dev_destroy(fd.as_raw_fd()).context("UI_DEV_DESTROY")?;
    }
    info!("destroyed uinput virtual device");
    Ok(())
}
