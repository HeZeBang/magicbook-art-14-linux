use common::{GestureId, REPORT_ID};

/// Decode a 9-byte HID packet into a gesture event.
/// Returns None if the packet is not a gesture report.
pub fn decode_gesture(packet: &[u8; 9]) -> Option<GestureId> {
    if packet[0] != REPORT_ID {
        return None;
    }

    match (packet[1], packet[2]) {
        (0x03, 0x01) => Some(GestureId::BrightnessUp),
        (0x03, 0x02) => Some(GestureId::BrightnessDown),
        (0x04, 0x01) => Some(GestureId::VolumeUp),
        (0x04, 0x02) => Some(GestureId::VolumeDown),
        (0x06, _) => Some(GestureId::KnuckleScreenshot),
        (0x07, _) => Some(GestureId::KnuckleScreenrecord),
        (0x08, _) => Some(GestureId::CornerLeft),
        (0x09, _) => Some(GestureId::CornerRight),
        (0x0A, _) => Some(GestureId::TwoFingerSwipe),
        _ => None,
    }
}
