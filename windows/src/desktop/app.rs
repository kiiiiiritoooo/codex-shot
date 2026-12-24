// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use editor::{Action as A, Editor, Menu};
use gdi::Surface;
use native::*;
use paint::{Hits, KEYS};
use platform::{Clients, cursor, date, monitor, stamp};
use std::{
    fs,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Shell::{NIM_ADD, NIM_DELETE, NIM_MODIFY};

pub const SHOT: usize = 74;

enum Output {
    Projects(Result<Vec<Project>>),
    Chats(Result<Vec<Chat>>),
    Delivery(Result<()>, Target),
    Text(Result<String>),
    Media(Result<Media>),
}
enum Media {
    Gif,
    Long(Raster),
}
pub struct App {
    pub main: HWND,
    pub overlay: HWND,
    pub icon: HICON,
    pub controls: Controls,
    pub settings: Settings,
    pub clients: Clients,
    pub ed: Option<Editor>,
    pub dpi: i32,
    pub pins: Vec<(HWND, Raster)>,
    pub hits: Hits,
    pub hover: Option<A>,
    pub down: Option<A>,
    pub info: String,
    pub delayed: bool,
    pub ime: bool,
    pub last_ime: Option<Instant>,
    pub folder: PathBuf,
    pub tray_ready: bool,
    pub tray_rebuilt: u32,
    pub canvas: Option<Surface>,
    events: Receiver<(u64, Output)>,
    notifier: Sender<(u64, Output)>,
    serial: u64,
    live: Option<Sender<()>>,
    finishing: bool,
    has_key: bool,
}

impl App {
    pub fn new(
        main: HWND,
        overlay: HWND,
        icon: HICON,
        folder: PathBuf,
        settings: Settings,
        clients: Clients,
    ) -> Result<Self> {
        let (notifier, events) = mpsc::channel();
        let controls = Controls::create(overlay)?;
        let tray_rebuilt = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
        Ok(Self {
            main,
            overlay,
            icon,
            folder,
            settings,
            clients,
            controls,
            ed: None,
            dpi: 96,
            pins: Vec::new(),
            hits: Hits::default(),
            hover: None,
            down: None,
            info: String::new(),
            delayed: false,
            ime: false,
            last_ime: None,
            tray_ready: false,
            tray_rebuilt,
            canvas: None,
            events,
            notifier,
            serial: 0,
            live: None,
            finishing: false,
            has_key: false,
        })
    }
    pub fn initialize(&mut self) {
        self.tray_ready = tray(self.main, self.icon, NIM_ADD, &self.tip(), "");
        self.has_key = bind(self.main, self.settings.shortcut);
        if !self.has_key {
            self.info = text::message(self.lang(), Problem::Hotkey).to_owned();
        }
        if !self.settings.start_hidden || !self.has_key || !self.tray_ready {
            self.settings_window()
        }
    }
    pub fn lang(&self) -> Language {
        text::effective(self.settings.language)
    }
    pub fn t(&self, s: &'static str) -> &'static str {
        text::tr(self.lang(), s)
    }
    fn tip(&self) -> String {
        format!("Codex Shot   ·   {}", KEYS[self.settings.shortcut as usize])
    }
    fn notify(&mut self, s: &str) {
        self.info = s.to_owned();
        if !tray(self.main, self.icon, NIM_MODIFY, &self.tip(), s) && self.ed.is_none() {
            self.settings_window();
        }
    }
    pub fn error(&mut self, e: Problem) {
        let s = text::message(self.lang(), e);
        if let Some(ed) = &mut self.ed {
            // Only the worker that set busy may clear it. A project lookup
            // can fail independently while OCR is still running.
            ed.info = s.into();
            self.arrange(false);
        } else {
            self.info = s.into();
            refresh(self.main);
            if unsafe { IsWindowVisible(self.main) } == 0 {
                self.notify(s)
            }
        }
    }
    pub fn settings_window(&mut self) {
        if self.live.is_some() || self.finishing {
            return;
        }
        if self.ed.is_some() {
            show(self.overlay);
            return;
        }
        self.hover = None;
        self.down = None;
        self.hits = Hits::default();
        self.dpi = center(self.main, cursor());
        show(self.main);
        refresh(self.main)
    }
    pub fn hide_settings(&mut self) {
        if self.tray_ready {
            hide(self.main)
        } else {
            self.quit()
        }
    }
    pub fn quit(&mut self) {
        if self.ed.as_ref().is_some_and(|e| e.busy) || self.finishing {
            return;
        }
        if self.live.is_some() {
            self.stop_live();
            return;
        }
        unsafe {
            PostQuitMessage(0);
        }
    }
    pub fn save_settings(&mut self) -> Result<()> {
        self.settings.save(&self.folder.join("settings.json"))
    }
    pub fn home(&mut self, a: A) -> Result<()> {
        let lang = self.lang();
        let t = |s| text::tr(lang, s);
        let p = cursor();
        let cfg = &self.settings;
        self.info.clear();
        match a {
            A::Capture => {
                self.request_capture();
                return Ok(());
            }
            A::Quit => {
                self.quit();
                return Ok(());
            }
            A::Scan => self.clients = Clients::discover(cfg, &platform::windows()),
            A::Hotkey => {
                let prior = cfg.shortcut;
                if let Some(n) = menu(self.main, p, &KEYS, Some(prior as usize)) {
                    if self.has_key {
                        unsafe {
                            UnregisterHotKey(self.main, HOTKEY);
                        }
                    }
                    if !bind(self.main, n as u8) {
                        self.has_key = bind(self.main, prior);
                        return Err(Problem::Hotkey);
                    }
                    self.has_key = true;
                    self.settings.shortcut = n as u8;
                }
            }
            A::Language => {
                let names = text::LANGUAGES.map(|l| text::lang_name(l, self.lang()));
                if let Some(n) = menu(
                    self.main,
                    p,
                    &names,
                    text::LANGUAGES.iter().position(|l| *l == cfg.language),
                ) {
                    self.settings.language = text::LANGUAGES[n];
                }
            }
            A::Delay => {
                if let Some(n) = menu(
                    self.main,
                    p,
                    &[t("None"), "3 s", "5 s", "10 s"],
                    paint::DELAYS.iter().position(|v| *v == cfg.delay),
                ) {
                    self.settings.delay = paint::DELAYS[n];
                }
            }
            A::SourceDefault => self.settings.include_source = !cfg.include_source,
            A::Archive => self.settings.archive = !cfg.archive,
            A::Hidden => self.settings.start_hidden = !cfg.start_hidden,
            A::Default(tool) => self.settings.tool = tool,
            A::Locate(tool) => {
                if let Some(path) = platform::file_dialog(self.main, "exe", "", false) {
                    let Some(base) = path.file_name() else {
                        return Err(Problem::Invalid);
                    };
                    if !base.eq_ignore_ascii_case(if tool == Tool::Codex {
                        "codex.exe"
                    } else {
                        "Antigravity.exe"
                    }) {
                        return Err(Problem::NoClient);
                    }
                    let selected = if tool == Tool::Codex {
                        &mut self.settings.codex_exe
                    } else {
                        &mut self.settings.antigravity_exe
                    };
                    *selected = path.to_string_lossy().into_owned();
                    self.clients = Clients::discover(&self.settings, &platform::windows());
                }
            }
            A::Folder => {
                let folder = self.local_folder()?;
                if !platform::execute(&folder.to_string_lossy()) {
                    return Err(Problem::Io);
                }
            }
            _ => return Ok(()),
        }
        tray(self.main, self.icon, NIM_MODIFY, &self.tip(), "");
        self.hover = None;
        refresh(self.main);
        self.save_settings()
    }
    fn local_folder(&self) -> Result<PathBuf> {
        let p = self.folder.join("Captures");
        fs::create_dir_all(&p).map_err(|_| Problem::Io)?;
        Ok(p)
    }
    fn archive(&self, png: &[u8]) -> Result<()> {
        use std::io::Write;
        if self.settings.archive {
            let path = self.local_folder()?.join(format!("{}.png", stamp()));
            let mut f = fs::File::create_new(path).map_err(|_| Problem::Io)?;
            f.write_all(png).map_err(|_| Problem::Io)?;
        }
        Ok(())
    }
    pub fn request_capture(&mut self) {
        if self.live.is_some() {
            self.stop_live();
            return;
        }
        if self.ed.is_some() || self.finishing {
            return;
        }
        unsafe {
            KillTimer(self.main, SHOT);
        }
        if self.delayed {
            self.delayed = false;
            return;
        }
        hide_before_capture(self.main);
        let delay = (self.settings.delay as u32 * 1000).max(140);
        self.delayed = unsafe { SetTimer(self.main, SHOT, delay, None) } != 0;
        if !self.delayed {
            self.error(Problem::Capture)
        }
    }
    pub fn capture(&mut self) -> Result<()> {
        unsafe {
            KillTimer(self.main, SHOT);
        }
        if !self.delayed || self.ed.is_some() {
            return Ok(());
        }
        self.delayed = false;
        let screen = platform::desktop();
        let windows = platform::windows();
        let bounds = platform::sources(&windows, screen);
        let src = Surface::screen(screen)?;
        self.clients = Clients::discover(&self.settings, &windows);
        self.begin(Editor::new(
            screen,
            src,
            bounds,
            &self.settings,
            &self.clients,
        ))?;
        Ok(())
    }
    pub fn begin(&mut self, mut e: Editor) -> Result<()> {
        self.serial += 1;
        e.epoch = self.serial;
        self.info.clear();
        self.hover = None;
        self.down = None;
        self.ime = false;
        self.last_ime = None;
        self.controls.reset();
        self.hits = Hits::default();
        self.canvas = Some(Surface::new(e.screen.w, e.screen.h)?);
        let bounds = e.screen;
        self.ed = Some(e);
        self.monitor_at(cursor());
        set_pos(self.overlay, bounds, true);
        show(self.overlay);
        unsafe {
            SetFocus(self.overlay);
        }
        refresh(self.overlay);
        Ok(())
    }
    pub fn monitor_at(&mut self, p: Point) {
        if let Some(e) = &mut self.ed {
            let work = monitor(p);
            e.work = work
                .translate(-e.screen.x, -e.screen.y)
                .clip(e.original.bounds());
            // Room for the composer and a searchable menu on either side.
            e.scale = layout_scale(e.work, monitor_dpi(p), 742, 496);
        }
    }
    pub fn arrange(&mut self, focus: bool) {
        if let Some(e) = &self.ed {
            self.controls.arrange(e, focus);
            refresh(self.overlay)
        }
    }
    pub fn dismiss(&mut self) {
        self.serial += 1;
        hide(self.overlay);
        self.ed = None;
        self.canvas = None;
        self.controls.reset();
        self.hover = None;
        self.down = None;
        self.hits = Hits::default();
        self.ime = false;
        self.last_ime = None;
        if !self.tray_ready {
            self.settings_window()
        }
    }
    pub fn tray_menu(&mut self) {
        let busy = self.live.is_some();
        let names = if busy {
            vec![self.t("Stop")]
        } else {
            vec![
                self.t("Capture a region"),
                self.t("Settings"),
                self.t("Quit"),
            ]
        };
        match menu(self.main, cursor(), &names, None) {
            Some(0) => self.request_capture(),
            Some(1) => self.settings_window(),
            Some(2) => self.quit(),
            _ => {}
        }
    }
    fn worker(&self, task: impl FnOnce() -> Output + Send + 'static) {
        let tx = self.notifier.clone();
        let id = self.serial;
        let main = self.main as usize;
        thread::spawn(move || {
            let result = task();
            if tx.send((id, result)).is_ok() {
                send_message(main as HWND, EVENT)
            }
        });
    }
    pub fn load_projects(&mut self) {
        let Some(e) = &mut self.ed else { return };
        let tool = e.target.tool;
        if !e.can_use(tool) || e.loading.is_some() {
            return;
        }
        let clients = self.clients.clone();
        e.loading = Some(Menu::Project);
        self.worker(move || Output::Projects(clients.projects(tool)));
    }
    fn load_chats(&mut self) {
        let Some(e) = &mut self.ed else { return };
        if !e.can_use(e.target.tool) || e.loading.is_some() {
            return;
        }
        let tool = e.target.tool;
        let p = e.target.project.clone();
        e.loading = Some(Menu::Chat);
        let clients = self.clients.clone();
        self.worker(move || Output::Chats(clients.chats(tool, &p)));
    }
    fn item_ready(&mut self, out: Output) -> Result<()> {
        if let Output::Media(done) = out {
            self.live = None;
            self.finishing = false;
            match done? {
                Media::Gif => self.notify(self.t("Saved")),
                Media::Long(r) => {
                    let png = r.png()?;
                    self.archive(&png)?;
                    clipboard::copy_image(self.main, &r, r.bounds(), &png)?;
                    self.notify(self.t("Copied"));
                }
            }
            return Ok(());
        }
        let Some(e) = &mut self.ed else { return Ok(()) };
        match out {
            Output::Projects(all) => {
                e.loading = None;
                e.projects = all?;
                let last = self.settings.last_project(e.target.tool);
                if let Some(p) = e.projects.iter().find(|p| p.id == last) {
                    e.target.change_project(p.clone())
                }
                if e.picker.as_ref().is_some_and(|p| p.kind == Menu::Project) {
                    e.menu(Menu::Project)
                }
                self.arrange(false)
            }
            Output::Chats(all) => {
                e.loading = None;
                e.chats = all?;
                if !e.busy && e.picker.is_none() {
                    e.menu(Menu::Chat);
                    clear(self.controls.search);
                    self.arrange(true)
                } else {
                    refresh(self.overlay);
                }
            }
            Output::Text(text) => {
                e.busy = false;
                clipboard::copy_text(self.overlay, &text?)?;
                e.info = text::tr(e.lang, "Copied text").to_owned();
                self.arrange(true);
            }
            Output::Delivery(delivery, target) => {
                e.busy = false;
                match delivery {
                    Ok(()) | Err(Problem::Wake) => {
                        self.settings.remember(&target);
                        let persisted = self.save_settings();
                        self.dismiss();
                        let notice = if delivery == Err(Problem::Wake) {
                            text::message(self.lang(), Problem::Wake)
                        } else {
                            self.t(if target.tool == Tool::Codex {
                                "Queued in Codex"
                            } else {
                                "Sent to Antigravity"
                            })
                        };
                        self.notify(notice);
                        if persisted.is_err() {
                            alert(self.main, self.lang(), Problem::Io)
                        }
                    }
                    Err(problem) => {
                        if matches!(problem, Problem::Staged | Problem::Unknown) {
                            self.dismiss();
                            alert(self.main, self.lang(), problem);
                        } else {
                            show(self.overlay);
                            self.arrange(true);
                            return Err(problem);
                        }
                    }
                }
            }
            Output::Media(_) => unreachable!(),
        }
        Ok(())
    }
    pub fn receive(&mut self) {
        while let Ok((serial, output)) = self.events.try_recv() {
            if serial == self.serial
                && let Err(problem) = self.item_ready(output)
            {
                self.error(problem)
            }
        }
    }
    pub(super) fn compose(&self) -> Result<Submission> {
        let text = edit_text(self.controls.input);
        let Some(e) = self.ed.as_ref() else {
            return Err(Problem::Empty);
        };
        if !e.can_use(e.target.tool) || (e.target.tool == Tool::Codex && !self.clients.registered) {
            return Err(Problem::NoClient);
        }
        if e.busy || e.loading.is_some() || e.picker.is_some() {
            return Err(Problem::Invalid);
        }
        if text.trim().is_empty() || !e.active() {
            return Err(Problem::Invalid);
        }
        let png = e.png()?;
        let job = Submission {
            target: e.target.clone(),
            prompt: core_app::with_source(&text, e.chosen(), self.t("Source app")),
            png,
        };
        job.validate()?;
        Ok(job)
    }
    fn submit(&mut self) -> Result<()> {
        if self
            .ed
            .as_ref()
            .is_none_or(|e| e.busy || e.loading.is_some() || e.picker.is_some())
        {
            return Ok(());
        }
        let job = self.compose()?;
        self.archive(&job.png)?;
        let clients = self.clients.clone();
        let owner = self.main as usize;
        self.ed.as_mut().unwrap().busy = true;
        self.arrange(false);
        if job.target.tool == Tool::Antigravity {
            hide(self.overlay)
        }
        self.worker(move || {
            let result = match job.target.tool {
                Tool::Codex => clients
                    .codex
                    .ok_or(Problem::NoClient)
                    .and_then(|c| c.enqueue(&job, &date()))
                    .and_then(|id| {
                        if platform::wake(&id) {
                            Ok(())
                        } else {
                            Err(Problem::Wake)
                        }
                    }),
                Tool::Antigravity => clients.gravity.ok_or(Problem::NoClient).and_then(|exe| {
                    gravity::send(owner as HWND, &exe, &clients.gravity_home, &job)
                }),
            };
            Output::Delivery(result, job.target)
        });
        Ok(())
    }
}

impl App {
    pub fn start_lookup(&mut self) {
        if self.ed.as_ref().is_some_and(|e| {
            e.active() && e.projects.len() == 1 && e.loading.is_none() && e.epoch == self.serial
        }) {
            if let Some(e) = &mut self.ed {
                e.epoch = 0;
            }
            self.load_projects();
        }
    }
    pub fn stop_live(&mut self) {
        if let Some(stop) = self.live.take() {
            self.finishing = true;
            let _ = stop.send(());
            self.notify(self.t("Working…"))
        }
    }
    fn start_live(&mut self, record: bool) -> Result<()> {
        if !self.has_key && !self.tray_ready {
            return Err(Problem::Hotkey);
        }
        let e = self.ed.as_ref().ok_or(Problem::Empty)?;
        let region = e.selection.translate(e.screen.x, e.screen.y);
        if region.w < 16 || region.h < 16 {
            return Err(Problem::Invalid);
        }
        let movie = if record {
            let Some(path) =
                platform::file_dialog(self.overlay, "gif", &format!("{}.gif", stamp()), true)
            else {
                return Ok(());
            };
            Some(media::Movie::start(&path, region)?)
        } else {
            None
        };
        let screen = e.screen;
        self.dismiss();
        hide(self.main);
        let (stop, rx) = mpsc::channel();
        self.live = Some(stop);
        self.info = self
            .t(if record {
                "Recording GIF. Press the capture shortcut again to stop."
            } else {
                "Scroll slowly, then press the capture shortcut to finish."
            })
            .into();
        // A balloon over the desktop would become part of the recording. Use
        // a tray tooltip and a stop command instead of drawing over the capture.
        tray(self.main, self.icon, NIM_MODIFY, &self.info, "");
        self.worker(move || Output::Media(live_capture(screen, region, movie, rx)));
        Ok(())
    }

    pub fn commit_label(&mut self) -> Result<()> {
        if let Some(e) = &mut self.ed
            && e.label_at.is_some()
        {
            let s = edit_text(self.controls.label);
            clear(self.controls.label);
            e.add_label(s)?;
            self.arrange(true);
        }
        Ok(())
    }
    pub fn action(&mut self, mut a: A) -> Result<()> {
        if self.ed.as_ref().is_none_or(|e| e.busy) {
            return Ok(());
        }
        self.commit_label()?;
        let e = self.ed.as_mut().unwrap();
        if let A::Row(k) = a {
            let Some(item) = e.picker.as_ref().and_then(|p| p.items.get(k)) else {
                return Ok(());
            };
            a = item.action;
        }
        e.info.clear();
        e.picker = None;
        self.hover = None;
        match a {
            A::Menu(kind) => {
                if matches!(kind, Menu::Chat | Menu::Project) && e.loading.is_some() {
                    return Ok(());
                }
                if matches!(kind, Menu::Chat | Menu::Project | Menu::Tool)
                    && !e.can_use(e.target.tool)
                {
                    return Err(Problem::NoClient);
                }
                clear(self.controls.search);
                if kind == Menu::Chat {
                    self.load_chats()
                } else {
                    e.menu(kind)
                }
            }
            A::Client(tool) => {
                if e.target.tool != tool {
                    self.serial += 1;
                    e.target = Target::new(tool);
                    e.projects = vec![Project::general()];
                    e.chats.clear();
                    e.epoch = 0;
                    e.loading = None;
                    self.load_projects();
                }
            }
            A::Desktop => e.select(e.original.bounds())?,
            A::Monitor => {
                let center = pt(
                    e.screen.x + e.selection.x + e.selection.w / 2,
                    e.screen.y + e.selection.y + e.selection.h / 2,
                );
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let m = unsafe {
                    MonitorFromPoint(
                        POINT {
                            x: center.x,
                            y: center.y,
                        },
                        MONITOR_DEFAULTTONEAREST,
                    )
                };
                if unsafe { GetMonitorInfoW(m, &mut mi) } == 0 {
                    return Err(Problem::Capture);
                }
                let r = mi.rcMonitor;
                e.select(rect(
                    r.left - e.screen.x,
                    r.top - e.screen.y,
                    r.right - r.left,
                    r.bottom - r.top,
                ))?;
            }
            A::Cancel => {
                self.dismiss();
                return Ok(());
            }
            A::Copy => {
                let (src, area) = self.ed.as_ref().ok_or(Problem::Empty)?.pixels()?;
                let png = src.png_region(area)?;
                self.archive(&png)?;
                clipboard::copy_image(self.overlay, src, area, &png)?;
                self.dismiss();
                self.notify(self.t("Copied"));
                return Ok(());
            }
            A::Pin => {
                let image = e.exported()?;
                if self.settings.archive {
                    self.archive(&image.png()?)?;
                }
                let (h, img) = pin(image)?;
                self.pins.push((h, img));
                self.dismiss();
                show(h);
                refresh(h);
                return Ok(());
            }
            A::Save => {
                if let Some(path) =
                    platform::file_dialog(self.overlay, "png", &format!("{}.png", stamp()), true)
                {
                    let bytes = e.png()?;
                    media::save_png(&path, &bytes)?;
                    self.dismiss();
                    self.notify(self.t("Saved"));
                    return Ok(());
                }
            }
            A::Send => return self.submit(),
            A::ReadText | A::ReadQr => {
                let img = e.exported()?;
                e.busy = true;
                self.worker(move || {
                    Output::Text(if a == A::ReadQr {
                        img.qr()
                    } else {
                        gravity::Apartment::enter().and_then(|_guard| media::ocr(&img))
                    })
                })
            }
            A::Record | A::Scroll => {
                self.arrange(false);
                let label = self.t(if a == A::Record {
                    "Recording GIF. Press the capture shortcut again to stop."
                } else {
                    "Scroll slowly, then press the capture shortcut to finish."
                });
                let title = self.t(if a == A::Record {
                    "Record GIF"
                } else {
                    "Scrolling capture"
                });
                let prompt = format!("{label}\n\n{}", KEYS[self.settings.shortcut as usize]);
                if unsafe {
                    MessageBoxW(
                        self.overlay,
                        wide(&prompt).as_ptr(),
                        wide(title).as_ptr(),
                        MB_OKCANCEL | MB_ICONINFORMATION,
                    )
                } == IDOK
                {
                    self.start_live(a == A::Record)?
                }
            }
            _ => e.choose(a)?,
        }
        self.arrange(true);
        Ok(())
    }
    pub fn cancel(&mut self) {
        if let Some(e) = &mut self.ed {
            if e.busy {
                return;
            }
            if e.label_at.take().is_some() {
                clear(self.controls.label)
            } else if e.picker.take().is_none() {
                self.dismiss();
                return;
            }
            self.arrange(true);
        }
    }
    pub fn cleanup(&mut self) {
        if let Some(s) = self.live.take() {
            let _ = s.send(());
        }
        unsafe {
            UnregisterHotKey(self.main, HOTKEY);
        }
        tray(self.main, self.icon, NIM_DELETE, "", "");
        for (p, _) in self.pins.drain(..) {
            unsafe {
                DestroyWindow(p);
            }
        }
        unsafe {
            DestroyWindow(self.overlay);
            DestroyWindow(self.main);
            DestroyIcon(self.icon);
        }
    }
}

fn live_capture(
    screen: Rect,
    region: Rect,
    mut movie: Option<media::Movie>,
    stop: Receiver<()>,
) -> Result<Media> {
    let mut scroll = if movie.is_none() {
        Some(core_app::capture::Scroll::new()?)
    } else {
        None
    };
    let mut wait = Duration::from_millis(350);
    let started = Instant::now();
    let mut total = 0usize;
    while matches!(
        stop.recv_timeout(wait),
        Err(mpsc::RecvTimeoutError::Timeout)
    ) {
        if screen != platform::desktop() {
            return Err(Problem::Capture);
        }
        let frame = Surface::screen(region)?;
        if let Some(rec) = &mut movie {
            rec.append(&frame)?;
            wait = Duration::from_millis(105);
        } else if let Some(stitch) = &mut scroll {
            stitch.add(&frame)?;
            wait = Duration::from_millis(370);
        }
        total += 1;
        if started.elapsed() > Duration::from_secs(300) {
            break;
        }
    }
    if total == 0 {
        return Err(Problem::Empty);
    }
    if let Some(rec) = movie {
        rec.finish()?;
        Ok(Media::Gif)
    } else {
        Ok(Media::Long(scroll.ok_or(Problem::Empty)?.finish()?))
    }
}
