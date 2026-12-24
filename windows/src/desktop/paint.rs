// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use editor::{Action as A, Editor, Menu, scale};
use gdi::*;
use text::{lang_name, tr};

pub const WIDTH: i32 = 704;
pub const HEIGHT: i32 = 574;
pub const KEYS: [&str; 4] = [
    "Ctrl + Alt + 1",
    "Ctrl + Shift + 1",
    "Alt + Shift + S",
    "Ctrl + Alt + A",
];
pub const DELAYS: [u8; 4] = [0, 3, 5, 10];

#[derive(Default)]
pub struct Hits(Vec<(Rect, A)>);
impl Hits {
    pub fn at(&self, p: Point) -> Option<A> {
        self.0
            .iter()
            .rev()
            .find_map(|(r, a)| r.contains(p).then_some(*a))
    }
    fn add(&mut self, r: Rect, a: A) {
        self.0.push((r, a))
    }
}

struct Paint<'a> {
    s: &'a Surface,
    dpi: i32,
    hover: Option<A>,
    hits: Hits,
}

impl Paint<'_> {
    fn button(&mut self, r: Rect, a: A, text: &str, selected: bool) {
        let hover = self.hover == Some(a);
        let (color, bg, edge) = match (selected, hover) {
            (true, true) => (PAPER, 0x08665d, 0x08665d),
            (true, false) => (PAPER, MINT, MINT),
            (false, true) => (MINT, TINT, 0xb7e4dc),
            _ => (INK, LIGHT, LINE),
        };
        self.s.rounded(r, scale(self.dpi, 9), bg, edge);
        self.s.text(
            rect(r.x + 4, r.y, r.w - 8, r.h),
            text,
            scale(self.dpi, 14),
            600,
            color,
            DT_CENTER,
        );
        self.hits.add(r, a);
    }
    fn choice(&mut self, r: Rect, a: A, label: &str, active: bool) {
        let hot = self.hover == Some(a) || active;
        let s = |n| scale(self.dpi, n);
        self.s.rounded(
            r,
            s(8),
            if hot { TINT } else { LIGHT },
            if hot { 0xc9ebe6 } else { LIGHT },
        );
        self.s.text(
            rect(r.x + s(10), r.y, r.w - s(37), r.h),
            label,
            s(14),
            550,
            if hot { MINT } else { INK },
            DT_LEFT,
        );
        let (x, y) = (r.right() - s(15), r.y + r.h / 2);
        self.s.path(
            &[pt(x - s(4), y - 1), pt(x, y + s(3)), pt(x + s(4), y - 1)],
            s(1).max(1),
            MUTED,
        );
        self.hits.add(r, a);
    }
    fn toggle(&mut self, r: Rect, a: A, text: &str, on: bool) {
        let s = |n| scale(self.dpi, n);
        let x = r.x;
        let y = r.y + (r.h - s(20)) / 2;
        let bg = if on { MINT } else { 0xc5d1dc };
        self.s.rounded(rect(x, y, s(35), s(20)), s(10), bg, bg);
        self.s.rounded(
            rect(x + s(if on { 18 } else { 3 }), y + s(3), s(14), s(14)),
            s(7),
            PAPER,
            PAPER,
        );
        self.s.text(
            rect(x + s(44), r.y, r.w - s(46), r.h),
            text,
            s(14),
            500,
            if self.hover == Some(a) { MINT } else { INK },
            DT_LEFT,
        );
        self.hits.add(r, a);
    }
}

pub fn home(
    s: &Surface,
    icon: HICON,
    cfg: &Settings,
    apps: &platform::Clients,
    dpi: i32,
    hover: Option<A>,
    info: &str,
) -> Hits {
    let mut ui = Paint {
        s,
        dpi,
        hover,
        hits: Hits::default(),
    };
    let l = text::effective(cfg.language);
    let t = |k| tr(l, k);
    let d = |n| scale(dpi, n);
    let r = |x, y, w, h| rect(d(x), d(y), d(w), d(h));
    s.fill(s.bounds(), 0xf3f6f8);
    s.fill(r(0, 0, WIDTH, 101), PAPER);
    s.fill(r(0, 100, WIDTH, 1), LINE);
    s.icon(r(21, 16, 68, 68), icon);
    s.text(r(99, 17, 310, 36), "Codex Shot", d(28), 700, INK, DT_LEFT);
    s.text(
        r(100, 53, 330, 26),
        &format!("Windows   /   {}", env!("CARGO_PKG_VERSION")),
        d(14),
        400,
        MUTED,
        DT_LEFT,
    );
    ui.button(r(480, 23, 193, 36), A::Capture, t("Capture a region"), true);
    s.text(
        r(476, 61, 200, 22),
        KEYS[cfg.shortcut as usize],
        d(13),
        500,
        MUTED,
        DT_CENTER,
    );
    s.rounded(r(24, 122, 656, 183), d(16), PAPER, LINE);
    s.text(
        r(45, 134, 405, 32),
        t("Send to AI"),
        d(20),
        650,
        INK,
        DT_LEFT,
    );
    s.text(
        r(45, 163, 482, 25),
        t("Choose the default tool. You can switch on each capture."),
        d(14),
        400,
        MUTED,
        DT_LEFT,
    );
    ui.button(r(539, 140, 119, 34), A::Scan, t("Find apps"), false);
    for (i, tool) in [Tool::Codex, Tool::Antigravity].into_iter().enumerate() {
        let x = 45 + i as i32 * 312;
        let yes = apps.available(tool);
        let selected = cfg.tool == tool;
        let area = r(x, 201, 301, 83);
        let hot = hover == Some(A::Default(tool));
        s.rounded(
            area,
            d(12),
            if selected {
                0xe6f6f2
            } else if hot {
                LIGHT
            } else {
                PAPER
            },
            if selected { MINT } else { LINE },
        );
        ui.hits.add(area, A::Default(tool));
        s.rounded(
            r(x + 14, 217, 17, 17),
            d(9),
            PAPER,
            if selected { MINT } else { 0xb9c8d9 },
        );
        if selected {
            s.rounded(r(x + 18, 221, 9, 9), d(5), MINT, MINT)
        }
        s.text(
            r(x + 39, 211, 120, 28),
            tool.name(),
            d(17),
            650,
            INK,
            DT_LEFT,
        );
        let status = if yes && tool == Tool::Codex && !apps.registered {
            t("CLI only")
        } else if yes {
            t("Available")
        } else {
            t("Not detected")
        };
        s.text(
            r(x + 15, 243, 142, 27),
            status,
            d(13),
            450,
            if yes { MINT } else { MUTED },
            DT_LEFT,
        );
        ui.button(
            r(x + 165, 225, 123, 33),
            A::Locate(tool),
            t(if i == 0 { "Locate CLI" } else { "Locate app" }),
            false,
        );
    }
    s.rounded(r(24, 323, 656, 163), d(16), PAPER, LINE);
    for (i, (label, a, choice)) in [
        (
            "Shortcut",
            A::Hotkey,
            KEYS[cfg.shortcut as usize].to_string(),
        ),
        (
            "Delay",
            A::Delay,
            if cfg.delay == 0 {
                t("None").to_owned()
            } else {
                format!("{} s", cfg.delay)
            },
        ),
        (
            "Language",
            A::Language,
            lang_name(cfg.language, l).to_owned(),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 45 + i as i32 * 208;
        s.text(r(x + 2, 336, 183, 25), t(label), d(14), 550, MUTED, DT_LEFT);
        ui.choice(r(x, 366, 196, 37), a, &choice, false);
    }
    s.fill(r(45, 419, 614, 1), LINE);
    for (i, (a, label, enabled)) in [
        (A::SourceDefault, "Include source app", cfg.include_source),
        (A::Archive, "Keep local copies", cfg.archive),
        (A::Hidden, "Start in tray", cfg.start_hidden),
    ]
    .into_iter()
    .enumerate()
    {
        ui.toggle(r(45 + i as i32 * 208, 432, 201, 36), a, t(label), enabled);
    }
    s.text(r(28, 491, 647, 25), info, d(13), 500, 0x9c4428, DT_LEFT);
    s.text(
        r(28, 522, 355, 32),
        "Codex Shot   ·   GPL-3.0+",
        d(13),
        400,
        MUTED,
        DT_LEFT,
    );
    ui.button(r(420, 520, 153, 35), A::Folder, t("Local folder"), false);
    ui.button(r(583, 520, 96, 35), A::Quit, t("Quit"), false);
    ui.hits
}

fn glyph(s: &Surface, r: Rect, a: A, c: u32, z: i32) {
    let d = |v| scale(z, v);
    let orig = pt(r.x + r.w / 2 - d(12), r.y + r.h / 2 - d(12));
    let p = |x, y| pt(orig.x + d(x), orig.y + d(y));
    let line = |points: &[(i32, i32)]| {
        s.path(
            &points.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(),
            d(2).max(1),
            c,
        )
    };
    let label = |v: &str, size| s.text(r, v, d(size), 600, c, DT_CENTER);
    let b = |x, y, w, h| rect(p(x, y).x, p(x, y).y, d(w), d(h));
    match a {
        A::Pen(Pen::Move) => {
            line(&[(12, 2), (12, 22)]);
            line(&[(2, 12), (22, 12)]);
            line(&[(8, 6), (12, 2), (16, 6)]);
            line(&[(8, 18), (12, 22), (16, 18)]);
            line(&[(6, 8), (2, 12), (6, 16)]);
            line(&[(18, 8), (22, 12), (18, 16)]);
        }
        A::Pen(Pen::Box) => s.outline(b(3, 5, 19, 15), c, d(2)),
        A::Pen(Pen::Ellipse) => {
            let mut m = Mark::new(Pen::Ellipse, p(3, 3), c, d(2));
            m.extend(p(22, 22));
            s.mark(&m, pt(0, 0));
        }
        A::Pen(Pen::Arrow) => {
            line(&[(4, 20), (20, 4), (10, 4)]);
            line(&[(20, 4), (20, 14)]);
        }
        A::Pen(Pen::Pencil) | A::Pen(Pen::Highlight) => {
            line(&[(3, 21), (5, 15), (17, 3), (21, 7), (9, 19), (3, 21)]);
            line(&[(14, 6), (18, 10)]);
            if a == A::Pen(Pen::Highlight) {
                s.fill(b(3, 20, 19, 3), c)
            }
        }
        A::Pen(Pen::Number) => {
            s.rounded(b(2, 2, 21, 21), d(11), c, c);
            s.text(r, "1", d(15), 700, PAPER, DT_CENTER);
        }
        A::Pen(Pen::Text) => label("T", 21),
        A::Pen(Pen::Mosaic) => {
            for j in 0..4 {
                for i in 0..4 {
                    if (i + j) % 2 == 0 {
                        s.fill(b(i * 5 + 2, j * 5 + 2, 5, 5), c)
                    }
                }
            }
        }
        A::Undo => {
            line(&[(8, 4), (2, 10), (8, 16)]);
            line(&[(2, 10), (14, 10), (19, 12), (21, 16), (21, 20)])
        }
        A::Redo => {
            line(&[(16, 4), (22, 10), (16, 16)]);
            line(&[(22, 10), (10, 10), (5, 12), (3, 16), (3, 20)])
        }
        A::Save => {
            line(&[(3, 14), (3, 21), (21, 21), (21, 14)]);
            line(&[(12, 2), (12, 15), (6, 9)]);
            line(&[(12, 15), (18, 9)])
        }
        A::Copy => {
            s.outline(b(8, 8, 14, 14), c, d(2));
            line(&[(5, 16), (3, 16), (3, 3), (16, 3), (16, 5)])
        }
        A::Pin => {
            line(&[
                (13, 3),
                (21, 11),
                (18, 11),
                (13, 16),
                (13, 20),
                (4, 11),
                (8, 11),
                (13, 6),
                (13, 3),
            ]);
            line(&[(8, 16), (3, 21)])
        }
        A::Cancel => {
            line(&[(5, 5), (19, 19)]);
            line(&[(19, 5), (5, 19)])
        }
        A::Menu(Menu::More) => label("···", 23),
        A::Send => {
            line(&[(12, 21), (12, 3), (4, 11)]);
            line(&[(12, 3), (20, 11)])
        }
        _ => {}
    }
}

fn size_tag(e: &Editor, r: Rect) -> Rect {
    let d = |n| scale(e.scale, n);
    let (w, h, gap) = (d(134), d(28), d(8));
    let tag = |x, y| rect(x, y, w, h).fit(e.work);
    let panel = if e.active() {
        e.card()
    } else {
        Rect::default()
    };
    // Prefer the outside of the selection. Full-screen captures may need
    // an inset badge, but never let the toolbar obscure its dimensions.
    [
        tag(r.x, r.y - h - gap),
        tag(r.x - w - gap, r.y),
        tag(r.right() + gap, r.y),
        tag(r.x, r.bottom() + gap),
        tag(r.x + gap, r.y + gap),
        tag(panel.x, panel.y - h - gap),
        tag(panel.x, panel.bottom() + gap),
    ]
    .into_iter()
    .filter(|b| b.clip(panel).area() == 0)
    .min_by_key(|b| b.clip(r).area())
    .unwrap_or_else(|| tag(r.x, r.y))
}

fn source_label(e: &Editor) -> String {
    let t = |key| tr(e.lang, key);
    if let Some(source) = e.chosen() {
        format!("{}  {}", t("From"), source.name)
    } else {
        t(if e.source == 1 {
            "Source hidden"
        } else {
            "Source unknown"
        })
        .to_owned()
    }
}

pub fn overlay(s: &Surface, icon: HICON, e: &Editor, hover: Option<A>) -> Hits {
    let mut ui = Paint {
        s,
        dpi: e.scale,
        hover,
        hits: Hits::default(),
    };
    let d = |n| scale(e.scale, n);
    let t = |key| tr(e.lang, key);
    s.image(&e.dim, s.bounds());
    let r = e.hover.unwrap_or(e.selection);
    if r.area() > 0 {
        let state = unsafe { SaveDC(s.dc) };
        unsafe {
            IntersectClipRect(s.dc, r.x, r.y, r.right(), r.bottom());
        }
        if let Some(preview) = e.preview.as_ref().filter(|_| !e.is_changing()) {
            s.image(preview, r);
        } else {
            s.image(&e.original, s.bounds());
        }
        if let Some(editor::Drag::Draw(mark)) = &e.drag {
            s.mark(mark, pt(r.x, r.y))
        }
        unsafe {
            RestoreDC(s.dc, state);
        }
        s.outline(
            rect(r.x - 1, r.y - 1, r.w + 2, r.h + 2),
            0x3896ff,
            d(2).max(1),
        );
        for x in [r.x, r.right()] {
            for y in [r.y, r.bottom()] {
                s.rounded(rect(x - d(4), y - d(4), d(9), d(9)), d(5), 0x287df2, PAPER)
            }
        }
        let size = format!("{}  ×  {}", r.w, r.h);
        let tag = size_tag(e, r);
        s.rounded(tag, d(6), DARK, DARK);
        s.text(tag, &size, d(13), 600, PAPER, DT_CENTER);
    }
    if e.selection.area() == 0 && e.drag.is_none() {
        let work = e.work;
        let bar = rect(
            work.x + (work.w - d(465)) / 2,
            work.y + d(22),
            d(465),
            d(44),
        );
        s.rounded(bar, d(12), DARK, DARK);
        s.text(
            bar,
            t("Drag to select · Click a window · Esc to cancel"),
            d(15),
            550,
            PAPER,
            DT_CENTER,
        );
        return ui.hits;
    }
    if e.is_changing() || e.selection.area() == 0 {
        return ui.hits;
    }
    let c = e.card();
    let row = |x, y, w, h| e.row(x, y, w, h);
    s.panel(c, d(15), d(8));
    let mut hint = None;
    let mut x = 10;
    for (i, (a, label)) in [
        (A::Pen(Pen::Move), "Move / resize"),
        (A::Pen(Pen::Box), "Rectangle"),
        (A::Pen(Pen::Ellipse), "Ellipse"),
        (A::Pen(Pen::Arrow), "Arrow"),
        (A::Pen(Pen::Pencil), "Pen"),
        (A::Pen(Pen::Highlight), "Highlight"),
        (A::Pen(Pen::Mosaic), "Mosaic"),
        (A::Pen(Pen::Number), "Number"),
        (A::Pen(Pen::Text), "Text"),
        (A::Menu(Menu::Color), "Color"),
        (A::Width, "Width"),
        (A::Undo, "Undo"),
        (A::Redo, "Redo"),
        (A::Pin, "Pin"),
        (A::Copy, "Copy"),
        (A::Save, "Save"),
        (A::Menu(Menu::More), "More"),
        (A::Cancel, "Cancel"),
    ]
    .into_iter()
    .enumerate()
    {
        if matches!(i, 9 | 11 | 13 | 17) {
            s.fill(row(x + 3, 15, 1, 24), LINE);
            x += 9
        }
        let b = row(x, 9, 36, 36);
        let active = a == A::Pen(e.pen)
            || a == A::Menu(Menu::Color)
                && e.picker.as_ref().is_some_and(|p| p.kind == Menu::Color);
        let unavailable =
            (a == A::Undo && e.marks.is_empty()) || (a == A::Redo && e.redo.is_empty());
        if hover == Some(a) {
            hint = Some((b, label))
        }
        if active || hover == Some(a) {
            let bg = if active { MINT } else { LIGHT };
            s.rounded(b, d(9), bg, bg)
        }
        let color = if unavailable {
            0xc6d0db
        } else if active {
            PAPER
        } else if a == A::Cancel {
            0xb64643
        } else {
            INK
        };
        if i == 9 {
            s.rounded(row(x + 8, 17, 20, 20), d(10), COLORS[e.color], LINE)
        } else if i == 10 {
            s.rounded(row(x + 6, 27 - e.width / 2, 24, e.width), d(3), INK, INK)
        } else {
            glyph(s, b, a, color, e.scale)
        }
        if !unavailable {
            ui.hits.add(b, a)
        }
        x += if e.collapsed { 36 } else { 38 };
    }
    if !e.collapsed {
        let extra = e.extra_height();
        s.fill(row(14, 53, 714, 1), LINE);
        s.icon(row(13, 59, 29, 29), icon);
        s.text(row(47, 58, 103, 30), "Codex Shot", d(15), 650, INK, DT_LEFT);
        ui.choice(
            row(156, 58, 230, 30),
            A::Menu(Menu::Source),
            &source_label(e),
            false,
        );
        let help = if e.busy {
            t("Sending…")
        } else if e.loading.is_some() {
            t("Loading…")
        } else {
            t("Enter to send   ·   Shift+Enter for a new line")
        };
        s.text(row(393, 58, 302, 30), help, d(12), 400, MUTED, DT_RIGHT);
        let p = &e.target.project;
        let label = if p.is_general() {
            t("No project")
        } else {
            &p.name
        };
        let chat = e.target.chat.as_ref().map_or(t("New chat"), |v| &v.name);
        ui.choice(
            row(15, 145 + extra, 146, 34),
            A::Menu(Menu::Tool),
            if e.can_use(e.target.tool) {
                e.target.tool.name()
            } else {
                t("Not detected")
            },
            true,
        );
        ui.choice(
            row(169, 145 + extra, 212, 34),
            A::Menu(Menu::Project),
            label,
            false,
        );
        ui.choice(
            row(389, 145 + extra, 276, 34),
            A::Menu(Menu::Chat),
            chat,
            false,
        );
        let send = row(689, 142 + extra, 39, 39);
        let bg = if e.can_send() {
            if hover == Some(A::Send) {
                0x005f57
            } else {
                MINT
            }
        } else {
            0xb5c4d1
        };
        s.rounded(send, d(20), bg, bg);
        glyph(s, send, A::Send, PAPER, e.scale);
        ui.hits.add(send, A::Send);
    }
    let collapse = if e.collapsed {
        row(700, 10, 33, 34)
    } else {
        row(698, 58, 32, 30)
    };
    if e.collapsed || hover == Some(A::Collapse) {
        s.rounded(collapse, d(9), TINT, TINT);
    }
    if hover == Some(A::Collapse) {
        hint = Some((
            collapse,
            if e.collapsed {
                "Show AI panel"
            } else {
                "Hide AI panel"
            },
        ));
    }
    s.text(
        collapse,
        if e.collapsed { "+" } else { "−" },
        d(19),
        600,
        if e.collapsed || hover == Some(A::Collapse) {
            MINT
        } else {
            MUTED
        },
        DT_CENTER,
    );
    ui.hits.add(collapse, A::Collapse);
    if !e.info.is_empty() {
        let info = rect(
            c.x,
            if c.bottom() + d(48) <= e.work.bottom() {
                c.bottom() + d(5)
            } else {
                c.y - d(46)
            },
            c.w,
            d(40),
        )
        .fit(e.work);
        s.rounded(info, d(9), DARK, DARK);
        s.text(info, &e.info, d(14), 550, PAPER, DT_CENTER);
    } else if let Some((b, key)) = hint.filter(|_| e.picker.is_none()) {
        let y = if c.y - d(36) >= e.work.y {
            c.y - d(36)
        } else {
            c.bottom() + d(7)
        };
        let tooltip = rect(b.x + b.w / 2 - d(82), y, d(164), d(28)).fit(e.work);
        s.rounded(tooltip, d(6), DARK, DARK);
        s.text(tooltip, t(key), d(13), 500, PAPER, DT_CENTER);
    }
    if let (Some(menu), Some(bounds)) = (&e.picker, e.picker_box()) {
        ui.hits.0.clear();
        s.panel(bounds, d(13), d(7));
        let header = if menu.has_search() {
            let above = bounds.y < c.y;
            let divider = if above {
                bounds.bottom() - d(45)
            } else {
                bounds.y + d(45)
            };
            s.fill(rect(bounds.x + d(12), divider, bounds.w - d(24), 1), LINE);
            if above { 8 } else { 51 }
        } else {
            8
        };
        if menu.visible.len() > menu.rows {
            let track = d(43 * menu.rows as i32);
            let thumb = (track as usize * menu.rows / menu.visible.len()).max(d(15) as usize);
            let travel = track as usize - thumb;
            let offset = travel * menu.offset / (menu.visible.len() - menu.rows);
            let grip = rect(
                bounds.right() - d(7),
                bounds.y + d(header) + offset as i32,
                d(3),
                thumb as i32,
            );
            s.rounded(grip, d(2), 0x95a9b8, 0x95a9b8);
        }
        if menu.visible.is_empty() {
            s.text(
                rect(bounds.x, bounds.y + d(header), bounds.w, d(40)),
                t("No matches"),
                d(14),
                400,
                MUTED,
                DT_CENTER,
            )
        }
        for (i, &k) in menu
            .visible
            .iter()
            .enumerate()
            .skip(menu.offset)
            .take(menu.rows)
        {
            let item = &menu.items[k];
            let area = rect(
                bounds.x + d(9),
                bounds.y + d(header + (i - menu.offset) as i32 * 43),
                bounds.w - d(18),
                d(42),
            );
            let a = A::Row(k);
            if i == menu.cursor || Some(a) == hover || item.selected {
                let bg = if item.selected { TINT } else { LIGHT };
                s.rounded(area, d(7), bg, bg);
            }
            let mut x = area.x + d(12);
            if let A::Color(color) = item.action {
                s.rounded(
                    rect(x, area.y + d(11), d(20), d(20)),
                    d(11),
                    COLORS[color],
                    LINE,
                );
                x += d(32);
            }
            let w = area.right() - d(42) - x;
            if item.sub.is_empty() {
                s.text(
                    rect(x, area.y, w, area.h),
                    &item.title,
                    d(15),
                    550,
                    INK,
                    DT_LEFT,
                );
            } else {
                s.text(
                    rect(x, area.y + d(2), w, d(21)),
                    &item.title,
                    d(14),
                    600,
                    INK,
                    DT_LEFT,
                );
                s.text(
                    rect(x, area.y + d(22), w, d(17)),
                    &item.sub,
                    d(12),
                    400,
                    MUTED,
                    DT_LEFT,
                );
            }
            if item.selected {
                s.text(
                    rect(area.right() - d(30), area.y, d(25), area.h),
                    "✓",
                    d(17),
                    700,
                    MINT,
                    DT_CENTER,
                );
            }
            ui.hits.add(area, a);
        }
    }
    ui.hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_app::rpc::Client;
    use std::fs;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    fn fake() -> platform::Clients {
        platform::Clients {
            codex: Some(Client::new(
                "codex.exe".into(),
                "demo".into(),
                "docs".into(),
            )),
            gravity: Some("Antigravity.exe".into()),
            gravity_home: "demo".into(),
            registered: true,
        }
    }
    fn example(w: i32, h: i32) -> Editor {
        let base = Surface::new(w, h).unwrap();
        base.fill(base.bounds(), 0xe0e9ef);
        let pad = w / 7;
        let top = h / 9;
        let area = rect(pad, top, w - 2 * pad, h / 3);
        base.rounded(area, 20, PAPER, LINE);
        base.text(
            rect(pad + 45, top + 22, 380, 26),
            "Layout preview",
            18,
            600,
            MUTED,
            DT_LEFT,
        );
        base.fill(rect(pad + 47, top + 62, area.w - 94, 1), LINE);
        base.fill(rect(pad + area.w / 2 - 140, top + 95, 112, 112), 0x276bc4);
        let mut m = Mark::new(
            Pen::Ellipse,
            pt(pad + area.w / 2 + 18, top + 97),
            0x008e83,
            12,
        );
        m.extend(pt(pad + area.w / 2 + 131, top + 210));
        base.mark(&m, pt(0, 0));
        let cfg = Settings {
            language: Language::English,
            ..Default::default()
        };
        let mut e = Editor::new(
            base.bounds(),
            base.raster().unwrap(),
            vec![(
                area,
                Source {
                    name: "Design".into(),
                    process: "Design.exe".into(),
                },
            )],
            &cfg,
            &fake(),
        );
        e.select(area).unwrap();
        let mut arrow = Mark::new(Pen::Arrow, pt(area.w / 2 + 77, area.h - 22), 0xec5535, 4);
        arrow.extend(pt(area.w / 2 - 3, 160));
        e.commit(arrow).unwrap();
        e.has_text = true;
        e.pen = Pen::Arrow;
        e
    }
    fn export(surface: &Surface, name: &str) {
        let dir = std::env::var_os("SHOT_PREVIEW_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("GITHUB_ACTIONS")?;
                std::env::var_os("CARGO_TARGET_DIR").map(|p| PathBuf::from(p).join("preview"))
            });
        if let Some(root) = dir {
            fs::create_dir_all(&root).unwrap();
            fs::write(
                Path::new(&root).join(name),
                surface.raster().unwrap().png().unwrap(),
            )
            .unwrap();
        }
    }
    fn logo() -> HICON {
        let data = include_bytes!("../../../docs/codex-shot/app-icon.png");
        unsafe {
            let icon = LoadImageW(
                GetModuleHandleW(null()),
                std::ptr::without_provenance::<u16>(1),
                IMAGE_ICON,
                64,
                64,
                LR_DEFAULTCOLOR,
            );
            if !icon.is_null() {
                return icon;
            }
            let mut png = data.to_vec();
            CreateIconFromResourceEx(
                png.as_mut_ptr(),
                png.len() as u32,
                1,
                0x30000,
                64,
                64,
                LR_DEFAULTCOLOR,
            )
        }
    }
    #[test]
    fn previews_are_drawn_by_the_windows_renderer() {
        let icon = logo();
        assert!(!icon.is_null());
        let cfg = Settings {
            language: Language::English,
            ..Default::default()
        };
        let settings = Surface::new(WIDTH, HEIGHT).unwrap();
        let hits = home(&settings, icon, &cfg, &fake(), 96, None, "");
        assert_eq!(hits.at(pt(528, 39)), Some(A::Capture));
        export(&settings, "settings.png");
        let mut e = example(1440, 900);
        let s = Surface::new(1440, 900).unwrap();
        let hits = overlay(&s, icon, &e, None);
        let c = e.card();
        assert_eq!(hits.at(pt(c.x + 705, c.y + 158)), Some(A::Send));
        s.text(
            e.prompt(),
            "Make the gap between these two shapes 24 px.",
            16,
            450,
            INK,
            DT_LEFT,
        );
        export(&s, "capture.png");
        let selected = e.exported().unwrap();
        let mut selection = Surface::new(selected.w, selected.h).unwrap();
        selection.load(&selected);
        export(&selection, "selection.png");
        e.projects.push(Project {
            id: "demo".into(),
            name: "Design system".into(),
            roots: vec![r"C:\Demo\Design system".into()],
        });
        e.menu(Menu::Project);
        let hits = overlay(&s, icon, &e, None);
        assert!(hits.0.len() == 2);
        export(&s, "projects.png");

        let zh = Settings::default();
        assert_eq!(zh.language, Language::Simplified);
        home(&settings, icon, &zh, &fake(), 96, None, "");
        export(&settings, "settings-zh.png");
        e.picker = None;
        e.lang = zh.language;
        overlay(&s, icon, &e, None);
        s.text(
            e.prompt(),
            "把这两个图形之间的间距调成 24 像素。",
            16,
            450,
            INK,
            DT_LEFT,
        );
        export(&s, "capture-zh.png");
        unsafe {
            DestroyIcon(icon);
        }
    }
    #[test]
    fn dimensions_stay_visible_when_the_composer_is_above_the_selection() {
        let mut e = example(1200, 720);
        e.work = rect(0, 0, 1920, 996);
        e.scale = 168;
        e.prompt_lines = 3;
        for r in [
            rect(1675, 865, 241, 129),
            rect(0, 0, 237, 91),
            rect(4, 863, 1890, 129),
            e.work,
        ] {
            e.selection = r;
            let tag = size_tag(&e, r);
            assert_eq!(tag.clip(e.work), tag);
            assert_eq!(tag.clip(e.card()).area(), 0, "hidden dimensions for {r:?}");
            if r.w < 320 {
                assert_eq!(tag.clip(r).area(), 0);
            }
        }
    }

    #[test]
    fn source_label_distinguishes_hidden_unknown_and_identified_apps() {
        let mut e = example(1200, 720);
        assert_eq!(source_label(&e), "From  Design");
        e.choose(A::Source(1)).unwrap();
        assert_eq!(source_label(&e), "Source hidden");
        e.lang = Language::Simplified;
        assert_eq!(source_label(&e), "已隐藏来源");
        e.auto = None;
        e.choose(A::Source(0)).unwrap();
        assert_eq!(source_label(&e), "未识别来源");
    }

    #[test]
    fn search_field_does_not_jump_while_filtering_upwards() {
        let mut e = example(1280, 800);
        e.selection = rect(30, 20, 1100, 550);
        e.menu(Menu::Source);
        let field = e.search_box().unwrap();
        let full = e.picker_box().unwrap();
        assert!(field.y < e.card().y);
        for q in ["Sketch", "Design", ""] {
            e.picker.as_mut().unwrap().filter(q.to_owned());
            assert_eq!(e.search_box().unwrap(), field);
            let list = e.picker_box().unwrap();
            assert_eq!(list.bottom(), full.bottom());
            assert_eq!(
                list.h < full.h,
                !q.is_empty(),
                "do not cover the screenshot with empty rows"
            );
        }
    }

    #[test]
    fn edge_selection_leaves_space_for_all_sides_of_the_toolbar() {
        let mut e = example(1280, 800);
        for dpi in [96, 120, 144] {
            e.scale = dpi;
            for x in [0, 44, 1220] {
                for y in [16, 260, 740] {
                    e.selection = rect(x, y, 60, 36);
                    let c = e.card();
                    assert!(c.x > e.work.x && c.right() < e.work.right(), "{c:?}");
                    assert!(c.y > e.work.y && c.bottom() < e.work.bottom());
                    e.menu(Menu::More);
                    let pop = e.picker_box().unwrap();
                    assert!(pop.y > e.work.y && pop.bottom() < e.work.bottom());
                }
            }
        }
    }

    #[test]
    fn scrolling_is_discoverable_even_with_a_long_list_of_identical_titles() {
        let mut e = example(1280, 800);
        e.projects = vec![Project::general(); 40];
        e.menu(Menu::Project);
        let menu = e.picker_box().unwrap();
        let s = Surface::new(1280, 800).unwrap();
        let pixels = |editor: &Editor| {
            overlay(&s, null_mut(), editor, None);
            s.raster().unwrap().rgb()
        };
        let first = pixels(&e);
        e.picker.as_mut().unwrap().move_by(39);
        let last = pixels(&e);
        assert!(
            (menu.y + 50..menu.bottom() - 7).any(|y| {
                let i = ((y * s.w + menu.right() - 8) * 3) as usize;
                first[i..i + 18] != last[i..i + 18]
            }),
            "no moving scroll indicator"
        );
    }

    #[test]
    fn chinese_and_english_composer_fit_short_portrait_and_scaled_desktops() {
        let mut e = example(1200, 720);
        e.projects = vec![Project::general(); 20];
        for (w, h, dpi) in [
            (800, 552, 96),
            (1024, 708, 120),
            (1280, 740, 120),
            (1366, 696, 144),
            (1920, 1008, 144),
            (1920, 996, 168),
            (1920, 984, 192),
            (2560, 1356, 168),
            (3840, 2040, 240),
            (1080, 1848, 144),
            (3440, 1356, 144),
        ] {
            e.work = rect(-w, 10, w, h);
            e.scale = native::layout_scale(e.work, dpi, 742, 496);
            for lang in [Language::Simplified, Language::English] {
                e.lang = lang;
                for y in [10, h / 5, h / 2, h - 85] {
                    e.selection = rect(-w, y, w - 18, 52);
                    e.prompt_lines = 2;
                    let before = e.card();
                    for lines in [2, 3, 4, 30] {
                        e.prompt_lines = lines;
                        let c = e.card();
                        assert_eq!(c.clip(e.work), c);
                        assert_eq!(
                            c.y < y,
                            before.y < y,
                            "changed side on {w} x {h} at {dpi} dpi"
                        );
                        assert_eq!(e.prompt().clip(c), e.prompt());
                        assert!(e.prompt().bottom() < e.row(689, 142 + e.extra_height(), 39, 39).y);
                        for kind in [
                            Menu::Project,
                            Menu::Chat,
                            Menu::Tool,
                            Menu::Source,
                            Menu::More,
                        ] {
                            e.menu(kind);
                            let pop = e.picker_box().unwrap();
                            assert_eq!(pop.clip(e.work), pop);
                            assert_eq!(pop.clip(c).area(), 0, "{pop:?} {c:?}");
                            if let Some(search) = e.search_box() {
                                assert_eq!(search.clip(pop), search);
                                e.picker.as_mut().unwrap().filter("missing".to_owned());
                                assert_eq!(e.search_box(), Some(search));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn toolbar_actions_do_not_share_pixels_at_any_scale() {
        let mut e = example(1440, 900);
        let surface = Surface::new(1440, 900).unwrap();
        e.work = rect(0, 0, 3840, 2160);
        for dpi in [96, 120, 144, 168, 192, 216, 240, 288, 83, 103, 111, 127] {
            e.scale = dpi;
            for collapsed in [true, false] {
                e.collapsed = collapsed;
                let hits = overlay(&surface, null_mut(), &e, None);
                for (i, &(area, action)) in hits.0.iter().enumerate() {
                    assert_eq!(area.clip(e.card()), area);
                    for &(other, target) in &hits.0[..i] {
                        assert_eq!(
                            area.clip(other).area(),
                            0,
                            "{action:?} {area:?} overlaps {target:?} {other:?} at {dpi} DPI"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn long_picker_keeps_the_composer_visible_on_short_screens() {
        let mut e = example(1366, 768);
        for n in 0..30 {
            e.projects.push(Project {
                id: format!("workspace-{n}"),
                name: "Project with a long name and mixed text 中文".repeat(4),
                roots: vec![format!(r"C:\Workspace\{n}")],
            });
        }
        for (w, h, dpi) in [
            (1366, 690, 144),
            (1280, 672, 120),
            (1920, 980, 192),
            (1024, 690, 125),
        ] {
            e.work = rect(0, 0, w, h);
            e.scale = dpi;
            for y in [12, h / 5, h / 2, h - 56] {
                e.selection = rect(100, y, w - 160, 44);
                for kind in [Menu::Project, Menu::More, Menu::Color] {
                    e.menu(kind);
                    let panel = e.picker_box().unwrap();
                    assert_eq!(panel.clip(e.work), panel);
                    assert_eq!(
                        panel.clip(e.card()).area(),
                        0,
                        "{kind:?} {panel:?} vs {:?}",
                        e.card()
                    );
                    let picker = e.picker.as_mut().unwrap();
                    picker.move_by(99);
                    assert!(picker.choice().is_some());
                    assert!(picker.offset + picker.rows > picker.cursor);
                }
            }
        }
    }

    #[test]
    fn picker_and_toolbar_fit_on_small_and_high_dpi_monitors() {
        let mut e = example(1440, 900);
        for (w, h, dpi) in [
            (768, 600, 96),
            (1024, 768, 120),
            (1440, 900, 168),
            (3840, 2160, 192),
        ] {
            e.work = rect(-50, 10, w, h);
            e.scale = dpi.min((w - 16) * 96 / 742);
            let c = e.card();
            assert_eq!(c.clip(e.work), c);
            assert_eq!(e.prompt().clip(c), e.prompt());
            e.menu(Menu::More);
            let pop = e.picker_box().unwrap();
            assert_eq!(pop.clip(e.work), pop);
        }
    }
    #[test]
    fn local_only_capture_starts_compact_and_missing_handlers_do_not_win() {
        let mut clients = fake();
        let settings = Settings::default();
        assert_eq!(clients.preferred(Tool::Codex), Tool::Codex);
        assert_eq!(clients.preferred(Tool::Antigravity), Tool::Antigravity);
        clients.registered = false;
        assert_eq!(clients.preferred(Tool::Codex), Tool::Antigravity);
        clients.gravity = None;
        let mut e = Editor::new(
            rect(0, 0, 960, 640),
            Raster::new(960, 640).unwrap(),
            vec![],
            &settings,
            &clients,
        );
        e.select(rect(15, 15, 340, 180)).unwrap();
        assert!(e.collapsed);
        assert_eq!(e.card().h, 54);
        e.choose(A::Collapse).unwrap();
        e.has_text = true;
        assert!(!e.can_send());
        assert!(e.png().is_ok());
    }
    #[test]
    fn drawing_undo_and_redo_use_the_same_pixels_as_send() {
        let mut e = example(1100, 740);
        let first = e.exported().unwrap();
        assert_eq!(e.png().unwrap(), first.png().unwrap());
        e.choose(A::Undo).unwrap();
        assert_ne!(first.rgb(), e.exported().unwrap().rgb());
        e.choose(A::Redo).unwrap();
        assert_eq!(first.rgb(), e.exported().unwrap().rgb());
        e.menu(Menu::Project);
        let m = e.picker.as_mut().unwrap();
        m.filter("unmatched".into());
        m.move_by(1);
        assert_eq!(m.choice(), None);
        e.choose(A::Source(1)).unwrap();
        assert!(e.chosen().is_none());
    }
}
