use std::cell::RefCell;
use std::mem::size_of;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::{
    Binding, Modifiers, MouseButton, is_modifier_vk, is_standalone_vk_allowed,
};
use crate::win32::{
    AdjustWindowRectEx, BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CS_HREDRAW,
    CS_VREDRAW, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, CreateWindowExW, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS,
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DefWindowProcW, DeleteDC, DeleteObject,
    DestroyWindow, DrawTextW, EndPaint, FW_NORMAL, FW_SEMIBOLD, FillRect, GetAsyncKeyState,
    GetClientRect, GetModuleHandleW, GetSystemMetrics, HTCLIENT, Hdc, Hwnd, IDC_ARROW, IDC_HAND,
    InvalidateRect, LoadCursorW, Lparam, Lresult, OUT_DEFAULT_PRECIS, PS_SOLID, PaintStruct,
    Point, Rect, RegisterClassExW, RoundRect, SM_CXSCREEN, SM_CYSCREEN, SRCCOPY, SW_SHOW,
    SelectObject, SetBkMode, SetCursor, SetFocus, SetForegroundWindow, SetTextColor, ShowWindow,
    TRANSPARENT_BK, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT,
    WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WS_CAPTION,
    WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE,
    WndClassExW, Wparam, XBUTTON1, XBUTTON2, apply_dialog_dwm_style, get_window_dpi,
    is_windows_dark_mode, rgb, to_wide,
};

const DIALOG_CLASS: &str = "WindowCloakHotkeyDialog";
const BASE_WIDTH: i32 = 424;
const BASE_HEIGHT: i32 = 276;

static DIALOG_OPEN: AtomicBool = AtomicBool::new(false);
static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

pub fn is_dialog_open() -> bool {
    DIALOG_OPEN.load(Ordering::Relaxed)
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum Slot {
    Cloak,
    Switch,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum HitArea {
    None,
    SlotCloak,
    SlotSwitch,
    BtnReset,
    BtnCancel,
    BtnSave,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum StatusTone {
    Muted,
    Accent,
    Warn,
    Error,
}

struct Palette {
    bg: u32,
    card: u32,
    card_hover: u32,
    card_active: u32,
    border: u32,
    border_hover: u32,
    accent: u32,
    accent_hover: u32,
    text: u32,
    muted: u32,
    warn: u32,
    error: u32,
    btn_bg: u32,
    btn_hover: u32,
    btn_primary_text: u32,
}

impl Palette {
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: rgb(30, 31, 36),
                card: rgb(42, 44, 51),
                card_hover: rgb(50, 53, 62),
                card_active: rgb(35, 50, 74),
                border: rgb(64, 67, 78),
                border_hover: rgb(96, 102, 118),
                accent: rgb(76, 148, 255),
                accent_hover: rgb(98, 164, 255),
                text: rgb(241, 245, 249),
                muted: rgb(156, 163, 175),
                warn: rgb(251, 191, 36),
                error: rgb(248, 113, 113),
                btn_bg: rgb(46, 48, 56),
                btn_hover: rgb(58, 61, 71),
                btn_primary_text: rgb(255, 255, 255),
            }
        } else {
            Self {
                bg: rgb(246, 247, 251),
                card: rgb(255, 255, 255),
                card_hover: rgb(249, 251, 255),
                card_active: rgb(239, 246, 255),
                border: rgb(216, 221, 230),
                border_hover: rgb(156, 172, 196),
                accent: rgb(37, 99, 235),
                accent_hover: rgb(29, 78, 216),
                text: rgb(24, 30, 42),
                muted: rgb(107, 114, 128),
                warn: rgb(180, 83, 9),
                error: rgb(220, 38, 38),
                btn_bg: rgb(255, 255, 255),
                btn_hover: rgb(241, 245, 249),
                btn_primary_text: rgb(255, 255, 255),
            }
        }
    }
}

struct Layout {
    dpi: u32,
    slot_cloak: Rect,
    slot_switch: Rect,
    btn_reset: Rect,
    btn_cancel: Rect,
    btn_save: Rect,
}

impl Layout {
    fn new(dpi: u32) -> Self {
        let s = |v: i32| (v * dpi as i32 + 48) / 96;
        Self {
            dpi,
            slot_cloak: Rect {
                left: s(188),
                top: s(54),
                right: s(402),
                bottom: s(96),
            },
            slot_switch: Rect {
                left: s(188),
                top: s(124),
                right: s(402),
                bottom: s(166),
            },
            btn_reset: Rect {
                left: s(22),
                top: s(222),
                right: s(114),
                bottom: s(256),
            },
            btn_cancel: Rect {
                left: s(232),
                top: s(222),
                right: s(310),
                bottom: s(256),
            },
            btn_save: Rect {
                left: s(320),
                top: s(222),
                right: s(402),
                bottom: s(256),
            },
        }
    }

    fn scale(&self, v: i32) -> i32 {
        (v * self.dpi as i32 + 48) / 96
    }

    fn hit_test(&self, pt: Point) -> HitArea {
        if self.slot_cloak.contains(pt) {
            HitArea::SlotCloak
        } else if self.slot_switch.contains(pt) {
            HitArea::SlotSwitch
        } else if self.btn_reset.contains(pt) {
            HitArea::BtnReset
        } else if self.btn_cancel.contains(pt) {
            HitArea::BtnCancel
        } else if self.btn_save.contains(pt) {
            HitArea::BtnSave
        } else {
            HitArea::None
        }
    }
}

pub type SaveCallback = fn(Binding, Binding) -> Result<(), String>;
pub type CloseCallback = fn();

struct DialogState {
    hwnd: Hwnd,
    cloak_binding: Binding,
    switch_binding: Binding,
    recording: Option<Slot>,
    hover: HitArea,
    status_text: String,
    status_tone: StatusTone,
    dark: bool,
    on_save: SaveCallback,
    on_close: CloseCallback,
}

thread_local! {
    static DIALOG: RefCell<Option<DialogState>> = const { RefCell::new(None) };
}

/// 打开或前置「自定义快捷键」窗口。
pub fn open_or_focus(
    cloak_binding: Binding,
    switch_binding: Binding,
    icon: isize,
    on_save: SaveCallback,
    on_close: CloseCallback,
) {
    let existing = DIALOG.with(|cell| cell.borrow().as_ref().map(|d| d.hwnd));
    if let Some(hwnd) = existing {
        // SAFETY: hwnd is our live dialog window.
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
        }
        return;
    }

    // SAFETY: GetModuleHandleW(null) returns current executable's HINSTANCE.
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let class_wide = to_wide(DIALOG_CLASS);
    if !CLASS_REGISTERED.swap(true, Ordering::SeqCst) {
        let wc = WndClassExW {
            cb_size: size_of::<WndClassExW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: dialog_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinstance,
            h_icon: icon,
            h_cursor: 0,
            hbr_background: 0,
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_wide.as_ptr(),
            h_icon_sm: icon,
        };
        // SAFETY: wc is properly initialized.
        if unsafe { RegisterClassExW(&wc) } == 0 {
            CLASS_REGISTERED.store(false, Ordering::SeqCst);
            return;
        }
    }

    let dpi = get_window_dpi(0);
    let client_w = (BASE_WIDTH * dpi as i32 + 48) / 96;
    let client_h = (BASE_HEIGHT * dpi as i32 + 48) / 96;
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN | WS_VISIBLE;
    let ex_style = (WS_EX_TOPMOST as u32) | WS_EX_DLGMODALFRAME;

    let mut rect = Rect {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    // SAFETY: Adjusting desired client rect to outer window rect.
    unsafe { AdjustWindowRectEx(&mut rect, style, 0, ex_style) };
    let win_w = rect.width();
    let win_h = rect.height();

    // SAFETY: Querying primary screen size to center the dialog cleanly.
    let (screen_w, screen_h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let pos_x = ((screen_w - win_w) / 2).max(0);
    let pos_y = ((screen_h - win_h) / 2).max(0);

    let title = to_wide("自定义快捷键 · WindowCloak");
    // SAFETY: Creating our custom hotkey dialog window.
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_wide.as_ptr(),
            title.as_ptr(),
            style,
            pos_x,
            pos_y,
            win_w,
            win_h,
            0,
            0,
            hinstance,
            ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return;
    }

    let dark = is_windows_dark_mode();
    apply_dialog_dwm_style(hwnd, dark);

    DIALOG.with(|cell| {
        *cell.borrow_mut() = Some(DialogState {
            hwnd,
            cloak_binding,
            switch_binding,
            recording: None,
            hover: HitArea::None,
            status_text: "支持 Ctrl / Alt / Shift / Win 组合、F1–F12 及鼠标侧键 / 中键".to_owned(),
            status_tone: StatusTone::Muted,
            dark,
            on_save,
            on_close,
        });
    });
    DIALOG_OPEN.store(true, Ordering::SeqCst);

    // SAFETY: Showing, painting, and focusing the newly created dialog.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        InvalidateRect(hwnd, ptr::null(), 0);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
}

pub fn close_if_open() {
    let hwnd = DIALOG.with(|cell| cell.borrow().as_ref().map(|d| d.hwnd));
    if let Some(hwnd) = hwnd {
        // SAFETY: Closing our own dialog window.
        unsafe { DestroyWindow(hwnd) };
    }
}

fn is_vk_down(vk: i32) -> bool {
    // SAFETY: GetAsyncKeyState is safe to call on UI thread.
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

fn current_modifiers() -> Modifiers {
    let mut mods = Modifiers::NONE;
    if is_vk_down(VK_CONTROL) {
        mods = mods.union(Modifiers::CTRL);
    }
    if is_vk_down(VK_MENU) {
        mods = mods.union(Modifiers::ALT);
    }
    if is_vk_down(VK_SHIFT) {
        mods = mods.union(Modifiers::SHIFT);
    }
    if is_vk_down(VK_LWIN) || is_vk_down(VK_RWIN) {
        mods = mods.union(Modifiers::WIN);
    }
    mods
}

impl DialogState {
    fn set_status(&mut self, tone: StatusTone, text: impl Into<String>) {
        self.status_tone = tone;
        self.status_text = text.into();
    }

    fn assign_binding(&mut self, slot: Slot, binding: Binding) {
        let mut swapped = false;
        match slot {
            Slot::Cloak => {
                if self.switch_binding == binding {
                    self.switch_binding = self.cloak_binding;
                    swapped = true;
                }
                self.cloak_binding = binding;
            }
            Slot::Switch => {
                if self.cloak_binding == binding {
                    self.cloak_binding = self.switch_binding;
                    swapped = true;
                }
                self.switch_binding = binding;
            }
        }
        self.recording = None;
        if swapped {
            self.set_status(StatusTone::Accent, "已自动互换两项快捷键，点击「保存」生效");
        } else {
            self.set_status(
                StatusTone::Muted,
                format!("已录入「{}」，点击「保存」生效", binding.display_label()),
            );
        }
        self.invalidate();
    }

    fn handle_mouse_capture(&mut self, button: MouseButton) {
        let Some(slot) = self.recording else {
            return;
        };
        let binding = Binding::Mouse {
            button,
            mods: current_modifiers(),
        };
        self.assign_binding(slot, binding);
    }

    fn handle_key_down(&mut self, vk: u16) {
        if let Some(slot) = self.recording {
            let mods = current_modifiers();
            if vk == VK_ESCAPE as u16 && mods.is_empty() {
                self.recording = None;
                self.set_status(StatusTone::Muted, "已取消本次录入");
                self.invalidate();
                return;
            }
            if is_modifier_vk(vk) {
                self.invalidate();
                return;
            }
            if mods.is_empty() && !is_standalone_vk_allowed(vk) {
                self.set_status(StatusTone::Warn, "普通按键请搭配 Ctrl / Alt / Shift / Win 使用");
                self.invalidate();
                return;
            }
            self.assign_binding(slot, Binding::Key { vk, mods });
            return;
        }

        if vk == VK_ESCAPE as u16 {
            // SAFETY: Closing our dialog on Esc when not recording.
            unsafe { DestroyWindow(self.hwnd) };
        } else if vk == VK_RETURN as u16 {
            self.try_save();
        }
    }

    fn handle_left_click(&mut self, pt: Point) {
        let layout = Layout::new(get_window_dpi(self.hwnd));
        match layout.hit_test(pt) {
            HitArea::SlotCloak => {
                self.recording = Some(Slot::Cloak);
                self.set_status(StatusTone::Accent, "正在录入「窗口隐身」… 按 Esc 取消");
                self.invalidate();
            }
            HitArea::SlotSwitch => {
                self.recording = Some(Slot::Switch);
                self.set_status(StatusTone::Accent, "正在录入「一键切窗口」… 按 Esc 取消");
                self.invalidate();
            }
            HitArea::BtnReset => {
                self.recording = None;
                self.cloak_binding = Binding::DEFAULT_CLOAK;
                self.switch_binding = Binding::DEFAULT_SWITCH;
                self.set_status(StatusTone::Accent, "已恢复默认方案，点击「保存」生效");
                self.invalidate();
            }
            HitArea::BtnCancel => {
                // SAFETY: Closing our dialog on Cancel.
                unsafe { DestroyWindow(self.hwnd) };
            }
            HitArea::BtnSave => {
                self.try_save();
            }
            HitArea::None => {
                if self.recording.is_some() {
                    self.recording = None;
                    self.set_status(StatusTone::Muted, "已取消本次录入");
                    self.invalidate();
                }
            }
        }
    }

    fn try_save(&mut self) {
        self.recording = None;
        let on_save = self.on_save;
        match on_save(self.cloak_binding, self.switch_binding) {
            Ok(()) => {
                // SAFETY: Closing our dialog after successful save.
                unsafe { DestroyWindow(self.hwnd) };
            }
            Err(err) => {
                self.set_status(StatusTone::Error, err);
                self.invalidate();
            }
        }
    }

    fn invalidate(&self) {
        // SAFETY: Requesting repaint of our dialog window.
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0) };
    }

    fn paint(&self, hdc: Hdc) {
        let mut client = Rect::default();
        // SAFETY: Reading client area dimensions of our dialog window.
        unsafe { GetClientRect(self.hwnd, &mut client) };
        let width = client.width().max(1);
        let height = client.height().max(1);

        // 双缓冲绘制，零闪烁
        // SAFETY: Creating compatible offscreen DC and bitmap, cleaned up before returning.
        unsafe {
            let mem_dc = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, width, height);
            let old_bmp = SelectObject(mem_dc, bmp);

            self.paint_contents(mem_dc, client);
            BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);

            SelectObject(mem_dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem_dc);
        }
    }

    unsafe fn paint_contents(&self, hdc: Hdc, client: Rect) {
        let palette = Palette::for_theme(self.dark);
        let layout = Layout::new(get_window_dpi(self.hwnd));
        let s = |v: i32| layout.scale(v);

        // SAFETY: All GDI objects created in this function are restored and deleted before exit.
        unsafe {
            let bg_brush = CreateSolidBrush(palette.bg);
            FillRect(hdc, &client, bg_brush);
            DeleteObject(bg_brush);

            SetBkMode(hdc, TRANSPARENT_BK);

            let font_title = create_ui_font(s(15), FW_SEMIBOLD);
            let font_body = create_ui_font(s(14), FW_SEMIBOLD);
            let font_sub = create_ui_font(s(12), FW_NORMAL);
            let font_btn = create_ui_font(s(13), FW_SEMIBOLD);

            // 顶部引导提示
            draw_text(
                hdc,
                font_sub,
                palette.muted,
                "点击右侧按键框后，直接按下键盘组合键或鼠标侧键 / 中键",
                Rect {
                    left: s(22),
                    top: s(16),
                    right: s(402),
                    bottom: s(38),
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // 行 1：窗口隐身 / 还原
            draw_text(
                hdc,
                font_title,
                palette.text,
                "窗口隐身 / 还原",
                Rect {
                    left: s(22),
                    top: s(54),
                    right: s(178),
                    bottom: s(76),
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            draw_text(
                hdc,
                font_sub,
                palette.muted,
                "半透明置顶并鼠标穿透",
                Rect {
                    left: s(22),
                    top: s(76),
                    right: s(178),
                    bottom: s(96),
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            self.draw_slot(
                hdc,
                &palette,
                font_body,
                layout.slot_cloak,
                Slot::Cloak,
                s(8),
            );

            // 行 2：一键切窗口
            draw_text(
                hdc,
                font_title,
                palette.text,
                "一键切窗口",
                Rect {
                    left: s(22),
                    top: s(124),
                    right: s(178),
                    bottom: s(146),
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            draw_text(
                hdc,
                font_sub,
                palette.muted,
                "极速切换前台焦点",
                Rect {
                    left: s(22),
                    top: s(146),
                    right: s(178),
                    bottom: s(166),
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            self.draw_slot(
                hdc,
                &palette,
                font_body,
                layout.slot_switch,
                Slot::Switch,
                s(8),
            );

            // 状态反馈条
            let status_color = match self.status_tone {
                StatusTone::Muted => palette.muted,
                StatusTone::Accent => palette.accent,
                StatusTone::Warn => palette.warn,
                StatusTone::Error => palette.error,
            };
            draw_text(
                hdc,
                font_sub,
                status_color,
                &self.status_text,
                Rect {
                    left: s(22),
                    top: s(184),
                    right: s(402),
                    bottom: s(208),
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );

            // 底部按钮
            draw_button(
                hdc,
                font_btn,
                layout.btn_reset,
                "恢复默认",
                ButtonStyle {
                    fill: if self.hover == HitArea::BtnReset {
                        palette.btn_hover
                    } else {
                        palette.btn_bg
                    },
                    border: palette.border,
                    text_color: palette.text,
                    radius: s(7),
                },
            );
            draw_button(
                hdc,
                font_btn,
                layout.btn_cancel,
                "取消",
                ButtonStyle {
                    fill: if self.hover == HitArea::BtnCancel {
                        palette.btn_hover
                    } else {
                        palette.btn_bg
                    },
                    border: palette.border,
                    text_color: palette.text,
                    radius: s(7),
                },
            );
            let save_fill = if self.hover == HitArea::BtnSave {
                palette.accent_hover
            } else {
                palette.accent
            };
            draw_button(
                hdc,
                font_btn,
                layout.btn_save,
                "保存",
                ButtonStyle {
                    fill: save_fill,
                    border: save_fill,
                    text_color: palette.btn_primary_text,
                    radius: s(7),
                },
            );

            DeleteObject(font_title);
            DeleteObject(font_body);
            DeleteObject(font_sub);
            DeleteObject(font_btn);
        }
    }

    unsafe fn draw_slot(
        &self,
        hdc: Hdc,
        palette: &Palette,
        font: isize,
        rect: Rect,
        slot: Slot,
        radius: i32,
    ) {
        let (binding, hovered) = match slot {
            Slot::Cloak => (self.cloak_binding, self.hover == HitArea::SlotCloak),
            Slot::Switch => (self.switch_binding, self.hover == HitArea::SlotSwitch),
        };
        let is_recording = self.recording == Some(slot);
        let (fill, border, border_w, text_color) = if is_recording {
            (palette.card_active, palette.accent, 2, palette.accent)
        } else if hovered {
            (palette.card_hover, palette.border_hover, 1, palette.text)
        } else {
            (palette.card, palette.border, 1, palette.text)
        };

        let label = if is_recording {
            let live = current_modifiers().format_live_prefix();
            if live.is_empty() {
                "请按下快捷键…".to_owned()
            } else {
                live
            }
        } else {
            binding.display_label()
        };

        // SAFETY: Drawing rounded box and text into offscreen DC.
        unsafe {
            draw_rounded_box(hdc, rect, fill, border, border_w, radius);
            draw_text(
                hdc,
                font,
                text_color,
                &label,
                Rect {
                    left: rect.left + 8,
                    top: rect.top,
                    right: rect.right - 8,
                    bottom: rect.bottom,
                },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }
    }
}

struct ButtonStyle {
    fill: u32,
    border: u32,
    text_color: u32,
    radius: i32,
}

unsafe fn create_ui_font(height: i32, weight: i32) -> isize {
    let face = to_wide("Microsoft YaHei UI");
    // SAFETY: Creating a ClearType UI font; caller deletes it with DeleteObject.
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH,
            face.as_ptr(),
        )
    }
}

unsafe fn draw_rounded_box(
    hdc: Hdc,
    rect: Rect,
    fill: u32,
    border: u32,
    border_width: i32,
    radius: i32,
) {
    // SAFETY: Creating temporary brush and pen, restoring prior objects before deleting.
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, border_width, border);
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen);
        RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius * 2,
            radius * 2,
        );
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

unsafe fn draw_button(hdc: Hdc, font: isize, rect: Rect, label: &str, style: ButtonStyle) {
    // SAFETY: Forwarding to GDI helpers on valid offscreen DC.
    unsafe {
        draw_rounded_box(hdc, rect, style.fill, style.border, 1, style.radius);
        draw_text(
            hdc,
            font,
            style.text_color,
            label,
            rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
}

unsafe fn draw_text(
    hdc: Hdc,
    font: isize,
    color: u32,
    text: &str,
    mut rect: Rect,
    flags: u32,
) {
    let wide = to_wide(text);
    // SAFETY: Selecting font, drawing UTF-16 text, then restoring previous font.
    unsafe {
        let old_font = SelectObject(hdc, font);
        SetTextColor(hdc, color);
        DrawTextW(hdc, wide.as_ptr(), -1, &mut rect, flags);
        SelectObject(hdc, old_font);
    }
}

fn lparam_point(lparam: Lparam) -> Point {
    Point {
        x: (lparam & 0xFFFF) as i16 as i32,
        y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
    }
}

unsafe extern "system" fn dialog_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    wparam: Wparam,
    lparam: Lparam,
) -> Lresult {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PaintStruct {
                hdc: 0,
                f_erase: 0,
                rc_paint: Rect::default(),
                f_restore: 0,
                f_inc_update: 0,
                rgb_reserved: [0; 32],
            };
            // SAFETY: Standard BeginPaint / EndPaint pair for WM_PAINT.
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            DIALOG.with(|cell| {
                if let Some(dlg) = cell.borrow().as_ref() {
                    dlg.paint(hdc);
                }
            });
            // SAFETY: Matches BeginPaint above.
            unsafe { EndPaint(hwnd, &ps) };
            0
        }
        WM_MOUSEMOVE => {
            let pt = lparam_point(lparam);
            DIALOG.with(|cell| {
                if let Some(dlg) = cell.borrow_mut().as_mut() {
                    let layout = Layout::new(get_window_dpi(hwnd));
                    let next = layout.hit_test(pt);
                    if next != dlg.hover {
                        dlg.hover = next;
                        dlg.invalidate();
                    }
                }
            });
            0
        }
        WM_SETCURSOR => {
            let hit_code = (lparam & 0xFFFF) as i16 as isize;
            if hit_code == HTCLIENT {
                let interactive = DIALOG.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .is_some_and(|d| d.hover != HitArea::None)
                });
                let cursor_id = if interactive { IDC_HAND } else { IDC_ARROW };
                // SAFETY: Loading standard Win32 system cursor via integer resource ID.
                unsafe {
                    let hcursor = LoadCursorW(0, cursor_id as *const u16);
                    SetCursor(hcursor);
                }
                return 1;
            }
            // SAFETY: Non-client cursor handled by DefWindowProcW.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_LBUTTONDOWN => {
            let pt = lparam_point(lparam);
            DIALOG.with(|cell| {
                if let Some(dlg) = cell.borrow_mut().as_mut() {
                    dlg.handle_left_click(pt);
                }
            });
            0
        }
        WM_MBUTTONDOWN => {
            DIALOG.with(|cell| {
                if let Some(dlg) = cell.borrow_mut().as_mut() {
                    dlg.handle_mouse_capture(MouseButton::Middle);
                }
            });
            0
        }
        WM_XBUTTONDOWN => {
            let hiword = ((wparam >> 16) & 0xFFFF) as u16;
            let button = match hiword {
                XBUTTON1 => Some(MouseButton::Back),
                XBUTTON2 => Some(MouseButton::Forward),
                _ => None,
            };
            if let Some(btn) = button {
                DIALOG.with(|cell| {
                    if let Some(dlg) = cell.borrow_mut().as_mut() {
                        dlg.handle_mouse_capture(btn);
                    }
                });
                return 1;
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = (wparam & 0xFFFF) as u16;
            DIALOG.with(|cell| {
                if let Some(dlg) = cell.borrow_mut().as_mut() {
                    dlg.handle_key_down(vk);
                }
            });
            0
        }
        WM_KEYUP | WM_SYSKEYUP => {
            let vk = (wparam & 0xFFFF) as u16;
            if is_modifier_vk(vk) {
                DIALOG.with(|cell| {
                    if let Some(dlg) = cell.borrow().as_ref()
                        && dlg.recording.is_some()
                    {
                        dlg.invalidate();
                    }
                });
            }
            0
        }
        WM_CLOSE => {
            // SAFETY: Destroying our dialog window triggers WM_DESTROY.
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            DIALOG_OPEN.store(false, Ordering::SeqCst);
            let on_close = DIALOG.with(|cell| cell.borrow_mut().take().map(|d| d.on_close));
            if let Some(cb) = on_close {
                cb();
            }
            0
        }
        _ => {
            // SAFETY: Default window procedure for unhandled messages.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}
