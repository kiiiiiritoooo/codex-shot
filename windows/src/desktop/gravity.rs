// SPDX-License-Identifier: GPL-3.0-or-later
//! Antigravity desktop only. A CLI chat is a separate history. Never send if
//! the visible conversation, project, attachment or destination cannot be read.
use super::*;
use core_app::route::gravity_chats;
use std::{
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    System::{Com::*, Variant::VARIANT},
    UI::Accessibility::*,
};

type Element = IUIAutomationElement;
pub struct Apartment;
impl Apartment {
    pub fn enter() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|_| Problem::Unavailable)?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn wait<T>(ms: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        if let Some(v) = f() {
            return Some(v);
        }
        if Instant::now() >= end {
            return None;
        }
        thread::sleep(Duration::from_millis(85));
    }
}

fn name(e: &Element) -> Option<String> {
    unsafe { e.CurrentName() }.ok().map(|s| s.to_string())
}
fn value(e: &Element) -> Option<String> {
    unsafe {
        if let Ok(pattern) = e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            && let Ok(s) = pattern.CurrentValue()
        {
            return Some(s.to_string());
        }
        let pat = e
            .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            .ok()?;
        Some(pat.DocumentRange().ok()?.GetText(131073).ok()?.to_string())
    }
}
fn normalized(v: &str) -> String {
    v.replace("\r\n", "\n").trim().to_owned()
}
fn route(url: &str) -> Option<(&str, &str)> {
    let url = url.split(['?', '#']).next()?;
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let (host, path) = rest.split_at(rest.find('/')?);
    let suffix = ["localhost", "127.0.0.1", "[::1]"]
        .into_iter()
        .find_map(|local| host.strip_prefix(local))?;
    if !suffix.is_empty() {
        let port = suffix.strip_prefix(':')?;
        if !port.bytes().all(|b| b.is_ascii_digit()) || port.parse::<u16>().ok()? == 0 {
            return None;
        }
    }
    (path == "/" || path.strip_prefix("/c/").is_some_and(core_app::valid_id))
        .then_some((&url[..url.len() - path.len()], path))
}

// Chromium may expose the URL as the legacy accessible value. Never fall
// back to document text or a link's visible title to identify a conversation.
fn address(element: &Element) -> Option<(String, String)> {
    let raw = unsafe {
        element
            .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                UIA_LegacyIAccessiblePatternId,
            )
            .and_then(|p| p.CurrentValue())
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| {
                element
                    .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                    .and_then(|p| p.CurrentValue())
                    .ok()
            })?
    }
    .to_string();
    let (origin, path) = route(&raw)?;
    Some((origin.into(), path.into()))
}
fn matches_route(element: &Element, origin: &str, path: &str) -> bool {
    address(element).is_some_and(|(o, p)| o == origin && p == path)
}

fn invoke(e: &Element) -> bool {
    unsafe {
        e.CurrentIsEnabled().is_ok_and(|v| v.as_bool())
            && e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .and_then(|p| p.Invoke())
                .is_ok()
    }
}

struct Ui {
    api: IUIAutomation,
    root: Element,
    window: HWND,
    exe: PathBuf,
}

fn find_window(exe: &Path) -> Result<Option<HWND>> {
    let mut matches = platform::windows()
        .into_iter()
        .filter(|w| {
            w.bounds.w >= 400 && w.bounds.h >= 260 && w.exe.canonicalize().is_ok_and(|p| p == exe)
        })
        .map(|w| w.handle);
    let one = matches.next();
    if matches.next().is_some() {
        return Err(Problem::ChatChanged);
    }
    Ok(one)
}

impl Ui {
    fn open(exe: &Path) -> Result<Self> {
        let exe = exe.canonicalize().map_err(|_| Problem::NoClient)?;
        if !exe
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("Antigravity.exe"))
        {
            return Err(Problem::NoClient);
        }
        if find_window(&exe)?.is_none() {
            let _ = std::process::Command::new(&exe)
                .spawn()
                .map_err(|_| Problem::NoClient)?;
        }
        let window = wait(9000, || find_window(&exe).transpose()).ok_or(Problem::Unavailable)??;
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
        wait(1500, || {
            (unsafe { GetForegroundWindow() } == window).then_some(())
        })
        .ok_or(Problem::Unavailable)?;
        let api: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
                .map_err(|_| Problem::Unavailable)?;
        let root = unsafe { api.ElementFromHandle(windows::Win32::Foundation::HWND(window)) }
            .map_err(|_| Problem::Unavailable)?;
        Ok(Self {
            api,
            root,
            window,
            exe,
        })
    }
    fn find(&self, parent: &Element, kind: UIA_CONTROLTYPE_ID) -> Option<Vec<Element>> {
        unsafe {
            let query = self
                .api
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind.0))
                .ok()?;
            let list = parent.FindAll(TreeScope_Descendants, &query).ok()?;
            let n = list.Length().ok()?;
            if !(0..=1200).contains(&n) {
                return None;
            }
            let mut out = Vec::new();
            for i in 0..n {
                out.push(list.GetElement(i).ok()?);
            }
            Some(out)
        }
    }
    fn one(
        &self,
        parent: &Element,
        kind: UIA_CONTROLTYPE_ID,
        filter: impl Fn(&Element) -> bool,
    ) -> Option<Element> {
        let mut matches = self
            .find(parent, kind)?
            .into_iter()
            .filter(|e| filter(e) && unsafe { e.CurrentIsOffscreen() }.is_ok_and(|b| !b.as_bool()));
        let element = matches.next()?;
        matches.next().is_none().then_some(element)
    }
    fn document(&self) -> Option<Element> {
        self.one(&self.root, UIA_DocumentControlTypeId, |d| {
            address(d).is_some()
        })
    }
    fn input(&self, doc: &Element) -> Option<Element> {
        self.one(doc, UIA_EditControlTypeId, |e| {
            name(e).as_deref() == Some("Message input")
        })
    }
    fn composer(&self, edit: &Element) -> Option<Element> {
        let walker = unsafe { self.api.ControlViewWalker() }.ok()?;
        let mut top = edit.clone();
        for _ in 0..7 {
            top = unsafe { walker.GetParentElement(&top) }.ok()?;
            if unsafe { top.CurrentControlType() }.ok()? == UIA_DocumentControlTypeId {
                return None;
            }
            for kind in [UIA_ButtonControlTypeId, UIA_ComboBoxControlTypeId] {
                if self
                    .one(&top, kind, |e| name(e).as_deref() == Some("Add Context"))
                    .is_some()
                {
                    return Some(top);
                }
            }
        }
        None
    }
    fn count(&self, scope: &Element) -> Option<usize> {
        Some(
            self.find(scope, UIA_ImageControlTypeId)?
                .iter()
                .filter(|e| name(e).as_deref() == Some("Image attachment"))
                .count(),
        )
    }
    fn ready(&self, edit: &Element) -> bool {
        if !value(edit).is_some_and(|v| v.trim().is_empty()) {
            return false;
        }
        let Some(scope) = self.composer(edit) else {
            return false;
        };
        self.count(&scope) == Some(0)
            && self
                .find(&scope, UIA_ButtonControlTypeId)
                .is_some_and(|buttons| {
                    buttons.iter().all(|button| {
                        name(button).is_some_and(|label| {
                            !["Remove ", "Stop", "Cancel generation", "Send message"]
                                .iter()
                                .any(|s| label.starts_with(s))
                        })
                    })
                })
    }
    fn project_picker(&self, doc: &Element) -> Option<Element> {
        [UIA_ComboBoxControlTypeId, UIA_ButtonControlTypeId]
            .into_iter()
            .find_map(|k| {
                self.one(doc, k, |e| {
                    name(e).is_some_and(|n| n.starts_with("Select project, current: "))
                })
            })
    }
    fn project_selected(&self, doc: &Element, p: &Project) -> bool {
        self.project_picker(doc).and_then(|e| name(&e))
            == Some(format!("Select project, current: {}", p.label()))
    }
    fn select(&self, doc: &Element, p: &Project) -> bool {
        if self.project_selected(doc, p) {
            return true;
        }
        if !self.project_picker(doc).is_some_and(|e| invoke(&e)) {
            return false;
        }
        let expected = format!("{} Project Settings", p.label());
        let option = wait(1600, || {
            self.one(doc, UIA_MenuItemControlTypeId, |e| {
                name(e).as_ref() == Some(&expected)
            })
        });
        option.is_some_and(|e| invoke(&e))
            && wait(1800, || self.project_selected(doc, p).then_some(())).is_some()
    }
    fn at(&self, edit: &Element, origin: &str, expected: &str, p: &Project) -> bool {
        if unsafe { GetForegroundWindow() } != self.window
            || !unsafe { edit.CurrentHasKeyboardFocus() }.is_ok_and(|v| v.as_bool())
        {
            return false;
        }
        let Some(doc) = self.document() else {
            return false;
        };
        matches_route(&doc, origin, expected)
            && (expected != "/" || self.project_selected(&doc, p))
            && self.input(&doc).is_some_and(|e| {
                unsafe { self.api.CompareElements(&e, edit) }.is_ok_and(|v| v.as_bool())
            })
            && find_window(&self.exe) == Ok(Some(self.window))
    }
    fn paste(&self, edit: &Element) -> bool {
        let key = |vk, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let keys = [
            key(VK_CONTROL, 0),
            key(VK_V, 0),
            key(VK_V, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        unsafe {
            if [VK_MENU, VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL]
                .iter()
                .any(|k| GetAsyncKeyState(*k as i32) < 0)
                || !edit.CurrentHasKeyboardFocus().is_ok_and(|v| v.as_bool())
                || GetForegroundWindow() != self.window
            {
                return false;
            }
            SendInput(4, keys.as_ptr(), std::mem::size_of::<INPUT>() as i32) == 4
        }
    }
}

fn validate(home: &Path, job: &Submission) -> Result<()> {
    let available = gravity_chats(home, &job.target.project)?;
    if let Some(old) = &job.target.chat
        && !available.iter().any(|c| c.id == old.id)
    {
        return Err(Problem::ChatChanged);
    }
    Ok(())
}

pub fn send(owner: HWND, path: &Path, home: &Path, job: &Submission) -> Result<()> {
    job.validate()?;
    if job.target.tool != Tool::Antigravity {
        return Err(Problem::Invalid);
    }
    let _com = Apartment::enter()?;
    validate(home, job)?;
    let ui = Ui::open(path)?;
    let p = &job.target.project;
    let expected = job
        .target
        .chat
        .as_ref()
        .map(|c| format!("/c/{}", c.id))
        .unwrap_or_else(|| "/".into());
    let (doc, input) = wait(5500, || {
        let doc = ui.document()?;
        let edit = ui.input(&doc)?;
        Some((doc, edit))
    })
    .ok_or(Problem::Unavailable)?;
    if !ui.ready(&input) {
        return Err(Problem::Busy);
    }
    let (origin, current) = address(&doc).ok_or(Problem::ChatChanged)?;
    if current != expected {
        let link = ui
            .one(&doc, UIA_HyperlinkControlTypeId, |e| {
                matches_route(e, &origin, &expected)
            })
            .ok_or(Problem::ChatChanged)?;
        if !invoke(&link) {
            return Err(Problem::Unavailable);
        }
    }
    let doc = wait(4500, || {
        ui.document()
            .filter(|e| matches_route(e, &origin, &expected))
    })
    .ok_or(Problem::ChatChanged)?;
    if expected == "/" && !ui.select(&doc, p) {
        return Err(Problem::ProjectChanged);
    }
    let edit = ui.input(&doc).ok_or(Problem::Unavailable)?;
    if !ui.ready(&edit) {
        return Err(Problem::Busy);
    }
    unsafe { edit.SetFocus() }.map_err(|_| Problem::Unavailable)?;
    let at = || ui.at(&edit, &origin, &expected, p);
    wait(1500, || at().then_some(())).ok_or(Problem::Unavailable)?;
    let scope = ui.composer(&edit).ok_or(Problem::Unavailable)?;
    validate(home, job)?;
    let mut clipboard = clipboard::Backup::save(owner)?;
    if !ui.ready(&edit) || !at() {
        return Err(Problem::Busy);
    }
    let exact = || value(&edit).is_some_and(|v| normalized(&v) == normalized(&job.prompt));
    clipboard.text(&job.prompt)?;
    if !clipboard.unchanged()
        || !ui.paste(&edit)
        || wait(2000, || exact().then_some(())).is_none()
        || !at()
        || ui.count(&scope) != Some(0)
    {
        return Err(Problem::Staged);
    }
    clipboard.png(&job.png).map_err(|_| Problem::Staged)?;
    if !clipboard.unchanged()
        || !ui.paste(&edit)
        || wait(4800, || (ui.count(&scope) == Some(1)).then_some(())).is_none()
    {
        return Err(Problem::Staged);
    }
    clipboard.restore().map_err(|_| Problem::Staged)?;
    let send = ui
        .one(&scope, UIA_ButtonControlTypeId, |e| {
            name(e).as_deref() == Some("Send message")
        })
        .ok_or(Problem::Staged)?;
    if validate(home, job).is_err() || !exact() || ui.count(&scope) != Some(1) || !at() {
        return Err(Problem::Staged);
    }
    if !invoke(&send) {
        return Err(Problem::Unknown);
    }
    wait(5000, || {
        let doc = ui.document()?;
        let (host, after) = address(&doc)?;
        if host != origin || after == "/" || (expected != "/" && after != expected) {
            return None;
        }
        let input = ui.input(&doc)?;
        (value(&input)?.trim().is_empty() && ui.count(&ui.composer(&input)?) == Some(0))
            .then_some(())
    })
    .ok_or(Problem::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_are_exact_and_never_derived_from_visible_chat_titles() {
        assert_eq!(
            route("http://localhost:8151/"),
            Some(("http://localhost:8151", "/"))
        );
        assert_eq!(route("https://[::1]/"), Some(("https://[::1]", "/")));
        assert_eq!(
            route("http://127.0.0.1:3000/c/12345678-1111-4222-8222-000000000010?x=1"),
            Some((
                "http://127.0.0.1:3000",
                "/c/12345678-1111-4222-8222-000000000010"
            ))
        );
        for path in [
            "http://localhost/c/foo",
            "http://localhost/chat",
            "http://localhost/c/../../",
            "http://localhost/c/12345678-1111-4222-8222-000000000010/echo",
            "https://example.org/",
            "https://localhost@other.example/",
            "https://localhost:70000/",
            "https://localhost.example/",
            "file://localhost/",
            "/",
            "",
        ] {
            assert_eq!(route(path), None)
        }
    }
}
