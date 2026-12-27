#![windows_subsystem = "windows"]

mod cloak;
mod config;
mod icon;
mod win32;

use std::cell::RefCell;
use std::mem::size_of;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicIsize, AtomicU16, AtomicU32, Ordering};

use cloak::{CloakManager, CloakState, ToggleOutcome, emergency_restore, is_cloaked_atomic};
use config::{Config, OpacityPercent, SideButton};
use icon::create_tray_icon;
use win32::{
    AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetAsyncKeyState, GetCursorPos, GetMessageW, GetModuleHandleW,
    HC_ACTION, Hhook, Hwnd, KillTimer, Lparam, Lresult, MF_CHECKED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, MsLlHookStruct, Msg, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP,
    NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NotifyIconDataW, OwnedIcon, Point, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    SetWindowsHookExW,
    Shell_NotifyIconW, SingleInstanceGuard, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TrackPopupMenu,
    TranslateMessage, UnhookWindowsHookEx, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON,
    VK_RWIN, VK_SHIFT, WH_MOUSE_LL, WM_APP, WM_COMMAND, WM_DESTROY, WM_ENDSESSION, WM_LBUTTONUP,
    WM_MOUSEWHEEL, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_TIMER, WM_XBUTTONDOWN, WM_XBUTTONUP,
    WndClassExW, Wparam, XBUTTON1, XBUTTON2, copy_wide_into, is_autostart_enabled,
    set_autostart_enabled, to_wide,
};

const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_TOGGLE: u32 = WM_APP + 2;
const WM_APP_WHEEL: u32 = WM_APP + 3;
const WM_APP_SWITCH: u32 = WM_APP + 4;

const TRAY_ICON_ID: u32 = 1;
const WATCHDOG_TIMER_ID: usize = 1;
const WATCHDOG_INTERVAL_MS: u32 = 500;
const ANIM_TIMER_ID: usize = 2;
const ANIM_INTERVAL_MS: u32 = 16;

const CMD_RESTORE: usize = 1001;
const CMD_OPACITY_30: usize = 1101;
const CMD_OPACITY_45: usize = 1102;
const CMD_OPACITY_60: usize = 1103;
const CMD_OPACITY_75: usize = 1104;
const CMD_BTN_FORWARD: usize = 1201;
const CMD_BTN_BACK: usize = 1202;
const CMD_TOGGLE_SWITCH: usize = 1250;
const CMD_AUTOSTART: usize = 1301;
const CMD_EXIT: usize = 1999;

const SIDE_DEBOUNCE_MS: u32 = 60;

/// 供低级鼠标钩子零锁访问的主窗口句柄、双侧键映射、配对吞噬标记与硬件防抖时间戳。
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static CLOAK_XBUTTON: AtomicU16 = AtomicU16::new(XBUTTON1);
static SWITCH_XBUTTON: AtomicU16 = AtomicU16::new(XBUTTON2);
static SWALLOWED_XBUTTON: AtomicU16 = AtomicU16::new(0);
static LAST_SIDE_TIME: AtomicU32 = AtomicU32::new(0);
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
}

impl App {
    fn new(hwnd: Hwnd) -> Option<Self> {
        let cfg_path = Config::default_path();
        let cfg = Config::load(&cfg_path);
        sync_button_atomics(cfg);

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
        };
        app.add_tray_icon();
        Some(app)
    }

    fn current_icon(&self) -> isize {
        match self.cloak.state() {
            CloakState::Idle => self.icon_idle.0,
            CloakState::Cloaked(_) => self.icon_cloaked.0,
        }
    }

    fn current_tooltip(&self) -> String {
        match self.cloak.state() {
            CloakState::Idle => {
                if self.cfg.switch_window_enabled {
                    format!(
                        "窗口隐身斗篷 · {}隐身 / {}切窗",
                        self.cfg.side_button.label(),
                        self.cfg.side_button.other().label()
                    )
                } else {
                    format!("窗口隐身斗篷 · 就绪（{}）", self.cfg.side_button.label())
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

    fn remove_tray_icon(&mut self) {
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

    fn handle_command(&mut self, cmd_id: usize) {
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
            CMD_BTN_FORWARD => self.set_side_button(SideButton::Forward),
            CMD_BTN_BACK => self.set_side_button(SideButton::Back),
            CMD_TOGGLE_SWITCH => {
                self.cfg.switch_window_enabled = !self.cfg.switch_window_enabled;
                sync_button_atomics(self.cfg);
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
                // SAFETY: Closing our own hidden message window triggers WM_DESTROY -> PostQuitMessage.
                unsafe { DestroyWindow(self.hwnd) };
            }
            _ => {}
        }
    }

    fn apply_opacity_preset(&mut self, pct: u8) {
        let opacity = OpacityPercent::clamped(pct);
        self.cfg.opacity = opacity;
        self.cfg.save(&self.cfg_path);
        let _ = self.cloak.set_opacity(opacity);
        self.refresh_tray();
    }

    fn set_side_button(&mut self, btn: SideButton) {
        self.cfg.side_button = btn;
        sync_button_atomics(self.cfg);
        self.cfg.save(&self.cfg_path);
        self.refresh_tray();
    }

    fn show_context_menu(&self) {
        // SAFETY: Creating and populating native Win32 popup menus, destroyed right after TrackPopupMenu.
        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return;
            }

            let header = match self.cloak.state() {
                CloakState::Idle => format!("就绪 · 按{}隐身当前窗口", self.cfg.side_button.label()),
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

            // 触发按键子菜单
            let btn_menu = CreatePopupMenu();
            if btn_menu != 0 {
                append_checked_item(
                    btn_menu,
                    CMD_BTN_BACK,
                    "前侧键切窗 / 后侧键隐身（默认）",
                    self.cfg.side_button == SideButton::Back,
                );
                append_checked_item(
                    btn_menu,
                    CMD_BTN_FORWARD,
                    "前侧键隐身 / 后侧键切窗",
                    self.cfg.side_button == SideButton::Forward,
                );
                let title = to_wide("侧键分工");
                AppendMenuW(menu, MF_POPUP, btn_menu as usize, title.as_ptr());
            }

            let switch_label = format!("{}：一键切窗口", self.cfg.side_button.other().label());
            append_checked_item(
                menu,
                CMD_TOGGLE_SWITCH,
                &switch_label,
                self.cfg.switch_window_enabled,
            );
            append_checked_item(menu, CMD_AUTOSTART, "开机自启", is_autostart_enabled());
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            append_menu_item(menu, MF_STRING, CMD_EXIT, "退出（自动还原窗口）");

            let mut pt = Point::default();
            GetCursorPos(&mut pt);
            // Win32 规范要求：弹出托盘菜单前必须把宿主窗置前，否则点击空白处不会自动关闭菜单
            SetForegroundWindow(self.hwnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                ptr::null(),
            );
            PostMessageW(self.hwnd, 0, 0, 0);
            DestroyMenu(menu);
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

fn sync_button_atomics(cfg: Config) {
    CLOAK_XBUTTON.store(cfg.side_button.as_xbutton(), Ordering::Relaxed);
    let switch_code = if cfg.switch_window_enabled {
        cfg.side_button.other().as_xbutton()
    } else {
        0
    };
    SWITCH_XBUTTON.store(switch_code, Ordering::Relaxed);
}

fn is_key_down(vk: i32) -> bool {
    // SAFETY: GetAsyncKeyState is fast and safe to query inside LL hook.
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

/// 当用户正按着修饰键或正在拖拽鼠标左/右键时，不触发侧键功能，避免与软件快捷键或拖拽打架。
fn has_busy_input_state() -> bool {
    is_key_down(VK_LBUTTON)
        || is_key_down(VK_RBUTTON)
        || is_key_down(VK_CONTROL)
        || is_key_down(VK_SHIFT)
        || is_key_down(VK_MENU)
        || is_key_down(VK_LWIN)
        || is_key_down(VK_RWIN)
}

/// 低级鼠标钩子：只做极速判定与异步投递消息，绝不在回调内做任何窗口操作。
unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: Wparam, lparam: Lparam) -> Lresult {
    if code == HC_ACTION && lparam != 0 {
        // SAFETY: For WH_MOUSE_LL with HC_ACTION, lparam points to a valid MSLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const MsLlHookStruct) };
        let msg = wparam as u32;
        let hiword = ((info.mouse_data >> 16) & 0xFFFF) as u16;
        let cloak_btn = CLOAK_XBUTTON.load(Ordering::Relaxed);
        let switch_btn = SWITCH_XBUTTON.load(Ordering::Relaxed);

        match msg {
            WM_XBUTTONDOWN if hiword == cloak_btn || (switch_btn != 0 && hiword == switch_btn) => {
                // 正在拖拽或按着修饰键时直接放行，避免与界面快捷键/框选操作打架
                if has_busy_input_state() {
                    // SAFETY: Passing unhandled event to next hook.
                    return unsafe { CallNextHookEx(0, code, wparam, lparam) };
                }
                // 吞掉该侧键按下并记下配对松手标记，避免浏览器/应用触发原生前进或后退
                SWALLOWED_XBUTTON.store(hiword, Ordering::Relaxed);

                // 60ms 微动硬件防抖：过滤物理开关抖动，不拖慢正常连按手感
                let prev_time = LAST_SIDE_TIME.swap(info.time, Ordering::Relaxed);
                if info.time.wrapping_sub(prev_time) >= SIDE_DEBOUNCE_MS {
                    let hwnd = MAIN_HWND.load(Ordering::Relaxed);
                    if hwnd != 0 {
                        let app_msg = if hiword == cloak_btn {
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
            WM_XBUTTONUP if hiword != 0 && SWALLOWED_XBUTTON.load(Ordering::Relaxed) == hiword => {
                // 仅成对吞掉已被拦截按下的松手事件，确保不残留孤立按键状态
                SWALLOWED_XBUTTON.store(0, Ordering::Relaxed);
                return 1;
            }
            WM_MOUSEWHEEL if is_cloaked_atomic() && is_key_down(VK_MENU) => {
                let hwnd = MAIN_HWND.load(Ordering::Relaxed);
                if hwnd != 0 {
                    let delta = hiword as i16;
                    // SAFETY: PostMessageW is asynchronous; passing signed wheel delta via wparam.
                    unsafe { PostMessageW(hwnd, WM_APP_WHEEL, delta as u16 as usize, 0) };
                }
                return 1;
            }
            _ => {}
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
        WM_APP_TRAY => {
            let mouse_msg = (lparam & 0xFFFF) as u32;
            match mouse_msg {
                WM_RBUTTONUP => {
                    APP.with(|cell| {
                        if let Some(app) = cell.borrow().as_ref() {
                            app.show_context_menu();
                        }
                    });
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
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.handle_command(cmd_id);
                }
            });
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
        WM_QUERYENDSESSION => {
            // 系统注销/关机前立刻还原隐身窗口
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
                // Explorer 任务栏重启后自动补回托盘图标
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
