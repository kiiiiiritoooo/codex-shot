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

pub fn font(height: i32, weight: i32) -> HFONT {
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
            wide("Segoe UI").as_ptr(),
        )
    }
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
        unsafe {
            let brush = CreateSolidBrush(rgb(color));
            let pen = CreatePen(PS_SOLID, 1, rgb(border));
            let old_b = SelectObject(self.dc, brush);
            let old_p = SelectObject(self.dc, pen);
            RoundRect(
                self.dc,
                r.x,
                r.y,
                r.right(),
                r.bottom(),
                radius * 2,
                radius * 2,
            );
            SelectObject(self.dc, old_p);
            SelectObject(self.dc, old_b);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }
    pub fn text(&self, r: Rect, text: &str, size: i32, weight: i32, color: u32, align: u32) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let f = font(size, weight);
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
