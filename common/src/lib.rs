use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const REPORT_ID: u8 = 0x0E;
pub const PACKET_SIZE: usize = 9;
pub const TARGET_HWID: &str = "TOPS0102";

pub const DEFAULT_CONFIG_PATH: &str = "/etc/magicbook-touchpad/config.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureId {
    BrightnessUp,
    BrightnessDown,
    VolumeUp,
    VolumeDown,
    KnuckleScreenshot,
    KnuckleScreenrecord,
    CornerLeft,
    CornerRight,
    TwoFingerSwipe,
}

impl GestureId {
    pub const ALL: &[GestureId] = &[
        GestureId::BrightnessUp,
        GestureId::BrightnessDown,
        GestureId::VolumeUp,
        GestureId::VolumeDown,
        GestureId::KnuckleScreenshot,
        GestureId::KnuckleScreenrecord,
        GestureId::CornerLeft,
        GestureId::CornerRight,
        GestureId::TwoFingerSwipe,
    ];

    /// HID command byte used to enable/disable this gesture on the hardware.
    pub fn hid_cmd_byte(self) -> u8 {
        match self {
            GestureId::BrightnessUp | GestureId::BrightnessDown => 0x03,
            GestureId::VolumeUp | GestureId::VolumeDown => 0x04,
            GestureId::KnuckleScreenshot => 0x06,
            GestureId::KnuckleScreenrecord => 0x07,
            GestureId::CornerLeft => 0x08,
            GestureId::CornerRight => 0x09,
            GestureId::TwoFingerSwipe => 0x0A,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            GestureId::BrightnessUp => "brightness_up",
            GestureId::BrightnessDown => "brightness_down",
            GestureId::VolumeUp => "volume_up",
            GestureId::VolumeDown => "volume_down",
            GestureId::KnuckleScreenshot => "knuckle_screenshot",
            GestureId::KnuckleScreenrecord => "knuckle_screenrecord",
            GestureId::CornerLeft => "corner_left",
            GestureId::CornerRight => "corner_right",
            GestureId::TwoFingerSwipe => "two_finger_swipe",
        }
    }

    pub fn from_name(name: &str) -> Option<GestureId> {
        match name {
            "brightness_up" => Some(GestureId::BrightnessUp),
            "brightness_down" => Some(GestureId::BrightnessDown),
            "volume_up" => Some(GestureId::VolumeUp),
            "volume_down" => Some(GestureId::VolumeDown),
            "knuckle_screenshot" => Some(GestureId::KnuckleScreenshot),
            "knuckle_screenrecord" => Some(GestureId::KnuckleScreenrecord),
            "corner_left" => Some(GestureId::CornerLeft),
            "corner_right" => Some(GestureId::CornerRight),
            "two_finger_swipe" => Some(GestureId::TwoFingerSwipe),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GestureMapping {
    pub enabled: bool,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceConfig {
    pub sensitivity: u8,
    pub vibration: u8,
}

impl Default for DeviceConfig {
    fn default() -> Self {
        Self {
            sensitivity: 1,
            vibration: 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub device: DeviceConfig,
    pub gestures: HashMap<String, GestureMapping>,
}

impl Default for Config {
    fn default() -> Self {
        let mut gestures = HashMap::new();
        gestures.insert(
            "brightness_up".into(),
            GestureMapping { enabled: true, key: "KEY_BRIGHTNESSUP".into() },
        );
        gestures.insert(
            "brightness_down".into(),
            GestureMapping { enabled: true, key: "KEY_BRIGHTNESSDOWN".into() },
        );
        gestures.insert(
            "volume_up".into(),
            GestureMapping { enabled: true, key: "KEY_VOLUMEUP".into() },
        );
        gestures.insert(
            "volume_down".into(),
            GestureMapping { enabled: true, key: "KEY_VOLUMEDOWN".into() },
        );
        gestures.insert(
            "knuckle_screenshot".into(),
            GestureMapping { enabled: true, key: "KEY_SYSRQ".into() },
        );
        gestures.insert(
            "knuckle_screenrecord".into(),
            GestureMapping { enabled: true, key: "KEY_F14".into() },
        );
        gestures.insert(
            "corner_left".into(),
            GestureMapping { enabled: true, key: "KEY_F15".into() },
        );
        gestures.insert(
            "corner_right".into(),
            GestureMapping { enabled: true, key: "KEY_F16".into() },
        );
        gestures.insert(
            "two_finger_swipe".into(),
            GestureMapping { enabled: true, key: "KEY_F17".into() },
        );
        Self {
            device: DeviceConfig::default(),
            gestures,
        }
    }
}

impl Config {
    pub fn gesture(&self, id: GestureId) -> Option<&GestureMapping> {
        self.gestures.get(id.name())
    }

    pub fn enabled_key_codes(&self) -> Vec<u16> {
        self.gestures
            .values()
            .filter(|m| m.enabled)
            .filter_map(|m| key_name_to_code(&m.key))
            .collect()
    }
}

/// Map a Linux KEY_xxx name to its numeric event code.
pub fn key_name_to_code(name: &str) -> Option<u16> {
    KEY_MAP.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// Map a numeric event code back to its KEY_xxx name.
pub fn key_code_to_name(code: u16) -> Option<&'static str> {
    KEY_MAP.iter().find(|(_, c)| *c == code).map(|(n, _)| *n)
}

/// Subset of Linux input event codes relevant to this project.
/// Full list in linux/input-event-codes.h — we include media keys, function keys, and common keys.
pub static KEY_MAP: &[(&str, u16)] = &[
    // Function keys
    ("KEY_F1", 59),
    ("KEY_F2", 60),
    ("KEY_F3", 61),
    ("KEY_F4", 62),
    ("KEY_F5", 63),
    ("KEY_F6", 64),
    ("KEY_F7", 65),
    ("KEY_F8", 66),
    ("KEY_F9", 67),
    ("KEY_F10", 68),
    ("KEY_F11", 87),
    ("KEY_F12", 88),
    ("KEY_F13", 183),
    ("KEY_F14", 184),
    ("KEY_F15", 185),
    ("KEY_F16", 186),
    ("KEY_F17", 187),
    ("KEY_F18", 188),
    ("KEY_F19", 189),
    ("KEY_F20", 190),
    ("KEY_F21", 191),
    ("KEY_F22", 192),
    ("KEY_F23", 193),
    ("KEY_F24", 194),
    // Media / special
    ("KEY_MUTE", 113),
    ("KEY_VOLUMEDOWN", 114),
    ("KEY_VOLUMEUP", 115),
    ("KEY_POWER", 116),
    ("KEY_PAUSE", 119),
    ("KEY_STOP", 128),
    ("KEY_PLAYPAUSE", 164),
    ("KEY_NEXTSONG", 163),
    ("KEY_PREVIOUSSONG", 165),
    ("KEY_BRIGHTNESSDOWN", 224),
    ("KEY_BRIGHTNESSUP", 225),
    ("KEY_SYSRQ", 99),
    ("KEY_SLEEP", 142),
    ("KEY_WAKEUP", 143),
    ("KEY_MICMUTE", 248),
    ("KEY_RFKILL", 247),
    // Common modifier/nav keys (for completeness)
    ("KEY_ESC", 1),
    ("KEY_ENTER", 28),
    ("KEY_SPACE", 57),
    ("KEY_TAB", 15),
    ("KEY_BACKSPACE", 14),
    ("KEY_DELETE", 111),
    ("KEY_HOME", 102),
    ("KEY_END", 107),
    ("KEY_PAGEUP", 104),
    ("KEY_PAGEDOWN", 109),
    ("KEY_UP", 103),
    ("KEY_DOWN", 108),
    ("KEY_LEFT", 105),
    ("KEY_RIGHT", 106),
    ("KEY_LEFTCTRL", 29),
    ("KEY_RIGHTCTRL", 97),
    ("KEY_LEFTSHIFT", 42),
    ("KEY_RIGHTSHIFT", 54),
    ("KEY_LEFTALT", 56),
    ("KEY_RIGHTALT", 100),
    ("KEY_LEFTMETA", 125),
    ("KEY_RIGHTMETA", 126),
    ("KEY_PRINT", 210),
    ("KEY_SCREENLOCK", 152),
    ("KEY_PROG1", 148),
    ("KEY_PROG2", 149),
    ("KEY_PROG3", 202),
    ("KEY_PROG4", 203),
];
