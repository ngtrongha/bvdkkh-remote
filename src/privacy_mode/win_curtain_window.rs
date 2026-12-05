// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

use super::{
    privacy_screen_config::PrivacyScreenRenderData,
    win_topmost_window::{PRIVACY_WINDOW_CLASS, PRIVACY_WINDOW_NAME},
};
use hbb_common::{bail, lazy_static, log, ResultType};
use std::{
    ffi::OsStr,
    io::Error,
    mem::size_of,
    os::windows::ffi::OsStrExt,
    sync::{
        mpsc::{channel, Sender},
        Mutex,
    },
    thread::JoinHandle,
};
use winapi::{
    shared::{
        minwindef::{BOOL, DWORD, FALSE, LPARAM, LRESULT, TRUE, UINT, WPARAM},
        ntdef::NULL,
        windef::{COLORREF, HBRUSH, HDC, HFONT, HMONITOR, HWND, POINT, RECT},
    },
    um::{
        libloaderapi::GetModuleHandleW,
        processthreadsapi::GetCurrentThreadId,
        wingdi::*,
        winuser::*,
    },
};

const WDA_EXCLUDEFROMCAPTURE: DWORD = 0x00000011;
const ERROR_CLASS_ALREADY_EXISTS: DWORD = 1410;
const WM_CURTAIN_CLOSE: UINT = WM_APP + 101;
const TOPMOST_TIMER_ID: usize = 1;
const TOPMOST_TIMER_MS: UINT = 500;

// Clinical Graphite Palette (matches WebAdmin Live Preview & DESIGN.md)
const COLOR_CANVAS: COLORREF = rgb(15, 20, 27); // #0F141B
const COLOR_CARD_BG: COLORREF = rgb(22, 29, 39); // #161D27
const COLOR_FOOTER_BG: COLORREF = rgb(17, 23, 32); // #111720
const COLOR_BORDER: COLORREF = rgb(39, 50, 66); // #273242
const COLOR_TEAL_ACCENT: COLORREF = rgb(13, 148, 136); // #0D9488
const COLOR_TEAL_LIGHT: COLORREF = rgb(42, 181, 163); // #2AB5A3
const COLOR_BADGE_BG: COLORREF = rgb(18, 43, 43); // #122B2B
const COLOR_BADGE_BORDER: COLORREF = rgb(30, 77, 74); // #1E4D4A
const COLOR_STATUS_BG: COLORREF = rgb(17, 39, 32); // #112720
const COLOR_STATUS_BORDER: COLORREF = rgb(31, 77, 62); // #1F4D3E
const COLOR_LIVE_GREEN: COLORREF = rgb(16, 185, 129); // #10B981
const COLOR_TEXT_MAIN: COLORREF = rgb(248, 250, 252); // #F8FAFC
const COLOR_TEXT_MUTED: COLORREF = rgb(148, 163, 184); // #94A3B8
const COLOR_KEYCAP_BG: COLORREF = rgb(30, 41, 59); // #1E293B
const COLOR_KEYCAP_BORDER: COLORREF = rgb(51, 65, 85); // #334155
const COLOR_KEYCAP_TEXT: COLORREF = rgb(203, 213, 225); // #CBD5E1

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as COLORREF) | ((g as COLORREF) << 8) | ((b as COLORREF) << 16)
}

lazy_static::lazy_static! {
    static ref CURTAIN_DATA: Mutex<PrivacyScreenRenderData> = Mutex::new(PrivacyScreenRenderData {
        enabled: true,
        organization_title: "Bệnh viện Đa khoa Khánh Hòa".to_string(),
        main_message: "Kỹ thuật viên đang truy cập để sửa lỗi".to_string(),
        subtitle: "Màn hình và thao tác tại máy tạm thời được khóa để bảo mật thông tin công việc.".to_string(),
        hostname: String::new(),
        started_at: String::new(),
        auto_enable_mode: "manual".to_string(),
        device_is_vip: false,
    });
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub struct CurtainController {
    thread_id: DWORD,
    join_handle: Option<JoinHandle<()>>,
}

impl CurtainController {
    pub fn show(
        render_data: PrivacyScreenRenderData,
        exclude_from_capture: bool,
    ) -> ResultType<Self> {
        {
            let mut lock = CURTAIN_DATA.lock().unwrap();
            *lock = render_data;
        }

        let (tx, rx) = channel::<ResultType<DWORD>>();
        let join_handle = std::thread::spawn(move || {
            run_curtain_thread(tx, exclude_from_capture);
        });

        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                join_handle: Some(join_handle),
            }),
            Ok(Err(e)) => {
                let _ = join_handle.join();
                Err(e)
            }
            Err(e) => {
                let _ = join_handle.join();
                bail!("Privacy curtain thread closed unexpectedly: {}", e)
            }
        }
    }

    pub fn hide(&mut self) -> ResultType<()> {
        if self.thread_id != 0 {
            unsafe {
                if FALSE == PostThreadMessageW(self.thread_id, WM_CURTAIN_CLOSE, 0, 0) {
                    let err = Error::last_os_error();
                    log::warn!("Failed PostThreadMessageW WM_CURTAIN_CLOSE: {}", err);
                }
            }
            self.thread_id = 0;
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
        Ok(())
    }
}

impl Drop for CurtainController {
    fn drop(&mut self) {
        let _ = self.hide();
    }
}

fn get_monitor_rects() -> ResultType<Vec<RECT>> {
    let mut rects: Vec<RECT> = Vec::new();
    unsafe {
        if FALSE
            == EnumDisplayMonitors(
                NULL as _,
                NULL as _,
                Some(enum_monitor_rect_proc),
                &mut rects as *mut Vec<RECT> as LPARAM,
            )
        {
            bail!("Failed EnumDisplayMonitors, error {}", Error::last_os_error());
        }
    }
    Ok(rects)
}

unsafe extern "system" fn enum_monitor_rect_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let rects = &mut *(lparam as *mut Vec<RECT>);
    let mut monitor_info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        dwFlags: 0,
    };
    if FALSE == GetMonitorInfoW(hmon, &mut monitor_info) {
        return FALSE;
    }
    rects.push(monitor_info.rcMonitor);
    TRUE
}

fn run_curtain_thread(tx: Sender<ResultType<DWORD>>, exclude_from_capture: bool) {
    let rects = match get_monitor_rects() {
        Ok(r) if !r.is_empty() => r,
        Ok(_) => {
            let _ = tx.send(Err(anyhow_msg("No physical monitors found")));
            return;
        }
        Err(e) => {
            let _ = tx.send(Err(e));
            return;
        }
    };

    unsafe {
        let hinstance = GetModuleHandleW(NULL as _);
        let class_name = to_wide(PRIVACY_WINDOW_CLASS);
        let window_name = to_wide(PRIVACY_WINDOW_NAME);

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(curtain_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: NULL as _,
            hCursor: NULL as _,
            hbrBackground: NULL as _,
            lpszMenuName: NULL as _,
            lpszClassName: class_name.as_ptr(),
            hIconSm: NULL as _,
        };

        if 0 == RegisterClassExW(&wc) {
            let last_err = Error::last_os_error();
            if last_err.raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS as i32) {
                let _ = tx.send(Err(anyhow_msg(&format!(
                    "RegisterClassExW failed: {}",
                    last_err
                ))));
                return;
            }
        }

        let mut hwnds: Vec<HWND> = Vec::with_capacity(rects.len());
        let ex_style = WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TRANSPARENT
            | WS_EX_LAYERED;

        for r in &rects {
            let w = (r.right - r.left).max(1);
            let h = (r.bottom - r.top).max(1);
            let hwnd = CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                window_name.as_ptr(),
                WS_POPUP,
                r.left,
                r.top,
                w,
                h,
                NULL as _,
                NULL as _,
                hinstance,
                NULL,
            );
            if hwnd.is_null() {
                let err = Error::last_os_error();
                for prev in hwnds {
                    DestroyWindow(prev);
                }
                let _ = tx.send(Err(anyhow_msg(&format!(
                    "CreateWindowExW failed: {}",
                    err
                ))));
                return;
            }

            if FALSE == SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) {
                log::warn!(
                    "SetLayeredWindowAttributes warning: {}",
                    Error::last_os_error()
                );
            }

            if exclude_from_capture {
                if FALSE == SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) {
                    let err = Error::last_os_error();
                    DestroyWindow(hwnd);
                    for prev in hwnds {
                        DestroyWindow(prev);
                    }
                    let _ = tx.send(Err(anyhow_msg(&format!(
                        "SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE) failed: {}",
                        err
                    ))));
                    return;
                }
            }

            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            UpdateWindow(hwnd);
            InvalidateRect(hwnd, NULL as _, FALSE);
            SetTimer(hwnd, TOPMOST_TIMER_ID, TOPMOST_TIMER_MS, None);
            hwnds.push(hwnd);
        }

        let thread_id = GetCurrentThreadId();
        if tx.send(Ok(thread_id)).is_err() {
            for hwnd in hwnds {
                DestroyWindow(hwnd);
            }
            return;
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, NULL as _, 0, 0) > 0 {
            if msg.message == WM_CURTAIN_CLOSE {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        for hwnd in hwnds {
            if IsWindow(hwnd) != FALSE {
                KillTimer(hwnd, TOPMOST_TIMER_ID);
                DestroyWindow(hwnd);
            }
        }
    }
}

fn anyhow_msg(msg: &str) -> hbb_common::anyhow::Error {
    hbb_common::anyhow::anyhow!("{}", msg)
}

unsafe extern "system" fn curtain_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_null() {
                paint_curtain(hwnd, hdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if wparam == TOPMOST_TIMER_ID {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_curtain(hwnd: HWND, screen_dc: HDC) {
    let mut client: RECT = std::mem::zeroed();
    if FALSE == GetClientRect(hwnd, &mut client) {
        return;
    }
    let width = (client.right - client.left).max(1);
    let height = (client.bottom - client.top).max(1);

    let mem_dc = CreateCompatibleDC(screen_dc);
    if mem_dc.is_null() {
        return;
    }
    let mem_bmp = CreateCompatibleBitmap(screen_dc, width, height);
    if mem_bmp.is_null() {
        DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);

    let data = CURTAIN_DATA.lock().unwrap().clone();
    draw_curtain_scene(mem_dc, width, height, &data);

    BitBlt(screen_dc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);

    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}

unsafe fn create_ui_font(px_height: i32, weight: i32, face: &str) -> HFONT {
    let mut face_w = to_wide(face);
    if face_w.len() > 32 {
        face_w.truncate(31);
        face_w.push(0);
    }
    CreateFontW(
        -px_height,
        0,
        0,
        0,
        weight,
        FALSE as _,
        FALSE as _,
        FALSE as _,
        DEFAULT_CHARSET as _,
        OUT_DEFAULT_PRECIS as _,
        CLIP_DEFAULT_PRECIS as _,
        CLEARTYPE_QUALITY as _,
        (DEFAULT_PITCH | FF_SWISS) as _,
        face_w.as_ptr(),
    )
}

unsafe fn fill_rect_color(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rect, brush);
    DeleteObject(brush as _);
}

unsafe fn draw_rounded_box(
    hdc: HDC,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    radius: i32,
    fill: COLORREF,
    border: COLORREF,
) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID as _, 1, border);
    let old_brush = SelectObject(hdc, brush as _);
    let old_pen = SelectObject(hdc, pen as _);
    RoundRect(hdc, left, top, right, bottom, radius, radius);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(pen as _);
    DeleteObject(brush as _);
}

unsafe fn draw_text_box(
    hdc: HDC,
    text: &str,
    rect: &mut RECT,
    font: HFONT,
    color: COLORREF,
    flags: UINT,
) -> i32 {
    let wide = to_wide(text);
    let old_font = SelectObject(hdc, font as _);
    SetBkMode(hdc, TRANSPARENT as _);
    SetTextColor(hdc, color);
    let len = wide.len().saturating_sub(1) as i32;
    let h = DrawTextW(hdc, wide.as_ptr(), len, rect, flags);
    SelectObject(hdc, old_font);
    h
}

unsafe fn draw_curtain_scene(
    hdc: HDC,
    width: i32,
    height: i32,
    data: &PrivacyScreenRenderData,
) {
    let dpi_y = GetDeviceCaps(hdc, LOGPIXELSY).max(96) as f32;
    let scale = (dpi_y / 96.0).clamp(1.0, 2.5);
    let s = |v: i32| -> i32 { ((v as f32) * scale).round() as i32 };

    // 1. Full canvas background (#0F141B)
    let full = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    fill_rect_color(hdc, &full, COLOR_CANVAS);

    // 2. Top 3px Clinical Teal bar (#0D9488)
    let top_bar = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: s(3).max(2),
    };
    fill_rect_color(hdc, &top_bar, COLOR_TEAL_ACCENT);

    // 3. Measure responsive card bounds
    let card_w = s(680).min((width - s(48)).max(s(340)));
    let pad_x = s(28);
    let header_h = s(76);
    let footer_h = s(48);
    let body_w = (card_w - pad_x * 2).max(s(200));

    let font_org = create_ui_font(s(16), FW_SEMIBOLD as _, "Segoe UI");
    let font_sub_org = create_ui_font(s(12), FW_NORMAL as _, "Segoe UI");
    let font_badge = create_ui_font(s(12), FW_MEDIUM as _, "Segoe UI");
    let font_main = create_ui_font(s(22), FW_SEMIBOLD as _, "Segoe UI");
    let font_subtitle = create_ui_font(s(14), FW_NORMAL as _, "Segoe UI");
    let font_footer = create_ui_font(s(12), FW_NORMAL as _, "Segoe UI");
    let font_keycap = create_ui_font(s(11), FW_MEDIUM as _, "Consolas");

    let mut measure_main = RECT {
        left: 0,
        top: 0,
        right: body_w,
        bottom: 0,
    };
    let main_h = draw_text_box(
        hdc,
        &data.main_message,
        &mut measure_main,
        font_main,
        COLOR_TEXT_MAIN,
        DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
    )
    .max(s(28));

    let mut measure_sub = RECT {
        left: 0,
        top: 0,
        right: body_w,
        bottom: 0,
    };
    let sub_h = draw_text_box(
        hdc,
        &data.subtitle,
        &mut measure_sub,
        font_subtitle,
        COLOR_TEXT_MUTED,
        DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
    )
    .max(s(20));

    let body_h = s(28) + main_h + s(12) + sub_h + s(28);
    let card_h = (header_h + body_h + footer_h).min((height - s(32)).max(s(240)));
    let card_left = (width - card_w) / 2;
    let card_top = (height - card_h) / 2;
    let card_right = card_left + card_w;
    let card_bottom = card_top + card_h;

    // 4. Outer Card (#161D27 with #273242 hairline)
    draw_rounded_box(
        hdc,
        card_left,
        card_top,
        card_right,
        card_bottom,
        s(16),
        COLOR_CARD_BG,
        COLOR_BORDER,
    );

    // 5. Header row: shield/cross icon badge + org title + status pill
    let badge_size = s(40);
    let badge_left = card_left + pad_x;
    let badge_top = card_top + (header_h - badge_size) / 2;
    draw_rounded_box(
        hdc,
        badge_left,
        badge_top,
        badge_left + badge_size,
        badge_top + badge_size,
        s(10),
        COLOR_BADGE_BG,
        COLOR_BADGE_BORDER,
    );
    draw_medical_shield(hdc, badge_left, badge_top, badge_size);

    let pill_w = s(156);
    let pill_h = s(26);
    let pill_right = card_right - pad_x;
    let pill_left = pill_right - pill_w;
    let pill_top = card_top + (header_h - pill_h) / 2;
    draw_rounded_box(
        hdc,
        pill_left,
        pill_top,
        pill_right,
        pill_top + pill_h,
        s(6),
        COLOR_STATUS_BG,
        COLOR_STATUS_BORDER,
    );

    // Live dot inside pill
    let dot_r = s(4).max(3);
    let dot_x = pill_left + s(12);
    let dot_y = pill_top + pill_h / 2;
    let dot_brush = CreateSolidBrush(COLOR_LIVE_GREEN);
    let dot_pen = CreatePen(PS_SOLID as _, 1, COLOR_LIVE_GREEN);
    let ob = SelectObject(hdc, dot_brush as _);
    let op = SelectObject(hdc, dot_pen as _);
    Ellipse(hdc, dot_x - dot_r, dot_y - dot_r, dot_x + dot_r, dot_y + dot_r);
    SelectObject(hdc, op);
    SelectObject(hdc, ob);
    DeleteObject(dot_pen as _);
    DeleteObject(dot_brush as _);

    let mut pill_txt_rect = RECT {
        left: dot_x + dot_r + s(6),
        top: pill_top,
        right: pill_right - s(8),
        bottom: pill_top + pill_h,
    };
    draw_text_box(
        hdc,
        "Đang bảo mật",
        &mut pill_txt_rect,
        font_badge,
        COLOR_LIVE_GREEN,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    // Org title & subtitle
    let title_left = badge_left + badge_size + s(14);
    let title_right = (pill_left - s(12)).max(title_left + s(60));
    let mut org_rect = RECT {
        left: title_left,
        top: card_top + s(18),
        right: title_right,
        bottom: card_top + s(40),
    };
    draw_text_box(
        hdc,
        &data.organization_title,
        &mut org_rect,
        font_org,
        COLOR_TEXT_MAIN,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    let mut sub_org_rect = RECT {
        left: title_left,
        top: card_top + s(40),
        right: title_right,
        bottom: card_top + s(60),
    };
    draw_text_box(
        hdc,
        "Hệ thống hỗ trợ kỹ thuật từ xa",
        &mut sub_org_rect,
        font_sub_org,
        COLOR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    // Header divider
    let div_y1 = card_top + header_h;
    draw_hline(hdc, card_left + 1, card_right - 1, div_y1, COLOR_BORDER);

    // 6. Body section: Main message + Subtitle
    let body_top = div_y1 + s(26);
    let mut main_rect = RECT {
        left: card_left + pad_x,
        top: body_top,
        right: card_right - pad_x,
        bottom: body_top + main_h,
    };
    draw_text_box(
        hdc,
        &data.main_message,
        &mut main_rect,
        font_main,
        COLOR_TEXT_MAIN,
        DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
    );

    let sub_top = body_top + main_h + s(12);
    let mut sub_rect = RECT {
        left: card_left + pad_x,
        top: sub_top,
        right: card_right - pad_x,
        bottom: (card_bottom - footer_h - s(12)).max(sub_top + s(20)),
    };
    draw_text_box(
        hdc,
        &data.subtitle,
        &mut sub_rect,
        font_subtitle,
        COLOR_TEXT_MUTED,
        DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
    );

    // 7. Footer strip (#111720)
    let footer_top = card_bottom - footer_h;
    let footer_fill = RECT {
        left: card_left + 2,
        top: footer_top,
        right: card_right - 2,
        bottom: card_bottom - 2,
    };
    fill_rect_color(hdc, &footer_fill, COLOR_FOOTER_BG);
    draw_hline(hdc, card_left + 1, card_right - 1, footer_top, COLOR_BORDER);

    let host_label = if data.hostname.trim().is_empty() {
        format!("Bắt đầu: {}", data.started_at)
    } else {
        format!("Máy trạm: {}  ·  {}", data.hostname.trim(), data.started_at)
    };
    let mut host_rect = RECT {
        left: card_left + pad_x,
        top: footer_top,
        right: card_left + card_w / 2 + s(40),
        bottom: card_bottom,
    };
    draw_text_box(
        hdc,
        &host_label,
        &mut host_rect,
        font_footer,
        COLOR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    // Right-aligned keycaps: [Ctrl+P] Tắt · [Ctrl+Alt+Del] Khẩn cấp
    let mut cursor_x = card_right - pad_x;
    let keycap_y_top = footer_top + (footer_h - s(22)) / 2;
    let keycap_y_bot = keycap_y_top + s(22);

    let label_esc_w = s(56);
    let mut r_esc = RECT {
        left: cursor_x - label_esc_w,
        top: footer_top,
        right: cursor_x,
        bottom: card_bottom,
    };
    draw_text_box(
        hdc,
        "Khẩn cấp",
        &mut r_esc,
        font_footer,
        COLOR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    cursor_x -= label_esc_w + s(6);

    let cad_w = s(92);
    draw_rounded_box(
        hdc,
        cursor_x - cad_w,
        keycap_y_top,
        cursor_x,
        keycap_y_bot,
        s(4),
        COLOR_KEYCAP_BG,
        COLOR_KEYCAP_BORDER,
    );
    let mut r_cad = RECT {
        left: cursor_x - cad_w,
        top: keycap_y_top,
        right: cursor_x,
        bottom: keycap_y_bot,
    };
    draw_text_box(
        hdc,
        "Ctrl+Alt+Del",
        &mut r_cad,
        font_keycap,
        COLOR_KEYCAP_TEXT,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    cursor_x -= cad_w + s(14);

    let label_off_w = s(24);
    let mut r_off = RECT {
        left: cursor_x - label_off_w,
        top: footer_top,
        right: cursor_x,
        bottom: card_bottom,
    };
    draw_text_box(
        hdc,
        "Tắt",
        &mut r_off,
        font_footer,
        COLOR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    cursor_x -= label_off_w + s(6);

    let cp_w = s(54);
    draw_rounded_box(
        hdc,
        cursor_x - cp_w,
        keycap_y_top,
        cursor_x,
        keycap_y_bot,
        s(4),
        COLOR_KEYCAP_BG,
        COLOR_KEYCAP_BORDER,
    );
    let mut r_cp = RECT {
        left: cursor_x - cp_w,
        top: keycap_y_top,
        right: cursor_x,
        bottom: keycap_y_bot,
    };
    draw_text_box(
        hdc,
        "Ctrl+P",
        &mut r_cp,
        font_keycap,
        COLOR_KEYCAP_TEXT,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    // Clean up all GDI fonts
    DeleteObject(font_org as _);
    DeleteObject(font_sub_org as _);
    DeleteObject(font_badge as _);
    DeleteObject(font_main as _);
    DeleteObject(font_subtitle as _);
    DeleteObject(font_footer as _);
    DeleteObject(font_keycap as _);
}

unsafe fn draw_hline(hdc: HDC, left: i32, right: i32, y: i32, color: COLORREF) {
    let pen = CreatePen(PS_SOLID as _, 1, color);
    let old_pen = SelectObject(hdc, pen as _);
    MoveToEx(hdc, left, y, NULL as _);
    LineTo(hdc, right, y);
    SelectObject(hdc, old_pen);
    DeleteObject(pen as _);
}

unsafe fn draw_medical_shield(hdc: HDC, left: i32, top: i32, size: i32) {
    let cx = left + size / 2;
    let cy = top + size / 2;
    let r = (size as f32 * 0.28).round() as i32;

    let mut pts = [
        POINT { x: cx, y: cy - r },
        POINT { x: cx + r, y: cy - r / 2 },
        POINT { x: cx + r, y: cy + r / 4 },
        POINT { x: cx, y: cy + r },
        POINT { x: cx - r, y: cy + r / 4 },
        POINT { x: cx - r, y: cy - r / 2 },
    ];
    let pen = CreatePen(PS_SOLID as _, 2, COLOR_TEAL_LIGHT);
    let null_brush = GetStockObject(NULL_BRUSH as _) as HBRUSH;
    let old_pen = SelectObject(hdc, pen as _);
    let old_brush = SelectObject(hdc, null_brush as _);
    Polygon(hdc, pts.as_mut_ptr(), pts.len() as i32);

    let arm = (r / 2).max(3);
    MoveToEx(hdc, cx - arm, cy, NULL as _);
    LineTo(hdc, cx + arm + 1, cy);
    MoveToEx(hdc, cx, cy - arm, NULL as _);
    LineTo(hdc, cx, cy + arm + 1);

    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(pen as _);
}
