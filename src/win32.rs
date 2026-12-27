use std::ffi::OsStr;
use std::iter::once;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

pub type Hwnd = isize;
pub type Hinstance = isize;
pub type Hicon = isize;
pub type Hmenu = isize;
pub type Hhook = isize;
pub type Handle = isize;
pub type Hbitmap = isize;
pub type Hdc = isize;
pub type Hbrush = isize;
pub type Hpen = isize;
pub type Hfont = isize;
pub type Hcursor = isize;
pub type Wparam = usize;
pub type Lparam = isize;
pub type Lresult = isize;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUERYENDSESSION: u32 = 0x0011;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_ENDSESSION: u32 = 0x0016;
pub const WM_SETCURSOR: u32 = 0x0020;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_XBUTTONDOWN: u32 = 0x020B;
pub const WM_XBUTTONUP: u32 = 0x020C;
pub const WM_HOTKEY: u32 = 0x0312;
pub const WM_APP: u32 = 0x8000;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub const WH_MOUSE_LL: i32 = 14;
pub const HC_ACTION: i32 = 0;

pub const XBUTTON1: u16 = 0x0001;
pub const XBUTTON2: u16 = 0x0002;

pub const VK_LBUTTON: i32 = 0x01;
pub const VK_RBUTTON: i32 = 0x02;
pub const VK_RETURN: i32 = 0x0D;
pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const VK_MENU: i32 = 0x12;
pub const VK_ESCAPE: i32 = 0x1B;
pub const VK_LWIN: i32 = 0x5B;
pub const VK_RWIN: i32 = 0x5C;

pub const WS_OVERLAPPED: u32 = 0x0000_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const CS_HREDRAW: u32 = 0x0002;
pub const CS_VREDRAW: u32 = 0x0001;

pub const GWL_EXSTYLE: i32 = -20;
pub const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
pub const WS_EX_TOPMOST: isize = 0x0000_0008;
pub const WS_EX_TRANSPARENT: isize = 0x0000_0020;
pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
pub const WS_EX_APPWINDOW: isize = 0x0004_0000;
pub const WS_EX_LAYERED: isize = 0x0008_0000;
pub const WS_EX_NOACTIVATE: isize = 0x0800_0000;

pub const SW_SHOW: i32 = 5;
pub const SW_RESTORE: i32 = 9;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const HTCLIENT: isize = 1;
pub const IDC_ARROW: usize = 32512;
pub const IDC_HAND: usize = 32649;

pub const PS_SOLID: i32 = 0;
pub const TRANSPARENT_BK: i32 = 1;
pub const SRCCOPY: u32 = 0x00CC_0020;
pub const LOGPIXELSX: i32 = 88;
pub const FW_NORMAL: i32 = 400;
pub const FW_SEMIBOLD: i32 = 600;
pub const DEFAULT_CHARSET: u32 = 1;
pub const OUT_DEFAULT_PRECIS: u32 = 0;
pub const CLIP_DEFAULT_PRECIS: u32 = 0;
pub const CLEARTYPE_QUALITY: u32 = 5;
pub const DEFAULT_PITCH: u32 = 0;
pub const DT_LEFT: u32 = 0x0000;
pub const DT_CENTER: u32 = 0x0001;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_END_ELLIPSIS: u32 = 0x8000;
pub const DT_NOPREFIX: u32 = 0x0800;

pub const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWCP_ROUND: u32 = 2;

pub const LWA_ALPHA: u32 = 0x0000_0002;

pub const HWND_TOPMOST: Hwnd = -1;
pub const HWND_NOTOPMOST: Hwnd = -2;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;

pub const GA_ROOT: u32 = 2;
pub const GW_HWNDNEXT: u32 = 2;
pub const GW_OWNER: u32 = 4;

pub const NIM_ADD: u32 = 0x0000_0000;
pub const NIM_MODIFY: u32 = 0x0000_0001;
pub const NIM_DELETE: u32 = 0x0000_0002;
pub const NIF_MESSAGE: u32 = 0x0000_0001;
pub const NIF_ICON: u32 = 0x0000_0002;
pub const NIF_TIP: u32 = 0x0000_0004;
pub const NIF_INFO: u32 = 0x0000_0010;
pub const NIIF_INFO: u32 = 0x0000_0001;

pub const MF_STRING: u32 = 0x0000_0000;
pub const MF_GRAYED: u32 = 0x0000_0001;
pub const MF_CHECKED: u32 = 0x0000_0008;
pub const MF_POPUP: u32 = 0x0000_0010;
pub const MF_SEPARATOR: u32 = 0x0000_0800;

pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_BOTTOMALIGN: u32 = 0x0020;

pub const ERROR_ALREADY_EXISTS: u32 = 183;

pub const HKEY_CURRENT_USER: isize = -2_147_483_647; // 0x8000_0001
pub const KEY_READ: u32 = 0x20019;
pub const KEY_WRITE: u32 = 0x20006;
pub const REG_SZ: u32 = 1;

pub const BI_RGB: u32 = 0;
pub const DIB_RGB_COLORS: u32 = 0;

pub const DWMWA_CLOAKED: u32 = 14;

pub type WndProc = unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;
pub type HookProc = unsafe extern "system" fn(i32, Wparam, Lparam) -> Lresult;
pub type EnumWindowsProc = unsafe extern "system" fn(Hwnd, Lparam) -> i32;

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn contains(self, pt: Point) -> bool {
        pt.x >= self.left && pt.x < self.right && pt.y >= self.top && pt.y < self.bottom
    }

    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }
}

#[repr(C)]
pub struct Msg {
    pub hwnd: Hwnd,
    pub message: u32,
    pub wparam: Wparam,
    pub lparam: Lparam,
    pub time: u32,
    pub pt: Point,
}

#[repr(C)]
pub struct WndClassExW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: WndProc,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: Hinstance,
    pub h_icon: Hicon,
    pub h_cursor: isize,
    pub hbr_background: isize,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: Hicon,
}

#[repr(C)]
pub struct MsLlHookStruct {
    pub pt: Point,
    pub mouse_data: u32,
    pub flags: u32,
    pub time: u32,
    pub dw_extra_info: usize,
}

#[repr(C)]
pub struct NotifyIconDataW {
    pub cb_size: u32,
    pub hwnd: Hwnd,
    pub u_id: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: Hicon,
    pub sz_tip: [u16; 128],
    pub dw_state: u32,
    pub dw_state_mask: u32,
    pub sz_info: [u16; 256],
    pub u_timeout_or_version: u32,
    pub sz_info_title: [u16; 64],
    pub dw_info_flags: u32,
}

#[repr(C)]
pub struct BitmapV5Header {
    pub b_v5_size: u32,
    pub b_v5_width: i32,
    pub b_v5_height: i32,
    pub b_v5_planes: u16,
    pub b_v5_bit_count: u16,
    pub b_v5_compression: u32,
    pub b_v5_size_image: u32,
    pub b_v5_x_pels_per_meter: i32,
    pub b_v5_y_pels_per_meter: i32,
    pub b_v5_clr_used: u32,
    pub b_v5_clr_important: u32,
    pub b_v5_red_mask: u32,
    pub b_v5_green_mask: u32,
    pub b_v5_blue_mask: u32,
    pub b_v5_alpha_mask: u32,
    pub b_v5_cs_type: u32,
    pub b_v5_endpoints: [i32; 9],
    pub b_v5_gamma_red: u32,
    pub b_v5_gamma_green: u32,
    pub b_v5_gamma_blue: u32,
    pub b_v5_intent: u32,
    pub b_v5_profile_data: u32,
    pub b_v5_profile_size: u32,
    pub b_v5_reserved: u32,
}

#[repr(C)]
pub struct IconInfo {
    pub f_icon: i32,
    pub x_hotspot: u32,
    pub y_hotspot: u32,
    pub hbm_mask: Hbitmap,
    pub hbm_color: Hbitmap,
}

#[repr(C)]
pub struct PaintStruct {
    pub hdc: Hdc,
    pub f_erase: i32,
    pub rc_paint: Rect,
    pub f_restore: i32,
    pub f_inc_update: i32,
    pub rgb_reserved: [u8; 32],
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassExW(wc: *const WndClassExW) -> u16;
    pub fn RegisterWindowMessageW(lp_string: *const u16) -> u32;
    pub fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: Hwnd,
        h_menu: Hmenu,
        h_instance: Hinstance,
        lp_param: *mut core::ffi::c_void,
    ) -> Hwnd;
    pub fn DestroyWindow(hwnd: Hwnd) -> i32;
    pub fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
    pub fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(lp_msg: *const Msg) -> i32;
    pub fn DispatchMessageW(lp_msg: *const Msg) -> Lresult;
    pub fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> i32;
    pub fn PostQuitMessage(exit_code: i32);
    pub fn SetTimer(hwnd: Hwnd, id: usize, elapse_ms: u32, func: isize) -> usize;
    pub fn KillTimer(hwnd: Hwnd, id: usize) -> i32;
    pub fn RegisterHotKey(hwnd: Hwnd, id: i32, fs_modifiers: u32, vk: u32) -> i32;
    pub fn UnregisterHotKey(hwnd: Hwnd, id: i32) -> i32;

    pub fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    pub fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> i32;
    pub fn GetDC(hwnd: Hwnd) -> Hdc;
    pub fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
    pub fn FillRect(hdc: Hdc, lprc: *const Rect, hbr: Hbrush) -> i32;
    pub fn DrawTextW(
        hdc: Hdc,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
    pub fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
    pub fn GetClientRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;
    pub fn AdjustWindowRectEx(
        lp_rect: *mut Rect,
        dw_style: u32,
        b_menu: i32,
        dw_ex_style: u32,
    ) -> i32;
    pub fn SetFocus(hwnd: Hwnd) -> Hwnd;
    pub fn GetSystemMetrics(n_index: i32) -> i32;
    pub fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    pub fn SetCursor(h_cursor: Hcursor) -> Hcursor;

    pub fn SetWindowsHookExW(id_hook: i32, lpfn: HookProc, hmod: Hinstance, thread_id: u32) -> Hhook;
    pub fn UnhookWindowsHookEx(hhk: Hhook) -> i32;
    pub fn CallNextHookEx(hhk: Hhook, n_code: i32, wparam: Wparam, lparam: Lparam) -> Lresult;

    pub fn GetForegroundWindow() -> Hwnd;
    pub fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    pub fn BringWindowToTop(hwnd: Hwnd) -> i32;
    pub fn EnumWindows(lp_enum_func: EnumWindowsProc, lparam: Lparam) -> i32;
    pub fn GetAncestor(hwnd: Hwnd, ga_flags: u32) -> Hwnd;
    pub fn GetWindow(hwnd: Hwnd, u_cmd: u32) -> Hwnd;
    pub fn IsWindow(hwnd: Hwnd) -> i32;
    pub fn IsWindowVisible(hwnd: Hwnd) -> i32;
    pub fn IsIconic(hwnd: Hwnd) -> i32;
    pub fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
    pub fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    pub fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
    pub fn GetLayeredWindowAttributes(
        hwnd: Hwnd,
        pcr_key: *mut u32,
        pb_alpha: *mut u8,
        pdw_flags: *mut u32,
    ) -> i32;
    pub fn SetLayeredWindowAttributes(hwnd: Hwnd, cr_key: u32, b_alpha: u8, dw_flags: u32) -> i32;
    pub fn SetWindowPos(
        hwnd: Hwnd,
        hwnd_insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
    pub fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
    pub fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
    pub fn GetClassNameW(hwnd: Hwnd, lp_class_name: *mut u16, n_max_count: i32) -> i32;
    pub fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
    pub fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: i32) -> i32;
    pub fn SwitchToThisWindow(hwnd: Hwnd, f_alt_tab: i32);
    pub fn GetAsyncKeyState(v_key: i32) -> i16;
    pub fn GetCursorPos(lp_point: *mut Point) -> i32;
    pub fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;

    pub fn CreatePopupMenu() -> Hmenu;
    pub fn AppendMenuW(h_menu: Hmenu, u_flags: u32, u_id_new_item: usize, lp_new_item: *const u16)
        -> i32;
    pub fn TrackPopupMenu(
        h_menu: Hmenu,
        u_flags: u32,
        x: i32,
        y: i32,
        n_reserved: i32,
        hwnd: Hwnd,
        prc_rect: *const core::ffi::c_void,
    ) -> i32;
    pub fn DestroyMenu(h_menu: Hmenu) -> i32;

    pub fn CreateIconIndirect(piconinfo: *const IconInfo) -> Hicon;
    pub fn DestroyIcon(h_icon: Hicon) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    pub fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hinstance;
    pub fn GetProcAddress(h_module: Hinstance, lp_proc_name: *const u8) -> isize;
    pub fn GetCurrentProcessId() -> u32;
    pub fn GetCurrentThreadId() -> u32;
    pub fn GetLastError() -> u32;
    pub fn SetLastError(dw_err_code: u32);
    pub fn CreateMutexW(
        lp_mutex_attributes: *const core::ffi::c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> Handle;
    pub fn CloseHandle(h_object: Handle) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateDIBSection(
        hdc: isize,
        pbmi: *const core::ffi::c_void,
        usage: u32,
        ppv_bits: *mut *mut core::ffi::c_void,
        h_section: Handle,
        offset: u32,
    ) -> Hbitmap;
    pub fn CreateBitmap(
        n_width: i32,
        n_height: i32,
        n_planes: u32,
        n_bit_count: u32,
        lp_bits: *const core::ffi::c_void,
    ) -> Hbitmap;
    pub fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    pub fn DeleteDC(hdc: Hdc) -> i32;
    pub fn CreateCompatibleBitmap(hdc: Hdc, cx: i32, cy: i32) -> Hbitmap;
    pub fn SelectObject(hdc: Hdc, h: isize) -> isize;
    pub fn BitBlt(
        hdc: Hdc,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: Hdc,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    pub fn CreateSolidBrush(color: u32) -> Hbrush;
    pub fn CreatePen(i_style: i32, c_width: i32, color: u32) -> Hpen;
    pub fn RoundRect(
        hdc: Hdc,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    pub fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    pub fn SetTextColor(hdc: Hdc, color: u32) -> u32;
    pub fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> Hfont;
    pub fn GetDeviceCaps(hdc: Hdc, index: i32) -> i32;
    pub fn DeleteObject(ho: isize) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegOpenKeyExW(
        h_key: isize,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;
    pub fn RegSetValueExW(
        h_key: isize,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;
    pub fn RegDeleteValueW(h_key: isize, lp_value_name: *const u16) -> i32;
    pub fn RegQueryValueExW(
        h_key: isize,
        lp_value_name: *const u16,
        lp_reserved: *const u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    pub fn RegCloseKey(h_key: isize) -> i32;
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(once(0)).collect()
}

pub fn copy_wide_into(dst: &mut [u16], src: &str) {
    dst.fill(0);
    let max_chars = dst.len().saturating_sub(1);
    for (slot, unit) in dst.iter_mut().take(max_chars).zip(OsStr::new(src).encode_wide()) {
        *slot = unit;
    }
}

pub fn get_window_title(hwnd: Hwnd) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: buf is a valid writable UTF-16 buffer of length 256.
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

pub fn get_window_class(hwnd: Hwnd) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: buf is a valid writable UTF-16 buffer of length 128.
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

pub fn get_window_pid(hwnd: Hwnd) -> u32 {
    let mut pid = 0u32;
    // SAFETY: pid is a valid mutable u32 pointer.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

pub fn is_window_alive(hwnd: Hwnd) -> bool {
    // SAFETY: IsWindow safely accepts any HWND value.
    unsafe { IsWindow(hwnd) != 0 }
}

pub fn is_window_visible(hwnd: Hwnd) -> bool {
    // SAFETY: IsWindowVisible safely accepts any HWND value.
    unsafe { IsWindowVisible(hwnd) != 0 }
}

pub fn is_window_minimized(hwnd: Hwnd) -> bool {
    // SAFETY: IsIconic safely accepts any HWND value.
    unsafe { IsIconic(hwnd) != 0 }
}

type DwmGetWindowAttributeFn =
    unsafe extern "system" fn(Hwnd, u32, *mut core::ffi::c_void, u32) -> i32;

/// 判断窗口是否被 Windows DWM 隐藏（如 UWP 后台挂起窗口或位于其他虚拟桌面）。
/// 动态加载系统 dwmapi.dll，不依赖工具链自带静态导入库。
pub fn is_dwm_cloaked(hwnd: Hwnd) -> bool {
    static DWM_FN: std::sync::OnceLock<Option<DwmGetWindowAttributeFn>> =
        std::sync::OnceLock::new();
    let func = *DWM_FN.get_or_init(|| {
        let dll = to_wide("dwmapi.dll");
        // SAFETY: dll is NUL-terminated UTF-16; LoadLibraryW returns module handle or 0.
        let hmod = unsafe { LoadLibraryW(dll.as_ptr()) };
        if hmod == 0 {
            return None;
        }
        // SAFETY: Function name is NUL-terminated ASCII; signature matches Win32 DwmGetWindowAttribute.
        let proc = unsafe { GetProcAddress(hmod, c"DwmGetWindowAttribute".as_ptr().cast()) };
        if proc == 0 {
            return None;
        }
        // SAFETY: Non-zero proc pointer from dwmapi.dll matches DwmGetWindowAttributeFn ABI.
        Some(unsafe { core::mem::transmute::<isize, DwmGetWindowAttributeFn>(proc) })
    });

    let Some(dwm_get_attr) = func else {
        return false;
    };
    let mut cloaked: u32 = 0;
    // SAFETY: cloaked is a valid u32 out-param matching size_of::<u32>().
    let hr = unsafe {
        dwm_get_attr(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            core::mem::size_of::<u32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

pub fn get_window_rect(hwnd: Hwnd) -> Option<Rect> {
    let mut rect = Rect::default();
    // SAFETY: rect is a valid writable RECT out-param.
    let ok = unsafe { GetWindowRect(hwnd, &mut rect) != 0 };
    ok.then_some(rect)
}

pub fn get_cursor_pos() -> Option<Point> {
    let mut pt = Point::default();
    // SAFETY: pt is a valid writable POINT out-param.
    let ok = unsafe { GetCursorPos(&mut pt) != 0 };
    ok.then_some(pt)
}

/// 按当前 Z 序从前到后枚举所有顶层窗口句柄。
pub fn enum_top_windows() -> Vec<Hwnd> {
    unsafe extern "system" fn collect(hwnd: Hwnd, lparam: Lparam) -> i32 {
        if lparam != 0 {
            // SAFETY: lparam points to the Vec<Hwnd> alive for the duration of EnumWindows.
            let list = unsafe { &mut *(lparam as *mut Vec<Hwnd>) };
            list.push(hwnd);
        }
        1
    }

    let mut list = Vec::with_capacity(64);
    // SAFETY: EnumWindows synchronously invokes collect before returning, so &mut list remains valid.
    unsafe { EnumWindows(collect, (&raw mut list) as Lparam) };
    list
}

/// 零拷贝检查窗口是否有非空标题，避免在枚举大量窗口时反复分配字符串。
pub fn has_window_title(hwnd: Hwnd) -> bool {
    // SAFETY: GetWindowTextLengthW safely accepts any live HWND.
    unsafe { GetWindowTextLengthW(hwnd) > 0 }
}

/// 极速、可靠地把键盘焦点切到目标窗口，不模拟 Alt 按键，绝不误触目标软件的菜单或快捷键。
pub fn focus_window_reliably(target: Hwnd) {
    if !is_window_alive(target) {
        return;
    }
    if is_window_minimized(target) {
        // SAFETY: target is a live window.
        unsafe { ShowWindow(target, SW_RESTORE) };
    }
    // SAFETY: SwitchToThisWindow is Windows' native Alt-Tab activation path (fast, no menu side effect).
    unsafe {
        SwitchToThisWindow(target, 1);
        if GetForegroundWindow() == target {
            return;
        }
        if SetForegroundWindow(target) != 0 {
            return;
        }

        let fg = GetForegroundWindow();
        let fg_tid = if fg != 0 {
            GetWindowThreadProcessId(fg, ptr::null_mut())
        } else {
            0
        };
        let cur_tid = GetCurrentThreadId();
        let attached =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, 0);
        }
    }
}

/// 单实例内核互斥锁，Drop 时自动关闭句柄。
pub struct SingleInstanceGuard(Handle);

impl SingleInstanceGuard {
    pub fn acquire(name: &str) -> Option<Self> {
        let wide = to_wide(name);
        // SAFETY: wide is NUL-terminated UTF-16.
        let handle = unsafe { CreateMutexW(ptr::null(), 1, wide.as_ptr()) };
        if handle == 0 {
            return None;
        }
        // SAFETY: GetLastError reads thread-local Win32 error code.
        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            // SAFETY: handle is valid and must be closed before returning None.
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self(handle))
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: self.0 is a valid mutex handle owned by this guard.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// RAII 图标句柄，Drop 时销毁。
pub struct OwnedIcon(pub Hicon);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: self.0 is an owned HICON created by CreateIconIndirect.
            unsafe { DestroyIcon(self.0) };
        }
    }
}

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTOSTART_VALUE: &str = "WindowCloak";

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide(RUN_SUBKEY);
    let value = to_wide(AUTOSTART_VALUE);
    let mut hkey: isize = 0;
    // SAFETY: subkey is NUL-terminated UTF-16 and hkey is valid out-param.
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 {
        return false;
    }
    let mut size = 0u32;
    // SAFETY: Querying existence/size of registry value with valid open key.
    let exists = unsafe {
        RegQueryValueExW(
            hkey,
            value.as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut size,
        ) == 0
    };
    // SAFETY: hkey was opened above.
    unsafe { RegCloseKey(hkey) };
    exists
}

pub fn set_autostart_enabled(enable: bool) -> bool {
    let subkey = to_wide(RUN_SUBKEY);
    let value = to_wide(AUTOSTART_VALUE);
    let mut hkey: isize = 0;
    // SAFETY: subkey is NUL-terminated UTF-16 and hkey is valid out-param.
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey) };
    if status != 0 {
        return false;
    }
    let ok = if enable {
        let Ok(exe) = std::env::current_exe() else {
            // SAFETY: hkey was opened above.
            unsafe { RegCloseKey(hkey) };
            return false;
        };
        let cmd = format!("\"{}\"", exe.display());
        let wide = to_wide(&cmd);
        let bytes = (wide.len() * 2) as u32;
        // SAFETY: wide buffer lives across RegSetValueExW call and byte length matches UTF-16 slice.
        unsafe {
            RegSetValueExW(
                hkey,
                value.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr().cast::<u8>(),
                bytes,
            ) == 0
        }
    } else {
        // SAFETY: Deleting registry value on valid open key.
        unsafe { RegDeleteValueW(hkey, value.as_ptr()) == 0 }
    };
    // SAFETY: hkey was opened above.
    unsafe { RegCloseKey(hkey) };
    ok
}

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// 启用 Per-Monitor V2 DPI 感知，确保弹窗在高分屏下文字与圆角清晰锐利。
pub fn enable_dpi_awareness() {
    type SetProcessDpiAwarenessContextFn = unsafe extern "system" fn(isize) -> i32;
    let dll = to_wide("user32.dll");
    // SAFETY: user32.dll is already loaded in every Win32 GUI process.
    let hmod = unsafe { LoadLibraryW(dll.as_ptr()) };
    if hmod == 0 {
        return;
    }
    // SAFETY: Querying optional Win10 1703+ API by NUL-terminated ASCII name.
    let proc = unsafe { GetProcAddress(hmod, c"SetProcessDpiAwarenessContext".as_ptr().cast()) };
    if proc != 0 {
        // SAFETY: Valid function pointer matching SetProcessDpiAwarenessContext ABI; -4 is DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2.
        let func: SetProcessDpiAwarenessContextFn = unsafe { core::mem::transmute(proc) };
        unsafe { func(-4) };
    }
}

/// 读取当前窗口（或屏幕）DPI，默认回退 96。
pub fn get_window_dpi(hwnd: Hwnd) -> u32 {
    type GetDpiForWindowFn = unsafe extern "system" fn(Hwnd) -> u32;
    static DPI_FN: std::sync::OnceLock<Option<GetDpiForWindowFn>> = std::sync::OnceLock::new();
    let func = *DPI_FN.get_or_init(|| {
        let dll = to_wide("user32.dll");
        // SAFETY: user32.dll is loaded.
        let hmod = unsafe { LoadLibraryW(dll.as_ptr()) };
        if hmod == 0 {
            return None;
        }
        // SAFETY: Querying GetDpiForWindow.
        let proc = unsafe { GetProcAddress(hmod, c"GetDpiForWindow".as_ptr().cast()) };
        if proc == 0 {
            return None;
        }
        // SAFETY: Matches GetDpiForWindow ABI.
        Some(unsafe { core::mem::transmute::<isize, GetDpiForWindowFn>(proc) })
    });
    if let Some(f) = func {
        // SAFETY: hwnd is a valid window or 0.
        let dpi = unsafe { f(hwnd) };
        if dpi >= 96 {
            return dpi;
        }
    }
    // SAFETY: GetDC(0) returns screen DC; released immediately.
    unsafe {
        let hdc = GetDC(0);
        if hdc == 0 {
            return 96;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSX);
        ReleaseDC(0, hdc);
        u32::try_from(dpi).unwrap_or(96).max(96)
    }
}

/// 为弹窗套用 Windows 11 原生圆角与深色/浅色标题栏。
pub fn apply_dialog_dwm_style(hwnd: Hwnd, dark: bool) {
    type DwmSetWindowAttributeFn =
        unsafe extern "system" fn(Hwnd, u32, *const core::ffi::c_void, u32) -> i32;
    static DWM_SET_FN: std::sync::OnceLock<Option<DwmSetWindowAttributeFn>> =
        std::sync::OnceLock::new();
    let func = *DWM_SET_FN.get_or_init(|| {
        let dll = to_wide("dwmapi.dll");
        // SAFETY: Loading system dwmapi.dll.
        let hmod = unsafe { LoadLibraryW(dll.as_ptr()) };
        if hmod == 0 {
            return None;
        }
        // SAFETY: Querying DwmSetWindowAttribute.
        let proc = unsafe { GetProcAddress(hmod, c"DwmSetWindowAttribute".as_ptr().cast()) };
        if proc == 0 {
            return None;
        }
        // SAFETY: Matches DwmSetWindowAttribute ABI.
        Some(unsafe { core::mem::transmute::<isize, DwmSetWindowAttributeFn>(proc) })
    });

    let Some(set_attr) = func else {
        return;
    };
    let dark_val: u32 = u32::from(dark);
    let corner_val: u32 = DWMWCP_ROUND;
    // SAFETY: Passing valid pointers to u32 attributes for our live HWND.
    unsafe {
        let _ = set_attr(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_val).cast(),
            core::mem::size_of::<u32>() as u32,
        );
        let _ = set_attr(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner_val).cast(),
            core::mem::size_of::<u32>() as u32,
        );
    }
}

/// 查询 Windows 当前应用是否使用深色主题。
pub fn is_windows_dark_mode() -> bool {
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = to_wide("AppsUseLightTheme");
    let mut hkey: isize = 0;
    // SAFETY: Querying HKCU theme preference key.
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return false;
    }
    let mut data: u32 = 1;
    let mut size: u32 = core::mem::size_of::<u32>() as u32;
    // SAFETY: data is a valid 4-byte out-param.
    let ok = unsafe {
        RegQueryValueExW(
            hkey,
            value.as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            (&raw mut data).cast::<u8>(),
            &mut size,
        ) == 0
    };
    // SAFETY: hkey was opened above.
    unsafe { RegCloseKey(hkey) };
    ok && data == 0
}
