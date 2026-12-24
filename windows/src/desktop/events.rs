// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use app::App;
use editor::Action as A;
use native::*;
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::{
    Controls::{EM_GETLINECOUNT, WM_MOUSELEAVE},
    Shell::NIM_ADD,
};

thread_local! {static STATE:RefCell<Option<App>>=const{RefCell::new(None)};}

fn dispatch(f: impl FnOnce(&mut App) -> Option<isize>) -> Option<isize> {
    // Some Win32 operations re-enter WndProc synchronously. Windows handles
    // nested notifications itself, never hand out two mutable App references.
    STATE.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut state| state.as_mut().and_then(f))
    })
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if msg == WM_COMMAND && (wp >> 16) as u32 == EN_CHANGE {
        unsafe {
            PostMessageW(h, REFRESH, wp, lp);
        }
        return 0;
    }
    if let Some(ret) = dispatch(|app| app.handle(h, msg, wp, lp)) {
        return ret;
    }
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

fn key_action(code: u16, edit: bool, shift: bool, ctrl: bool, composition: bool) -> Option<A> {
    if composition {
        return None;
    }
    match code {
        VK_RETURN if !shift && !ctrl && edit => Some(A::Send),
        VK_S if ctrl => Some(A::Save),
        VK_C if ctrl && !edit => Some(A::Copy),
        VK_Z if ctrl && !edit => Some(if shift { A::Redo } else { A::Undo }),
        VK_Y if ctrl && !edit => Some(A::Redo),
        VK_A if ctrl && !edit => Some(A::Desktop),
        _ => None,
    }
}
impl App {
    fn paint(&mut self, h: HWND) -> Result<()> {
        let mut ps = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(h, &mut ps) };
        if dc.is_null() {
            return Err(Problem::Capture);
        }
        let result = (|| {
            let bounds = client(h);
            if bounds.area() == 0 {
                return Ok(());
            }
            let render = |surface: &gdi::Surface| {
                let r = ps.rcPaint;
                unsafe {
                    BitBlt(
                        dc,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        surface.dc,
                        r.left,
                        r.top,
                        SRCCOPY,
                    );
                }
            };
            if h == self.main {
                let canvas = gdi::Surface::new(bounds.w, bounds.h)?;
                self.hits = paint::home(
                    &canvas,
                    self.icon,
                    &self.settings,
                    &self.clients,
                    self.dpi,
                    self.hover,
                    &self.info,
                );
                render(&canvas);
            } else if h == self.overlay {
                if let (Some(canvas), Some(e)) = (&self.canvas, &self.ed) {
                    let clip = ps.rcPaint;
                    let prev = unsafe { SaveDC(canvas.dc) };
                    unsafe {
                        IntersectClipRect(canvas.dc, clip.left, clip.top, clip.right, clip.bottom);
                    }
                    self.hits = paint::overlay(canvas, self.icon, e, self.hover);
                    unsafe {
                        RestoreDC(canvas.dc, prev);
                    }
                    render(canvas);
                }
            } else if let Some((_, r)) = self.pins.iter().find(|p| p.0 == h) {
                let s = gdi::Surface::new(bounds.w, bounds.h)?;
                s.image(r, bounds);
                render(&s);
            }
            Ok(())
        })();
        unsafe {
            EndPaint(h, &ps);
        }
        result
    }
    fn run_action(&mut self, a: A) {
        if let Err(err) = self.action(a) {
            self.error(err)
        }
    }
    fn keyboard(&mut self, h: HWND, key: u16) -> bool {
        if self.pins.iter().any(|(p, _)| *p == h) && key == VK_ESCAPE {
            send_message(h, WM_CLOSE);
            return true;
        }
        if h == self.main && key == VK_ESCAPE {
            self.hide_settings();
            return true;
        }
        if ![
            self.overlay,
            self.controls.input,
            self.controls.label,
            self.controls.search,
        ]
        .contains(&h)
        {
            return false;
        }
        let Some(e) = self.ed.as_mut() else {
            return false;
        };
        if e.busy {
            return true;
        }
        let native_input = h != self.overlay;
        let ime = native_input && (self.ime || composing(h));
        if ime || key == VK_PROCESSKEY {
            return false;
        }
        if key == VK_RETURN
            && self
                .last_ime
                .take()
                .is_some_and(|i| i.elapsed() < Duration::from_millis(65))
        {
            return true;
        }
        if key == VK_ESCAPE {
            self.cancel();
            return true;
        }
        if let Some(menu) = &mut e.picker {
            match key {
                VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT => {
                    let n = match key {
                        VK_UP => -1,
                        VK_DOWN => 1,
                        VK_PRIOR => -5,
                        _ => 5,
                    };
                    menu.move_by(n);
                    self.hover = None;
                    refresh(self.overlay);
                    return true;
                }
                VK_RETURN => {
                    if let Some(a) = menu.choice() {
                        self.run_action(a)
                    }
                    return true;
                }
                _ => return h != self.controls.search,
            }
        }
        if h == self.controls.label {
            if key == VK_RETURN && !pressed(VK_SHIFT) {
                if let Err(e) = self.commit_label() {
                    self.error(e)
                }
                return true;
            }
            return false;
        }
        if let Some(action) = key_action(
            key,
            h == self.controls.input,
            pressed(VK_SHIFT),
            pressed(VK_CONTROL),
            ime,
        ) {
            if e.active() {
                self.run_action(action)
            }
            return true;
        }
        false
    }
    pub fn pre_translate(&mut self, msg: &MSG) -> bool {
        if msg.message == WM_KEYDOWN {
            return self.keyboard(msg.hwnd, msg.wParam as u16);
        }
        if msg.message == WM_CHAR
            && msg.wParam == 13
            && !pressed(VK_SHIFT)
            && [
                self.controls.input,
                self.controls.label,
                self.controls.search,
            ]
            .contains(&msg.hwnd)
            && !self.ime
        {
            return true;
        }
        false
    }
    fn mouse_down(&mut self, h: HWND, p: Point) {
        if self.ed.as_ref().is_some_and(|e| e.busy) {
            return;
        }
        if let Some(hit) = self.hits.at(p) {
            self.down = Some(hit);
            unsafe {
                SetCapture(h);
            }
            return;
        }
        let Some(e) = &mut self.ed else { return };
        if e.picker.is_some() {
            self.cancel();
            return;
        }
        if e.label_at.is_some() {
            if let Err(problem) = self.commit_label() {
                self.error(problem)
            }
            return;
        }
        if e.active() && e.card().contains(p) {
            return;
        }
        if let Err(problem) = e.down(p) {
            self.error(problem);
            return;
        }
        if e.drag.is_some() {
            unsafe {
                SetCapture(h);
            }
        }
        let focus = e.label_at.is_some();
        self.arrange(focus);
    }
    fn mouse_up(&mut self, h: HWND, p: Point) {
        unsafe {
            ReleaseCapture();
        }
        if let Some(item) = self.down.take() {
            if self.hits.at(p) == Some(item) {
                if h == self.main {
                    if let Err(problem) = self.home(item) {
                        self.error(problem)
                    }
                } else {
                    self.run_action(item)
                }
            }
            return;
        }
        let Some(e) = &mut self.ed else { return };
        if e.drag.is_none() {
            return;
        }
        let changing = e.is_changing();
        if let Err(problem) = e.up(p) {
            self.error(problem);
            return;
        }
        if changing {
            let r = e.selection;
            let center = pt(e.screen.x + r.x + r.w / 2, e.screen.y + r.y + r.h / 2);
            self.monitor_at(center);
            self.start_lookup();
        }
        self.arrange(true);
    }
    fn mouse_move(&mut self, h: HWND, p: Point) {
        if let Some(e) = &mut self.ed {
            if e.busy {
                return;
            }
            if e.drag.is_some() {
                e.moving(p);
                refresh(h);
                return;
            }
            if e.selection.area() == 0 {
                let prior = e.hover;
                e.moving(p);
                if prior != e.hover {
                    refresh(h)
                }
                return;
            }
        }
        self.update_hover(h, self.hits.at(p));
    }
    fn update_hover(&mut self, h: HWND, hover: Option<A>) {
        if self.hover != hover {
            if self.hover.is_none() && hover.is_some() {
                let mut request = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    ..Default::default()
                };
                unsafe {
                    TrackMouseEvent(&mut request);
                }
            }
            self.hover = hover;
            if let Some(e) = &self.ed {
                let card = e.card();
                let x = editor::scale(e.scale, 86);
                let y = editor::scale(e.scale, 42);
                invalidate(
                    h,
                    rect(card.x - x, card.y - y, card.w + 2 * x, card.h + 2 * y),
                );
                if let Some(b) = e.picker_box() {
                    invalidate(h, b)
                }
            } else {
                refresh(h)
            }
        }
    }
    fn handle_pin(&mut self, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let index = self.pins.iter().position(|p| p.0 == h)?;
        match msg {
            WM_LBUTTONDOWN => unsafe {
                ReleaseCapture();
                PostMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, lp);
            },
            WM_LBUTTONDBLCLK | WM_RBUTTONUP | WM_CLOSE => {
                self.pins.remove(index);
                unsafe {
                    DestroyWindow(h);
                }
            }
            WM_MOUSEWHEEL => {
                let r = client(h);
                let f = if ((wp >> 16) as i16) > 0 {
                    1.1
                } else {
                    1.0 / 1.1
                };
                let p = platform::cursor();
                let work = platform::monitor(p);
                let w = (r.w as f64 * f).round() as i32;
                let height = (r.h as f64 * f).round() as i32;
                if w > 18 && height > 18 && w <= work.w && height <= work.h {
                    set_pos(
                        h,
                        rect(p.x - w / 2, p.y - height / 2, w, height).fit(work),
                        true,
                    );
                    refresh(h)
                }
            }
            _ => return None,
        }
        Some(0)
    }
    fn handle(&mut self, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        if msg == WM_PAINT {
            if let Err(problem) = self.paint(h) {
                self.info = text::message(self.lang(), problem).into();
            }
            return Some(0);
        }
        if h != self.main && h != self.overlay {
            return self.handle_pin(h, msg, wp, lp);
        }
        if msg == self.tray_rebuilt && self.tray_rebuilt != 0 && h == self.main {
            self.tray_ready = tray(self.main, self.icon, NIM_ADD, "Codex Shot", "");
            return Some(0);
        }
        match msg {
            OPEN => self.settings_window(),
            START | WM_HOTKEY => self.request_capture(),
            TRAY => match lp as u32 {
                WM_LBUTTONUP => self.request_capture(),
                WM_RBUTTONUP => self.tray_menu(),
                _ => {}
            },
            WM_TIMER if wp == app::SHOT => {
                if let Err(e) = self.capture() {
                    self.error(e)
                }
            }
            WM_CLOSE => {
                if h == self.main {
                    self.hide_settings()
                } else {
                    self.cancel()
                }
            }
            EVENT => self.receive(),
            IME_STATE
                if h == self.overlay
                    && [
                        self.controls.input,
                        self.controls.search,
                        self.controls.label,
                    ]
                    .contains(&(lp as HWND)) =>
            {
                self.ime = wp != 0;
                self.last_ime = (!self.ime).then(Instant::now);
            }
            REFRESH => {
                if let Some(e) = &mut self.ed {
                    if lp as HWND == self.controls.input {
                        let was = e.has_text;
                        e.has_text = unsafe { GetWindowTextLengthW(self.controls.input) } > 0;
                        let lines = unsafe {
                            SendMessageW(self.controls.input, EM_GETLINECOUNT, 0, 0) as i32
                        }
                        .clamp(2, 4);
                        if e.has_text != was {
                            refresh(self.controls.input);
                            invalidate(h, e.card());
                        }
                        if e.prompt_lines != lines {
                            e.prompt_lines = lines;
                            self.arrange(false);
                        }
                    } else if lp as HWND == self.controls.search
                        && let Some(picker) = &mut e.picker
                    {
                        picker.filter(edit_text(self.controls.search));
                        self.arrange(false);
                    }
                }
            }
            WM_SETCURSOR if lp as u16 == HTCLIENT as u16 && wp as HWND == h => {
                // This is sent before WM_MOUSEMOVE. Use the current hit, not
                // the previous hover, even if the pointer moves in one jump.
                let mut cursor = POINT::default();
                if unsafe { GetCursorPos(&mut cursor) == 0 || ScreenToClient(h, &mut cursor) == 0 }
                {
                    return None;
                }
                let p = pt(cursor.x, cursor.y);
                let icon = if self.hits.at(p).is_some() {
                    IDC_HAND
                } else if h == self.main
                    || self.ed.as_ref().is_some_and(|e| {
                        e.active() && e.card().contains(p)
                            || e.picker_box().is_some_and(|b| b.contains(p))
                    })
                {
                    IDC_ARROW
                } else {
                    IDC_CROSS
                };
                unsafe {
                    SetCursor(LoadCursorW(null_mut(), icon));
                }
                return Some(1);
            }
            WM_MOUSELEAVE => self.update_hover(h, None),
            WM_MOUSEMOVE => self.mouse_move(h, point(lp)),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.mouse_down(h, point(lp)),
            WM_LBUTTONUP => self.mouse_up(h, point(lp)),
            WM_RBUTTONUP if h == self.overlay => self.cancel(),
            WM_MOUSEWHEEL if h == self.overlay => {
                if let Some(m) = self.ed.as_mut().and_then(|e| e.picker.as_mut()) {
                    m.move_by(-((wp >> 16) as i16 as i32).signum() * 2);
                    self.hover = None;
                    refresh(h)
                }
            }
            WM_DISPLAYCHANGE if h == self.main => {
                self.stop_live();
                if self.ed.as_ref().is_some_and(|e| !e.busy) {
                    self.dismiss()
                }
            }
            WM_DPICHANGED if h == self.main => {
                self.dpi = center(h, platform::cursor());
                refresh(h)
            }
            WM_SIZE if h == self.main && wp == SIZE_MINIMIZED as usize => {
                if self.tray_ready {
                    hide(h)
                }
            }
            _ => return None,
        }
        Some(0)
    }
}

fn register() -> Result<HICON> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let id = std::ptr::without_provenance::<u16>(1);
        let icon = LoadImageW(instance, id, IMAGE_ICON, 64, 64, LR_DEFAULTCOLOR);
        if icon.is_null() {
            return Err(Problem::Unavailable);
        }
        let name = wide(CLASS);
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpfnWndProc: Some(proc),
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Problem::Unavailable);
        }
        Ok(icon)
    }
}

pub fn start() -> Result<()> {
    let folder = platform::data_root().ok_or(Problem::Io)?;
    let settings = Settings::load(&folder.join("settings.json"));
    let capture = std::env::args_os().any(|a| a == "--capture");
    let prior = unsafe { FindWindowW(wide(CLASS).as_ptr(), wide("Codex Shot").as_ptr()) };
    if !prior.is_null() {
        send_message(prior, if capture { START } else { OPEN });
        return Ok(());
    }
    let icon = register()?;
    let main = create(false, "Codex Shot")?;
    let overlay = create(true, "Codex Shot · Capture")?;
    let clients = platform::Clients::discover(&settings, &platform::windows());
    let mut app = App::new(main, overlay, icon, folder, settings, clients)?;
    if capture {
        let hidden = app.settings.start_hidden;
        app.settings.start_hidden = true;
        app.initialize();
        app.settings.start_hidden = hidden;
        send_message(main, START)
    } else {
        app.initialize()
    }
    STATE.with(|cell| *cell.borrow_mut() = Some(app));
    refresh(main);
    let mut m = MSG::default();
    loop {
        let code = unsafe { GetMessageW(&mut m, null_mut(), 0, 0) };
        if code <= 0 {
            break;
        }
        if dispatch(|app| app.pre_translate(&m).then_some(1)).is_some() {
            continue;
        }
        unsafe {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    if let Some(mut app) = STATE.with(|s| s.borrow_mut().take()) {
        app.cleanup()
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_editor_composes_a_selection_and_releases_it_on_escape() {
        let icon = register().unwrap();
        let main = create(false, "Codex Shot test").unwrap();
        let overlay = create(true, "Codex Shot test overlay").unwrap();
        let settings = Settings {
            language: Language::English,
            ..Default::default()
        };
        let clients = platform::Clients {
            codex: Some(core_app::rpc::Client::new(
                "test-client".into(),
                "fixture".into(),
                "docs".into(),
            )),
            gravity: None,
            gravity_home: "fixture".into(),
            registered: true,
        };
        let mut app = App::new(main, overlay, icon, PathBuf::new(), settings, clients).unwrap();
        app.tray_ready = true;
        let mut image = Raster::new(1050, 720).unwrap();
        image.bytes.fill(128);
        let mut ed = editor::Editor::new(
            image.bounds(),
            image,
            vec![(
                rect(16, 16, 620, 320),
                Source {
                    name: "Example".into(),
                    process: "Example.exe".into(),
                },
            )],
            &app.settings,
            &app.clients,
        );
        ed.epoch = 1; // This synthetic editor must never launch a client lookup.
        app.ed = Some(ed);
        app.canvas = Some(gdi::Surface::new(1050, 720).unwrap());
        app.mouse_down(overlay, pt(20, 30));
        app.mouse_move(overlay, pt(350, 230));
        app.mouse_up(overlay, pt(350, 230));
        let input = app.controls.input;
        // Entering the child EDIT must clear any toolbar tooltip.
        app.hover = Some(A::Collapse);
        app.handle(overlay, WM_MOUSELEAVE, 0, 0);
        assert_eq!(app.hover, None);
        assert!(app.compose().is_err());
        let print_input = || {
            let bounds = client(input);
            let surface = gdi::Surface::new(bounds.w, bounds.h).unwrap();
            surface.fill(bounds, gdi::PAPER);
            unsafe {
                SendMessageW(
                    input,
                    WM_PRINTCLIENT,
                    surface.dc as usize,
                    PRF_CLIENT as isize,
                );
            }
            surface.raster().unwrap().rgb()
        };
        let blank = print_input();
        assert!(
            blank.iter().filter(|&&v| v < 200).count() > 60,
            "missing input hint"
        );
        assert!(edit_text(input).is_empty());
        let original = app.ed.as_ref().unwrap().card().h;
        let update = |app: &mut App, lines: &str| {
            unsafe {
                SetWindowTextW(input, wide(lines).as_ptr());
            }
            app.handle(overlay, REFRESH, 0, input as LPARAM);
            let editor = app.ed.as_ref().unwrap();
            assert_eq!(editor.prompt().clip(editor.card()), editor.prompt());
            editor.card().h
        };
        let three = update(&mut app, "one\r\ntwo\r\nthree");
        assert!(three > original, "the third line should expand the input");
        let four = update(&mut app, "a\r\nb\r\nc\r\nd");
        assert!(four > three);
        assert_eq!(update(&mut app, &"text\r\n".repeat(30)), four);
        assert_eq!(update(&mut app, ""), original);
        let prompt = "Review this.\r\n检查间距";
        unsafe {
            assert_ne!(SetWindowTextW(input, wide(prompt).as_ptr()), 0);
        }
        assert_eq!(edit_text(input), prompt);
        let job = app.compose().unwrap();
        assert!(job.target.project.is_general() && job.target.chat.is_none());
        assert_eq!(
            job.prompt,
            format!("{prompt}\n\nSource app: Example (Example.exe)")
        );
        assert_eq!(
            Raster::decode(&job.png).unwrap().bounds(),
            rect(0, 0, 330, 200)
        );
        app.action(A::Source(1)).unwrap();
        assert_eq!(app.compose().unwrap().prompt, prompt);
        STATE.with(|cell| *cell.borrow_mut() = Some(app));
        unsafe {
            SendMessageW(input, WM_IME_STARTCOMPOSITION, 0, 0);
        }
        assert_eq!(dispatch(|a| Some(a.ime as isize)), Some(1));
        unsafe {
            SendMessageW(input, WM_IME_ENDCOMPOSITION, 0, 0);
        }
        let mut app = STATE.with(|cell| cell.borrow_mut().take().unwrap());
        assert!(!app.ime && app.last_ime.is_some());
        app.cancel();
        assert!(app.ed.is_none() && app.canvas.is_none());
        assert_eq!(edit_text(input), "");
        app.cleanup();
        assert_eq!(unsafe { IsWindow(overlay) }, 0);
    }
    #[test]
    fn enter_during_composition_never_sends() {
        assert_eq!(
            key_action(VK_RETURN, true, false, false, false),
            Some(A::Send)
        );
        for (focus, shift, ctrl, ime) in [
            (false, false, false, false),
            (true, false, false, true),
            (true, true, false, false),
            (true, false, true, false),
        ] {
            assert_eq!(key_action(VK_RETURN, focus, shift, ctrl, ime), None)
        }
        assert_eq!(key_action(VK_C, true, false, true, false), None);
        assert_eq!(key_action(VK_C, false, false, true, false), Some(A::Copy));
    }
}
