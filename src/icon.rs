use std::mem::size_of;
use std::ptr;

use crate::win32::{
    BI_RGB, BitmapV5Header, CreateBitmap, CreateDIBSection, CreateIconIndirect, DIB_RGB_COLORS,
    DeleteObject, IconInfo, OwnedIcon,
};

const ICON_SIZE: i32 = 32;

/// 生成双态 32x32 ARGB 托盘图标：
/// - `cloaked = false`: 素雅实心双层窗框（深灰/银白，深浅任务栏都清晰）。
/// - `cloaked = true`: 淡青蓝半透明虚线“斗篷态”窗框，一眼看出当前有窗口正在隐身。
pub fn create_tray_icon(cloaked: bool) -> Option<OwnedIcon> {
    let mut pixels = vec![0u32; (ICON_SIZE * ICON_SIZE) as usize];
    draw_window_glyph(&mut pixels, cloaked);
    pixels_to_icon(&pixels)
}

fn draw_window_glyph(pixels: &mut [u32], cloaked: bool) {
    let w = ICON_SIZE as usize;
    let put = |buf: &mut [u32], x: usize, y: usize, bgra: u32| {
        if x < w && y < w {
            buf[y * w + x] = bgra;
        }
    };

    if !cloaked {
        // 就绪态：克制的素银/深石板色小窗，带顶栏和双像素描边
        let border = pack_bgra(235, 238, 244, 255);
        let shadow = pack_bgra(38, 44, 54, 220);
        let fill = pack_bgra(68, 78, 94, 210);
        let title_bar = pack_bgra(215, 222, 234, 255);

        for y in 6..27 {
            for x in 5..28 {
                put(pixels, x, y, shadow);
            }
        }
        for y in 5..26 {
            for x in 4..27 {
                let on_border = x <= 5 || x >= 25 || y <= 6 || y >= 24;
                if on_border {
                    put(pixels, x, y, border);
                } else if y <= 10 {
                    put(pixels, x, y, title_bar);
                } else {
                    put(pixels, x, y, fill);
                }
            }
        }
    } else {
        // 隐身态：清透冰青色虚线框 + 内部半透明纱幕
        let dash = pack_bgra(110, 215, 255, 255);
        let veil = pack_bgra(95, 195, 245, 115);
        let accent = pack_bgra(165, 235, 255, 230);

        for y in 5..26 {
            for x in 4..27 {
                let on_border = x <= 5 || x >= 25 || y <= 6 || y >= 24;
                if on_border {
                    // 虚线效果：每 5 像素留 2 像素空隙
                    let step = (x + y) % 6;
                    if step < 4 {
                        put(pixels, x, y, dash);
                    }
                } else if y <= 9 && (x % 3 != 0) {
                    put(pixels, x, y, accent);
                } else {
                    put(pixels, x, y, veil);
                }
            }
        }
    }
}

/// Windows 32-bit DIB 使用预乘 BGRA（小端 u32: 0xAA_RR_GG_BB）。
fn pack_bgra(r: u8, g: u8, b: u8, a: u8) -> u32 {
    let a16 = u16::from(a);
    let pr = (u16::from(r) * a16 / 255) as u32;
    let pg = (u16::from(g) * a16 / 255) as u32;
    let pb = (u16::from(b) * a16 / 255) as u32;
    (u32::from(a) << 24) | (pr << 16) | (pg << 8) | pb
}

fn pixels_to_icon(pixels: &[u32]) -> Option<OwnedIcon> {
    let bmi = BitmapV5Header {
        b_v5_size: size_of::<BitmapV5Header>() as u32,
        b_v5_width: ICON_SIZE,
        // 负高度表示自顶向下扫描，与 pixels 数组坐标系一致
        b_v5_height: -ICON_SIZE,
        b_v5_planes: 1,
        b_v5_bit_count: 32,
        b_v5_compression: BI_RGB,
        b_v5_size_image: 0,
        b_v5_x_pels_per_meter: 0,
        b_v5_y_pels_per_meter: 0,
        b_v5_clr_used: 0,
        b_v5_clr_important: 0,
        b_v5_red_mask: 0x00FF_0000,
        b_v5_green_mask: 0x0000_FF00,
        b_v5_blue_mask: 0x0000_00FF,
        b_v5_alpha_mask: 0xFF00_0000,
        b_v5_cs_type: 0,
        b_v5_endpoints: [0; 9],
        b_v5_gamma_red: 0,
        b_v5_gamma_green: 0,
        b_v5_gamma_blue: 0,
        b_v5_intent: 0,
        b_v5_profile_data: 0,
        b_v5_profile_size: 0,
        b_v5_reserved: 0,
    };

    let mut bits_ptr: *mut core::ffi::c_void = ptr::null_mut();
    // SAFETY: bmi is a valid BITMAPV5HEADER; CreateDIBSection writes the allocated pixel pointer into bits_ptr.
    let hbm_color = unsafe {
        CreateDIBSection(
            0,
            (&raw const bmi).cast(),
            DIB_RGB_COLORS,
            &mut bits_ptr,
            0,
            0,
        )
    };
    if hbm_color == 0 || bits_ptr.is_null() {
        return None;
    }

    // SAFETY: bits_ptr points to ICON_SIZE * ICON_SIZE u32 pixels owned by hbm_color.
    unsafe {
        ptr::copy_nonoverlapping(pixels.as_ptr(), bits_ptr.cast::<u32>(), pixels.len());
    }

    // SAFETY: 1-bit monochrome mask bitmap; alpha channel on hbm_color drives actual transparency.
    let hbm_mask = unsafe { CreateBitmap(ICON_SIZE, ICON_SIZE, 1, 1, ptr::null()) };
    if hbm_mask == 0 {
        // SAFETY: hbm_color was created above.
        unsafe { DeleteObject(hbm_color) };
        return None;
    }

    let info = IconInfo {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask,
        hbm_color,
    };
    // SAFETY: info references valid bitmaps; CreateIconIndirect copies them.
    let hicon = unsafe { CreateIconIndirect(&info) };
    // SAFETY: Both temporary GDI bitmaps must be freed after CreateIconIndirect.
    unsafe {
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
    }

    if hicon == 0 {
        None
    } else {
        Some(OwnedIcon(hicon))
    }
}
