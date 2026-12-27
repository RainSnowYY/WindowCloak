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

    pub fn display_parts(self) -> Vec<&'static str> {
        let mut out = Vec::with_capacity(4);
        if self.contains(Self::CTRL) {
            out.push("Ctrl");
        }
        if self.contains(Self::ALT) {
            out.push("Alt");
        }
        if self.contains(Self::SHIFT) {
            out.push("Shift");
        }
        if self.contains(Self::WIN) {
            out.push("Win");
        }
        out
    }

    pub fn format_live_prefix(self) -> String {
        let parts = self.display_parts();
        if parts.is_empty() {
            String::new()
        } else {
            format!("{} + …", parts.join(" + "))
        }
    }

    fn serialize_parts(self) -> Vec<&'static str> {
        let mut out = Vec::with_capacity(4);
        if self.contains(Self::CTRL) {
            out.push("ctrl");
        }
        if self.contains(Self::ALT) {
            out.push("alt");
        }
        if self.contains(Self::SHIFT) {
            out.push("shift");
        }
        if self.contains(Self::WIN) {
            out.push("win");
        }
        out
    }
}

/// 可绑定的鼠标功能键。
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MouseButton {
    /// 后侧键（XBUTTON1 / 后退）。
    Back,
    /// 前侧键（XBUTTON2 / 前进）。
    Forward,
    /// 鼠标中键（滚轮按下）。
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

    /// 将鼠标绑定压缩为单个 u16 供低级鼠标钩子零锁读取（0 表示非鼠标绑定）。
    pub const fn pack_mouse_atomic(self) -> u16 {
        match self {
            Self::Mouse { button, mods } => {
                (button.to_code() as u16) | ((mods.bits() as u16) << 8)
            }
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
        let mods = Modifiers::from_bits((packed >> 8) as u8);
        Some((button, mods))
    }

    pub fn display_label(self) -> String {
        match self {
            Self::Mouse { button, mods } => {
                let mut parts = mods.display_parts();
                parts.push(button.label());
                parts.join(" + ")
            }
            Self::Key { vk, mods } => {
                let mut parts: Vec<String> =
                    mods.display_parts().into_iter().map(str::to_owned).collect();
                parts.push(vk_display_name(vk));
                parts.join(" + ")
            }
        }
    }

    pub fn serialize(self) -> String {
        match self {
            Self::Mouse { button, mods } => {
                let mut parts = mods.serialize_parts();
                parts.push(button.slug());
                format!("mouse:{}", parts.join("+"))
            }
            Self::Key { vk, mods } => {
                let mut parts: Vec<String> = mods
                    .serialize_parts()
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                parts.push(vk_serialize_token(vk));
                format!("key:{}", parts.join("+"))
            }
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let (kind, body) = raw.trim().split_once(':')?;
        let tokens: Vec<&str> = body
            .split('+')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect();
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
            "mouse" => {
                let button = MouseButton::from_slug(last)?;
                Some(Self::Mouse { button, mods })
            }
            "key" => {
                let vk = parse_vk_token(last)?;
                if is_modifier_vk(vk) {
                    return None;
                }
                if mods.is_empty() && !is_standalone_vk_allowed(vk) {
                    return None;
                }
                Some(Self::Key { vk, mods })
            }
            _ => None,
        }
    }
}

/// 快捷键方案视图：由实际绑定推导，无冗余状态字段。
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BindingPreset {
    /// 前侧键切窗 / 后侧键隐身（默认）
    BackCloakForwardSwitch,
    /// 前侧键隐身 / 后侧键切窗
    ForwardCloakBackSwitch,
    /// 自定义快捷键
    Custom,
}

/// 判断是否为纯修饰键（不可作为独立热键主键）。
pub const fn is_modifier_vk(vk: u16) -> bool {
    matches!(
        vk,
        0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5
    )
}

/// 判断该虚拟键是否允许不搭配修饰键单独作为全局热键（功能键、小键盘与导航控制键）。
pub const fn is_standalone_vk_allowed(vk: u16) -> bool {
    matches!(
        vk,
        0x13 // Pause
        | 0x21..=0x24 // PageUp, PageDown, End, Home
        | 0x2C..=0x2E // PrintScreen, Insert, Delete
        | 0x60..=0x6F // Numpad 0-9 & operators
        | 0x70..=0x87 // F1-F24
        | 0x91 // ScrollLock
    )
}

pub fn vk_display_name(vk: u16) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x08 => "Backspace".to_owned(),
        0x09 => "Tab".to_owned(),
        0x0D => "Enter".to_owned(),
        0x13 => "Pause".to_owned(),
        0x20 => "Space".to_owned(),
        0x21 => "PageUp".to_owned(),
        0x22 => "PageDown".to_owned(),
        0x23 => "End".to_owned(),
        0x24 => "Home".to_owned(),
        0x25 => "Left".to_owned(),
        0x26 => "Up".to_owned(),
        0x27 => "Right".to_owned(),
        0x28 => "Down".to_owned(),
        0x2C => "PrtSc".to_owned(),
        0x2D => "Insert".to_owned(),
        0x2E => "Delete".to_owned(),
        0x6A => "Num*".to_owned(),
        0x6B => "Num+".to_owned(),
        0x6D => "Num-".to_owned(),
        0x6E => "Num.".to_owned(),
        0x6F => "Num/".to_owned(),
        0x91 => "ScrollLock".to_owned(),
        0xBA => ";".to_owned(),
        0xBB => "=".to_owned(),
        0xBC => ",".to_owned(),
        0xBD => "-".to_owned(),
        0xBE => ".".to_owned(),
        0xBF => "/".to_owned(),
        0xC0 => "`".to_owned(),
        0xDB => "[".to_owned(),
        0xDC => "\\".to_owned(),
        0xDD => "]".to_owned(),
        0xDE => "'".to_owned(),
        _ => format!("Key(0x{vk:02X})"),
    }
}

fn vk_serialize_token(vk: u16) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x08 => "Backspace".to_owned(),
        0x09 => "Tab".to_owned(),
        0x0D => "Enter".to_owned(),
        0x13 => "Pause".to_owned(),
        0x20 => "Space".to_owned(),
        0x21 => "PageUp".to_owned(),
        0x22 => "PageDown".to_owned(),
        0x23 => "End".to_owned(),
        0x24 => "Home".to_owned(),
        0x25 => "Left".to_owned(),
        0x26 => "Up".to_owned(),
        0x27 => "Right".to_owned(),
        0x28 => "Down".to_owned(),
        0x2C => "PrtSc".to_owned(),
        0x2D => "Insert".to_owned(),
        0x2E => "Delete".to_owned(),
        0x6A => "NumMul".to_owned(),
        0x6B => "NumAdd".to_owned(),
        0x6D => "NumSub".to_owned(),
        0x6E => "NumDec".to_owned(),
        0x6F => "NumDiv".to_owned(),
        0x91 => "ScrollLock".to_owned(),
        0xBA => "Semicolon".to_owned(),
        0xBB => "Equal".to_owned(),
        0xBC => "Comma".to_owned(),
        0xBD => "Minus".to_owned(),
        0xBE => "Period".to_owned(),
        0xBF => "Slash".to_owned(),
        0xC0 => "Grave".to_owned(),
        0xDB => "LBracket".to_owned(),
        0xDC => "Backslash".to_owned(),
        0xDD => "RBracket".to_owned(),
        0xDE => "Quote".to_owned(),
        _ => format!("VK_{vk:02X}"),
    }
}

fn parse_vk_token(token: &str) -> Option<u16> {
    if token.len() == 1 {
        let b = token.as_bytes()[0].to_ascii_uppercase();
        if b.is_ascii_digit() || b.is_ascii_uppercase() {
            return Some(u16::from(b));
        }
    }
    let upper = token.to_ascii_uppercase();
    if let Some(num_str) = upper.strip_prefix('F')
        && let Ok(n) = num_str.parse::<u16>()
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n);
    }
    if let Some(num_str) = upper.strip_prefix("NUM")
        && num_str.len() == 1
        && let Ok(n) = num_str.parse::<u16>()
        && n <= 9
    {
        return Some(0x60 + n);
    }
    if let Some(hex) = upper.strip_prefix("VK_") {
        let vk = u16::from_str_radix(hex, 16).ok()?;
        return (1..=0xFE).contains(&vk).then_some(vk);
    }
    match upper.as_str() {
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
        "PRTSC" | "PRINTSCREEN" => Some(0x2C),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        "NUMMUL" => Some(0x6A),
        "NUMADD" => Some(0x6B),
        "NUMSUB" => Some(0x6D),
        "NUMDEC" => Some(0x6E),
        "NUMDIV" => Some(0x6F),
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
    /// 窗口隐身 / 还原快捷键。
    pub cloak_binding: Binding,
    /// 一键切窗口快捷键。
    pub switch_binding: Binding,
    /// 是否开启一键切窗口。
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
            (
                Binding::Mouse {
                    button: MouseButton::Back,
                    mods: Modifiers::NONE,
                },
                Binding::Mouse {
                    button: MouseButton::Forward,
                    mods: Modifiers::NONE,
                },
            ) => BindingPreset::BackCloakForwardSwitch,
            (
                Binding::Mouse {
                    button: MouseButton::Forward,
                    mods: Modifiers::NONE,
                },
                Binding::Mouse {
                    button: MouseButton::Back,
                    mods: Modifiers::NONE,
                },
            ) => BindingPreset::ForwardCloakBackSwitch,
            _ => BindingPreset::Custom,
        }
    }

    pub fn apply_side_button_preset(&mut self, forward_cloaks: bool) {
        if forward_cloaks {
            self.cloak_binding = Binding::Mouse {
                button: MouseButton::Forward,
                mods: Modifiers::NONE,
            };
            self.switch_binding = Binding::Mouse {
                button: MouseButton::Back,
                mods: Modifiers::NONE,
            };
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
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        let mut legacy_side_button: Option<bool> = None;
        let mut has_explicit_cloak = false;
        let mut has_explicit_switch = false;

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
                    "forward" => legacy_side_button = Some(true),
                    "back" => legacy_side_button = Some(false),
                    _ => {}
                },
                "cloak_hotkey" => {
                    if let Some(binding) = Binding::parse(val) {
                        cfg.cloak_binding = binding;
                        has_explicit_cloak = true;
                    }
                }
                "switch_hotkey" => {
                    if let Some(binding) = Binding::parse(val) {
                        cfg.switch_binding = binding;
                        has_explicit_switch = true;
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

        if !has_explicit_cloak && !has_explicit_switch
            && let Some(forward_cloaks) = legacy_side_button
        {
            cfg.apply_side_button_preset(forward_cloaks);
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

    /// 写入配置；若目标目录只读则静默跳过，不影响主流程。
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
        assert_eq!(OpacityPercent::clamped(15).stepped(-10).value(), 15);
        assert_eq!(OpacityPercent::clamped(95).stepped(10).value(), 95);
        assert_eq!(OpacityPercent::clamped(50).to_alpha(), 128);
    }

    #[test]
    fn binding_parse_serialize_and_labels() {
        let cases = [
            (
                Binding::Mouse {
                    button: MouseButton::Back,
                    mods: Modifiers::NONE,
                },
                "mouse:back",
                "鼠标后侧键",
            ),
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
                    vk: 0x78, // F9
                    mods: Modifiers::NONE,
                },
                "key:F9",
                "F9",
            ),
            (
                Binding::Key {
                    vk: 0x20, // Space
                    mods: Modifiers::CTRL.union(Modifiers::SHIFT),
                },
                "key:ctrl+shift+Space",
                "Ctrl + Shift + Space",
            ),
        ];

        for (binding, expected_raw, expected_label) in cases {
            assert_eq!(binding.serialize(), expected_raw);
            assert_eq!(Binding::parse(expected_raw), Some(binding));
            assert_eq!(binding.display_label(), expected_label);
        }

        // 不带修饰键的普通字母键不可绑定，避免打字冲突
        assert_eq!(Binding::parse("key:Q"), None);
        // 纯修饰键不可作为主键
        assert_eq!(Binding::parse("key:ctrl+VK_11"), None);
    }

    #[test]
    fn mouse_atomic_pack_roundtrip() {
        let b = Binding::Mouse {
            button: MouseButton::Middle,
            mods: Modifiers::CTRL.union(Modifiers::SHIFT),
        };
        let packed = b.pack_mouse_atomic();
        assert_ne!(packed, 0);
        assert_eq!(
            Binding::unpack_mouse_atomic(packed),
            Some((MouseButton::Middle, Modifiers::CTRL.union(Modifiers::SHIFT)))
        );

        let k = Binding::Key {
            vk: 0x78,
            mods: Modifiers::NONE,
        };
        assert_eq!(k.pack_mouse_atomic(), 0);
    }

    #[test]
    fn config_roundtrip_legacy_and_presets() {
        let legacy = Config::parse("opacity=15\nside_button=forward\nswitch_window=false\n");
        assert_eq!(legacy.opacity.value(), 15);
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

        let fallback = Config::parse("# comment\nopacity=999\ncloak_hotkey=bad\nbadline\n");
        assert_eq!(fallback.opacity.value(), 95);
        assert_eq!(fallback.preset(), BindingPreset::BackCloakForwardSwitch);
        assert!(fallback.switch_window_enabled);
    }
}
