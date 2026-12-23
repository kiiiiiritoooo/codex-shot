// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::{fs::File, io::BufWriter, time::Instant};
use windows::{
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};

pub fn ocr(image: &Raster) -> Result<String> {
    fn run(image: &Raster) -> windows::core::Result<String> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(&image.bytes)?;
        let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            image.w,
            image.h,
            BitmapAlphaMode::Ignore,
        )?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let lines = result.Lines()?;
        let mut text = Vec::new();
        for line in lines {
            text.push(line.Text()?.to_string());
        }
        Ok(text.join("\r\n"))
    }
    let max = OcrEngine::MaxImageDimension().map_err(|_| Problem::Unavailable)? as i32;
    if image.w > max || image.h > max {
        return Err(Problem::Oversize);
    }
    let s = run(image).map_err(|_| Problem::Unavailable)?;
    if s.trim().is_empty() {
        Err(Problem::NotFound)
    } else {
        Ok(s)
    }
}

// Keep the previous file intact if a recording is stopped before the first
// frame or a write fails. The staging file lives on the destination volume.
struct PendingFile {
    temporary: PathBuf,
    destination: PathBuf,
}
impl PendingFile {
    fn create(path: &Path) -> Result<(Self, File)> {
        let temporary = path.with_file_name(format!(".codex-shot-{}.part", uuid::Uuid::new_v4()));
        let file = File::create_new(&temporary).map_err(|_| Problem::Io)?;
        Ok((
            Self {
                temporary,
                destination: path.into(),
            },
            file,
        ))
    }
    fn commit(self) -> Result<()> {
        std::fs::rename(&self.temporary, &self.destination).map_err(|_| Problem::Io)
    }
}
impl Drop for PendingFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.temporary);
    }
}

pub fn save_png(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let (pending, mut file) = PendingFile::create(path)?;
    file.write_all(bytes).map_err(|_| Problem::Io)?;
    drop(file);
    pending.commit()
}

/// Stream frames to disk. Capture never builds an in-memory movie.
pub struct Movie {
    writer: gif::Encoder<BufWriter<File>>,
    output: PendingFile,
    has_frame: bool,
    last: Instant,
}
impl Movie {
    pub fn start(path: &Path, r: Rect) -> Result<Self> {
        if r.area() <= 0 || r.area() > 4_194_304 || r.w > 8192 || r.h > 8192 {
            return Err(Problem::Oversize);
        }
        let (output, file) = PendingFile::create(path)?;
        let mut writer = gif::Encoder::new(BufWriter::new(file), r.w as u16, r.h as u16, &[])
            .map_err(|_| Problem::Io)?;
        writer
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|_| Problem::Io)?;
        Ok(Self {
            writer,
            output,
            has_frame: false,
            last: Instant::now(),
        })
    }
    pub fn append(&mut self, r: &Raster) -> Result<()> {
        let mut f = gif::Frame::from_rgb_speed(r.w as u16, r.h as u16, &r.rgb(), 20);
        f.delay = (self.last.elapsed().as_millis() / 10).clamp(10, 65535) as u16;
        self.last = Instant::now();
        self.writer.write_frame(&f).map_err(|_| Problem::Io)?;
        self.has_frame = true;
        Ok(())
    }
    pub fn finish(self) -> Result<()> {
        use std::io::Write;
        if !self.has_frame {
            return Err(Problem::Empty);
        }
        let mut buf = self.writer.into_inner().map_err(|_| Problem::Io)?;
        buf.flush().map_err(|_| Problem::Io)?;
        drop(buf);
        self.output.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_movie_preserves_the_existing_file_and_removes_partial_data() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("existing.gif");
        std::fs::write(&file, b"old").unwrap();
        let movie = Movie::start(&file, rect(0, 0, 32, 32)).unwrap();
        assert_eq!(movie.finish(), Err(Problem::Empty));
        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let png = dir.join("copy.png");
        save_png(&png, b"one").unwrap();
        save_png(&png, b"two").unwrap();
        assert_eq!(std::fs::read(&png).unwrap(), b"two");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn recording_streams_two_frames_without_desktop_access() {
        let file = std::env::temp_dir().join(format!("{}.gif", uuid::Uuid::new_v4()));
        let mut img = Raster::new(16, 12).unwrap();
        let mut movie = Movie::start(&file, img.bounds()).unwrap();
        movie.append(&img).unwrap();
        img.bytes.fill(255);
        movie.append(&img).unwrap();
        movie.finish().unwrap();
        let mut reader = gif::DecodeOptions::new()
            .read_info(File::open(&file).unwrap())
            .unwrap();
        assert_eq!(reader.width(), 16);
        assert!(reader.read_next_frame().unwrap().is_some());
        assert!(reader.read_next_frame().unwrap().is_some());
        assert!(reader.read_next_frame().unwrap().is_none());
        drop(reader);
        std::fs::remove_file(file).unwrap();
    }
}
