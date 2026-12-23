// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::{mem::size_of, thread, time::Duration};
use windows_sys::Win32::System::{DataExchange::*, Memory::*, Ole::*};

struct Open;
impl Open {
    fn lock(owner: HWND) -> Result<Self> {
        for _ in 0..8 {
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Self);
            }
            thread::sleep(Duration::from_millis(12));
        }
        Err(Problem::Clipboard)
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

struct Format(u32, HGLOBAL);
impl Format {
    fn new(id: u32, data: &[u8]) -> Result<Self> {
        Self::filled(id, data.len(), |out| out.copy_from_slice(data))
    }
    fn filled(id: u32, len: usize, fill: impl FnOnce(&mut [u8])) -> Result<Self> {
        if id == 0 || len == 0 {
            return Err(Problem::Clipboard);
        }
        unsafe {
            let global = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, len);
            if global.is_null() {
                return Err(Problem::Clipboard);
            }
            let mem = Self(id, global);
            let dst = GlobalLock(global);
            if dst.is_null() {
                return Err(Problem::Clipboard);
            }
            // SAFETY: the new, zero-initialized block is locked exclusively for
            // the duration of this call. No reference escapes to the clipboard.
            fill(std::slice::from_raw_parts_mut(dst.cast(), len));
            GlobalUnlock(global);
            Ok(mem)
        }
    }
    fn publish(mut self) -> Result<()> {
        if unsafe { SetClipboardData(self.0, self.1) }.is_null() {
            return Err(Problem::Clipboard);
        }
        self.1 = null_mut(); // transferred to the system
        Ok(())
    }
}
impl Drop for Format {
    fn drop(&mut self) {
        if !self.1.is_null() {
            unsafe {
                GlobalFree(self.1);
            }
        }
    }
}

fn registered(s: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(wide(s).as_ptr()) }
}
fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
fn text_data(s: &str) -> Result<Format> {
    let data: Vec<_> = wide(&s.replace("\r\n", "\n").replace('\n', "\r\n"))
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    Format::new(CF_UNICODETEXT as u32, &data)
}
fn image_data(image: &Raster, area: Rect, png: &[u8]) -> Result<Vec<Format>> {
    let rows = image.rows(area)?;
    let header = size_of::<BITMAPINFOHEADER>();
    let bytes = 4 * area.area() as usize;
    let dib = Format::filled(CF_DIB as u32, header + bytes, |buf| {
        let fields = [
            header as i32,
            area.w,
            area.h,
            0x00200001,
            0,
            bytes as i32,
            0,
            0,
            0,
            0,
        ];
        for (dst, field) in buf[..header].chunks_exact_mut(4).zip(fields) {
            dst.copy_from_slice(&field.to_le_bytes());
        }
        // DIB rows are bottom-up. The alpha byte of a captured BGRA surface
        // might be zero, so make the exported pixels explicitly opaque.
        for (dst, src) in buf[header..]
            .chunks_exact_mut(area.w as usize * 4)
            .zip(rows.rev())
        {
            dst.copy_from_slice(src);
            for alpha in dst[3..].iter_mut().step_by(4) {
                *alpha = 255;
            }
        }
    })?;
    Ok(vec![Format::new(registered("PNG"), png)?, dib])
}

fn replace(data: Vec<Format>) -> Result<()> {
    if unsafe { EmptyClipboard() } == 0 {
        return Err(Problem::Clipboard);
    }
    let mut ret = Ok(());
    for item in data {
        if let Err(e) = item.publish() {
            ret = Err(e)
        }
    }
    ret
}

pub fn copy_image(owner: HWND, image: &Raster, area: Rect, png: &[u8]) -> Result<()> {
    let data = image_data(image, area, png)?;
    let _guard = Open::lock(owner)?;
    replace(data)
}
pub fn copy_text(owner: HWND, text: &str) -> Result<()> {
    let data = text_data(text)?;
    let _guard = Open::lock(owner)?;
    replace(vec![data])
}

/// Snapshot before touching the clipboard. Refuse protected, delayed and
/// non-memory formats instead of destructively replacing data we cannot restore.
pub struct Backup {
    owner: HWND,
    formats: Vec<Format>,
    generation: u32,
    changed: bool,
}
impl Backup {
    pub fn save(owner: HWND) -> Result<Self> {
        let _guard = Open::lock(owner)?;
        let mut total = 0usize;
        let mut formats = Vec::new();
        let mut f = 0u32;
        unsafe {
            loop {
                SetLastError(0);
                f = EnumClipboardFormats(f);
                if f == 0 {
                    if GetLastError() != 0 {
                        return Err(Problem::Clipboard);
                    }
                    break;
                }
                if f == CF_BITMAP as u32 && IsClipboardFormatAvailable(CF_DIB as u32) != 0 {
                    continue;
                }
                if f >= 0xc000 {
                    let mut name = [0; 260];
                    if GetClipboardFormatNameW(f, name.as_mut_ptr(), 260) == 0 {
                        return Err(Problem::Clipboard);
                    }
                    let name = string(&name).to_lowercase();
                    if [
                        "excludeclipboard",
                        "history",
                        "caninclude",
                        "password",
                        "cloudclipboard",
                        "sensitive",
                        "ole private",
                        "dataobject",
                        "filecontents",
                    ]
                    .iter()
                    .any(|k| name.contains(k))
                    {
                        return Err(Problem::Clipboard);
                    }
                } else if ![
                    CF_UNICODETEXT,
                    CF_TEXT,
                    CF_OEMTEXT,
                    CF_DIB,
                    CF_DIBV5,
                    CF_LOCALE,
                    CF_HDROP,
                ]
                .contains(&(f as u16))
                {
                    return Err(Problem::Clipboard);
                }
                let handle = GetClipboardData(f);
                let len = GlobalSize(handle);
                total = total.saturating_add(len);
                if len == 0 || total > 64 * 1024 * 1024 {
                    return Err(Problem::Clipboard);
                }
                let data = GlobalLock(handle);
                if data.is_null() {
                    return Err(Problem::Clipboard);
                }
                let copied = Format::new(f, std::slice::from_raw_parts(data.cast(), len));
                GlobalUnlock(handle);
                formats.push(copied?);
            }
        }
        Ok(Self {
            owner,
            formats,
            generation: sequence(),
            changed: false,
        })
    }
    pub fn unchanged(&self) -> bool {
        self.generation == sequence()
    }
    fn stage(&mut self, mut data: Vec<Format>) -> Result<()> {
        for key in [
            "CanIncludeInClipboardHistory",
            "CanUploadToCloudClipboard",
            "ExcludeClipboardContentFromMonitorProcessing",
        ] {
            data.push(Format::new(registered(key), &0u32.to_le_bytes())?);
        }
        let _guard = Open::lock(self.owner)?;
        if !self.unchanged() {
            return Err(Problem::Clipboard);
        }
        let result = replace(data);
        self.generation = sequence();
        self.changed = true;
        result
    }
    pub fn text(&mut self, text: &str) -> Result<()> {
        self.stage(vec![text_data(text)?])
    }
    pub fn png(&mut self, png: &[u8]) -> Result<()> {
        let image = Raster::decode(png)?;
        self.stage(image_data(&image, image.bounds(), png)?)
    }
    pub fn restore(&mut self) -> Result<()> {
        if !self.changed {
            return Ok(());
        }
        let _guard = Open::lock(self.owner)?;
        if !self.unchanged() {
            return Err(Problem::Clipboard);
        }
        self.changed = false;
        replace(std::mem::take(&mut self.formats))
    }
}
impl Drop for Backup {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_and_dib_serialize_top_and_bottom_rows_correctly() {
        let mut img = Raster::new(3, 2).unwrap();
        img.bytes[4..8].copy_from_slice(&[20, 40, 90, 0]);
        img.bytes[16..20].copy_from_slice(&[100, 120, 200, 255]);
        let area = rect(1, 0, 1, 2);
        let formats = image_data(&img, area, &img.png_region(area).unwrap()).unwrap();
        let handle = formats[1].1;
        unsafe {
            let p = GlobalLock(handle);
            assert!(!p.is_null());
            let bytes = std::slice::from_raw_parts(p.cast::<u8>(), 48);
            assert_eq!(&bytes[40..], [100, 120, 200, 255, 20, 40, 90, 255]);
            GlobalUnlock(handle);
        }
    }
}
