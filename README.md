# magicbook-touchpad

Linux daemon for the Huawei MagicBook Art 14 (TOPS0102) touchpad gestures.

Reads raw HID reports from the touchpad via hidraw, decodes gestures, and emits standard Linux key events through uinput. The daemon only translates — it does not execute any commands. Desktop environments, keybind daemons (`keyd`, `actkbd`, etc.), or custom scripts respond to the emitted keys.

## Architecture

```
TOPS0102 Touchpad                              Linux Input Subsystem
     │                                                  ▲
 /dev/hidrawN                                  /dev/input/eventN
 (9-byte vendor HID)                           (standard key events)
     │                                                  │
     ▼                                                  │
┌────────────────────────────────────────────────────────┐
│               magicbook-touchpad (daemon)               │
│                                                        │
│  hidraw reader → gesture decoder → key mapper → uinput │
│       ▲                                  ▲             │
│       │                                  │             │
│  device init ◄── config (TOML) ◄── inotify watcher    │
└────────────────────────────────────────────────────────┘
```

## Supported Gestures

| Gesture | Default Key | Description |
|---------|-------------|-------------|
| `brightness_up` | `KEY_BRIGHTNESSUP` | Brightness swipe up |
| `brightness_down` | `KEY_BRIGHTNESSDOWN` | Brightness swipe down |
| `volume_up` | `KEY_VOLUMEUP` | Volume swipe up |
| `volume_down` | `KEY_VOLUMEDOWN` | Volume swipe down |
| `knuckle_screenshot` | `KEY_SYSRQ` | Knuckle double-tap (screenshot) |
| `knuckle_screenrecord` | `KEY_F14` | Knuckle double-tap (screenrecord) |
| `corner_left` | `KEY_F15` | Left corner tap |
| `corner_right` | `KEY_F16` | Right corner tap |
| `two_finger_swipe` | `KEY_F17` | Two-finger swipe |

Brightness and volume gestures map to standard media keys that work out of the box with most desktop environments. Other gestures map to high-numbered function keys (F14-F17) that don't conflict with physical keyboards — bind them to whatever action you like in your DE or keybind daemon.

## Installation

### Arch Linux (AUR / makepkg)

```bash
git clone https://github.com/HeZeBang/magicbook-art-14-linux.git
cd magicbook-art-14-linux/dist
makepkg -si
```

### Manual

```bash
cargo build --locked --release

sudo install -Dm755 target/release/magicbook-touchpad /usr/bin/magicbook-touchpad
sudo install -Dm755 target/release/magicbook-touchpad-ctl /usr/bin/magicbook-touchpad-ctl
sudo install -Dm644 dist/magicbook-touchpad.service /usr/lib/systemd/system/magicbook-touchpad.service
sudo install -Dm644 dist/99-magicbook-touchpad.rules /usr/lib/udev/rules.d/99-magicbook-touchpad.rules
sudo install -Dm644 dist/config.toml /etc/magicbook-touchpad/config.toml

sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
sudo systemctl daemon-reload
```

### Enable the service

```bash
sudo systemctl enable --now magicbook-touchpad
```

## Configuration

Config file: `/etc/magicbook-touchpad/config.toml`

Changes are picked up automatically via inotify — no need to restart the daemon.

```toml
[device]
sensitivity = 1   # 0 = low, 1 = high
vibration = 2     # 0 = low, 1 = medium, 2 = high

[gestures.brightness_up]
enabled = true
key = "KEY_BRIGHTNESSUP"

[gestures.knuckle_screenshot]
enabled = true
key = "KEY_SYSRQ"            # Change to any KEY_xxx you want

# ...
```

### CLI tool (May require sudo)

```bash
magicbook-touchpad-ctl get                              # Print current config
magicbook-touchpad-ctl set sensitivity 0                # Set sensitivity to low
magicbook-touchpad-ctl set vibration 1                  # Set vibration to medium
magicbook-touchpad-ctl enable knuckle_screenshot        # Enable a gesture
magicbook-touchpad-ctl disable corner_left              # Disable a gesture
magicbook-touchpad-ctl map knuckle_screenshot KEY_F20   # Remap a gesture
```

The CLI edits the config file directly. The daemon detects changes and reloads automatically.

## Verifying

```bash
# Check service status
sudo systemctl status magicbook-touchpad

# Watch daemon logs
journalctl -u magicbook-touchpad -f

# Monitor emitted key events (pick "MagicBook Touchpad Gestures" from the list)
sudo evtest
```

## Uninstall

```bash
# Arch Linux
sudo pacman -R magicbook-touchpad

# Manual
sudo systemctl disable --now magicbook-touchpad
sudo rm /usr/bin/magicbook-touchpad /usr/bin/magicbook-touchpad-ctl
sudo rm /usr/lib/systemd/system/magicbook-touchpad.service
sudo rm /usr/lib/udev/rules.d/99-magicbook-touchpad.rules
sudo rm -r /etc/magicbook-touchpad
sudo udevadm control --reload-rules
sudo systemctl daemon-reload
```

## Project Structure

```
├── common/          # Shared: gesture IDs, key code tables, config types
├── daemon/          # Main daemon (hidraw → decode → uinput)
├── ctl/             # CLI config editor (magicbook-touchpad-ctl)
└── dist/            # systemd unit, udev rules, default config, PKGBUILD
```

## License

MIT
