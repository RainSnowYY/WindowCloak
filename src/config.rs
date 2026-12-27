use std::fs;
use std::path::{Path, PathBuf};

/// 键盘修饰键位掩码（Ctrl / Alt / Shift / Win）。
#[derive(Copy, Clone, Debug, Eq, PartialEq, Default)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const NONE: Self = Self(0);
    pub const CTRL: Self = Self(1 << 0);
    pub const ALT: Self = Self(1 << 1);
    pub const SHIFT: Self = Self(1 << 2);
    pub const WIN: Self = Self(1 << 3);

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & 0x0F)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn to_win32_flags(self) -> u32 {
        let mut flags = 0u32;
        if self.contains(Self::ALT) {
            flags |= crate::win32::MOD_ALT;
        }
        if self.contains(Self::CTRL) {
            flags |= crate::win32::MOD_CONTROL;
        }
        if self.contains(Self::SHIFT) {
            flags |= crate::win32::MOD_SHIFT;
        }
        if self.contains(Self::WIN) {
            flags |= crate::win32::MOD_WIN;
        }
        flags
    }

    fn parts(self, lower: bool) -> Vec<&'static str> {
        let mut out = Vec::with_capacity(4);
        if self.contains(Self::CTRL) {
            out.push(if lower { "ctrl" } else { "Ctrl" });
        }
        if self.contains(Self::ALT) {
            out.push(if lower { "alt" } else { "Alt" });
        }
        if self.contains(Self::SHIFT) {
            out.push(if lower { "shift" } else { "Shift" });
        }
        if self.contains(Self::WIN) {
            out.push(if lower { "win" } else { "Win" });
        }
        out
    }
}

/// 可绑定的鼠标功能键。
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MouseButton {
    Back,
    Forward,
    Middle,
}

impl MouseButton {
    pub const fn to_code(self) -> u8 {
        match self {
            Self::Back => 1,
            Self::Forward => 2,
            Self::Middle => 3,
        }
    }

    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Back),
            2 => Some(Self::Forward),
            3 => Some(Self::Middle),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Back => "鼠标后侧键",
            Self::Forward => "鼠标前侧键",
            Self::Middle => "鼠标中键",
        }
    }

    const fn slug(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Middle => "middle",
        }
    }

    fn from_slug(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "back" => Some(Self::Back),
            "forward" => Some(Self::Forward),
            "middle" => Some(Self::Middle),
            _ => None,
        }
    }
}

/// 统一的快捷键绑定：支持鼠标功能键（可选修饰键）或键盘快捷键。
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Binding {
    Mouse {
        button: MouseButton,
        mods: Modifiers,
    },
    Key {
        vk: u16,
        mods: Modifiers,
    },
}

impl Binding {
    pub const DEFAULT_CLOAK: Self = Self::Mouse {
        button: MouseButton::Back,
        mods: Modifiers::NONE,
    };
    pub const DEFAULT_SWITCH: Self = Self::Mouse {
        button: MouseButton::Forward,
        mods: Modifiers::NONE,
    };

    /// 将鼠标绑定压缩为 u16 供低级鼠标钩子零锁读取（0 表示非鼠标绑定）。
    pub const fn pack_mouse_atomic(self) -> u16 {
        match self {
            Self::Mouse { button, mods } => (button.to_code() as u16) | ((mods.bits() as u16) << 8),
            Self::Key { .. } => 0,
        }
    }

    pub const fn unpack_mouse_atomic(packed: u16) -> Option<(MouseButton, Modifiers)> {
        if packed == 0 {
            return None;
        }
        let Some(button) = MouseButton::from_code((packed & 0xFF) as u8) else {
            return None;
        };
        Some((button, Modifiers::from_bits((packed >> 8) as u8)))
    }

    /// 打包进 PostMessage 的 WPARAM（高 16 位：kind=1 鼠标 / 2 键盘 + mods；低 16 位：button code 或 vk）。
    pub const fn pack_msg(self) -> usize {
        match self {
            Self::Mouse { button, mods } => {
                (1usize << 24) | ((mods.bits() as usize) << 16) | (button.to_code() as usize)
            }
            Self::Key { vk, mods } => {
                (2usize << 24) | ((mods.bits() as usize) << 16) | (vk as usize)
            }
        }
    }

    pub const fn unpack_msg(val: usize) -> Option<Self> {
        let kind = (val >> 24) & 0xFF;
        let mods = Modifiers::from_bits(((val >> 16) & 0xFF) as u8);
        let low = (val & 0xFFFF) as u16;
        match kind {
            1 => {
                let Some(button) = MouseButton::from_code(low as u8) else {
                    return None;
                };
                Some(Self::Mouse { button, mods })
            }
            2 => Some(Self::Key { vk: low, mods }),
            _ => None,
        }
    }

    pub fn display_label(self) -> String {
        match self {
            Self::Mouse { button, mods } => {
                let mut parts = mods.parts(false);
                parts.push(button.label());
                parts.join(" + ")
            }
            Self::Key { vk, mods } => {
                let mut parts: Vec<String> = mods.parts(false).into_iter().map(str::to_owned).collect();
                parts.push(vk_name(vk));
                parts.join(" + ")
            }
        }
    }

    pub fn serialize(self) -> String {
        match self {
            Self::Mouse { button, mods } => {
                let mut parts = mods.parts(true);
                parts.push(button.slug());
                format!("mouse:{}", parts.join("+"))
            }
            Self::Key { vk, mods } => {
                let mut parts: Vec<String> = mods.parts(true).into_iter().map(str::to_owned).collect();
                parts.push(vk_token(vk));
                format!("key:{}", parts.join("+"))
            }
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let (kind, body) = raw.trim().split_once(':')?;
        let tokens: Vec<&str> = body.split('+').map(str::trim).filter(|t| !t.is_empty()).collect();
        if tokens.is_empty() {
            return None;
        }
        let mut mods = Modifiers::NONE;
        for &tok in &tokens[..tokens.len() - 1] {
            match tok.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods = mods.union(Modifiers::CTRL),
                "alt" => mods = mods.union(Modifiers::ALT),
                "shift" => mods = mods.union(Modifiers::SHIFT),
                "win" | "super" => mods = mods.union(Modifiers::WIN),
                _ => return None,
            }
        }
        let last = tokens[tokens.len() - 1];
        match kind.trim().to_ascii_lowercase().as_str() {
            "mouse" => Some(Self::Mouse {
                button: MouseButton::from_slug(last)?,
                mods,
            }),
            "key" => {
                let vk = parse_vk_token(last)?;
                if is_modifier_vk(vk) || (mods.is_empty() && !is_standalone_vk_allowed(vk)) {
                    return None;
                }
                Some(Self::Key { vk, mods })
            }
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BindingPreset {
    BackCloakForwardSwitch,
    ForwardCloakBackSwitch,
    Custom,
}

pub const fn is_modifier_vk(vk: u16) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

pub const fn is_standalone_vk_allowed(vk: u16) -> bool {
    matches!(vk, 0x13 | 0x21..=0x24 | 0x2C..=0x2E | 0x60..=0x6F | 0x70..=0x87 | 0x91)
}

fn vk_name(vk: u16) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x13 => "Pause".into(),
        0x20 => "Space".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2C => "PrtSc".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x91 => "ScrollLock".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("VK_{vk:02X}"),
    }
}

fn vk_token(vk: u16) -> String {
    match vk {
        0xBA => "Semicolon".into(),
        0xBB => "Equal".into(),
        0xBC => "Comma".into(),
        0xBD => "Minus".into(),
        0xBE => "Period".into(),
        0xBF => "Slash".into(),
        0xC0 => "Grave".into(),
        0xDB => "LBracket".into(),
        0xDC => "Backslash".into(),
        0xDD => "RBracket".into(),
        0xDE => "Quote".into(),
        _ => vk_name(vk),
    }
}

fn parse_vk_token(token: &str) -> Option<u16> {
    if token.len() == 1 {
        let b = token.as_bytes()[0].to_ascii_uppercase();
        if b.is_ascii_digit() || b.is_ascii_uppercase() {
            return Some(u16::from(b));
        }
    }
    let up = token.to_ascii_uppercase();
    if let Some(n) = up.strip_prefix('F').and_then(|s| s.parse::<u16>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n);
    }
    if let Some(n) = up.strip_prefix("NUM").and_then(|s| s.parse::<u16>().ok())
        && n <= 9
    {
        return Some(0x60 + n);
    }
    if let Some(hex) = up.strip_prefix("VK_") {
        let vk = u16::from_str_radix(hex, 16).ok()?;
        return (1..=0xFE).contains(&vk).then_some(vk);
    }
    match up.as_str() {
        "BACKSPACE" => Some(0x08),
        "TAB" => Some(0x09),
        "ENTER" => Some(0x0D),
        "PAUSE" => Some(0x13),
        "SPACE" => Some(0x20),
        "PAGEUP" => Some(0x21),
        "PAGEDOWN" => Some(0x22),
        "END" => Some(0x23),
        "HOME" => Some(0x24),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "PRTSC" => Some(0x2C),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        "SCROLLLOCK" => Some(0x91),
        "SEMICOLON" => Some(0xBA),
        "EQUAL" => Some(0xBB),
        "COMMA" => Some(0xBC),
        "MINUS" => Some(0xBD),
        "PERIOD" => Some(0xBE),
        "SLASH" => Some(0xBF),
        "GRAVE" => Some(0xC0),
        "LBRACKET" => Some(0xDB),
        "BACKSLASH" => Some(0xDC),
        "RBRACKET" => Some(0xDD),
        "QUOTE" => Some(0xDE),
        _ => None,
    }
}

/// 窗口清晰度百分比（15..=95，数值越小越透明）。
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct OpacityPercent(u8);

impl OpacityPercent {
    pub const MIN: u8 = 15;
    pub const MAX: u8 = 95;
    pub const DEFAULT: Self = Self(45);

    pub fn clamped(value: u8) -> Self {
        Self(value.clamp(Self::MIN, Self::MAX))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn to_alpha(self) -> u8 {
        let scaled = (u16::from(self.0) * 255 + 50) / 100;
        u8::try_from(scaled.min(255)).expect("scaled alpha fits u8")
    }

    pub fn stepped(self, delta_percent: i16) -> Self {
        let next = (i16::from(self.0) + delta_percent)
            .clamp(i16::from(Self::MIN), i16::from(Self::MAX));
        Self(u8::try_from(next).expect("clamped percent fits u8"))
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub opacity: OpacityPercent,
    pub cloak_binding: Binding,
    pub switch_binding: Binding,
    pub switch_window_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            opacity: OpacityPercent::DEFAULT,
            cloak_binding: Binding::DEFAULT_CLOAK,
            switch_binding: Binding::DEFAULT_SWITCH,
            switch_window_enabled: true,
        }
    }
}

impl Config {
    pub fn preset(&self) -> BindingPreset {
        match (self.cloak_binding, self.switch_binding) {
            (Binding::DEFAULT_CLOAK, Binding::DEFAULT_SWITCH) => {
                BindingPreset::BackCloakForwardSwitch
            }
            (Binding::DEFAULT_SWITCH, Binding::DEFAULT_CLOAK) => {
                BindingPreset::ForwardCloakBackSwitch
            }
            _ => BindingPreset::Custom,
        }
    }

    pub fn apply_side_button_preset(&mut self, forward_cloaks: bool) {
        if forward_cloaks {
            self.cloak_binding = Binding::DEFAULT_SWITCH;
            self.switch_binding = Binding::DEFAULT_CLOAK;
        } else {
            self.cloak_binding = Binding::DEFAULT_CLOAK;
            self.switch_binding = Binding::DEFAULT_SWITCH;
        }
    }

    pub fn default_path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join("cloak.cfg")))
            .unwrap_or_else(|| PathBuf::from("cloak.cfg"))
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path).map_or_else(|_| Self::default(), |t| Self::parse(&t))
    }

    pub fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        let mut legacy_forward: Option<bool> = None;
        let mut has_new = false;

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let val = val.trim();
            match key.trim() {
                "opacity" => {
                    if let Ok(pct) = val.parse::<u16>() {
                        cfg.opacity = OpacityPercent::clamped(pct.min(255) as u8);
                    }
                }
                "side_button" => match val {
                    "forward" => legacy_forward = Some(true),
                    "back" => legacy_forward = Some(false),
                    _ => {}
                },
                "cloak_hotkey" => {
                    if let Some(b) = Binding::parse(val) {
                        cfg.cloak_binding = b;
                        has_new = true;
                    }
                }
                "switch_hotkey" => {
                    if let Some(b) = Binding::parse(val) {
                        cfg.switch_binding = b;
                        has_new = true;
                    }
                }
                "switch_window" => match val {
                    "true" | "1" => cfg.switch_window_enabled = true,
                    "false" | "0" => cfg.switch_window_enabled = false,
                    _ => {}
                },
                _ => {}
            }
        }
        if !has_new && let Some(fwd) = legacy_forward {
            cfg.apply_side_button_preset(fwd);
        }
        cfg
    }

    pub fn serialize(&self) -> String {
        format!(
            "# WindowCloak 配置文件\nopacity={}\ncloak_hotkey={}\nswitch_hotkey={}\nswitch_window={}\n",
            self.opacity.value(),
            self.cloak_binding.serialize(),
            self.switch_binding.serialize(),
            self.switch_window_enabled
        )
    }

    pub fn save(&self, path: &Path) {
        let _ = fs::write(path, self.serialize());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opacity_clamps_and_steps() {
        assert_eq!(OpacityPercent::clamped(0).value(), 15);
        assert_eq!(OpacityPercent::clamped(100).value(), 95);
        assert_eq!(OpacityPercent::clamped(45).stepped(5).value(), 50);
        assert_eq!(OpacityPercent::clamped(50).to_alpha(), 128);
    }

    #[test]
    fn binding_roundtrip_and_pack() {
        let cases = [
            (Binding::DEFAULT_CLOAK, "mouse:back", "鼠标后侧键"),
            (
                Binding::Mouse {
                    button: MouseButton::Middle,
                    mods: Modifiers::ALT,
                },
                "mouse:alt+middle",
                "Alt + 鼠标中键",
            ),
            (
                Binding::Key {
                    vk: b'Q' as u16,
                    mods: Modifiers::CTRL.union(Modifiers::ALT),
                },
                "key:ctrl+alt+Q",
                "Ctrl + Alt + Q",
            ),
            (
                Binding::Key {
                    vk: 0x78,
                    mods: Modifiers::NONE,
                },
                "key:F9",
                "F9",
            ),
        ];
        for (b, raw, label) in cases {
            assert_eq!(b.serialize(), raw);
            assert_eq!(Binding::parse(raw), Some(b));
            assert_eq!(b.display_label(), label);
            assert_eq!(Binding::unpack_msg(b.pack_msg()), Some(b));
        }
        assert_eq!(Binding::parse("key:Q"), None);
    }

    #[test]
    fn config_roundtrip_and_legacy() {
        let legacy = Config::parse("opacity=15\nside_button=forward\nswitch_window=false\n");
        assert_eq!(legacy.preset(), BindingPreset::ForwardCloakBackSwitch);
        assert!(!legacy.switch_window_enabled);

        let custom = Config {
            opacity: OpacityPercent::clamped(60),
            cloak_binding: Binding::Key {
                vk: b'H' as u16,
                mods: Modifiers::ALT,
            },
            switch_binding: Binding::Mouse {
                button: MouseButton::Middle,
                mods: Modifiers::NONE,
            },
            switch_window_enabled: true,
        };
        assert_eq!(custom.preset(), BindingPreset::Custom);
        assert_eq!(Config::parse(&custom.serialize()), custom);
    }
}
