// SPDX-License-Identifier: GPL-3.0-or-later
mod app;
mod clipboard;
mod editor;
mod events;
mod gdi;
mod gravity;
mod media;
mod native;
mod paint;
mod platform;
mod text;

use codex_shot_windows as core_app;
use core_app::capture::{Point, Raster, Rect, pt, rect};
use core_app::{
    Chat, Language, Problem, Project, Result, Settings, Source, Submission, Target, Tool,
};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub(super) fn string(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|b| *b == 0).unwrap_or(buf.len())])
}
pub fn run() {
    if let Err(e) = events::start() {
        native::alert(null_mut(), Language::default(), e)
    }
}
