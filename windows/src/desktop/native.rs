// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::desktop::editor::scale;
use std::mem::size_of;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_TRANSITIONS_FORCEDISABLED, DwmFlush, DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::{
    Controls::{EM_GETRECT, EM_SETCUEBANNER, EM_SETLIMITTEXT},
    HiDpi::*,
    Input::Ime::*,
    Shell::*,
};

pub const TRAY: u32 = WM_APP + 1;
pub const EVENT: u32 = WM_APP + 2;
pub const OPEN: u32 = WM_APP + 3;
pub const START: u32 = WM_APP + 4;
pub const REFRESH: u32 = WM_APP + 5;
pub const IME_STATE: u32 = WM_APP + 6;
pub const TRAY_ID: u32 = 1;
pub const HOTKEY: i32 = 0x5231;
pub const CLASS: &str = "CodexShot.Native.Rust";
const HOME_STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
const POPUP_STYLE: u32 = WS_POPUP | WS_CLIPCHILDREN;

pub fn point(lp: LPARAM) -> Point {
    pt(lp as i16 as i32, (lp >> 16) as i16 as i32)
}
pub fn pressed(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key as i32) < 0 }
}
pub fn composing(hwnd: HWND) -> bool {
    unsafe {
        let ctx = ImmGetContext(hwnd);
        if ctx.is_null() {
            return false;
        }
        let active = ImmGetCompositionStringW(ctx, GCS_COMPSTR, null_mut(), 0) > 0;
        ImmReleaseContext(hwnd, ctx);
        active
    }
}
pub fn monitor_dpi(p: Point) -> i32 {
    let (mut x, mut y) = (96, 96);
    unsafe {
        let m = MonitorFromPoint(POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONEAREST);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    (x as i32).max(96)
}
pub fn layout_scale(work: Rect, dpi: i32, width: i32, height: i32) -> i32 {
    dpi.min((work.w - 12) * 96 / width)
        .min((work.h - 12) * 96 / height)
        .clamp(48, 384)
}
fn home_frame(work: Rect, dpi: i32, frame_w: i32, frame_h: i32) -> (i32, Rect) {
    let space = rect(0, 0, work.w - frame_w, work.h - frame_h);
    let z = layout_scale(space, dpi, paint::WIDTH, paint::HEIGHT);
    let w = scale(z, paint::WIDTH) + frame_w;
    let h = scale(z, paint::HEIGHT) + frame_h;
    (
        z,
        rect(work.x + (work.w - w) / 2, work.y + (work.h - h) / 2, w, h),
    )
}
pub fn center(h: HWND, p: Point) -> i32 {
    let work = platform::monitor(p);
    // A hidden window may still report the DPI of its previous monitor.
    // Its non-client area uses the destination DPI even if we scale the content down.
    let dpi = monitor_dpi(p);
    let mut frame = RECT::default();
    unsafe {
        AdjustWindowRectExForDpi(&mut frame, HOME_STYLE, 0, WS_EX_APPWINDOW, dpi as u32);
        let (z, r) = home_frame(
            work,
            dpi,
            frame.right - frame.left,
            frame.bottom - frame.top,
        );
        SetWindowPos(h, HWND_TOP, r.x, r.y, r.w, r.h, SWP_NOACTIVATE);
        z
    }
}
pub fn set_pos(h: HWND, r: Rect, show: bool) {
    let flags = if show { SWP_SHOWWINDOW } else { SWP_NOACTIVATE };
    unsafe {
        SetWindowPos(h, HWND_TOPMOST, r.x, r.y, r.w, r.h, flags);
    }
}
pub fn client(h: HWND) -> Rect {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(h, &mut r);
    }
    rect(r.left, r.top, r.right - r.left, r.bottom - r.top)
}
pub fn refresh(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}
pub fn show(h: HWND) {
    unsafe {
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
    }
}
pub fn hide(h: HWND) {
    unsafe {
        ShowWindow(h, SW_HIDE);
    }
}
pub fn hide_before_capture(h: HWND) {
    // SW_HIDE can return while the compositor is still fading out our settings.
    // Suppress that transition for this one hide, never for the desktop.
    let transitions = |disabled: i32| unsafe {
        DwmSetWindowAttribute(
            h,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            (&disabled as *const i32).cast(),
            size_of::<i32>() as u32,
        )
    };
    if unsafe { IsWindowVisible(h) } != 0 {
        let changed = transitions(1) >= 0;
        hide(h);
        unsafe { DwmFlush() };
        if changed {
            transitions(0);
        }
    }
}
pub fn send_message(h: HWND, id: u32) {
    unsafe {
        PostMessageW(h, id, 0, 0);
    }
}

pub fn create(popup: bool, title: &str) -> Result<HWND> {
    let ex = if popup {
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST
    } else {
        WS_EX_APPWINDOW
    };
    let style = if popup { POPUP_STYLE } else { HOME_STYLE };
    let h = unsafe {
        CreateWindowExW(
            ex,
            wide(CLASS).as_ptr(),
            wide(title).as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            760,
            620,
            null_mut(),
            null_mut(),
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
            null(),
        )
    };
    if h.is_null() {
        Err(Problem::Unavailable)
    } else {
        Ok(h)
    }
}

pub fn bind(main: HWND, choice: u8) -> bool {
    let (modifiers, k) = match choice {
        1 => (MOD_CONTROL | MOD_SHIFT, VK_1),
        2 => (MOD_ALT | MOD_SHIFT, VK_S),
        3 => (MOD_CONTROL | MOD_ALT, VK_A),
        _ => (MOD_CONTROL | MOD_ALT, VK_1),
    };
    unsafe { RegisterHotKey(main, HOTKEY, modifiers | MOD_NOREPEAT, k as u32) != 0 }
}

pub struct Controls {
    pub input: HWND,
    pub search: HWND,
    pub label: HWND,
    font: HFONT,
    dpi: i32,
    language: Option<Language>,
}
impl Drop for Controls {
    fn drop(&mut self) {
        unsafe {
            for h in [self.input, self.search, self.label] {
                if IsWindow(h) != 0 {
                    DestroyWindow(h);
                }
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
        }
    }
}

pub fn edit_text(h: HWND) -> String {
    unsafe {
        let mut v = vec![0; GetWindowTextLengthW(h).max(0) as usize + 1];
        GetWindowTextW(h, v.as_mut_ptr(), v.len() as i32);
        string(&v)
    }
}
pub fn clear(h: HWND) {
    unsafe {
        SetWindowTextW(h, wide("").as_ptr());
    }
}
// Multiline EDIT controls do not support EM_SETCUEBANNER. Draw the hint
// without changing the value, selection, undo history or IME composition.
fn prompt_hint(h: HWND, dc: HDC, lang: Language) {
    if dc.is_null() {
        return;
    }
    let cue = wide(text::tr(
        lang,
        "What should the AI do with this screenshot?",
    ));
    unsafe {
        let mut area = RECT::default();
        SendMessageW(h, EM_GETRECT, 0, (&mut area as *mut RECT) as LPARAM);
        area.left += 3;
        let state = SaveDC(dc);
        SelectObject(dc, SendMessageW(h, WM_GETFONT, 0, 0) as HFONT);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, gdi::rgb(gdi::MUTED));
        DrawTextW(
            dc,
            cue.as_ptr(),
            -1,
            &mut area,
            DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        RestoreDC(dc, state);
    }
}

// IME composition notifications are often sent directly to the EDIT control,
// bypassing the GetMessage loop. Keep the native IME in charge of those keys.
unsafe extern "system" fn edit_proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    hint: usize,
) -> LRESULT {
    unsafe {
        match msg {
            WM_SETTEXT if hint > 0 => {
                // A multiline EDIT doesn't send EN_CHANGE for WM_SETTEXT.
                let result = DefSubclassProc(h, msg, wp, lp);
                PostMessageW(GetParent(h), REFRESH, 0, h as LPARAM);
                return result;
            }
            WM_PAINT | WM_PRINTCLIENT
                if hint > 0 && GetWindowTextLengthW(h) == 0 && !composing(h) =>
            {
                let result = DefSubclassProc(h, msg, wp, lp);
                let dc = if msg == WM_PRINTCLIENT {
                    wp as HDC
                } else {
                    GetDC(h)
                };
                prompt_hint(h, dc, text::LANGUAGES[hint - 1]);
                if msg == WM_PAINT && !dc.is_null() {
                    ReleaseDC(h, dc);
                }
                return result;
            }
            WM_IME_STARTCOMPOSITION | WM_IME_ENDCOMPOSITION => {
                SendMessageW(
                    GetParent(h),
                    IME_STATE,
                    usize::from(msg == WM_IME_STARTCOMPOSITION),
                    h as LPARAM,
                );
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(h, Some(edit_proc), id);
            }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}
impl Controls {
    pub fn create(overlay: HWND) -> Result<Self> {
        let edit = |multi: bool, id: usize| {
            let es = if multi {
                ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL
            } else {
                ES_AUTOHSCROLL
            };
            unsafe {
                CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    null(),
                    WS_CHILD | WS_TABSTOP | es as u32,
                    0,
                    0,
                    0,
                    0,
                    overlay,
                    id as HMENU,
                    windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
                    null(),
                )
            }
        };
        let c = Self {
            input: edit(true, 10),
            search: edit(false, 11),
            label: edit(true, 12),
            font: null_mut(),
            dpi: 0,
            language: None,
        };
        for h in [c.input, c.search, c.label] {
            if h.is_null() || unsafe { SetWindowSubclass(h, Some(edit_proc), 1, 0) } == 0 {
                return Err(Problem::Unavailable);
            }
            unsafe {
                SendMessageW(
                    h,
                    EM_SETLIMITTEXT,
                    if h == c.input { 32000 } else { 512 },
                    0,
                );
            }
        }
        Ok(c)
    }
    pub fn reset(&self) {
        for h in [self.input, self.search, self.label] {
            hide(h);
            clear(h)
        }
    }
    pub fn arrange(&mut self, e: &editor::Editor, focus: bool) {
        if self.dpi != e.scale || self.language != Some(e.lang) {
            let old = self.font;
            self.font = gdi::font(
                scale(e.scale, 16),
                400,
                matches!(e.lang, Language::Simplified | Language::Traditional),
            );
            self.dpi = e.scale;
            self.language = Some(e.lang);
            unsafe {
                if let Some(i) = text::LANGUAGES.iter().position(|&l| l == e.lang) {
                    SetWindowSubclass(self.input, Some(edit_proc), 1, i + 1);
                }
                for h in [self.input, self.search, self.label] {
                    SendMessageW(h, WM_SETFONT, self.font as usize, 1);
                }
                if !old.is_null() {
                    DeleteObject(old);
                }
            }
        }
        let set = |h: HWND, r: Option<Rect>| {
            if let Some(r) = r {
                unsafe {
                    SetWindowPos(
                        h,
                        HWND_TOP,
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            } else {
                hide(h)
            }
        };
        let typing = e.active()
            && !e.collapsed
            && !e.busy
            && e.label_at.is_none()
            && e.picker_box()
                .is_none_or(|p| p.clip(e.prompt()).area() == 0);
        let label = e.label_box();
        let filter = e.search_box();
        set(self.input, typing.then_some(e.prompt()));
        set(self.label, label);
        set(self.search, filter);
        if focus {
            let target = if filter.is_some() {
                self.search
            } else if label.is_some() {
                self.label
            } else if e.picker.is_none() && typing {
                self.input
            } else {
                unsafe { GetParent(self.input) }
            };
            unsafe {
                SendMessageW(
                    self.search,
                    EM_SETCUEBANNER,
                    1,
                    wide(text::tr(e.lang, "Search")).as_ptr() as isize,
                );
                SetFocus(target);
            }
        }
    }
}

fn write_string<const N: usize>(a: &mut [u16; N], s: &str) {
    for (dst, u) in a.iter_mut().take(N - 1).zip(s.encode_utf16()) {
        *dst = u;
    }
}
pub fn tray(h: HWND, icon: HICON, cmd: u32, tip: &str, info: &str) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        hIcon: icon,
        uID: TRAY_ID,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    let mut hint = [0u16; 128];
    write_string(&mut hint, tip);
    data.szTip = hint;
    if !info.is_empty() {
        data.uFlags |= NIF_INFO;
        data.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
        let mut title = [0u16; 64];
        write_string(&mut title, "Codex Shot");
        data.szInfoTitle = title;
        let mut body = [0u16; 256];
        write_string(&mut body, info);
        data.szInfo = body;
    }
    unsafe { Shell_NotifyIconW(cmd, &data) != 0 }
}
pub fn menu(h: HWND, here: Point, choices: &[&str], selected: Option<usize>) -> Option<usize> {
    unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return None;
        }
        for (i, label) in choices.iter().enumerate() {
            let style = if selected == Some(i) {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            AppendMenuW(popup, style, i + 1, wide(label).as_ptr());
        }
        SetForegroundWindow(h);
        let id = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            here.x,
            here.y,
            0,
            h,
            null(),
        );
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(popup);
        (id as usize).checked_sub(1)
    }
}
pub fn alert(h: HWND, l: Language, e: Problem) {
    unsafe {
        MessageBoxW(
            h,
            wide(text::message(l, e)).as_ptr(),
            wide("Codex Shot").as_ptr(),
            MB_ICONWARNING | MB_OK,
        );
    }
}
pub fn invalidate(handle: HWND, rect: Rect) {
    unsafe {
        InvalidateRect(handle, &gdi::native(rect), 0);
    }
}
pub fn pin(src: Raster) -> Result<(HWND, Raster)> {
    let hwnd = create(true, "Codex Shot · Pin")?;
    let p = platform::cursor();
    let work = platform::monitor(p);
    let ratio = (work.w as f64 * 0.8 / src.w as f64)
        .min(work.h as f64 * 0.8 / src.h as f64)
        .min(1.);
    let bounds = rect(
        p.x,
        p.y,
        (ratio * src.w as f64) as i32,
        (ratio * src.h as f64) as i32,
    )
    .fit(work);
    set_pos(hwnd, bounds, true);
    Ok((hwnd, src))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_frame_fits_the_destination_work_area_including_the_caption() {
        for (w, h, dpi, frame_w, frame_h) in [
            (800, 552, 96, 2, 31),
            (1280, 740, 120, 2, 38),
            (1366, 696, 144, 4, 47),
            (1920, 984, 192, 4, 62),
            (1100, 1900, 144, 4, 47),
            (3840, 2040, 240, 4, 80),
        ] {
            let work = rect(-w, 56, w, h);
            let (z, r) = home_frame(work, dpi, frame_w, frame_h);
            assert_eq!(r.clip(work), r);
            assert_eq!(r.h - frame_h, scale(z, paint::HEIGHT));
            assert_eq!(r.w - frame_w, scale(z, paint::WIDTH));
            assert!(z <= dpi && r.bottom() <= work.bottom() - 5);
        }
    }
}
