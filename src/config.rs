use std::fs;
use std::path::{Path, PathBuf};

/// 触发隐身的鼠标侧键选择。
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SideButton {
    /// 前侧键（Windows 中通常映射为 XBUTTON2 / 前进）。
    Forward,
    /// 后侧键（Windows 中通常映射为 XBUTTON1 / 后退）。
    Back,
}

impl SideButton {
    pub fn as_xbutton(self) -> u16 {
        match self {
            Self::Forward => crate::win32::XBUTTON2,
            Self::Back => crate::win32::XBUTTON1,
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Forward => Self::Back,
            Self::Back => Self::Forward,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Forward => "鼠标前侧键",
            Self::Back => "鼠标后侧键",
        }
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
        let next = (i16::from(self.0) + delta_percent).clamp(i16::from(Self::MIN), i16::from(Self::MAX));
        Self(u8::try_from(next).expect("clamped percent fits u8"))
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub opacity: OpacityPercent,
    /// 用于窗口隐身斗篷的侧键；另一枚侧键自动负责一键切窗口。
    pub side_button: SideButton,
    /// 是否开启另一枚侧键的一键切窗口（并拦截应用原生前进/后退）。
    pub switch_window_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            opacity: OpacityPercent::DEFAULT,
            // 默认：后侧键管隐身斗篷，更常用的前侧键管一键切窗口
            side_button: SideButton::Back,
            switch_window_enabled: true,
        }
    }
}

impl Config {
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
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "opacity" => {
                    if let Ok(pct) = val.trim().parse::<u16>() {
                        cfg.opacity = OpacityPercent::clamped(pct.min(255) as u8);
                    }
                }
                "side_button" => match val.trim() {
                    "forward" => cfg.side_button = SideButton::Forward,
                    "back" => cfg.side_button = SideButton::Back,
                    _ => {}
                },
                "switch_window" => match val.trim() {
                    "true" | "1" => cfg.switch_window_enabled = true,
                    "false" | "0" => cfg.switch_window_enabled = false,
                    _ => {}
                },
                _ => {}
            }
        }
        cfg
    }

    pub fn serialize(&self) -> String {
        let btn = match self.side_button {
            SideButton::Forward => "forward",
            SideButton::Back => "back",
        };
        format!(
            "# WindowCloak 配置文件\nopacity={}\nside_button={}\nswitch_window={}\n",
            self.opacity.value(),
            btn,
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
    fn config_roundtrip_and_fallback() {
        let cfg = Config {
            opacity: OpacityPercent::clamped(60),
            side_button: SideButton::Back,
            switch_window_enabled: false,
        };
        assert_eq!(Config::parse(&cfg.serialize()), cfg);
        assert_eq!(SideButton::Forward.other(), SideButton::Back);
        assert_eq!(SideButton::Back.other(), SideButton::Forward);

        let parsed = Config::parse("# comment\nopacity=999\nside_button=unknown\nbadline\n");
        assert_eq!(parsed.opacity.value(), 95);
        assert_eq!(parsed.side_button, SideButton::Back);
        assert!(parsed.switch_window_enabled);
    }
}
