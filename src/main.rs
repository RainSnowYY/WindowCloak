#![windows_subsystem = "windows"]

mod cloak;
mod config;
mod icon;
mod win32;

use std::cell::RefCell;
use std::mem::size_of;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicIsize, AtomicU8, AtomicU16, AtomicU32, Ordering};

use cloak::{CloakManager, CloakState, ToggleOutcome, emergency_restore, is_cloaked_atomic};
use config::{
    Binding, BindingPreset, Config, Modifiers, MouseButton, OpacityPercent, is_modifier_vk,
    is_standalone_vk_allowed,
};
use icon::create_tray_icon;
use win32::{
    AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetAsyncKeyState, GetCursorPos, GetMessageW, GetModuleHandleW,
    HC_ACTION, Hhook, Hmenu, Hwnd, KbdLlHookStruct, KillTimer, Lparam, Lresult, MF_CHECKED,
    MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MOD_NOREPEAT, MsLlHookStruct, Msg, NIF_ICON,
    NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NotifyIconDataW,
    OwnedIcon, Point, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterHotKey,
    RegisterWindowMessageW, SetForegroundWindow, SetTimer, SetWindowsHookExW, Shell_NotifyIconW,
    SingleInstanceGuard, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
    UnhookWindowsHookEx, UnregisterHotKey, VK_CONTROL, VK_ESCAPE, VK_LBUTTON, VK_LWIN, VK_MENU,
    VK_RBUTTON, VK_RWIN, VK_SHIFT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_COMMAND, WM_DESTROY,
    WM_ENDSESSION, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEWHEEL, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_TIMER, WM_XBUTTONDOWN,
    WM_XBUTTONUP, WndClassExW, Wparam, XBUTTON1, XBUTTON2, copy_wide_into, is_autostart_enabled,
    set_autostart_enabled, to_wide,
};

const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_TOGGLE: u32 = WM_APP + 2;
const WM_APP_WHEEL: u32 = WM_APP + 3;
const WM_APP_SWITCH: u32 = WM_APP + 4;
const WM_APP_CAPTURED: u32 = WM_APP + 5;
const WM_APP_CAPTURE_CANCEL: u32 = WM_APP + 6;
const WM_APP_CAPTURE_WARN: u32 = WM_APP + 7;

const TRAY_ICON_ID: u32 = 1;
const WATCHDOG_TIMER_ID: usize = 1;
const WATCHDOG_INTERVAL_MS: u32 = 500;
const ANIM_TIMER_ID: usize = 2;
const ANIM_INTERVAL_MS: u32 = 16;
const CAPTURE_TIMER_ID: usize = 3;
const CAPTURE_TIMEOUT_MS: u32 = 15_000;

const HOTKEY_ID_CLOAK: i32 = 1;
const HOTKEY_ID_SWITCH: i32 = 2;

const CMD_RESTORE: usize = 1001;
const CMD_OPACITY_30: usize = 1101;
const CMD_OPACITY_45: usize = 1102;
const CMD_OPACITY_60: usize = 1103;
const CMD_OPACITY_75: usize = 1104;
const CMD_BTN_FORWARD: usize = 1201;
const CMD_BTN_BACK: usize = 1202;
const CMD_CAPTURE_CLOAK: usize = 1203;
const CMD_CAPTURE_SWITCH: usize = 1204;
const CMD_TOGGLE_SWITCH: usize = 1250;
const CMD_AUTOSTART: usize = 1301;
const CMD_EXIT: usize = 1999;

const SIDE_DEBOUNCE_MS: u32 = 60;

const CAPTURE_NONE: u8 = 0;
const CAPTURE_CLOAK: u8 = 1;
const CAPTURE_SWITCH: u8 = 2;

/// 供低级钩子零锁访问的句柄、鼠标绑定、录制目标、配对吞噬与防抖时间戳。
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static CLOAK_MOUSE_PACKED: AtomicU16 = AtomicU16::new(Binding::DEFAULT_CLOAK.pack_mouse_atomic());
static SWITCH_MOUSE_PACKED: AtomicU16 = AtomicU16::new(Binding::DEFAULT_SWITCH.pack_mouse_atomic());
static CAPTURING_SLOT: AtomicU8 = AtomicU8::new(CAPTURE_NONE);
static SWALLOWED_MOUSE_CODE: AtomicU8 = AtomicU8::new(0);
static LAST_MOUSE_TIME: AtomicU32 = AtomicU32::new(0);
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    hwnd: Hwnd,
    cfg_path: PathBuf,
    cfg: Config,
    cloak: CloakManager,
    icon_idle: OwnedIcon,
    icon_cloaked: OwnedIcon,
    timer_active: bool,
    anim_timer_active: bool,
    capture_slot: u8,
    capture_kbd_hook: Hhook,
}

impl App {
    fn new(hwnd: Hwnd) -> Option<Self> {
        let cfg_path = Config::default_path();
        let cfg = Config::load(&cfg_path);

        let icon_idle = create_tray_icon(false)?;
        let icon_cloaked = create_tray_icon(true)?;

        let app = Self {
            hwnd,
            cfg_path,
            cfg,
            cloak: CloakManager::new(),
            icon_idle,
            icon_cloaked,
            timer_active: false,
            anim_timer_active: false,
            capture_slot: CAPTURE_NONE,
            capture_kbd_hook: 0,
        };
        app.add_tray_icon();
        if let Err(err) = app.sync_active_bindings() {
            app.show_balloon("快捷键注册提醒", &err);
        }
        Some(app)
    }

    fn current_icon(&self) -> isize {
        match self.cloak.state() {
            CloakState::Idle => self.icon_idle.0,
            CloakState::Cloaked(_) => self.icon_cloaked.0,
        }
    }

    fn current_tooltip(&self) -> String {
        if self.capture_slot != CAPTURE_NONE {
            let name = if self.capture_slot == CAPTURE_CLOAK {
                "窗口隐身"
            } else {
                "一键切窗口"
            };
            return format!("窗口隐身斗篷 · 正在录入「{name}」快捷键（按 Esc 取消）");
        }
        match self.cloak.state() {
            CloakState::Idle => {
                let cloak_lbl = self.cfg.cloak_binding.display_label();
                if self.cfg.switch_window_enabled {
                    let switch_lbl = self.cfg.switch_binding.display_label();
                    format!("窗口隐身斗篷 · {cloak_lbl}隐身 / {switch_lbl}切窗")
                } else {
                    format!("窗口隐身斗篷 · 就绪（{cloak_lbl}）")
                }
            }
            CloakState::Cloaked(win) => {
                format!(
                    "窗口隐身斗篷 · 隐身中 {}% - {}",
                    win.opacity.value(),
                    win.title
                )
            }
        }
    }

    fn add_tray_icon(&self) {
        let mut nid = self.base_nid();
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_APP_TRAY;
        nid.h_icon = self.current_icon();
        copy_wide_into(&mut nid.sz_tip, &self.current_tooltip());
        // SAFETY: nid has valid cb_size and initialized fields.
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    }

    fn refresh_tray(&mut self) {
        let should_watch = matches!(self.cloak.state(), CloakState::Cloaked(_));
        if should_watch && !self.timer_active {
            // SAFETY: hwnd is our live message window.
            unsafe { SetTimer(self.hwnd, WATCHDOG_TIMER_ID, WATCHDOG_INTERVAL_MS, 0) };
            self.timer_active = true;
        } else if !should_watch && self.timer_active {
            // SAFETY: hwnd is our live message window.
            unsafe { KillTimer(self.hwnd, WATCHDOG_TIMER_ID) };
            self.timer_active = false;
        }

        let mut nid = self.base_nid();
        nid.u_flags = NIF_ICON | NIF_TIP;
        nid.h_icon = self.current_icon();
        copy_wide_into(&mut nid.sz_tip, &self.current_tooltip());
        // SAFETY: nid has valid cb_size and initialized fields.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }

    fn show_balloon(&self, title: &str, body: &str) {
        let mut nid = self.base_nid();
        nid.u_flags = NIF_INFO;
        nid.dw_info_flags = NIIF_INFO;
        copy_wide_into(&mut nid.sz_info_title, title);
        copy_wide_into(&mut nid.sz_info, body);
        // SAFETY: nid has valid cb_size and initialized fields.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }

    fn sync_anim_timer(&mut self) {
        let need = self.cloak.has_active_anim();
        if need && !self.anim_timer_active {
            // SAFETY: hwnd is our live message window.
            unsafe { SetTimer(self.hwnd, ANIM_TIMER_ID, ANIM_INTERVAL_MS, 0) };
            self.anim_timer_active = true;
        } else if !need && self.anim_timer_active {
            // SAFETY: hwnd is our live message window.
            unsafe { KillTimer(self.hwnd, ANIM_TIMER_ID) };
            self.anim_timer_active = false;
        }
    }

    fn unregister_all_hotkeys(&self) {
        // SAFETY: Safe to call even if IDs are not currently registered.
        unsafe {
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_ID_CLOAK);
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_ID_SWITCH);
        }
    }

    fn sync_active_bindings(&self) -> Result<(), String> {
        self.register_bindings(
            self.cfg.cloak_binding,
            self.cfg.switch_binding,
            self.cfg.switch_window_enabled,
        )
    }

    fn register_bindings(
        &self,
        cloak_binding: Binding,
        switch_binding: Binding,
        switch_enabled: bool,
    ) -> Result<(), String> {
        self.unregister_all_hotkeys();

        if let Binding::Key { vk, mods } = cloak_binding {
            // SAFETY: Registering global keyboard hotkey on our live host window.
            let ok = unsafe {
                RegisterHotKey(
                    self.hwnd,
                    HOTKEY_ID_CLOAK,
                    mods.to_win32_flags() | MOD_NOREPEAT,
                    u32::from(vk),
                ) != 0
            };
            if !ok {
                return Err(format!(
                    "「{}」已被其他程序占用，请换一个快捷键",
                    cloak_binding.display_label()
                ));
            }
        }

        if switch_enabled && let Binding::Key { vk, mods } = switch_binding {
            // SAFETY: Registering global keyboard hotkey on our live host window.
            let ok = unsafe {
                RegisterHotKey(
                    self.hwnd,
                    HOTKEY_ID_SWITCH,
                    mods.to_win32_flags() | MOD_NOREPEAT,
                    u32::from(vk),
                ) != 0
            };
            if !ok {
                // SAFETY: Roll back HOTKEY_ID_CLOAK on failure.
                unsafe {
                    let _ = UnregisterHotKey(self.hwnd, HOTKEY_ID_CLOAK);
                }
                return Err(format!(
                    "「{}」已被其他程序占用，请换一个快捷键",
                    switch_binding.display_label()
                ));
            }
        }

        CLOAK_MOUSE_PACKED.store(cloak_binding.pack_mouse_atomic(), Ordering::Relaxed);
        let switch_packed = if switch_enabled {
            switch_binding.pack_mouse_atomic()
        } else {
            0
        };
        SWITCH_MOUSE_PACKED.store(switch_packed, Ordering::Relaxed);
        Ok(())
    }

    fn start_capture(&mut self, slot: u8) {
        self.stop_capture(false);
        self.unregister_all_hotkeys();

        // SAFETY: Installing short-lived low-level keyboard hook solely during hotkey capture.
        let hmod = unsafe { GetModuleHandleW(ptr::null()) };
        let kbd = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, keyboard_hook_proc, hmod, 0) };
        self.capture_kbd_hook = kbd;
        self.capture_slot = slot;
        CAPTURING_SLOT.store(slot, Ordering::SeqCst);

        // SAFETY: 15s auto-cancel watchdog ensures capture never gets stuck.
        unsafe { SetTimer(self.hwnd, CAPTURE_TIMER_ID, CAPTURE_TIMEOUT_MS, 0) };
        self.refresh_tray();

        let action = if slot == CAPTURE_CLOAK {
            "窗口隐身"
        } else {
            "一键切窗口"
        };
        self.show_balloon(
            &format!("请按下「{action}」新快捷键"),
            "支持键盘组合键、F1–F12 或鼠标侧键 / 中键（按 Esc 取消）",
        );
    }

    fn stop_capture(&mut self, restore_hotkeys: bool) {
        CAPTURING_SLOT.store(CAPTURE_NONE, Ordering::SeqCst);
        self.capture_slot = CAPTURE_NONE;
        // SAFETY: Killing capture timeout timer and unhooking temporary keyboard hook.
        unsafe {
            KillTimer(self.hwnd, CAPTURE_TIMER_ID);
            if self.capture_kbd_hook != 0 {
                UnhookWindowsHookEx(self.capture_kbd_hook);
                self.capture_kbd_hook = 0;
            }
        }
        if restore_hotkeys {
            let _ = self.sync_active_bindings();
            self.refresh_tray();
        }
    }

    fn finish_capture(&mut self, slot: u8, binding: Binding) {
        self.stop_capture(false);

        let mut next_cloak = self.cfg.cloak_binding;
        let mut next_switch = self.cfg.switch_binding;
        let mut swapped = false;
        if slot == CAPTURE_CLOAK {
            if next_switch == binding {
                next_switch = next_cloak;
                swapped = true;
            }
            next_cloak = binding;
        } else {
            if next_cloak == binding {
                next_cloak = next_switch;
                swapped = true;
            }
            next_switch = binding;
        }

        if let Err(err) =
            self.register_bindings(next_cloak, next_switch, self.cfg.switch_window_enabled)
        {
            let _ = self.sync_active_bindings();
            self.refresh_tray();
            self.show_balloon("快捷键未更改", &err);
            return;
        }

        self.cfg.cloak_binding = next_cloak;
        self.cfg.switch_binding = next_switch;
        self.cfg.save(&self.cfg_path);
        self.refresh_tray();

        let action = if slot == CAPTURE_CLOAK {
            "窗口隐身"
        } else {
            "一键切窗口"
        };
        let note = if swapped {
            format!("已设为「{}」（与另一项自动互换）", binding.display_label())
        } else {
            format!("已设为「{}」", binding.display_label())
        };
        self.show_balloon(&format!("「{action}」快捷键已更新"), &note);
    }

    fn remove_tray_icon(&mut self) {
        self.stop_capture(false);
        self.unregister_all_hotkeys();
        if self.timer_active {
            // SAFETY: hwnd is our live message window.
            unsafe { KillTimer(self.hwnd, WATCHDOG_TIMER_ID) };
            self.timer_active = false;
        }
        if self.anim_timer_active {
            // SAFETY: hwnd is our live message window.
            unsafe { KillTimer(self.hwnd, ANIM_TIMER_ID) };
            self.anim_timer_active = false;
        }
        let nid = self.base_nid();
        // SAFETY: nid identifies our tray icon.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
    }

    fn base_nid(&self) -> NotifyIconDataW {
        NotifyIconDataW {
            cb_size: size_of::<NotifyIconDataW>() as u32,
            hwnd: self.hwnd,
            u_id: TRAY_ICON_ID,
            u_flags: 0,
            u_callback_message: 0,
            h_icon: 0,
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_timeout_or_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
        }
    }

    fn handle_toggle(&mut self) {
        match self.cloak.toggle(self.cfg.opacity) {
            ToggleOutcome::Cloaked | ToggleOutcome::Restored => {
                self.refresh_tray();
                self.sync_anim_timer();
            }
            ToggleOutcome::AccessDenied { title } => {
                self.show_balloon(
                    "无法隐身该窗口",
                    &format!("「{title}」以管理员权限运行，普通模式无法接管。"),
                );
            }
            ToggleOutcome::Ignored => {}
        }
    }

    fn handle_anim_tick(&mut self) {
        if !self.cloak.tick_anim() {
            self.sync_anim_timer();
        }
    }

    fn handle_wheel(&mut self, delta: i16) {
        let step = if delta > 0 { 5 } else { -5 };
        let next = self.cfg.opacity.stepped(step);
        if next == self.cfg.opacity {
            return;
        }
        self.cfg.opacity = next;
        self.cfg.save(&self.cfg_path);
        let _ = self.cloak.set_opacity(next);
        self.refresh_tray();
    }

    fn handle_switch(&mut self) {
        let _ = self.cloak.switch_to_other_window();
    }

    fn handle_watchdog(&mut self) {
        if self.cloak.prune_if_gone() {
            self.refresh_tray();
        }
    }

    /// 返回 true 表示需要退出程序（由调用方在释放 RefCell 借用后再 DestroyWindow）。
    fn handle_command(&mut self, cmd_id: usize) -> bool {
        match cmd_id {
            CMD_RESTORE => {
                let _ = self.cloak.restore_current_animated(true);
                self.refresh_tray();
                self.sync_anim_timer();
            }
            CMD_OPACITY_30 => self.apply_opacity_preset(30),
            CMD_OPACITY_45 => self.apply_opacity_preset(45),
            CMD_OPACITY_60 => self.apply_opacity_preset(60),
            CMD_OPACITY_75 => self.apply_opacity_preset(75),
            CMD_BTN_FORWARD => self.apply_side_preset(true),
            CMD_BTN_BACK => self.apply_side_preset(false),
            CMD_CAPTURE_CLOAK => self.start_capture(CAPTURE_CLOAK),
            CMD_CAPTURE_SWITCH => self.start_capture(CAPTURE_SWITCH),
            CMD_TOGGLE_SWITCH => {
                self.cfg.switch_window_enabled = !self.cfg.switch_window_enabled;
                if let Err(err) = self.sync_active_bindings() {
                    self.cfg.switch_window_enabled = false;
                    let _ = self.sync_active_bindings();
                    self.show_balloon("无法启用切窗快捷键", &err);
                }
                self.cfg.save(&self.cfg_path);
                self.refresh_tray();
            }
            CMD_AUTOSTART => {
                let next = !is_autostart_enabled();
                let _ = set_autostart_enabled(next);
            }
            CMD_EXIT => {
                let _ = self.cloak.restore_current(false);
                self.remove_tray_icon();
                return true;
            }
            _ => {}
        }
        false
    }

    fn apply_opacity_preset(&mut self, pct: u8) {
        let opacity = OpacityPercent::clamped(pct);
        self.cfg.opacity = opacity;
        self.cfg.save(&self.cfg_path);
        let _ = self.cloak.set_opacity(opacity);
        self.refresh_tray();
    }

    fn apply_side_preset(&mut self, forward_cloaks: bool) {
        self.stop_capture(false);
        self.cfg.apply_side_button_preset(forward_cloaks);
        let _ = self.sync_active_bindings();
        self.cfg.save(&self.cfg_path);
        self.refresh_tray();
    }

    /// 构建托盘右键菜单句柄，返回给调用方在释放 RefCell 借用后再弹窗，避免模态循环重入。
    fn build_context_menu(&self) -> Hmenu {
        // SAFETY: Creating and populating native Win32 popup menus.
        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return 0;
            }

            let cloak_lbl = self.cfg.cloak_binding.display_label();
            let switch_lbl = self.cfg.switch_binding.display_label();
            let header = match self.cloak.state() {
                CloakState::Idle => format!("就绪 · 按 {cloak_lbl} 隐身当前窗口"),
                CloakState::Cloaked(win) => {
                    format!("隐身中：{}（{}%）", win.title, win.opacity.value())
                }
            };
            append_menu_item(menu, MF_STRING | MF_GRAYED, 0, &header);

            let restore_flags = match self.cloak.state() {
                CloakState::Idle => MF_STRING | MF_GRAYED,
                CloakState::Cloaked(_) => MF_STRING,
            };
            append_menu_item(menu, restore_flags, CMD_RESTORE, "一键还原窗口");
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

            // 清晰度子菜单
            let opacity_menu = CreatePopupMenu();
            if opacity_menu != 0 {
                let cur = self.cfg.opacity.value();
                append_checked_item(opacity_menu, CMD_OPACITY_30, "30%（极淡）", cur == 30);
                append_checked_item(opacity_menu, CMD_OPACITY_45, "45%（推荐）", cur == 45);
                append_checked_item(opacity_menu, CMD_OPACITY_60, "60%（清晰）", cur == 60);
                append_checked_item(opacity_menu, CMD_OPACITY_75, "75%（偏实）", cur == 75);
                AppendMenuW(opacity_menu, MF_SEPARATOR, 0, ptr::null());
                append_menu_item(
                    opacity_menu,
                    MF_STRING | MF_GRAYED,
                    0,
                    "提示：隐身时 Alt + 滚轮可微调",
                );
                let title = to_wide(&format!("画面清晰度（当前 {}%）", cur));
                AppendMenuW(menu, MF_POPUP, opacity_menu as usize, title.as_ptr());
            }

            // 快捷键设置子菜单（零弹窗，直接在托盘内一键录入）
            let btn_menu = CreatePopupMenu();
            if btn_menu != 0 {
                let preset = self.cfg.preset();
                append_checked_item(
                    btn_menu,
                    CMD_BTN_BACK,
                    "前侧键切窗 / 后侧键隐身（默认）",
                    preset == BindingPreset::BackCloakForwardSwitch,
                );
                append_checked_item(
                    btn_menu,
                    CMD_BTN_FORWARD,
                    "前侧键隐身 / 后侧键切窗",
                    preset == BindingPreset::ForwardCloakBackSwitch,
                );
                AppendMenuW(btn_menu, MF_SEPARATOR, 0, ptr::null());
                append_checked_item(
                    btn_menu,
                    CMD_CAPTURE_CLOAK,
                    &format!("自定义隐身键（{cloak_lbl}）"),
                    self.capture_slot == CAPTURE_CLOAK,
                );
                append_checked_item(
                    btn_menu,
                    CMD_CAPTURE_SWITCH,
                    &format!("自定义切窗键（{switch_lbl}）"),
                    self.capture_slot == CAPTURE_SWITCH,
                );
                let title = to_wide("快捷键设置");
                AppendMenuW(menu, MF_POPUP, btn_menu as usize, title.as_ptr());
            }

            let switch_label = format!("{switch_lbl}：一键切窗口");
            append_checked_item(
                menu,
                CMD_TOGGLE_SWITCH,
                &switch_label,
                self.cfg.switch_window_enabled,
            );
            append_checked_item(menu, CMD_AUTOSTART, "开机自启", is_autostart_enabled());
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            append_menu_item(menu, MF_STRING, CMD_EXIT, "退出（自动还原窗口）");
            menu
        }
    }
}

unsafe fn append_menu_item(menu: isize, flags: u32, id: usize, label: &str) {
    let wide = to_wide(label);
    // SAFETY: Caller provides a valid HMENU and wide is NUL-terminated UTF-16.
    unsafe { AppendMenuW(menu, flags, id, wide.as_ptr()) };
}

unsafe fn append_checked_item(menu: isize, id: usize, label: &str, checked: bool) {
    let flags = if checked {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    // SAFETY: Forwarded to append_menu_item with valid HMENU.
    unsafe { append_menu_item(menu, flags, id, label) };
}

fn is_key_down(vk: i32) -> bool {
    // SAFETY: GetAsyncKeyState is fast and safe to query inside LL hook.
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

fn current_modifiers_hook() -> Modifiers {
    let mut mods = Modifiers::NONE;
    if is_key_down(VK_CONTROL) {
        mods = mods.union(Modifiers::CTRL);
    }
    if is_key_down(VK_MENU) {
        mods = mods.union(Modifiers::ALT);
    }
    if is_key_down(VK_SHIFT) {
        mods = mods.union(Modifiers::SHIFT);
    }
    if is_key_down(VK_LWIN) || is_key_down(VK_RWIN) {
        mods = mods.union(Modifiers::WIN);
    }
    mods
}

fn is_mouse_dragging() -> bool {
    is_key_down(VK_LBUTTON) || is_key_down(VK_RBUTTON)
}

fn match_mouse_binding(packed: u16, button: MouseButton, held_mods: Modifiers) -> bool {
    let Some((target_btn, req_mods)) = Binding::unpack_mouse_atomic(packed) else {
        return false;
    };
    target_btn == button && held_mods == req_mods
}

/// 临时低级键盘钩子：仅在点击「自定义快捷键」后的几秒内挂载，录完/取消立刻卸载。
unsafe extern "system" fn keyboard_hook_proc(
    code: i32,
    wparam: Wparam,
    lparam: Lparam,
) -> Lresult {
    if code == HC_ACTION && lparam != 0 {
        let msg = wparam as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let slot = CAPTURING_SLOT.load(Ordering::Acquire);
            if slot != CAPTURE_NONE {
                // SAFETY: For WH_KEYBOARD_LL with HC_ACTION, lparam points to KBDLLHOOKSTRUCT.
                let info = unsafe { &*(lparam as *const KbdLlHookStruct) };
                let vk = info.vk_code as u16;

                if is_modifier_vk(vk) {
                    // 放行修饰键，让系统实时更新 Ctrl/Alt/Shift/Win 按下状态
                    return unsafe { CallNextHookEx(0, code, wparam, lparam) };
                }

                let hwnd = MAIN_HWND.load(Ordering::Relaxed);
                let mods = current_modifiers_hook();
                if vk == VK_ESCAPE as u16 && mods.is_empty() {
                    if CAPTURING_SLOT.swap(CAPTURE_NONE, Ordering::SeqCst) != CAPTURE_NONE
                        && hwnd != 0
                    {
                        // SAFETY: PostMessageW is async and safe from LL hook.
                        unsafe { PostMessageW(hwnd, WM_APP_CAPTURE_CANCEL, 0, 0) };
                    }
                    return 1;
                }

                if mods.is_empty() && !is_standalone_vk_allowed(vk) {
                    if hwnd != 0 {
                        // SAFETY: PostMessageW is async and safe from LL hook.
                        unsafe { PostMessageW(hwnd, WM_APP_CAPTURE_WARN, 0, 0) };
                    }
                    return 1;
                }

                if CAPTURING_SLOT.swap(CAPTURE_NONE, Ordering::SeqCst) != CAPTURE_NONE && hwnd != 0
                {
                    let packed = Binding::Key { vk, mods }.pack_msg();
                    // SAFETY: PostMessageW is async and safe from LL hook.
                    unsafe { PostMessageW(hwnd, WM_APP_CAPTURED, packed, slot as isize) };
                }
                return 1;
            }
        }
    }
    // SAFETY: Passing unhandled events to next hook.
    unsafe { CallNextHookEx(0, code, wparam, lparam) }
}

/// 低级鼠标钩子：只做极速判定与异步投递消息，绝不在回调内做任何窗口操作。
unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: Wparam, lparam: Lparam) -> Lresult {
    if code == HC_ACTION && lparam != 0 {
        // SAFETY: For WH_MOUSE_LL with HC_ACTION, lparam points to a valid MSLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const MsLlHookStruct) };
        let msg = wparam as u32;
        let hiword = ((info.mouse_data >> 16) & 0xFFFF) as u16;

        let down_button = match msg {
            WM_XBUTTONDOWN if hiword == XBUTTON1 => Some(MouseButton::Back),
            WM_XBUTTONDOWN if hiword == XBUTTON2 => Some(MouseButton::Forward),
            WM_MBUTTONDOWN => Some(MouseButton::Middle),
            _ => None,
        };

        if let Some(button) = down_button {
            let held_mods = current_modifiers_hook();
            let cap_slot = CAPTURING_SLOT.load(Ordering::Acquire);
            if cap_slot != CAPTURE_NONE {
                SWALLOWED_MOUSE_CODE.store(button.to_code(), Ordering::Relaxed);
                if CAPTURING_SLOT.swap(CAPTURE_NONE, Ordering::SeqCst) != CAPTURE_NONE {
                    let hwnd = MAIN_HWND.load(Ordering::Relaxed);
                    if hwnd != 0 {
                        let packed = Binding::Mouse {
                            button,
                            mods: held_mods,
                        }
                        .pack_msg();
                        // SAFETY: PostMessageW is async and safe from LL hook.
                        unsafe { PostMessageW(hwnd, WM_APP_CAPTURED, packed, cap_slot as isize) };
                    }
                }
                return 1;
            }

            let cloak_packed = CLOAK_MOUSE_PACKED.load(Ordering::Relaxed);
            let switch_packed = SWITCH_MOUSE_PACKED.load(Ordering::Relaxed);
            let is_cloak = match_mouse_binding(cloak_packed, button, held_mods);
            let is_switch = !is_cloak && match_mouse_binding(switch_packed, button, held_mods);

            if is_cloak || is_switch {
                if is_mouse_dragging() {
                    // SAFETY: Passing unhandled event to next hook while dragging.
                    return unsafe { CallNextHookEx(0, code, wparam, lparam) };
                }
                SWALLOWED_MOUSE_CODE.store(button.to_code(), Ordering::Relaxed);

                // 60ms 微动硬件防抖：过滤物理开关抖动，不拖慢正常连按手感
                let prev_time = LAST_MOUSE_TIME.swap(info.time, Ordering::Relaxed);
                if info.time.wrapping_sub(prev_time) >= SIDE_DEBOUNCE_MS {
                    let hwnd = MAIN_HWND.load(Ordering::Relaxed);
                    if hwnd != 0 {
                        let app_msg = if is_cloak {
                            WM_APP_TOGGLE
                        } else {
                            WM_APP_SWITCH
                        };
                        // SAFETY: PostMessageW is asynchronous and safe from LL hook.
                        unsafe { PostMessageW(hwnd, app_msg, 0, 0) };
                    }
                }
                return 1;
            }
        }

        let up_button = match msg {
            WM_XBUTTONUP if hiword == XBUTTON1 => Some(MouseButton::Back),
            WM_XBUTTONUP if hiword == XBUTTON2 => Some(MouseButton::Forward),
            WM_MBUTTONUP => Some(MouseButton::Middle),
            _ => None,
        };
        if let Some(button) = up_button
            && SWALLOWED_MOUSE_CODE.load(Ordering::Relaxed) == button.to_code()
        {
            SWALLOWED_MOUSE_CODE.store(0, Ordering::Relaxed);
            return 1;
        }

        if msg == WM_MOUSEWHEEL && is_cloaked_atomic() && is_key_down(VK_MENU) {
            let hwnd = MAIN_HWND.load(Ordering::Relaxed);
            if hwnd != 0 {
                let delta = hiword as i16;
                // SAFETY: PostMessageW is asynchronous; passing signed wheel delta via wparam.
                unsafe { PostMessageW(hwnd, WM_APP_WHEEL, delta as u16 as usize, 0) };
            }
            return 1;
        }
    }
    // SAFETY: Passing unhandled events to the next hook in chain.
    unsafe { CallNextHookEx(0, code, wparam, lparam) }
}

unsafe extern "system" fn wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    wparam: Wparam,
    lparam: Lparam,
) -> Lresult {
    match msg {
        WM_APP_TOGGLE => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.handle_toggle();
                }
            });
            0
        }
        WM_APP_WHEEL => {
            let delta = (wparam & 0xFFFF) as u16 as i16;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.handle_wheel(delta);
                }
            });
            0
        }
        WM_APP_SWITCH => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.handle_switch();
                }
            });
            0
        }
        WM_APP_CAPTURED => {
            if let Some(binding) = Binding::unpack_msg(wparam) {
                let slot = lparam as u8;
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.finish_capture(slot, binding);
                    }
                });
            }
            0
        }
        WM_APP_CAPTURE_CANCEL => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.stop_capture(true);
                    app.show_balloon("已取消录入", "保留原有快捷键设置");
                }
            });
            0
        }
        WM_APP_CAPTURE_WARN => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow().as_ref() {
                    app.show_balloon(
                        "按键无效",
                        "普通字母/数字请搭配 Ctrl / Alt / Shift / Win 使用（或按 Esc 取消）",
                    );
                }
            });
            0
        }
        WM_HOTKEY => {
            let id = wparam as i32;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    match id {
                        HOTKEY_ID_CLOAK => app.handle_toggle(),
                        HOTKEY_ID_SWITCH => app.handle_switch(),
                        _ => {}
                    }
                }
            });
            0
        }
        WM_APP_TRAY => {
            let mouse_msg = (lparam & 0xFFFF) as u32;
            match mouse_msg {
                WM_RBUTTONUP => {
                    // 先构建菜单再释放 RefCell 借用，防止 TrackPopupMenu 模态循环期间定时器重入 panic
                    let menu = APP.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .map_or(0, App::build_context_menu)
                    });
                    if menu != 0 {
                        // SAFETY: Displaying and destroying the popup menu outside any RefCell borrow.
                        unsafe {
                            let mut pt = Point::default();
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            TrackPopupMenu(
                                menu,
                                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                ptr::null(),
                            );
                            PostMessageW(hwnd, 0, 0, 0);
                            DestroyMenu(menu);
                        }
                    }
                }
                WM_LBUTTONUP => {
                    // 左键轻点托盘图标：若正在隐身则一键顺滑还原
                    APP.with(|cell| {
                        if let Some(app) = cell.borrow_mut().as_mut()
                            && matches!(app.cloak.state(), CloakState::Cloaked(_))
                        {
                            let _ = app.cloak.restore_current_animated(true);
                            app.refresh_tray();
                            app.sync_anim_timer();
                        }
                    });
                }
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let cmd_id = wparam & 0xFFFF;
            let should_exit = APP.with(|cell| {
                cell.borrow_mut()
                    .as_mut()
                    .is_some_and(|app| app.handle_command(cmd_id))
            });
            if should_exit {
                // SAFETY: Calling DestroyWindow strictly after dropping the RefCell borrow avoids WM_DESTROY re-entrancy.
                unsafe { DestroyWindow(hwnd) };
            }
            0
        }
        WM_TIMER if wparam == WATCHDOG_TIMER_ID => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.handle_watchdog();
                }
            });
            0
        }
        WM_TIMER if wparam == ANIM_TIMER_ID => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.handle_anim_tick();
                }
            });
            0
        }
        WM_TIMER if wparam == CAPTURE_TIMER_ID => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.stop_capture(true);
                    app.show_balloon("录入已超时", "已自动恢复原有快捷键");
                }
            });
            0
        }
        WM_QUERYENDSESSION => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    let _ = app.cloak.restore_current(false);
                }
            });
            1
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        let _ = app.cloak.restore_current(false);
                        app.remove_tray_icon();
                    }
                });
            }
            0
        }
        WM_DESTROY => {
            APP.with(|cell| {
                if let Some(mut app) = cell.borrow_mut().take() {
                    let _ = app.cloak.restore_current(false);
                    app.remove_tray_icon();
                }
            });
            // SAFETY: Ends the main message loop cleanly.
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => {
            let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
            if tb_msg != 0 && msg == tb_msg {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow().as_ref() {
                        app.add_tray_icon();
                    }
                });
                return 0;
            }
            // SAFETY: Default window procedure for unhandled messages.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

struct HookGuard(Hhook);

impl Drop for HookGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: self.0 is an active hook installed by SetWindowsHookExW.
            unsafe { UnhookWindowsHookEx(self.0) };
        }
    }
}

fn main() {
    // 崩溃兜底：任何意外退出路径先无锁把隐身窗口还原为实体
    std::panic::set_hook(Box::new(|_| {
        emergency_restore();
    }));

    // 防多开：避免同时挂两个鼠标钩子互相打架
    let Some(_instance_guard) = SingleInstanceGuard::acquire("Local\\WindowCloak_SingleInstance_v1")
    else {
        return;
    };

    // SAFETY: GetModuleHandleW(null) returns the current executable's HINSTANCE.
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let class_name = to_wide("WindowCloakHiddenHost");

    let wc = WndClassExW {
        cb_size: size_of::<WndClassExW>() as u32,
        style: 0,
        lpfn_wnd_proc: wnd_proc,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: hinstance,
        h_icon: 0,
        h_cursor: 0,
        hbr_background: 0,
        lpsz_menu_name: ptr::null(),
        lpsz_class_name: class_name.as_ptr(),
        h_icon_sm: 0,
    };
    // SAFETY: wc is properly initialized with valid cb_size and class_name.
    if unsafe { RegisterClassExW(&wc) } == 0 {
        return;
    }

    let window_name = to_wide("WindowCloak");
    // SAFETY: Creating a hidden top-level host window to receive tray, timer, and session messages.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            hinstance,
            ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return;
    }
    MAIN_HWND.store(hwnd, Ordering::SeqCst);

    let tb_name = to_wide("TaskbarCreated");
    // SAFETY: tb_name is NUL-terminated UTF-16.
    let tb_msg = unsafe { RegisterWindowMessageW(tb_name.as_ptr()) };
    TASKBAR_CREATED_MSG.store(tb_msg, Ordering::Relaxed);

    let Some(app) = App::new(hwnd) else {
        // SAFETY: hwnd was created above.
        unsafe { DestroyWindow(hwnd) };
        return;
    };
    APP.with(|cell| {
        *cell.borrow_mut() = Some(app);
    });

    // SAFETY: Installing global low-level mouse hook; HookGuard ensures unhook on exit.
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, mouse_hook_proc, hinstance, 0) };
    if hook == 0 {
        // SAFETY: Clean up host window if hook registration fails.
        unsafe { DestroyWindow(hwnd) };
        return;
    }
    let _hook_guard = HookGuard(hook);

    let mut msg = Msg {
        hwnd: 0,
        message: 0,
        wparam: 0,
        lparam: 0,
        time: 0,
        pt: Point::default(),
    };
    // SAFETY: Standard Win32 message loop; GetMessageW returns 0 on WM_QUIT and -1 on error.
    while unsafe { GetMessageW(&mut msg, 0, 0, 0) } > 0 {
        // SAFETY: Translating and dispatching valid MSG retrieved above.
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // 保险起见再做一次无锁紧急复原
    emergency_restore();
}
