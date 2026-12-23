// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{Problem, Result, Source};
use snow_stitch_images::{Frame, PixelFormat, StitchOptions, Stitcher};
use std::io::Cursor;

pub const MAX_PIXELS: usize = 48 * 1024 * 1024;
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
pub fn pt(x: i32, y: i32) -> Point {
    Point { x, y }
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn from_points(a: Point, b: Point) -> Self {
        rect(
            a.x.min(b.x),
            a.y.min(b.y),
            (b.x - a.x).abs(),
            (b.y - a.y).abs(),
        )
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
    pub fn clip(self, b: Self) -> Self {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        rect(
            x,
            y,
            (self.right().min(b.right()) - x).max(0),
            (self.bottom().min(b.bottom()) - y).max(0),
        )
    }
    pub fn area(self) -> i64 {
        i64::from(self.w.max(0)) * i64::from(self.h.max(0))
    }
    pub fn translate(self, dx: i32, dy: i32) -> Self {
        rect(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn fit(self, b: Self) -> Self {
        let (w, h) = (self.w.min(b.w), self.h.min(b.h));
        rect(
            self.x.clamp(b.x, b.right() - w),
            self.y.clamp(b.y, b.bottom() - h),
            w,
            h,
        )
    }
    pub fn dock(self, screen: Self, w: i32, h: i32, gap: i32) -> Self {
        let below = self.bottom() + gap;
        let above = self.y - gap - h;
        let y = if below + h <= screen.bottom() {
            below
        } else if above >= screen.y {
            above
        } else {
            screen.bottom() - h - gap
        };
        rect(self.right() - w, y, w, h).fit(screen)
    }
    fn visible_pieces(self, cover: Self, dst: &mut Vec<Self>) {
        let c = self.clip(cover);
        if c.area() == 0 {
            dst.push(self);
            return;
        }
        let parts = [
            rect(self.x, self.y, self.w, c.y - self.y),
            rect(self.x, c.bottom(), self.w, self.bottom() - c.bottom()),
            rect(self.x, c.y, c.x - self.x, c.h),
            rect(c.right(), c.y, self.right() - c.right(), c.h),
        ];
        dst.extend(parts.into_iter().filter(|x| x.area() > 0));
    }
}

/// Windows are in front-to-back order. An occluded pixel can count only once.
pub fn source_at(selection: Rect, windows: &[(Rect, Source)]) -> Option<Source> {
    let mut free = vec![selection];
    let mut next = Vec::new();
    let mut scores: Vec<(&Source, i64)> = Vec::new();
    for (bounds, app) in windows {
        if free.is_empty() || free.len() > 4096 {
            break;
        }
        let mut n = 0;
        for r in free.drain(..) {
            n += r.clip(*bounds).area();
            r.visible_pieces(*bounds, &mut next);
        }
        std::mem::swap(&mut free, &mut next);
        if n > 0 && !app.name.is_empty() {
            if let Some(pair) = scores.iter_mut().find(|x| x.0 == app) {
                pair.1 += n
            } else {
                scores.push((app, n))
            }
        }
    }
    scores
        .into_iter()
        .rev()
        .max_by_key(|x| x.1)
        .map(|x| x.0.clone())
}

/// Top-down BGRA in the same layout as a 32-bit Windows DIB. Alpha is ignored on export.
#[derive(Clone)]
pub struct Raster {
    pub w: i32,
    pub h: i32,
    pub bytes: Vec<u8>,
}
impl Raster {
    pub fn new(w: i32, h: i32) -> Result<Self> {
        if w < 1 || h < 1 || (w as i64 * h as i64) > MAX_PIXELS as i64 {
            return Err(Problem::Oversize);
        }
        let n = w as usize * h as usize * 4;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(n).map_err(|_| Problem::Oversize)?;
        bytes.resize(n, 0);
        Ok(Self { w, h, bytes })
    }
    pub fn bounds(&self) -> Rect {
        rect(0, 0, self.w, self.h)
    }
    /// Iterate an in-bounds selection without allocating a second pixel buffer.
    pub fn rows(&self, r: Rect) -> Result<impl DoubleEndedIterator<Item = &[u8]>> {
        if r.area() == 0 || r.x < 0 || r.y < 0 || r.x > self.w - r.w || r.y > self.h - r.h {
            return Err(Problem::Invalid);
        }
        let offset = (r.y * self.w + r.x) as usize * 4;
        let stride = self.w as usize * 4;
        Ok((0..r.h as usize).map(move |y| {
            let start = offset + y * stride;
            &self.bytes[start..start + r.w as usize * 4]
        }))
    }
    pub fn crop(&self, r: Rect) -> Result<Self> {
        let rows = self.rows(r)?;
        let mut out = Self::new(r.w, r.h)?;
        for (dst, row) in out.bytes.chunks_exact_mut(r.w as usize * 4).zip(rows) {
            dst.copy_from_slice(row);
        }
        Ok(out)
    }
    pub fn dim(&mut self) {
        for px in self.bytes.chunks_exact_mut(4) {
            for v in &mut px[..3] {
                *v = (*v >> 1) + 5
            }
        }
    }
    pub fn rgb(&self) -> Vec<u8> {
        self.bytes
            .chunks_exact(4)
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect()
    }
    pub fn png(&self) -> Result<Vec<u8>> {
        self.png_region(self.bounds())
    }
    pub fn png_region(&self, area: Rect) -> Result<Vec<u8>> {
        use std::io::Write;
        let rows = self.rows(area)?;
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, area.w as u32, area.h as u32);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_compression(png::Compression::Fast);
            let mut writer = enc.write_header().map_err(|_| Problem::Io)?;
            let mut stream = writer.stream_writer().map_err(|_| Problem::Io)?;
            let mut rgb = vec![0; area.w as usize * 3];
            for row in rows {
                for (dest, p) in rgb.chunks_exact_mut(3).zip(row.chunks_exact(4)) {
                    dest.copy_from_slice(&[p[2], p[1], p[0]]);
                }
                stream.write_all(&rgb).map_err(|_| Problem::Io)?;
            }
            stream.finish().map_err(|_| Problem::Io)?;
            writer.finish().map_err(|_| Problem::Io)?;
        }
        Ok(out)
    }
    pub fn decode(data: &[u8]) -> Result<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(data));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|_| Problem::Invalid)?;
        let info = reader.info();
        if info.width > 32768 || info.height > 131072 {
            return Err(Problem::Oversize);
        }
        let mut image = Self::new(info.width as i32, info.height as i32)?;
        let mut buf = vec![0; reader.output_buffer_size().ok_or(Problem::Oversize)?];
        let frame = reader.next_frame(&mut buf).map_err(|_| Problem::Invalid)?;
        let ch = frame.color_type.samples();
        for (p, src) in image.bytes.chunks_exact_mut(4).zip(buf.chunks_exact(ch)) {
            if ch >= 3 {
                p.copy_from_slice(&[src[2], src[1], src[0], 255])
            } else {
                p.copy_from_slice(&[src[0], src[0], src[0], 255])
            }
        }
        Ok(image)
    }
    pub fn qr(&self) -> Result<String> {
        if self.w > 8192 || self.h > 8192 || self.bounds().area() > 20_000_000 {
            return Err(Problem::Oversize);
        }
        let gray = self
            .bytes
            .chunks_exact(4)
            .map(|p| ((p[2] as u32 * 77 + p[1] as u32 * 150 + p[0] as u32 * 29) >> 8) as u8)
            .collect::<Vec<_>>();
        let mut qr = quircs::Quirc::default();
        let mut found = vec![];
        for code in qr
            .identify(self.w as usize, self.h as usize, &gray)
            .flatten()
        {
            if let Ok(data) = code.decode()
                && let Ok(s) = String::from_utf8(data.payload)
                && !s.trim().is_empty()
            {
                found.push(s);
            }
        }
        if found.is_empty() {
            Err(Problem::NotFound)
        } else {
            Ok(found.join("\r\n"))
        }
    }
    pub fn mosaic(&mut self, area: Rect, size: i32) {
        let block = size.clamp(3, 90);
        let area = area.clip(self.bounds());
        for top in (area.y..area.bottom()).step_by(block as usize) {
            for left in (area.x..area.right()).step_by(block as usize) {
                let mut sum = [0u32; 3];
                let (w, h) = (
                    block.min(area.right() - left),
                    block.min(area.bottom() - top),
                );
                for y in top..top + h {
                    let start = ((y * self.w + left) * 4) as usize;
                    for px in self.bytes[start..start + w as usize * 4].chunks_exact(4) {
                        for i in 0..3 {
                            sum[i] += u32::from(px[i]);
                        }
                    }
                }
                let avg = sum.map(|s| (s / (w * h) as u32) as u8);
                for y in top..top + h {
                    let start = ((y * self.w + left) * 4) as usize;
                    for px in self.bytes[start..start + w as usize * 4].chunks_exact_mut(4) {
                        px[..3].copy_from_slice(&avg);
                    }
                }
            }
        }
    }
}

pub struct Scroll {
    stitch: Stitcher,
}
impl Scroll {
    pub fn new() -> Result<Self> {
        Ok(Self {
            stitch: Stitcher::new_with_pixel_limit(StitchOptions::default(), MAX_PIXELS as u64)
                .map_err(|_| Problem::Invalid)?,
        })
    }
    pub fn add(&mut self, image: &Raster) -> Result<(u32, u32)> {
        let frame = Frame::new(
            image.w as u32,
            image.h as u32,
            PixelFormat::Rgb8,
            image.rgb(),
        )
        .map_err(|_| Problem::Invalid)?;
        self.stitch.push(frame).map_err(|_| Problem::TooLong)?;
        self.stitch.image_dimensions().ok_or(Problem::Invalid)
    }
    pub fn finish(self) -> Result<Raster> {
        let frame = self.stitch.image().ok_or(Problem::Empty)?;
        let mut out = Raster::new(frame.width() as i32, frame.height() as i32)?;
        for (dest, px) in out
            .bytes
            .chunks_exact_mut(4)
            .zip(frame.pixels().chunks_exact(3))
        {
            dest.copy_from_slice(&[px[2], px[1], px[0], 255]);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crop_and_png_have_no_toolbar_or_surroundings() {
        let mut r = Raster::new(14, 12).unwrap();
        r.bytes.fill(255);
        for p in r.bytes.chunks_exact_mut(4).skip(3 * 14 + 5).take(3) {
            p.copy_from_slice(&[1, 15, 230, 0]);
        }
        let part = r.crop(rect(5, 3, 3, 1)).unwrap();
        let png = part.png().unwrap();
        let decoded = Raster::decode(&png).unwrap();
        assert_eq!(decoded.rgb(), [230, 15, 1].repeat(3));
        assert!(r.crop(rect(-1, 0, 5, 5)).is_err());
        assert!(Raster::new(60000, 60000).is_err());
        assert!(r.qr().is_err());
    }
    #[test]
    fn streaming_subregion_matches_a_separate_crop_in_both_row_orders() {
        let mut img = Raster::new(37, 17).unwrap();
        for (i, b) in img.bytes.iter_mut().enumerate() {
            *b = i as u8;
        }
        for r in [img.bounds(), rect(3, 1, 11, 8), rect(36, 16, 1, 1)] {
            let crop = img.crop(r).unwrap();
            assert_eq!(img.png_region(r).unwrap(), crop.png().unwrap());
            assert!(
                img.rows(r)
                    .unwrap()
                    .rev()
                    .eq(crop.bytes.chunks_exact(r.w as usize * 4).rev())
            );
        }
        for invalid in [rect(0, 0, 0, 4), rect(37, 0, 1, 1), rect(i32::MAX, 1, 3, 1)] {
            assert!(img.png_region(invalid).is_err());
        }
    }
    #[test]
    fn dock_clamps_to_secondary_monitor_and_avoids_the_selection() {
        let monitor = rect(-1440, -300, 1440, 900);
        let shot = Rect::from_points(pt(-20, 550), pt(-880, 220));
        let panel = shot.dock(monitor, 700, 125, 6);
        assert_eq!(panel, rect(-720, 89, 700, 125));
        assert_eq!(panel.clip(shot).area(), 0);
        assert_eq!(rect(-1400, 0, 86, 40).dock(monitor, 682, 132, 4).x, -1440);
    }
    #[test]
    fn attribution_ignores_covered_windows_and_sums_same_app() {
        let a = Source {
            name: "chat".into(),
            process: "a.exe".into(),
        };
        let b = Source {
            name: "mail".into(),
            process: "b.exe".into(),
        };
        let area = rect(-8, 30, 100, 100);
        let windows = [
            (rect(-8, 30, 30, 100), a.clone()),
            (rect(62, 30, 30, 100), a.clone()),
            (area, b.clone()),
        ];
        assert_eq!(source_at(area, &windows), Some(a));
        assert_eq!(source_at(rect(25, 40, 10, 20), &windows), Some(b));
        assert_eq!(source_at(rect(0, 0, 10, 10), &windows), None);
    }
    #[test]
    fn mosaic_stays_inside_selection() {
        let mut r = Raster::new(6, 5).unwrap();
        r.bytes[0] = 120;
        r.bytes[12] = 222;
        r.mosaic(rect(-6, -1, 9, 4), 5);
        assert_eq!((r.bytes[0], r.bytes[4], r.bytes[12]), (13, 13, 222));
    }
    #[test]
    fn snow_stitch_combines_two_overlapping_frames() {
        let mut data = Raster::new(360, 620).unwrap();
        let mut s = 27_u32;
        for b in &mut data.bytes {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            *b = (s >> 24) as u8;
        }
        let mut scroll = Scroll::new().unwrap();
        let first = data.crop(rect(0, 0, 360, 440)).unwrap();
        scroll.add(&first).unwrap();
        assert_eq!(scroll.add(&first).unwrap(), (360, 440));
        assert_eq!(
            scroll
                .add(&data.crop(rect(0, 180, 360, 440)).unwrap())
                .unwrap(),
            (360, 620)
        );
        assert_eq!(scroll.finish().unwrap().rgb(), data.rgb());
    }
}
