// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 drawing surface shared by on-screen preview, offscreen tests and export.
use super::*;
use std::mem::size_of;

pub const INK: u32 = 0x142b46;
pub const MUTED: u32 = 0x576e87;
pub const LINE: u32 = 0xdbe4eb;
pub const PAPER: u32 = 0xffffff;
pub const MINT: u32 = 0x007e75;
pub const TINT: u32 = 0xe1f5f1;
pub const LIGHT: u32 = 0xf3f6f9;
pub const DARK: u32 = 0x0e233a;
pub const COLORS: [u32; 6] = [0xe23c3a, 0x246bef, 0x048478, 0xf4a608, 0x162c43, 0xffffff];

fn mix(a: u32, b: u32, opacity: f32) -> u32 {
    if opacity >= 1.0 {
        return b;
    }
    if opacity <= 0.0 {
        return a;
    }
    let k = (opacity * 256.0).round() as u32;
    let rb = ((a & 0xff00ff) * (256 - k) + (b & 0xff00ff) * k) >> 8;
    let g = ((a & 0xff00) * (256 - k) + (b & 0xff00) * k) >> 8;
    (rb & 0xff00ff) | (g & 0xff00)
}
pub fn rgb(c: u32) -> u32 {
    ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255)
}
pub fn native(r: Rect) -> RECT {
    RECT {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}
fn info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn font(height: i32, weight: i32, chinese: bool) -> HFONT {
    let family = if chinese {
        "Microsoft YaHei UI"
    } else {
        "Segoe UI"
    };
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
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide(family).as_ptr(),
        )
    }
}
fn text_font(text: &str, size: i32, weight: i32) -> HFONT {
    let chinese = text.chars().any(|c| matches!(c, '\u{3400}'..='\u{9fff}'));
    font(size, weight, chinese)
}

pub struct Surface {
    pub dc: HDC,
    bitmap: HBITMAP,
    prior: HGDIOBJ,
    pixels: *mut u8,
    pub w: i32,
    pub h: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.prior);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
impl Surface {
    pub fn new(w: i32, h: i32) -> Result<Self> {
        if w < 1 || h < 1 || (w as i64 * h as i64) > core_app::capture::MAX_PIXELS as i64 {
            return Err(Problem::Oversize);
        }
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(Problem::Capture);
            }
            let mut bits = null_mut();
            let bitmap =
                CreateDIBSection(dc, &info(w, h), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return Err(Problem::Capture);
            }
            let prior = SelectObject(dc, bitmap);
            if prior.is_null() || bits.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Err(Problem::Capture);
            }
            SetBkMode(dc, TRANSPARENT as i32);
            Ok(Self {
                dc,
                bitmap,
                prior,
                pixels: bits.cast(),
                w,
                h,
            })
        }
    }
    pub fn bounds(&self) -> Rect {
        rect(0, 0, self.w, self.h)
    }
    fn length(&self) -> usize {
        self.w as usize * self.h as usize * 4
    }
    pub fn raster(&self) -> Result<Raster> {
        let mut copy = Raster::new(self.w, self.h)?;
        // SAFETY: top-down 32 bpp DIB, exactly 4*w bytes per line. Synchronize
        // outstanding GDI writes before accessing the bitmap from Rust.
        unsafe {
            GdiFlush();
            std::ptr::copy_nonoverlapping(self.pixels, copy.bytes.as_mut_ptr(), self.length());
        }
        Ok(copy)
    }
    pub fn load(&mut self, img: &Raster) {
        assert_eq!(
            (self.w, self.h, self.length()),
            (img.w, img.h, img.bytes.len())
        );
        unsafe {
            GdiFlush();
            std::ptr::copy_nonoverlapping(img.bytes.as_ptr(), self.pixels, self.length());
        }
    }
    pub fn screen(bounds: Rect) -> Result<Raster> {
        let surface = Self::new(bounds.w, bounds.h)?;
        unsafe {
            let src = GetDC(null_mut());
            if src.is_null() {
                return Err(Problem::Capture);
            }
            let ok = BitBlt(
                surface.dc,
                0,
                0,
                bounds.w,
                bounds.h,
                src,
                bounds.x,
                bounds.y,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(null_mut(), src);
            if ok == 0 {
                return Err(Problem::Capture);
            }
        }
        surface.raster()
    }
    pub fn image(&self, img: &Raster, dst: Rect) {
        if dst.area() == 0
            || img.w <= 0
            || img.h <= 0
            || img.bytes.len() != img.w as usize * img.h as usize * 4
        {
            return;
        }
        unsafe {
            SetStretchBltMode(
                self.dc,
                if img.w == dst.w && img.h == dst.h {
                    COLORONCOLOR
                } else {
                    HALFTONE
                },
            );
            SetBrushOrgEx(self.dc, 0, 0, null_mut());
            StretchDIBits(
                self.dc,
                dst.x,
                dst.y,
                dst.w,
                dst.h,
                0,
                0,
                img.w,
                img.h,
                img.bytes.as_ptr().cast(),
                &info(img.w, img.h),
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
    pub fn fill(&self, rect: Rect, color: u32) {
        let brush = unsafe { CreateSolidBrush(rgb(color)) };
        unsafe {
            FillRect(self.dc, &native(rect), brush);
            DeleteObject(brush);
        }
    }
    pub fn rounded(&self, r: Rect, radius: i32, color: u32, border: u32) {
        self.rounded_layer(r, radius, color, border, 0);
    }
    pub fn panel(&self, r: Rect, radius: i32, blur: i32) {
        self.rounded_layer(r, radius, PAPER, LINE, blur);
    }
    // The DIB is already allocated. Fill the interior in spans and calculate
    // fractional pixel coverage only at the corners and the outer edge.
    fn rounded_layer(&self, r: Rect, radius: i32, color: u32, border: u32, blur: i32) {
        if r.area() == 0 {
            return;
        }
        let mut clip = RECT::default();
        // Our memory DC only has rectangular clips, including during partial repaints.
        if unsafe { GetClipBox(self.dc, &mut clip) } != SIMPLEREGION {
            return;
        }
        let paint = rect(r.x - blur, r.y - blur, r.w + 2 * blur, r.h + 2 * blur)
            .clip(rect(
                clip.left,
                clip.top,
                clip.right - clip.left,
                clip.bottom - clip.top,
            ))
            .clip(self.bounds());
        if paint.area() == 0 {
            return;
        }
        let radius = radius.clamp(1, (r.w.min(r.h) + 1) / 2);
        // SAFETY: CreateDIBSection provides aligned, tightly packed 32-bit BGRX
        // rows. GDI writes are flushed, and no DC calls occur while this slice
        // is live. Surface is thread-local and all spans are clipped to its size.
        let pixels = unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels.cast::<u32>(), self.length() / 4)
        };
        for y in paint.y..paint.bottom() {
            let start = (y * self.w + paint.x) as usize;
            let row = &mut pixels[start..start + paint.w as usize];
            let vertical = (y - r.y).min(r.bottom() - 1 - y);
            let left = (r.x + radius - paint.x).clamp(0, paint.w) as usize;
            let right = (r.right() - radius - paint.x).clamp(left as i32, paint.w) as usize;
            if vertical >= 0 {
                row[left..right].fill(if vertical == 0 { border } else { color });
            }
            let dy = (radius - vertical) as f32 - 0.5;
            let shade = |(i, px): (usize, &mut u32)| {
                let x = i as i32 + paint.x;
                let dx = (radius - (x - r.x).min(r.right() - 1 - x)) as f32 - 0.5;
                let inside = radius as f32
                    - if dx > 0.0 && dy > 0.0 {
                        (dx * dx + dy * dy).sqrt()
                    } else {
                        dx.max(dy)
                    };
                if inside >= 0.5 {
                    *px = mix(border, color, inside - 0.5);
                } else {
                    if blur > 0 {
                        let falloff = (1.0 + inside / blur as f32).clamp(0.0, 1.0);
                        *px = mix(*px, DARK, falloff * falloff * 0.23);
                    }
                    *px = mix(*px, border, inside + 0.5);
                }
            };
            if vertical < 0 {
                row.iter_mut().enumerate().for_each(shade);
            } else {
                row.iter_mut().enumerate().take(left).for_each(shade);
                row.iter_mut().enumerate().skip(right).for_each(shade);
            }
        }
    }
    pub fn text(&self, r: Rect, text: &str, size: i32, weight: i32, color: u32, align: u32) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let f = text_font(text, size, weight);
        let mut area = native(r);
        unsafe {
            let old = SelectObject(self.dc, f);
            SetTextColor(self.dc, rgb(color));
            DrawTextW(
                self.dc,
                wide(text).as_ptr(),
                -1,
                &mut area,
                align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(self.dc, old);
            DeleteObject(f);
        }
    }
    pub fn icon(&self, target: Rect, icon: HICON) {
        unsafe {
            DrawIconEx(
                self.dc,
                target.x,
                target.y,
                icon,
                target.w,
                target.h,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
    pub fn outline(&self, r: Rect, color: u32, width: i32) {
        self.stroke(color, width, || unsafe {
            Rectangle(self.dc, r.x, r.y, r.right(), r.bottom());
        });
    }
    fn stroke(&self, color: u32, width: i32, draw: impl FnOnce()) {
        unsafe {
            let pen = CreatePen(PS_SOLID, width, rgb(color));
            let old_p = SelectObject(self.dc, pen);
            let old_b = SelectObject(self.dc, GetStockObject(HOLLOW_BRUSH));
            draw();
            SelectObject(self.dc, old_b);
            SelectObject(self.dc, old_p);
            DeleteObject(pen);
        }
    }
    pub fn path(&self, p: &[Point], width: i32, color: u32) {
        if p.is_empty() {
            return;
        }
        self.stroke(color, width, || unsafe {
            MoveToEx(self.dc, p[0].x, p[0].y, null_mut());
            if p.len() == 1 {
                LineTo(self.dc, p[0].x + 1, p[0].y);
            }
            for v in &p[1..] {
                LineTo(self.dc, v.x, v.y);
            }
        });
    }
    pub fn mark(&self, m: &Mark, origin: Point) {
        let off = |v: Point| pt(v.x + origin.x, v.y + origin.y);
        let a = off(m.first());
        let b = off(m.last());
        let r = Rect::from_points(a, b);
        let (c, t) = (m.color, m.width);
        match m.kind {
            Pen::Box => self.outline(r, c, t),
            Pen::Ellipse => self.stroke(c, t, || unsafe {
                Ellipse(self.dc, r.x, r.y, r.right(), r.bottom());
            }),
            Pen::Arrow => {
                let angle = ((b.y - a.y) as f64).atan2((b.x - a.x) as f64);
                let leg = |theta: f64| {
                    pt(
                        b.x - ((theta + angle).cos() * (t * 4 + 6) as f64) as i32,
                        b.y - ((theta + angle).sin() * (t * 4 + 6) as f64) as i32,
                    )
                };
                self.path(&[a, b, leg(0.51), b, leg(-0.51)], t, c);
            }
            Pen::Pencil => self.path(&m.path.iter().copied().map(off).collect::<Vec<_>>(), t, c),
            Pen::Number => {
                let rad = 10 + t * 2;
                let badge = rect(a.x - rad, a.y - rad, rad * 2, rad * 2);
                self.rounded(badge, rad, c, c);
                self.text(
                    badge,
                    &m.label,
                    rad + 2,
                    700,
                    if c == PAPER { DARK } else { PAPER },
                    DT_CENTER,
                );
            }
            Pen::Text => {
                for (i, s) in m.label.lines().enumerate() {
                    let y = a.y + i as i32 * (20 + t * 2);
                    self.text(
                        rect(a.x, y, (self.w - a.x).max(1), 22 + t * 2),
                        s,
                        13 + t * 2,
                        600,
                        c,
                        DT_LEFT,
                    );
                }
            }
            Pen::Mosaic | Pen::Highlight => self.outline(r, c, 1),
            Pen::Move => {}
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pen {
    Move,
    Box,
    Ellipse,
    Arrow,
    Pencil,
    Highlight,
    Mosaic,
    Number,
    Text,
}
#[derive(Clone)]
pub struct Mark {
    pub kind: Pen,
    pub path: Vec<Point>,
    pub color: u32,
    pub width: i32,
    pub label: String,
}
impl Mark {
    pub fn new(kind: Pen, start: Point, color: u32, width: i32) -> Self {
        Self {
            kind,
            path: vec![start],
            color,
            width,
            label: String::new(),
        }
    }
    pub fn first(&self) -> Point {
        self.path[0]
    }
    pub fn last(&self) -> Point {
        *self.path.last().unwrap()
    }
    pub fn extend(&mut self, v: Point) {
        if self.last() == v {
            return;
        }
        if self.kind != Pen::Pencil {
            self.path.truncate(1)
        }
        if self.path.len() < 65536 {
            self.path.push(v)
        }
    }
}

pub fn annotated(src: &Raster, region: Rect, marks: &[Mark]) -> Result<Raster> {
    let mut image = src.crop(region)?;
    if marks.is_empty() {
        return Ok(image);
    }
    let mut buffer = Surface::new(region.w, region.h)?;
    buffer.load(&image);
    for mark in marks {
        if matches!(mark.kind, Pen::Mosaic | Pen::Highlight) {
            let r = Rect::from_points(mark.first(), mark.last()).clip(image.bounds());
            image = buffer.raster()?;
            if mark.kind == Pen::Mosaic {
                image.mosaic(r, mark.width * 4 + 4);
            } else {
                let bg = mark.color.to_le_bytes();
                for y in r.y..r.bottom() {
                    for x in r.x..r.right() {
                        let i = ((y * image.w + x) * 4) as usize;
                        for (p, tint) in image.bytes[i..i + 3].iter_mut().zip(&bg[..3]) {
                            *p = ((u16::from(*p) * 3 + u16::from(*tint) * 2) / 5) as u8;
                        }
                    }
                }
            }
            buffer.load(&image);
        } else {
            buffer.mark(mark, pt(0, 0));
        }
    }
    buffer.raster()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chinese_and_english_fixed_labels_fit_without_ellipsis() {
        let s = Surface::new(64, 64).unwrap();
        for dpi in [84, 96, 108, 120, 144, 156, 168, 192, 240] {
            let d = |n| editor::scale(dpi, n);
            for lang in [Language::Simplified, Language::English] {
                for (key, size, weight, space) in [
                    ("Language", 14, 550, 183),
                    ("Include source app", 14, 500, 155),
                    ("Keep local copies", 14, 500, 155),
                    ("Start in tray", 14, 500, 155),
                    ("Capture a region", 14, 600, 183),
                    ("Antigravity", 17, 650, 120),
                    ("Not detected", 14, 550, 109),
                    ("No project", 14, 550, 175),
                    ("New chat", 14, 550, 239),
                    ("Source hidden", 14, 550, 193),
                    (
                        "Enter to send   ·   Shift+Enter for a new line",
                        12,
                        400,
                        302,
                    ),
                ] {
                    let value = text::tr(lang, key);
                    let f = text_font(value, d(size), weight);
                    let mut area = RECT::default();
                    unsafe {
                        let old = SelectObject(s.dc, f);
                        DrawTextW(
                            s.dc,
                            wide(value).as_ptr(),
                            -1,
                            &mut area,
                            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
                        );
                        SelectObject(s.dc, old);
                        DeleteObject(f);
                    }
                    assert!(
                        (1..=d(space)).contains(&area.right),
                        "{value:?} needs {} pixels but has {} at {dpi} dpi",
                        area.right,
                        d(space)
                    );
                }
            }
        }
    }

    #[test]
    fn rounded_edges_are_smoothed_inside_the_dirty_rect_only() {
        let s = Surface::new(80, 45).unwrap();
        s.fill(s.bounds(), PAPER);
        unsafe {
            IntersectClipRect(s.dc, 0, 0, 28, 45);
        }
        s.rounded(rect(0, 0, 70, 40), 12, 0, 0);
        let bytes = s.raster().unwrap().rgb();
        let value = |x: usize, y: usize| bytes[3 * (y * 80 + x)];
        assert_eq!(value(0, 0), 255);
        assert_eq!(value(20, 10), 0);
        assert_eq!(value(29, 10), 255);
        assert!(
            bytes.iter().any(|&v| v > 0 && v < 255),
            "no antialiasing on rounded corners"
        );
    }

    #[test]
    fn native_annotated_pixels_match_the_exported_crop() {
        let mut raw = Raster::new(420, 264).unwrap();
        raw.bytes.fill(255);
        let region = rect(5, 8, 320, 220);
        let mut overlay = Mark::new(Pen::Box, pt(10, 10), 0xe02020, 5);
        overlay.extend(pt(170, 86));
        let mut circle = Mark::new(Pen::Ellipse, pt(195, 20), 0x155aee, 4);
        circle.extend(pt(262, 96));
        let img = annotated(&raw, region, &[overlay, circle]).unwrap();
        assert_eq!((img.w, img.h), (320, 220));
        assert!(
            img.bytes
                .chunks_exact(4)
                .filter(|p| p[2] == 224 && p[1] == 32)
                .count()
                > 1600
        );
        assert!(
            img.bytes
                .chunks_exact(4)
                .filter(|p| p[0] == 238 && p[1] == 90)
                .count()
                > 350
        );
        let data = img.png().unwrap();
        assert_eq!(Raster::decode(&data).unwrap().rgb(), img.rgb());
    }
}
