// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use core_app::capture::source_at;
use gdi::{COLORS, Mark, Pen};
use text::tr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    Source,
    Tool,
    Project,
    Chat,
    More,
    Color,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Capture,
    Quit,
    Scan,
    Hotkey,
    Language,
    Delay,
    Folder,
    Archive,
    SourceDefault,
    Hidden,
    Locate(Tool),
    Default(Tool),
    Pen(Pen),
    Color(usize),
    Width,
    Undo,
    Redo,
    Save,
    Copy,
    Pin,
    Cancel,
    Menu(Menu),
    Row(usize),
    Send,
    Desktop,
    Monitor,
    Scroll,
    Record,
    ReadText,
    ReadQr,
    Client(Tool),
    Source(usize),
    Project(usize),
    Chat(usize),
    Collapse,
}

pub struct Item {
    pub title: String,
    pub sub: String,
    pub action: Action,
    pub selected: bool,
}
impl Item {
    fn new(title: &str, sub: &str, action: Action, selected: bool) -> Self {
        Self {
            title: title.into(),
            sub: sub.into(),
            action,
            selected,
        }
    }
    fn matches(&self, query: &str) -> bool {
        query.split_whitespace().all(|s| {
            let s = s.to_lowercase();
            self.title.to_lowercase().contains(&s) || self.sub.to_lowercase().contains(&s)
        })
    }
}
pub struct Picker {
    pub kind: Menu,
    pub items: Vec<Item>,
    pub visible: Vec<usize>,
    pub cursor: usize,
    pub offset: usize,
    pub rows: usize,
    pub query: String,
}
impl Picker {
    pub fn has_search(&self) -> bool {
        matches!(self.kind, Menu::Chat | Menu::Project | Menu::Source)
    }
    fn height(&self, dpi: i32, rows: usize) -> i32 {
        let padding = if self.has_search() { 60 } else { 17 };
        scale(dpi, rows as i32 * 43 + padding)
    }
    pub fn filter(&mut self, q: String) {
        self.visible = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.matches(&q))
            .map(|(n, _)| n)
            .collect();
        self.cursor = 0;
        self.offset = 0;
        if q.is_empty()
            && let Some(i) = self.items.iter().position(|i| i.selected)
        {
            self.move_by(i as i32)
        }
        self.query = q;
    }
    pub fn move_by(&mut self, n: i32) {
        self.cursor =
            (self.cursor as i32 + n).clamp(0, self.visible.len().saturating_sub(1) as i32) as usize;
        self.offset = self
            .offset
            .min(self.cursor)
            .max((self.cursor + 1).saturating_sub(self.rows));
    }
    pub fn choice(&self) -> Option<Action> {
        self.visible.get(self.cursor).map(|i| self.items[*i].action)
    }
}
pub type Sources = Vec<(Rect, Source)>;

pub enum Drag {
    Fresh(Point),
    Move(Point, Rect),
    Resize(Point),
    Draw(Mark),
}
pub struct Editor {
    pub screen: Rect,
    pub work: Rect,
    pub scale: i32,
    pub original: Raster,
    pub dim: Raster,
    pub selection: Rect,
    pub preview: Option<Raster>,
    pub sources: Sources,
    pub apps: Vec<Source>,
    pub source: usize, // 0 automatic, 1 off, then explicit application
    pub auto: Option<Source>,
    pub target: Target,
    pub projects: Vec<Project>,
    pub chats: Vec<Chat>,
    pub available: [bool; 2],
    pub loading: Option<Menu>,
    pub picker: Option<Picker>,
    pub drag: Option<Drag>,
    pub marks: Vec<Mark>,
    pub redo: Vec<Mark>,
    pub pen: Pen,
    pub color: usize,
    pub width: i32,
    pub info: String,
    pub collapsed: bool,
    pub label_at: Option<Point>,
    pub busy: bool,
    pub has_text: bool,
    pub prompt_lines: i32,
    pub epoch: u64,
    pub lang: Language,
    pub hover: Option<Rect>,
}

pub fn scale(dpi: i32, units: i32) -> i32 {
    (dpi * units + 48) / 96
}
impl Editor {
    pub fn new(
        screen: Rect,
        capture: Raster,
        sources: Sources,
        cfg: &Settings,
        clients: &platform::Clients,
    ) -> Self {
        let mut dim = capture.clone();
        dim.dim();
        let mut apps = Vec::new();
        for (_, app) in &sources {
            if !app.name.is_empty() && !apps.contains(app) {
                apps.push(app.clone())
            }
        }
        let tool = clients.preferred(cfg.tool);
        Self {
            screen,
            work: capture.bounds(),
            scale: 96,
            original: capture,
            dim,
            selection: Rect::default(),
            preview: None,
            sources,
            apps,
            source: usize::from(!cfg.include_source),
            auto: None,
            target: Target::new(tool),
            projects: vec![Project::general()],
            chats: vec![],
            loading: None,
            available: [
                clients.usable(Tool::Codex),
                clients.usable(Tool::Antigravity),
            ],
            picker: None,
            drag: None,
            marks: vec![],
            redo: vec![],
            pen: Pen::Move,
            color: 0,
            width: 3,
            info: String::new(),
            collapsed: !clients.usable(tool),
            label_at: None,
            busy: false,
            has_text: false,
            prompt_lines: 2,
            epoch: 0,
            lang: text::effective(cfg.language),
            hover: None,
        }
    }
    pub fn active(&self) -> bool {
        self.selection.area() > 0 && self.drag.is_none()
    }
    pub fn chosen(&self) -> Option<&Source> {
        match self.source {
            0 => self.auto.as_ref(),
            1 => None,
            k => self.apps.get(k - 2),
        }
    }
    pub fn can_use(&self, t: Tool) -> bool {
        self.available[usize::from(t == Tool::Antigravity)]
    }
    pub fn can_send(&self) -> bool {
        self.can_use(self.target.tool)
            && self.loading.is_none()
            && !self.busy
            && self.has_text
            && self.active()
            && self.picker.is_none()
    }
    pub fn window_at(&self, p: Point) -> Option<Rect> {
        self.sources
            .iter()
            .find(|(r, _)| r.contains(p))
            .map(|(r, _)| r.clip(self.original.bounds()))
    }
    pub fn extra_height(&self) -> i32 {
        if self.collapsed || self.prompt_lines <= 2 {
            return 0;
        }
        // Keep the toolbar on the same side of the capture while typing.
        // A tight space falls back to native scrolling instead of moving it.
        let d = |n| scale(self.scale, n);
        let below = self.work.bottom() - self.selection.bottom() - d(7);
        let above = self.selection.y - self.work.y - d(7);
        let room = if below >= d(190) {
            below
        } else if above >= d(190) {
            above
        } else {
            self.work.h
        };
        let lines = self.prompt_lines.min(4) - 2;
        (1..=lines)
            .rev()
            .map(|n| n * 23)
            .find(|&extra| d(190 + extra) + d(7) <= room)
            .unwrap_or(0)
    }
    pub fn card(&self) -> Rect {
        let w = scale(self.scale, 742);
        let h = scale(
            self.scale,
            if self.collapsed {
                54
            } else {
                190 + self.extra_height()
            },
        );
        let gap = scale(self.scale, 7);
        let margin = gap
            .min((self.work.w - w) / 2)
            .min((self.work.h - h) / 2)
            .max(0);
        let safe = rect(
            self.work.x + margin,
            self.work.y + margin,
            self.work.w - 2 * margin,
            self.work.h - 2 * margin,
        );
        self.selection.dock(self.work, w, h, gap).fit(safe)
    }
    pub fn row(&self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        let c = self.card();
        let s = |n| scale(self.scale, n);
        // Round shared edges once so adjacent buttons never share a pixel.
        rect(c.x + s(x), c.y + s(y), s(x + w) - s(x), s(y + h) - s(y))
    }
    pub fn prompt(&self) -> Rect {
        self.row(18, 92, 706, 46 + self.extra_height())
    }
    pub fn label_box(&self) -> Option<Rect> {
        let p = self.label_at?;
        Some(
            rect(
                self.selection.x + p.x,
                self.selection.y + p.y,
                scale(self.scale, 290),
                scale(self.scale, 59),
            )
            .fit(self.work),
        )
    }
    pub fn picker_box(&self) -> Option<Rect> {
        let menu = self.picker.as_ref()?;
        let s = |n| scale(self.scale, n);
        let h = menu.height(self.scale, menu.visible.len().clamp(1, menu.rows));
        let c = self.card();
        let x = match menu.kind {
            Menu::Source | Menu::Tool | Menu::Color => c.x,
            Menu::More | Menu::Chat => c.right() - s(410),
            _ => c.x + s(134),
        };
        // Keep the anchor and search field still while filtering the list.
        let top = if c.bottom() + s(11) + menu.height(self.scale, menu.rows) <= self.work.bottom() {
            c.bottom() + s(5)
        } else {
            c.y - h - s(5)
        };
        Some(rect(x, top, s(410), h).fit(self.work))
    }
    pub fn search_box(&self) -> Option<Rect> {
        if !self.picker.as_ref()?.has_search() {
            return None;
        }
        let b = self.picker_box()?;
        let s = |n| scale(self.scale, n);
        let y = if b.y < self.card().y {
            b.bottom() - s(40)
        } else {
            b.y + s(13)
        };
        Some(rect(b.x + s(15), y, b.w - s(30), s(27)))
    }
    pub fn is_changing(&self) -> bool {
        matches!(
            self.drag,
            Some(Drag::Move(..) | Drag::Fresh(_) | Drag::Resize(_))
        )
    }
    pub fn refresh(&mut self) -> Result<()> {
        self.auto = source_at(self.selection, &self.sources);
        self.preview = None;
        if !self.marks.is_empty() {
            self.preview = Some(gdi::annotated(&self.original, self.selection, &self.marks)?);
        }
        Ok(())
    }
    pub fn pixels(&self) -> Result<(&Raster, Rect)> {
        if let Some(p) = &self.preview {
            return Ok((p, p.bounds()));
        }
        if !self.marks.is_empty() {
            return Err(Problem::Capture);
        }
        Ok((&self.original, self.selection))
    }
    pub fn png(&self) -> Result<Vec<u8>> {
        let (image, area) = self.pixels()?;
        image.png_region(area)
    }
    pub fn exported(&self) -> Result<Raster> {
        let (image, area) = self.pixels()?;
        image.crop(area)
    }
    pub fn select(&mut self, r: Rect) -> Result<()> {
        self.selection = r.clip(self.original.bounds());
        self.drag = None;
        self.hover = None;
        self.marks.clear();
        self.redo.clear();
        self.label_at = None;
        self.info.clear();
        self.picker = None;
        self.refresh()
    }
    pub fn commit(&mut self, mark: Mark) -> Result<()> {
        if self.marks.len() >= 512 {
            return Err(Problem::TooLong);
        }
        self.marks.push(mark);
        self.redo.clear();
        self.refresh()
    }
    pub fn add_label(&mut self, label: String) -> Result<()> {
        if let Some(p) = self.label_at.take()
            && !label.trim().is_empty()
        {
            let mut mark = Mark::new(Pen::Text, p, COLORS[self.color], self.width);
            mark.label = label;
            self.commit(mark)?;
        }
        Ok(())
    }
    pub fn down(&mut self, p: Point) -> Result<()> {
        self.info.clear();
        let r = self.selection;
        let delta = scale(self.scale, 6);
        if self.pen == Pen::Move && r.area() > 0 {
            for x in [r.x, r.right()] {
                for y in [r.y, r.bottom()] {
                    if (p.x - x).abs() <= delta && (p.y - y).abs() <= delta {
                        self.drag = Some(Drag::Resize(pt(
                            if x == r.x { r.right() } else { r.x },
                            if y == r.y { r.bottom() } else { r.y },
                        )));
                        return Ok(());
                    }
                }
            }
        }
        if !r.contains(p) {
            self.drag = Some(Drag::Fresh(p));
            self.hover = None;
            return Ok(());
        }
        let local = pt(p.x - r.x, p.y - r.y);
        match self.pen {
            Pen::Move => self.drag = Some(Drag::Move(p, r)),
            Pen::Text => self.label_at = Some(local),
            _ => {
                let mut mark = Mark::new(self.pen, local, COLORS[self.color], self.width);
                if self.pen == Pen::Number {
                    mark.label = (1 + self.marks.iter().filter(|m| m.kind == Pen::Number).count())
                        .to_string();
                    self.commit(mark)?;
                } else {
                    self.drag = Some(Drag::Draw(mark))
                }
            }
        }
        Ok(())
    }
    pub fn moving(&mut self, p: Point) {
        let bounds = self.original.bounds();
        match &mut self.drag {
            Some(Drag::Fresh(a) | Drag::Resize(a)) => {
                self.selection = Rect::from_points(*a, p).clip(bounds)
            }
            Some(Drag::Move(start, r)) => {
                self.selection = r.translate(p.x - start.x, p.y - start.y).fit(bounds)
            }
            Some(Drag::Draw(mark)) => {
                let r = self.selection;
                mark.extend(pt(
                    (p.x - r.x).clamp(0, r.w - 1),
                    (p.y - r.y).clamp(0, r.h - 1),
                ));
            }
            None => {
                if self.selection.area() == 0 {
                    self.hover = self.window_at(p)
                }
            }
        }
    }
    pub fn up(&mut self, p: Point) -> Result<()> {
        self.moving(p);
        match self.drag.take() {
            Some(Drag::Fresh(start)) => {
                let mut r = self.selection;
                if r.w < 3 || r.h < 3 {
                    r = self.window_at(start).unwrap_or_default()
                }
                self.select(r)?
            }
            Some(Drag::Resize(_)) if self.selection.w < 3 || self.selection.h < 3 => {
                self.select(Rect::default())?
            }
            Some(Drag::Draw(mark)) => self.commit(mark)?,
            Some(_) => self.refresh()?,
            None => {}
        }
        Ok(())
    }

    pub fn menu(&mut self, kind: Menu) {
        use Action::*;
        let t = |s| tr(self.lang, s);
        let mut items = Vec::new();
        match kind {
            self::Menu::Tool => {
                for a in [Tool::Codex, Tool::Antigravity] {
                    if self.can_use(a) {
                        items.push(Item::new(a.name(), "", Client(a), self.target.tool == a))
                    }
                }
            }
            self::Menu::Source => {
                items.push(Item::new(
                    t("Automatic"),
                    self.auto.as_ref().map_or(t("Unknown"), |s| s.name.as_str()),
                    Source(0),
                    self.source == 0,
                ));
                items.push(Item::new(t("Hide source"), "", Source(1), self.source == 1));
                for (i, app) in self.apps.iter().enumerate() {
                    items.push(Item::new(
                        &app.name,
                        &app.process,
                        Source(i + 2),
                        self.source == i + 2,
                    ))
                }
            }
            self::Menu::Project => {
                for (i, p) in self.projects.iter().enumerate() {
                    items.push(Item::new(
                        if p.is_general() {
                            t("No project")
                        } else {
                            &p.name
                        },
                        &p.roots.join("  ·  "),
                        Project(i),
                        self.target.project == *p,
                    ))
                }
            }
            self::Menu::Chat => {
                items.push(Item::new(
                    t("New chat"),
                    "",
                    Chat(0),
                    self.target.chat.is_none(),
                ));
                for (i, c) in self.chats.iter().enumerate() {
                    items.push(Item::new(
                        &c.name,
                        &c.id[..c.id.len().min(8)],
                        Chat(i + 1),
                        self.target
                            .chat
                            .as_ref()
                            .is_some_and(|chat| chat.id == c.id),
                    ))
                }
            }
            self::Menu::Color => {
                for (i, c) in COLORS.iter().enumerate() {
                    items.push(Item::new(
                        &format!("#{c:06X}"),
                        "",
                        Color(i),
                        i == self.color,
                    ))
                }
            }
            self::Menu::More => {
                for (name, action) in [
                    ("This monitor", Monitor),
                    ("Full screen", Desktop),
                    ("Read text locally", ReadText),
                    ("Read QR code", ReadQr),
                    ("Scrolling capture", Scroll),
                    ("Record GIF", Record),
                ] {
                    items.push(Item::new(t(name), "", action, false))
                }
            }
        }
        let mut picker = Picker {
            kind,
            items,
            visible: vec![],
            cursor: 0,
            offset: 0,
            rows: 6,
            query: String::new(),
        };
        let c = self.card();
        let available =
            (c.y - self.work.y).max(self.work.bottom() - c.bottom()) - scale(self.scale, 11);
        picker.rows = (1..=picker.items.len().clamp(1, 6))
            .rev()
            .find(|&n| picker.height(self.scale, n) <= available)
            .unwrap_or(1);
        picker.filter(String::new());
        self.picker = Some(picker);
    }
    pub fn choose(&mut self, a: Action) -> Result<()> {
        self.picker = None;
        self.info.clear();
        match a {
            Action::Pen(p) => self.pen = p,
            Action::Color(k) => self.color = k,
            Action::Width => {
                self.width = match self.width {
                    3 => 5,
                    5 => 8,
                    8 => 1,
                    _ => 3,
                }
            }
            Action::Undo => {
                if let Some(m) = self.marks.pop() {
                    self.redo.push(m);
                    self.refresh()?
                }
            }
            Action::Redo => {
                if let Some(m) = self.redo.pop() {
                    self.marks.push(m);
                    self.refresh()?
                }
            }
            Action::Source(i) => self.source = i,
            Action::Project(i) => {
                let p = self.projects.get(i).ok_or(Problem::ProjectChanged)?.clone();
                self.target.change_project(p);
                self.chats.clear();
            }
            Action::Chat(n) => {
                self.target.chat = if n == 0 {
                    None
                } else {
                    Some(self.chats.get(n - 1).ok_or(Problem::ChatChanged)?.clone())
                };
            }
            Action::Collapse => self.collapsed = !self.collapsed,
            _ => return Err(Problem::Invalid),
        }
        Ok(())
    }
}
