//! Virtual-key mapping, shortcut normalization, key categories, and ANSI keyboard layout.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCategory {
    Letter,
    Digit,
    EditNav,
    Modifier,
    Symbol,
    Function,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
    Thumb,
    Other,
}

/// Maps a Windows virtual-key code (and whether it's an extended key) to a canonical key ID.
#[cfg(windows)]
pub fn vk_to_key_id(vk: u32, extended: bool) -> Option<&'static str> {
    match vk {
        // Letters A-Z
        0x41 => Some("A"),
        0x42 => Some("B"),
        0x43 => Some("C"),
        0x44 => Some("D"),
        0x45 => Some("E"),
        0x46 => Some("F"),
        0x47 => Some("G"),
        0x48 => Some("H"),
        0x49 => Some("I"),
        0x4A => Some("J"),
        0x4B => Some("K"),
        0x4C => Some("L"),
        0x4D => Some("M"),
        0x4E => Some("N"),
        0x4F => Some("O"),
        0x50 => Some("P"),
        0x51 => Some("Q"),
        0x52 => Some("R"),
        0x53 => Some("S"),
        0x54 => Some("T"),
        0x55 => Some("U"),
        0x56 => Some("V"),
        0x57 => Some("W"),
        0x58 => Some("X"),
        0x59 => Some("Y"),
        0x5A => Some("Z"),

        // Top-row digits 0-9
        0x30 => Some("0"),
        0x31 => Some("1"),
        0x32 => Some("2"),
        0x33 => Some("3"),
        0x34 => Some("4"),
        0x35 => Some("5"),
        0x36 => Some("6"),
        0x37 => Some("7"),
        0x38 => Some("8"),
        0x39 => Some("9"),

        // Numpad
        0x60 => Some("Num0"),
        0x61 => Some("Num1"),
        0x62 => Some("Num2"),
        0x63 => Some("Num3"),
        0x64 => Some("Num4"),
        0x65 => Some("Num5"),
        0x66 => Some("Num6"),
        0x67 => Some("Num7"),
        0x68 => Some("Num8"),
        0x69 => Some("Num9"),
        0x6A => Some("Num*"),
        0x6B => Some("Num+"),
        0x6D => Some("Num-"),
        0x6E => Some("Num."),
        0x6F => Some("Num/"),

        // Function keys
        0x70 => Some("F1"),
        0x71 => Some("F2"),
        0x72 => Some("F3"),
        0x73 => Some("F4"),
        0x74 => Some("F5"),
        0x75 => Some("F6"),
        0x76 => Some("F7"),
        0x77 => Some("F8"),
        0x78 => Some("F9"),
        0x79 => Some("F10"),
        0x7A => Some("F11"),
        0x7B => Some("F12"),

        // Core editing & navigation
        0x08 => Some("Backspace"),
        0x09 => Some("Tab"),
        0x0D => Some(if extended { "NumEnter" } else { "Enter" }),
        0x1B => Some("Esc"),
        0x20 => Some("Space"),
        0x14 => Some("CapsLock"),
        0x21 => Some("PageUp"),
        0x22 => Some("PageDown"),
        0x23 => Some("End"),
        0x24 => Some("Home"),
        0x25 => Some("Left"),
        0x26 => Some("Up"),
        0x27 => Some("Right"),
        0x28 => Some("Down"),
        0x2C => Some("PrtSc"),
        0x2D => Some("Insert"),
        0x2E => Some("Delete"),

        // Modifiers
        0xA0 | 0x10 => Some("LShift"),
        0xA1 => Some("RShift"),
        0xA2 | 0x11 => Some("LCtrl"),
        0xA3 => Some("RCtrl"),
        0xA4 | 0x12 => Some("LAlt"),
        0xA5 => Some("RAlt"),
        0x5B => Some("LWin"),
        0x5C => Some("RWin"),
        0x5D => Some("Menu"),

        // OEM Punctuation (US ANSI)
        0xBA => Some(";"),
        0xBB => Some("="),
        0xBC => Some(","),
        0xBD => Some("-"),
        0xBE => Some("."),
        0xBF => Some("/"),
        0xC0 => Some("`"),
        0xDB => Some("["),
        0xDC => Some("\\"),
        0xDD => Some("]"),
        0xDE => Some("'"),

        // Lock & Media
        0x90 => Some("NumLock"),
        0x91 => Some("ScrollLock"),
        0xAD => Some("Mute"),
        0xAE => Some("VolDown"),
        0xAF => Some("VolUp"),
        0xB0 => Some("MediaNext"),
        0xB1 => Some("MediaPrev"),
        0xB3 => Some("MediaPlay"),

        _ => None,
    }
}

#[cfg(windows)]
pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(
        vk,
        0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5
    )
}

/// Maps a macOS Carbon virtual keycode (`CGKeyCode`) to a canonical key ID.
#[cfg(target_os = "macos")]
pub fn mac_keycode_to_key_id(code: u16) -> Option<&'static str> {
    match code {
        0x00 => Some("A"),
        0x01 => Some("S"),
        0x02 => Some("D"),
        0x03 => Some("F"),
        0x04 => Some("H"),
        0x05 => Some("G"),
        0x06 => Some("Z"),
        0x07 => Some("X"),
        0x08 => Some("C"),
        0x09 => Some("V"),
        0x0B => Some("B"),
        0x0C => Some("Q"),
        0x0D => Some("W"),
        0x0E => Some("E"),
        0x0F => Some("R"),
        0x10 => Some("Y"),
        0x11 => Some("T"),
        0x12 => Some("1"),
        0x13 => Some("2"),
        0x14 => Some("3"),
        0x15 => Some("4"),
        0x16 => Some("6"),
        0x17 => Some("5"),
        0x18 => Some("="),
        0x19 => Some("9"),
        0x1A => Some("7"),
        0x1B => Some("-"),
        0x1C => Some("8"),
        0x1D => Some("0"),
        0x1E => Some("]"),
        0x1F => Some("O"),
        0x20 => Some("U"),
        0x21 => Some("["),
        0x22 => Some("I"),
        0x23 => Some("P"),
        0x24 => Some("Enter"),
        0x25 => Some("L"),
        0x26 => Some("J"),
        0x27 => Some("'"),
        0x28 => Some("K"),
        0x29 => Some(";"),
        0x2A => Some("\\"),
        0x2B => Some(","),
        0x2C => Some("/"),
        0x2D => Some("N"),
        0x2E => Some("M"),
        0x2F => Some("."),
        0x30 => Some("Tab"),
        0x31 => Some("Space"),
        0x32 => Some("`"),
        0x33 => Some("Backspace"),
        0x35 => Some("Esc"),
        0x36 => Some("RWin"),
        0x37 => Some("LWin"),
        0x38 => Some("LShift"),
        0x39 => Some("CapsLock"),
        0x3A => Some("LAlt"),
        0x3B => Some("LCtrl"),
        0x3C => Some("RShift"),
        0x3D => Some("RAlt"),
        0x3E => Some("RCtrl"),
        0x4C => Some("NumEnter"),
        0x60 => Some("F5"),
        0x61 => Some("F6"),
        0x62 => Some("F7"),
        0x63 => Some("F3"),
        0x64 => Some("F8"),
        0x65 => Some("F9"),
        0x67 => Some("F11"),
        0x6D => Some("F10"),
        0x6F => Some("F12"),
        0x72 => Some("Insert"),
        0x73 => Some("Home"),
        0x74 => Some("PageUp"),
        0x75 => Some("Delete"),
        0x76 => Some("F4"),
        0x77 => Some("End"),
        0x78 => Some("F2"),
        0x79 => Some("PageDown"),
        0x7A => Some("F1"),
        0x7B => Some("Left"),
        0x7C => Some("Right"),
        0x7D => Some("Down"),
        0x7E => Some("Up"),
        _ => None,
    }
}

/// Maps a Linux X11 evdev keycode (`evdev + 8`) to a canonical key ID.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn x11_keycode_to_key_id(kc: u8) -> Option<&'static str> {
    match kc {
        9 => Some("Esc"),
        10 => Some("1"),
        11 => Some("2"),
        12 => Some("3"),
        13 => Some("4"),
        14 => Some("5"),
        15 => Some("6"),
        16 => Some("7"),
        17 => Some("8"),
        18 => Some("9"),
        19 => Some("0"),
        20 => Some("-"),
        21 => Some("="),
        22 => Some("Backspace"),
        23 => Some("Tab"),
        24 => Some("Q"),
        25 => Some("W"),
        26 => Some("E"),
        27 => Some("R"),
        28 => Some("T"),
        29 => Some("Y"),
        30 => Some("U"),
        31 => Some("I"),
        32 => Some("O"),
        33 => Some("P"),
        34 => Some("["),
        35 => Some("]"),
        36 => Some("Enter"),
        37 => Some("LCtrl"),
        38 => Some("A"),
        39 => Some("S"),
        40 => Some("D"),
        41 => Some("F"),
        42 => Some("G"),
        43 => Some("H"),
        44 => Some("J"),
        45 => Some("K"),
        46 => Some("L"),
        47 => Some(";"),
        48 => Some("'"),
        49 => Some("`"),
        50 => Some("LShift"),
        51 => Some("\\"),
        52 => Some("Z"),
        53 => Some("X"),
        54 => Some("C"),
        55 => Some("V"),
        56 => Some("B"),
        57 => Some("N"),
        58 => Some("M"),
        59 => Some(","),
        60 => Some("."),
        61 => Some("/"),
        62 => Some("RShift"),
        64 => Some("LAlt"),
        65 => Some("Space"),
        66 => Some("CapsLock"),
        67 => Some("F1"),
        68 => Some("F2"),
        69 => Some("F3"),
        70 => Some("F4"),
        71 => Some("F5"),
        72 => Some("F6"),
        73 => Some("F7"),
        74 => Some("F8"),
        75 => Some("F9"),
        76 => Some("F10"),
        95 => Some("F11"),
        96 => Some("F12"),
        104 => Some("NumEnter"),
        105 => Some("RCtrl"),
        108 => Some("RAlt"),
        110 => Some("Home"),
        111 => Some("Up"),
        112 => Some("PageUp"),
        113 => Some("Left"),
        114 => Some("Right"),
        115 => Some("End"),
        116 => Some("Down"),
        117 => Some("PageDown"),
        118 => Some("Insert"),
        119 => Some("Delete"),
        133 => Some("LWin"),
        134 => Some("RWin"),
        135 => Some("Menu"),
        _ => None,
    }
}

/// Builds a canonical shortcut string when at least one non-Shift modifier is active.
pub fn format_shortcut_with_meta(
    ctrl: bool,
    alt: bool,
    shift: bool,
    meta: bool,
    meta_label: &'static str,
    key_id: &str,
) -> Option<String> {
    if !ctrl && !alt && !meta {
        return None;
    }
    let mut parts = Vec::with_capacity(5);
    if ctrl {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    if meta {
        parts.push(meta_label);
    }
    parts.push(short_display_name(key_id));
    Some(parts.join("+"))
}

/// Builds a canonical shortcut string (e.g. `Ctrl+C`, `Ctrl+Shift+V`, `Alt+Tab`)
/// when at least one non-Shift modifier (Ctrl, Alt, or Win) is active.
#[allow(dead_code)]
pub fn format_shortcut(
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    key_id: &str,
) -> Option<String> {
    format_shortcut_with_meta(ctrl, alt, shift, win, "Win", key_id)
}

/// Concise label for display in rankings and shortcut badges.
pub fn short_display_name(key_id: &str) -> &str {
    match key_id {
        "Backspace" => "Bksp",
        "CapsLock" => "Caps",
        "LShift" => "LShift",
        "RShift" => "RShift",
        "LCtrl" => "LCtrl",
        "RCtrl" => "RCtrl",
        "LAlt" => "LAlt",
        "RAlt" => "RAlt",
        "LWin" => "Win",
        "RWin" => "RWin",
        "PageUp" => "PgUp",
        "PageDown" => "PgDn",
        "Delete" => "Del",
        "Insert" => "Ins",
        "NumEnter" => "Enter",
        other => other,
    }
}

pub fn categorize_key(key_id: &str) -> KeyCategory {
    if key_id.len() == 1 {
        let b = key_id.as_bytes()[0];
        if b.is_ascii_uppercase() {
            return KeyCategory::Letter;
        }
        if b.is_ascii_digit() {
            return KeyCategory::Digit;
        }
        return KeyCategory::Symbol;
    }
    match key_id {
        "Num0" | "Num1" | "Num2" | "Num3" | "Num4" | "Num5" | "Num6" | "Num7" | "Num8"
        | "Num9" => KeyCategory::Digit,
        "Num*" | "Num+" | "Num-" | "Num." | "Num/" => KeyCategory::Symbol,
        "LCtrl" | "RCtrl" | "LShift" | "RShift" | "LAlt" | "RAlt" | "LWin" | "RWin" | "Menu" => {
            KeyCategory::Modifier
        }
        "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12"
        | "Esc" | "PrtSc" | "NumLock" | "ScrollLock" | "Mute" | "VolDown" | "VolUp"
        | "MediaNext" | "MediaPrev" | "MediaPlay" => KeyCategory::Function,
        _ => KeyCategory::EditNav,
    }
}

pub fn key_hand(key_id: &str) -> Hand {
    match key_id {
        "Space" => Hand::Thumb,
        "`" | "1" | "2" | "3" | "4" | "5" | "Tab" | "Q" | "W" | "E" | "R" | "T" | "CapsLock"
        | "A" | "S" | "D" | "F" | "G" | "LShift" | "Z" | "X" | "C" | "V" | "B" | "LCtrl"
        | "LWin" | "LAlt" | "Esc" | "F1" | "F2" | "F3" | "F4" | "F5" => Hand::Left,
        "6" | "7" | "8" | "9" | "0" | "-" | "=" | "Backspace" | "Y" | "U" | "I" | "O" | "P"
        | "[" | "]" | "\\" | "H" | "J" | "K" | "L" | ";" | "'" | "Enter" | "NumEnter" | "N"
        | "M" | "," | "." | "/" | "RShift" | "RAlt" | "RWin" | "Menu" | "RCtrl" | "F6" | "F7"
        | "F8" | "F9" | "F10" | "F11" | "F12" | "Delete" | "Insert" | "Home" | "End"
        | "PageUp" | "PageDown" | "Up" | "Down" | "Left" | "Right" | "Num0" | "Num1" | "Num2"
        | "Num3" | "Num4" | "Num5" | "Num6" | "Num7" | "Num8" | "Num9" => Hand::Right,
        _ => Hand::Other,
    }
}

/// Keycap descriptor for rendering the interactive ANSI keyboard heatmap.
#[derive(Debug, Clone, Copy)]
pub struct KeyCapSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// Relative width in standard 1U key units.
    pub width: f32,
}

impl KeyCapSpec {
    pub const fn new(id: &'static str, label: &'static str, width: f32) -> Self {
        Self { id, label, width }
    }
}

/// Compact 75% ANSI keyboard layout (15U wide per row) with full F-row and arrows.
pub const KEYBOARD_ROWS: &[&[KeyCapSpec]] = &[
    // Row 0: Function row (total 15.0U)
    &[
        KeyCapSpec::new("Esc", "Esc", 1.2),
        KeyCapSpec::new("F1", "F1", 1.0),
        KeyCapSpec::new("F2", "F2", 1.0),
        KeyCapSpec::new("F3", "F3", 1.0),
        KeyCapSpec::new("F4", "F4", 1.0),
        KeyCapSpec::new("F5", "F5", 1.0),
        KeyCapSpec::new("F6", "F6", 1.0),
        KeyCapSpec::new("F7", "F7", 1.0),
        KeyCapSpec::new("F8", "F8", 1.0),
        KeyCapSpec::new("F9", "F9", 1.0),
        KeyCapSpec::new("F10", "F10", 1.0),
        KeyCapSpec::new("F11", "F11", 1.0),
        KeyCapSpec::new("F12", "F12", 1.0),
        KeyCapSpec::new("Delete", "Del", 1.8),
    ],
    // Row 1: Number row (total 15.0U)
    &[
        KeyCapSpec::new("`", "`", 1.0),
        KeyCapSpec::new("1", "1", 1.0),
        KeyCapSpec::new("2", "2", 1.0),
        KeyCapSpec::new("3", "3", 1.0),
        KeyCapSpec::new("4", "4", 1.0),
        KeyCapSpec::new("5", "5", 1.0),
        KeyCapSpec::new("6", "6", 1.0),
        KeyCapSpec::new("7", "7", 1.0),
        KeyCapSpec::new("8", "8", 1.0),
        KeyCapSpec::new("9", "9", 1.0),
        KeyCapSpec::new("0", "0", 1.0),
        KeyCapSpec::new("-", "-", 1.0),
        KeyCapSpec::new("=", "=", 1.0),
        KeyCapSpec::new("Backspace", "Bksp", 2.0),
    ],
    // Row 2: QWERTY row (total 15.0U)
    &[
        KeyCapSpec::new("Tab", "Tab", 1.5),
        KeyCapSpec::new("Q", "Q", 1.0),
        KeyCapSpec::new("W", "W", 1.0),
        KeyCapSpec::new("E", "E", 1.0),
        KeyCapSpec::new("R", "R", 1.0),
        KeyCapSpec::new("T", "T", 1.0),
        KeyCapSpec::new("Y", "Y", 1.0),
        KeyCapSpec::new("U", "U", 1.0),
        KeyCapSpec::new("I", "I", 1.0),
        KeyCapSpec::new("O", "O", 1.0),
        KeyCapSpec::new("P", "P", 1.0),
        KeyCapSpec::new("[", "[", 1.0),
        KeyCapSpec::new("]", "]", 1.0),
        KeyCapSpec::new("\\", "\\", 1.5),
    ],
    // Row 3: Home row (total 15.0U)
    &[
        KeyCapSpec::new("CapsLock", "Caps", 1.75),
        KeyCapSpec::new("A", "A", 1.0),
        KeyCapSpec::new("S", "S", 1.0),
        KeyCapSpec::new("D", "D", 1.0),
        KeyCapSpec::new("F", "F", 1.0),
        KeyCapSpec::new("G", "G", 1.0),
        KeyCapSpec::new("H", "H", 1.0),
        KeyCapSpec::new("J", "J", 1.0),
        KeyCapSpec::new("K", "K", 1.0),
        KeyCapSpec::new("L", "L", 1.0),
        KeyCapSpec::new(";", ";", 1.0),
        KeyCapSpec::new("'", "'", 1.0),
        KeyCapSpec::new("Enter", "Enter", 2.25),
    ],
    // Row 4: Shift row + Up arrow (total 15.0U)
    &[
        KeyCapSpec::new("LShift", "Shift", 2.25),
        KeyCapSpec::new("Z", "Z", 1.0),
        KeyCapSpec::new("X", "X", 1.0),
        KeyCapSpec::new("C", "C", 1.0),
        KeyCapSpec::new("V", "V", 1.0),
        KeyCapSpec::new("B", "B", 1.0),
        KeyCapSpec::new("N", "N", 1.0),
        KeyCapSpec::new("M", "M", 1.0),
        KeyCapSpec::new(",", ",", 1.0),
        KeyCapSpec::new(".", ".", 1.0),
        KeyCapSpec::new("/", "/", 1.0),
        KeyCapSpec::new("RShift", "Shift", 1.75),
        KeyCapSpec::new("Up", "↑", 1.0),
    ],
    // Row 5: Bottom row + Left/Down/Right arrows (total 15.0U)
    &[
        KeyCapSpec::new("LCtrl", "Ctrl", 1.25),
        KeyCapSpec::new("LWin", "Win", 1.25),
        KeyCapSpec::new("LAlt", "Alt", 1.25),
        KeyCapSpec::new("Space", "Space", 5.25),
        KeyCapSpec::new("RAlt", "Alt", 1.0),
        KeyCapSpec::new("RCtrl", "Ctrl", 1.0),
        KeyCapSpec::new("Left", "←", 1.0),
        KeyCapSpec::new("Down", "↓", 1.0),
        KeyCapSpec::new("Right", "→", 1.0),
        KeyCapSpec::new("Menu", "Fn", 1.0),
    ],
];

pub const ALPHABET: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_rows_have_balanced_width() {
        for (i, row) in KEYBOARD_ROWS.iter().enumerate() {
            let sum: f32 = row.iter().map(|k| k.width).sum();
            assert!(
                (sum - 15.0).abs() < 0.01,
                "row {i} width sum is {sum}, expected 15.0"
            );
        }
    }

    #[test]
    fn shortcut_formatting() {
        assert_eq!(format_shortcut(true, false, false, false, "C").as_deref(), Some("Ctrl+C"));
        assert_eq!(
            format_shortcut(true, false, true, false, "V").as_deref(),
            Some("Ctrl+Shift+V")
        );
        assert_eq!(format_shortcut(false, false, true, false, "A"), None);
    }
}
