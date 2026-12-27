use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU32, Ordering};

use crate::config::OpacityPercent;
use crate::win32::{
    GA_ROOT, GW_HWNDNEXT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetCurrentProcessId,
    GetForegroundWindow, GetLastError, GetLayeredWindowAttributes, GetWindow, GetWindowLongPtrW,
    HWND_NOTOPMOST, HWND_TOPMOST, Hwnd, LWA_ALPHA, Point, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetLastError, SetLayeredWindowAttributes, SetWindowLongPtrW,
    SetWindowPos, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, enum_top_windows, focus_window_reliably, get_cursor_pos,
    get_window_class, get_window_pid, get_window_rect, get_window_title, has_window_title,
    is_dwm_cloaked, is_window_alive, is_window_minimized, is_window_visible,
};

/// 供低级鼠标钩子零锁读取“当前是否有隐身窗口”。
static IS_CLOAKED_FLAG: AtomicBool = AtomicBool::new(false);

/// 无锁崩溃/异常退场恢复槽：保证即使发生 panic 也能把窗口还原为实体。
static EMERGENCY_HWND: AtomicIsize = AtomicIsize::new(0);
static EMERGENCY_ORIG_EX_STYLE: AtomicIsize = AtomicIsize::new(0);
static EMERGENCY_WAS_TOPMOST: AtomicBool = AtomicBool::new(false);
static EMERGENCY_HAD_LAYERED: AtomicBool = AtomicBool::new(false);
static EMERGENCY_ORIG_KEY: AtomicU32 = AtomicU32::new(0);
static EMERGENCY_ORIG_ALPHA: AtomicU8 = AtomicU8::new(255);
static EMERGENCY_ORIG_FLAGS: AtomicU32 = AtomicU32::new(0);

pub fn is_cloaked_atomic() -> bool {
    IS_CLOAKED_FLAG.load(Ordering::Relaxed)
}

/// 无锁紧急恢复函数（注册给 panic hook，绝不获取任何锁）。
pub fn emergency_restore() {
    let hwnd = EMERGENCY_HWND.swap(0, Ordering::SeqCst);
    IS_CLOAKED_FLAG.store(false, Ordering::SeqCst);
    if hwnd == 0 || !is_window_alive(hwnd) {
        return;
    }
    let orig_ex = EMERGENCY_ORIG_EX_STYLE.load(Ordering::SeqCst);
    let was_topmost = EMERGENCY_WAS_TOPMOST.load(Ordering::SeqCst);
    let had_layered = EMERGENCY_HAD_LAYERED.load(Ordering::SeqCst);

    // SAFETY: hwnd was verified alive above; restoring original window styles.
    unsafe {
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, orig_ex);
        if had_layered {
            let key = EMERGENCY_ORIG_KEY.load(Ordering::SeqCst);
            let alpha = EMERGENCY_ORIG_ALPHA.load(Ordering::SeqCst);
            let flags = EMERGENCY_ORIG_FLAGS.load(Ordering::SeqCst);
            if flags != 0 {
                let _ = SetLayeredWindowAttributes(hwnd, key, alpha, flags);
            }
        }
        let z = if was_topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let _ = SetWindowPos(
            hwnd,
            z,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[derive(Copy, Clone, Debug)]
struct LayeredAttr {
    color_key: u32,
    alpha: u8,
    flags: u32,
}

#[derive(Debug)]
pub struct CloakedWindow {
    pub hwnd: Hwnd,
    pub title: String,
    orig_ex_style: isize,
    orig_layered: Option<LayeredAttr>,
    was_topmost: bool,
    pub opacity: OpacityPercent,
}

#[derive(Debug)]
pub enum CloakState {
    Idle,
    Cloaked(CloakedWindow),
}

#[derive(Debug)]
pub enum ToggleOutcome {
    Cloaked,
    Restored,
    Ignored,
    AccessDenied { title: String },
}

struct FadeAnim {
    hwnd: Hwnd,
    from_alpha: u8,
    to_alpha: u8,
    step: u8,
    total_steps: u8,
    /// 若为 Some，表示这是“还原淡出”动画，末帧需彻底恢复窗口样式并交回焦点。
    finish_restore: Option<(CloakedWindow, bool)>,
}

pub struct CloakManager {
    state: CloakState,
    anim: Option<FadeAnim>,
    /// 多窗口循环切换的固定顺序快照（仅在连续按切窗键期间生效，极轻量）。
    switch_ring: Vec<Hwnd>,
    last_switched: Option<Hwnd>,
    last_switch_cursor: Option<Point>,
}

impl CloakManager {
    pub fn new() -> Self {
        Self {
            state: CloakState::Idle,
            anim: None,
            switch_ring: Vec::new(),
            last_switched: None,
            last_switch_cursor: None,
        }
    }

    pub fn has_active_anim(&self) -> bool {
        self.anim.is_some()
    }

    pub fn state(&self) -> &CloakState {
        &self.state
    }

    /// 检查已隐身的窗口是否被用户外部关掉了；若是，自动清理回 Idle。
    /// 返回 true 表示状态发生了变化（需要刷新托盘）。
    pub fn prune_if_gone(&mut self) -> bool {
        let CloakState::Cloaked(ref win) = self.state else {
            return false;
        };
        if is_window_alive(win.hwnd) {
            return false;
        }
        self.clear_state_flags();
        self.state = CloakState::Idle;
        true
    }

    /// 单斗篷核心切换：
    /// - 若当前已有隐身窗口且它还活着 -> 顺滑淡回实体并把焦点交回给它。
    /// - 若原隐身窗口已被外部关闭，或当前本就是 Idle -> 把当前焦点窗口顺滑隐身，并把焦点平滑交给底下窗口。
    pub fn toggle(&mut self, default_opacity: OpacityPercent) -> ToggleOutcome {
        self.finish_anim_immediately();
        if let CloakState::Cloaked(win) = &self.state {
            if is_window_alive(win.hwnd) {
                return self.restore_current_animated(true);
            }
            // 原窗口已经没了：直接清理并顺手隐身当前焦点窗口，不浪费用户一次按键
            self.clear_state_flags();
            self.state = CloakState::Idle;
        }
        self.cloak_foreground(default_opacity)
    }

    /// 主动还原当前隐身窗口（带 80ms 薄纱淡出过渡，供交互点击/菜单调用）。
    pub fn restore_current_animated(&mut self, refocus: bool) -> ToggleOutcome {
        self.finish_anim_immediately();
        let prev = std::mem::replace(&mut self.state, CloakState::Idle);
        IS_CLOAKED_FLAG.store(false, Ordering::SeqCst);

        let CloakState::Cloaked(win) = prev else {
            return ToggleOutcome::Ignored;
        };
        if !is_window_alive(win.hwnd) {
            EMERGENCY_HWND.store(0, Ordering::SeqCst);
            return ToggleOutcome::Ignored;
        }

        let target_alpha = win.orig_layered.map_or(255, |a| {
            if a.flags != 0 { a.alpha } else { 255 }
        });
        let start_alpha = win.opacity.to_alpha();
        self.anim = Some(FadeAnim {
            hwnd: win.hwnd,
            from_alpha: start_alpha,
            to_alpha: target_alpha,
            step: 0,
            total_steps: 5,
            finish_restore: Some((win, refocus)),
        });
        self.reset_switch_cycle();
        ToggleOutcome::Restored
    }

    /// 立即同步还原当前隐身窗口（退出、关机、Drop 时调用，零等待）。
    pub fn restore_current(&mut self, refocus: bool) -> ToggleOutcome {
        self.finish_anim_immediately();
        let prev = std::mem::replace(&mut self.state, CloakState::Idle);
        self.clear_state_flags();

        let CloakState::Cloaked(win) = prev else {
            return ToggleOutcome::Ignored;
        };
        apply_window_restore(&win, refocus);
        self.reset_switch_cycle();
        ToggleOutcome::Restored
    }

    /// 推进一帧 16ms 薄纱过渡动画；返回 true 表示动画仍在继续，false 表示已完成可关闭定时器。
    pub fn tick_anim(&mut self) -> bool {
        let Some(mut anim) = self.anim.take() else {
            return false;
        };
        if !is_window_alive(anim.hwnd) {
            if anim.finish_restore.is_some() {
                EMERGENCY_HWND.store(0, Ordering::SeqCst);
            }
            return false;
        }

        anim.step = anim.step.saturating_add(1);
        let alpha = ease_out_alpha(anim.from_alpha, anim.to_alpha, anim.step, anim.total_steps);

        if anim.step >= anim.total_steps {
            if let Some((win, refocus)) = anim.finish_restore {
                EMERGENCY_HWND.store(0, Ordering::SeqCst);
                apply_window_restore(&win, refocus);
            } else {
                // SAFETY: anim.hwnd is verified alive and layered.
                unsafe {
                    let _ = SetLayeredWindowAttributes(anim.hwnd, 0, anim.to_alpha, LWA_ALPHA);
                }
            }
            return false;
        }

        // SAFETY: anim.hwnd is verified alive and layered.
        unsafe {
            let _ = SetLayeredWindowAttributes(anim.hwnd, 0, alpha, LWA_ALPHA);
        }
        self.anim = Some(anim);
        true
    }

    /// 若存在未播完的过渡动画，立刻收敛到终态，确保连点/退出绝不串状态。
    fn finish_anim_immediately(&mut self) {
        let Some(anim) = self.anim.take() else {
            return;
        };
        if let Some((win, refocus)) = anim.finish_restore {
            EMERGENCY_HWND.store(0, Ordering::SeqCst);
            apply_window_restore(&win, refocus);
        } else if is_window_alive(anim.hwnd) {
            // SAFETY: anim.hwnd is verified alive and layered.
            unsafe {
                let _ = SetLayeredWindowAttributes(anim.hwnd, 0, anim.to_alpha, LWA_ALPHA);
            }
        }
    }

    /// 实时更新当前隐身窗口的透明度（供滚轮微调或托盘档位切换调用）。
    pub fn set_opacity(&mut self, opacity: OpacityPercent) -> bool {
        self.finish_anim_immediately();
        let CloakState::Cloaked(ref mut win) = self.state else {
            return false;
        };
        if !is_window_alive(win.hwnd) {
            self.clear_state_flags();
            self.state = CloakState::Idle;
            return false;
        }
        win.opacity = opacity;
        // SAFETY: win.hwnd is alive and already has WS_EX_LAYERED.
        unsafe { SetLayeredWindowAttributes(win.hwnd, 0, opacity.to_alpha(), LWA_ALPHA) != 0 }
    }

    /// 后侧键切换窗口焦点：
    /// - 鼠标停在某个非当前焦点的正常窗口范围内 -> 直接把焦点切给它；
    /// - 鼠标停在当前焦点窗口内（或桌面空白处）-> 在所有可见正常窗口间循环轮转（A -> B -> C -> A）。
    pub fn switch_to_other_window(&mut self) -> bool {
        let fg_root = current_foreground_root();
        let cloaked_hwnd = match &self.state {
            CloakState::Cloaked(win) => Some(win.hwnd),
            CloakState::Idle => None,
        };

        let live_windows: Vec<Hwnd> = enum_top_windows()
            .into_iter()
            .filter(|&hwnd| Some(hwnd) != cloaked_hwnd && is_switchable_window(hwnd))
            .collect();

        // 按 Z 序找鼠标正下方第一个可见正常窗口（天然穿透已过滤掉的隐身窗与系统幽灵窗）
        let cursor = get_cursor_pos();
        let hovered = cursor.and_then(|pt| {
            live_windows
                .iter()
                .copied()
                .find(|&hwnd| get_window_rect(hwnd).is_some_and(|r| r.contains(pt)))
        });

        let Some(target) = pick_switch_target(
            fg_root,
            &live_windows,
            hovered,
            cursor,
            &mut self.switch_ring,
            &mut self.last_switched,
            &mut self.last_switch_cursor,
        ) else {
            return false;
        };
        focus_window_reliably(target);
        true
    }

    fn reset_switch_cycle(&mut self) {
        self.switch_ring.clear();
        self.last_switched = None;
        self.last_switch_cursor = None;
    }

    fn cloak_foreground(&mut self, opacity: OpacityPercent) -> ToggleOutcome {
        // SAFETY: GetForegroundWindow has no preconditions.
        let fg = unsafe { GetForegroundWindow() };
        if fg == 0 {
            return ToggleOutcome::Ignored;
        }
        // 取顶层根窗口，避免误操作子控件句柄
        // SAFETY: fg is a non-null HWND.
        let root = unsafe { GetAncestor(fg, GA_ROOT) };
        let hwnd = if root != 0 { root } else { fg };

        if !is_cloakable_window(hwnd) {
            return ToggleOutcome::Ignored;
        }

        // 在把 hwnd 置顶前，先找出它正下方最近的正常窗口，方便隐身后立刻交接键盘焦点
        let under_hwnd = find_next_normal_window(hwnd);

        let title = display_title(hwnd);
        // SAFETY: hwnd is a valid live window.
        let orig_ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        let was_topmost = (orig_ex_style & WS_EX_TOPMOST) != 0;
        let had_layered = (orig_ex_style & WS_EX_LAYERED) != 0;

        let orig_layered = if had_layered {
            let mut key = 0u32;
            let mut alpha = 255u8;
            let mut flags = 0u32;
            // SAFETY: Pointers are valid mutable locals.
            let ok = unsafe {
                GetLayeredWindowAttributes(hwnd, &mut key, &mut alpha, &mut flags) != 0
            };
            if ok {
                Some(LayeredAttr {
                    color_key: key,
                    alpha,
                    flags,
                })
            } else {
                // 某些窗口有 WS_EX_LAYERED 但走 UpdateLayeredWindow，flags=0 表示还原时不额外覆写 LWA
                Some(LayeredAttr {
                    color_key: 0,
                    alpha: 255,
                    flags: 0,
                })
            }
        } else {
            None
        };

        let new_ex_style = orig_ex_style | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        // SAFETY: Clear last error before SetWindowLongPtrW per Win32 docs to detect UIPI/access denied.
        let set_style_ok = unsafe {
            SetLastError(0);
            let prev = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex_style);
            prev != 0 || GetLastError() == 0
        };
        if !set_style_ok {
            return ToggleOutcome::AccessDenied { title };
        }

        let start_alpha = orig_layered.map_or(255, |a| {
            if a.flags != 0 { a.alpha } else { 255 }
        });
        let target_alpha = opacity.to_alpha();
        // 先以首帧轻微淡出起步，随后通过 5 帧(~80ms) 平滑过渡到目标清晰度
        let first_alpha = ease_out_alpha(start_alpha, target_alpha, 1, 5);
        // SAFETY: hwnd now has WS_EX_LAYERED; applying initial alpha.
        let alpha_ok =
            unsafe { SetLayeredWindowAttributes(hwnd, 0, first_alpha, LWA_ALPHA) != 0 };
        if !alpha_ok {
            // 失败立刻回滚，绝不残留半吊子状态
            // SAFETY: Rolling back to orig_ex_style on failure.
            unsafe {
                let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, orig_ex_style);
            }
            return ToggleOutcome::AccessDenied { title };
        }

        // SAFETY: Elevate to TOPMOST without stealing activation, and flush frame/hit-test cache.
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
        };

        // 写入无锁紧急恢复槽
        EMERGENCY_ORIG_EX_STYLE.store(orig_ex_style, Ordering::SeqCst);
        EMERGENCY_WAS_TOPMOST.store(was_topmost, Ordering::SeqCst);
        match orig_layered {
            Some(attr) => {
                EMERGENCY_HAD_LAYERED.store(true, Ordering::SeqCst);
                EMERGENCY_ORIG_KEY.store(attr.color_key, Ordering::SeqCst);
                EMERGENCY_ORIG_ALPHA.store(attr.alpha, Ordering::SeqCst);
                EMERGENCY_ORIG_FLAGS.store(attr.flags, Ordering::SeqCst);
            }
            None => {
                EMERGENCY_HAD_LAYERED.store(false, Ordering::SeqCst);
                EMERGENCY_ORIG_FLAGS.store(0, Ordering::SeqCst);
            }
        }
        EMERGENCY_HWND.store(hwnd, Ordering::SeqCst);
        IS_CLOAKED_FLAG.store(true, Ordering::SeqCst);

        self.state = CloakState::Cloaked(CloakedWindow {
            hwnd,
            title,
            orig_ex_style,
            orig_layered,
            was_topmost,
            opacity,
        });
        self.anim = Some(FadeAnim {
            hwnd,
            from_alpha: start_alpha,
            to_alpha: target_alpha,
            step: 1,
            total_steps: 5,
            finish_restore: None,
        });

        // 隐身后把键盘焦点平滑还给底下窗口，避免打字继续落进透明窗
        if let Some(under) = under_hwnd {
            focus_window_reliably(under);
        }
        self.reset_switch_cycle();

        ToggleOutcome::Cloaked
    }

    fn clear_state_flags(&self) {
        IS_CLOAKED_FLAG.store(false, Ordering::SeqCst);
        EMERGENCY_HWND.store(0, Ordering::SeqCst);
    }
}

impl Drop for CloakManager {
    fn drop(&mut self) {
        let _ = self.restore_current(false);
    }
}

fn apply_window_restore(win: &CloakedWindow, refocus: bool) {
    if !is_window_alive(win.hwnd) {
        return;
    }
    // SAFETY: win.hwnd is verified alive; restoring original styles and Z-order.
    unsafe {
        let _ = SetWindowLongPtrW(win.hwnd, GWL_EXSTYLE, win.orig_ex_style);
        if let Some(attr) = win.orig_layered
            && attr.flags != 0
        {
            let _ = SetLayeredWindowAttributes(win.hwnd, attr.color_key, attr.alpha, attr.flags);
        }
        let z = if win.was_topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let _ = SetWindowPos(
            win.hwnd,
            z,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    if refocus {
        focus_window_reliably(win.hwnd);
    }
}

/// 二次缓出插值，用于 80ms 薄纱淡入/淡出，起始轻快、收尾柔和。
fn ease_out_alpha(from: u8, to: u8, step: u8, total_steps: u8) -> u8 {
    if total_steps == 0 || step >= total_steps {
        return to;
    }
    let t = f32::from(step) / f32::from(total_steps);
    let eased = 1.0 - (1.0 - t) * (1.0 - t);
    let val = f32::from(from) + (f32::from(to) - f32::from(from)) * eased;
    val.round().clamp(0.0, 255.0) as u8
}

/// 禁止隐身的系统壳窗口类名，避免把桌面、任务栏或开始菜单变成穿透状态。
const FORBIDDEN_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelOverflowWindow",
    "Windows.UI.Core.CoreWindow",
    "TaskListThumbnailWnd",
    "MultitaskingViewFrame",
    "XamlExplorerHostIslandWindow",
];

fn is_forbidden_class(class_name: &str) -> bool {
    FORBIDDEN_CLASSES.contains(&class_name)
}

fn is_cloakable_window(hwnd: Hwnd) -> bool {
    if hwnd == 0 || !is_window_alive(hwnd) || !is_window_visible(hwnd) || is_window_minimized(hwnd)
    {
        return false;
    }
    // SAFETY: GetCurrentProcessId has no preconditions.
    let self_pid = unsafe { GetCurrentProcessId() };
    if get_window_pid(hwnd) == self_pid {
        return false;
    }
    let class_name = get_window_class(hwnd);
    !is_forbidden_class(&class_name)
}

/// 返回当前前台窗口的顶层根句柄。
fn current_foreground_root() -> Option<Hwnd> {
    // SAFETY: GetForegroundWindow has no preconditions.
    let fg = unsafe { GetForegroundWindow() };
    if fg == 0 {
        return None;
    }
    // SAFETY: fg is non-null.
    let root = unsafe { GetAncestor(fg, GA_ROOT) };
    Some(if root != 0 { root } else { fg })
}

/// 按 Windows Alt+Tab 同款标准，快速筛选出真正可见、可激活的应用顶层窗口。
/// 检查按开销从低到高排序，先用纯内核检查刷掉 95%+ 隐藏/附属/微小窗口，最后才查 DWM，确保微秒级响应。
fn is_switchable_window(hwnd: Hwnd) -> bool {
    if hwnd == 0 || !is_window_visible(hwnd) || is_window_minimized(hwnd) {
        return false;
    }
    // SAFETY: hwnd is visible and alive.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    if (ex & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE)) != 0 {
        return false;
    }
    // 有父窗口且未显式声明 WS_EX_APPWINDOW 的附属浮窗/工具条不参与切窗，避免打断循环序列
    // SAFETY: GetWindow(GW_OWNER) safely queries window owner.
    let owner = unsafe { GetWindow(hwnd, GW_OWNER) };
    if owner != 0 && (ex & WS_EX_APPWINDOW) == 0 {
        return false;
    }
    if !has_window_title(hwnd) {
        return false;
    }
    // 过滤 0x0 / 1x1 隐藏宿主窗与极细悬浮边条
    let Some(rect) = get_window_rect(hwnd) else {
        return false;
    };
    if rect.width() < 80 || rect.height() < 80 {
        return false;
    }
    // SAFETY: GetCurrentProcessId has no preconditions.
    if get_window_pid(hwnd) == unsafe { GetCurrentProcessId() } {
        return false;
    }
    let class_name = get_window_class(hwnd);
    if is_forbidden_class(&class_name) {
        return false;
    }
    !is_dwm_cloaked(hwnd)
}

/// 顺着 Z 序向下找到第一个适合接管键盘焦点的正常可见窗口。
fn find_next_normal_window(start_hwnd: Hwnd) -> Option<Hwnd> {
    // SAFETY: GetWindow walks the window Z-order safely.
    let mut cur = unsafe { GetWindow(start_hwnd, GW_HWNDNEXT) };
    let mut steps = 0;
    while cur != 0 && steps < 256 {
        steps += 1;
        if is_switchable_window(cur) {
            return Some(cur);
        }
        // SAFETY: GetWindow advances to next Z-order sibling.
        cur = unsafe { GetWindow(cur, GW_HWNDNEXT) };
    }
    None
}

/// 判断鼠标是否基本停留在原地（允许微颤 12px），用于区分“原地连按循环切窗”与“主动移到另一个窗口指哪切哪”。
fn cursor_stayed_put(prev: Option<Point>, cur: Option<Point>) -> bool {
    let (Some(a), Some(b)) = (prev, cur) else {
        return false;
    };
    (a.x - b.x).abs() <= 12 && (a.y - b.y).abs() <= 12
}

/// 纯状态决策函数：结合鼠标悬停目标与多窗口循环队列选出下一个焦点窗口。
fn pick_switch_target(
    fg_root: Option<Hwnd>,
    live_z_order: &[Hwnd],
    hovered: Option<Hwnd>,
    cursor: Option<Point>,
    ring: &mut Vec<Hwnd>,
    last_target: &mut Option<Hwnd>,
    last_cursor: &mut Option<Point>,
) -> Option<Hwnd> {
    let continuing = fg_root.is_some() && fg_root == *last_target && !ring.is_empty();
    let stayed = cursor_stayed_put(*last_cursor, cursor);

    // 仅当不是“原地连按循环”时，鼠标停在非焦点窗口上才触发指哪切哪，避免错位窗口把循环拉回原窗
    if !(continuing && stayed)
        && let Some(target) = hovered
        && Some(target) != fg_root
    {
        ring.clear();
        ring.extend_from_slice(live_z_order);
        *last_target = Some(target);
        *last_cursor = cursor;
        return Some(target);
    }

    if live_z_order.is_empty() {
        ring.clear();
        *last_target = None;
        *last_cursor = None;
        return None;
    }

    if continuing {
        ring.retain(|h| live_z_order.contains(h));
        for &h in live_z_order {
            if !ring.contains(&h) {
                ring.push(h);
            }
        }
    } else {
        ring.clear();
        ring.extend_from_slice(live_z_order);
    }

    if ring.is_empty() {
        *last_target = None;
        *last_cursor = None;
        return None;
    }

    let next = match fg_root.and_then(|fg| ring.iter().position(|&h| h == fg)) {
        Some(pos) => {
            if ring.len() <= 1 {
                return None;
            }
            ring[(pos + 1) % ring.len()]
        }
        None => ring[0],
    };

    *last_target = Some(next);
    *last_cursor = cursor;
    Some(next)
}

fn display_title(hwnd: Hwnd) -> String {
    let raw = get_window_title(hwnd);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "未命名窗口".to_string();
    }
    truncate_chars(trimmed, 24)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in s.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_shell_classes_are_blocked() {
        assert!(is_forbidden_class("Shell_TrayWnd"));
        assert!(is_forbidden_class("Progman"));
        assert!(is_forbidden_class("WorkerW"));
        assert!(!is_forbidden_class("Chrome_WidgetWin_1"));
        assert!(!is_forbidden_class("ApplicationFrameWindow"));
    }

    #[test]
    fn truncate_handles_cjk_and_emoji_safely() {
        assert_eq!(truncate_chars("短标题", 10), "短标题");
        assert_eq!(truncate_chars("一二三四五六", 4), "一二三四…");
        assert_eq!(truncate_chars("🎨画图参考Window", 5), "🎨画图参考…");
    }

    #[test]
    fn three_windows_cycle_even_when_cursor_stays_over_first_window() {
        let mut ring = Vec::new();
        let mut last = None;
        let mut last_pt = None;
        let pt_a = Some(Point { x: 100, y: 100 });

        // 模拟窗口 1、2、3 位置错开：鼠标始终停在窗口 1 上不动，连续按后侧键必须完整循环 1 -> 2 -> 3 -> 1
        let t1 = pick_switch_target(
            Some(1),
            &[1, 2, 3],
            Some(1),
            pt_a,
            &mut ring,
            &mut last,
            &mut last_pt,
        );
        assert_eq!(t1, Some(2));
        // 切到 2 后，鼠标依然停在窗口 1 上（hovered=1 != fg=2），但因鼠标没动，必须继续循环到 3！
        let t2 = pick_switch_target(
            Some(2),
            &[2, 1, 3],
            Some(1),
            pt_a,
            &mut ring,
            &mut last,
            &mut last_pt,
        );
        assert_eq!(t2, Some(3));
        // 切到 3 后，鼠标依然停在窗口 1 上，必须继续循环回 1！
        let t3 = pick_switch_target(
            Some(3),
            &[3, 2, 1],
            Some(1),
            pt_a,
            &mut ring,
            &mut last,
            &mut last_pt,
        );
        assert_eq!(t3, Some(1));
        // 再按继续循环到 2
        let t4 = pick_switch_target(
            Some(1),
            &[1, 3, 2],
            Some(1),
            pt_a,
            &mut ring,
            &mut last,
            &mut last_pt,
        );
        assert_eq!(t4, Some(2));
    }

    #[test]
    fn moving_cursor_to_other_window_switches_directly() {
        let mut ring = vec![1, 2, 3];
        let mut last = Some(1);
        let mut last_pt = Some(Point { x: 100, y: 100 });

        // 主动把鼠标移到窗口 3 上 -> 直接切到 3
        let t = pick_switch_target(
            Some(1),
            &[1, 2, 3],
            Some(3),
            Some(Point { x: 600, y: 400 }),
            &mut ring,
            &mut last,
            &mut last_pt,
        );
        assert_eq!(t, Some(3));
        assert_eq!(last, Some(3));
    }

    #[test]
    fn cycle_adapts_when_window_closes_or_opens() {
        let mut ring = Vec::new();
        let mut last = None;
        let mut last_pt = None;
        let pt = Some(Point { x: 200, y: 200 });

        assert_eq!(
            pick_switch_target(
                Some(1),
                &[1, 2, 3],
                Some(1),
                pt,
                &mut ring,
                &mut last,
                &mut last_pt
            ),
            Some(2)
        );
        // 窗口 3 关闭，同时新打开窗口 4
        assert_eq!(
            pick_switch_target(
                Some(2),
                &[2, 1, 4],
                Some(1),
                pt,
                &mut ring,
                &mut last,
                &mut last_pt
            ),
            Some(4)
        );
        // 只剩单窗口时安静返回 None
        assert_eq!(
            pick_switch_target(
                Some(4),
                &[4],
                Some(4),
                pt,
                &mut ring,
                &mut last,
                &mut last_pt
            ),
            None
        );
    }

    #[test]
    fn ease_out_alpha_reaches_endpoints_monotonically() {
        let s0 = ease_out_alpha(255, 115, 0, 5);
        let s1 = ease_out_alpha(255, 115, 1, 5);
        let s3 = ease_out_alpha(255, 115, 3, 5);
        let s5 = ease_out_alpha(255, 115, 5, 5);
        assert_eq!(s0, 255);
        assert!(s0 > s1 && s1 > s3 && s3 > s5);
        assert_eq!(s5, 115);
    }
}
