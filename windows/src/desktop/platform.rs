// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use core_app::{route, rpc::Client};
use std::{env, mem::size_of, os::windows::ffi::OsStringExt};
use windows_sys::Win32::{
    Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    System::{SystemInformation::GetLocalTime, Threading::*},
    UI::{Controls::Dialogs::*, Shell::*},
};

pub fn date() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}
pub fn stamp() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!(
        "Codex Shot {} {:02}-{:02}-{:02}-{:03}",
        date(),
        t.wHour,
        t.wMinute,
        t.wSecond,
        t.wMilliseconds
    )
}

pub fn special(n: i32) -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let hr = unsafe {
        SHGetFolderPathW(
            null_mut(),
            n,
            null_mut(),
            SHGFP_TYPE_CURRENT as u32,
            buf.as_mut_ptr(),
        )
    };
    (hr == 0)
        .then(|| PathBuf::from(string(&buf)))
        .filter(|p| p.is_absolute())
}

fn directory(k: &str) -> Option<PathBuf> {
    env::var_os(k)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}
pub fn data_root() -> Option<PathBuf> {
    special(CSIDL_LOCAL_APPDATA as i32)
        .or_else(|| directory("LOCALAPPDATA"))
        .map(|p| p.join("Codex Shot"))
}

fn process_path(hwnd: HWND) -> Option<PathBuf> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 2048];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    unsafe { CloseHandle(handle) };
    (ok != 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buf[..len as usize])))
}

pub struct Window {
    pub handle: HWND,
    pub bounds: Rect,
    pub exe: PathBuf,
}
pub fn windows() -> Vec<Window> {
    unsafe extern "system" fn visit(hwnd: HWND, lp: LPARAM) -> i32 {
        // SAFETY: EnumWindows calls us synchronously on the calling thread. The
        // Vec belongs to windows() and is not accessed until EnumWindows returns.
        unsafe {
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return 1;
            }
            let mut hidden = 0u32;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                (&mut hidden as *mut u32).cast(),
                4,
            );
            if hidden != 0 {
                return 1;
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut r as *mut RECT).cast(),
                size_of::<RECT>() as u32,
            ) != 0
                && GetWindowRect(hwnd, &mut r) == 0
            {
                return 1;
            }
            let b = rect(r.left, r.top, r.right - r.left, r.bottom - r.top);
            if b.w < 20 || b.h < 20 {
                return 1;
            }
            if let Some(exe) = process_path(hwnd) {
                let list = &mut *(lp as *mut Vec<Window>);
                list.push(Window {
                    handle: hwnd,
                    bounds: b,
                    exe,
                });
            }
            1
        }
    }
    let mut out: Vec<Window> = vec![];
    unsafe { EnumWindows(Some(visit), (&mut out as *mut Vec<Window>) as LPARAM) };
    out
}

pub fn sources(list: &[Window], desktop: Rect) -> Vec<(Rect, Source)> {
    list.iter()
        .filter_map(|w| {
            let name = w.exe.file_stem()?.to_str()?.to_owned();
            let process = w.exe.file_name()?.to_str()?.to_owned();
            Some((
                w.bounds.translate(-desktop.x, -desktop.y),
                Source { name, process },
            ))
        })
        .collect()
}

pub fn monitor(global: Point) -> Rect {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mon = unsafe {
        MonitorFromPoint(
            POINT {
                x: global.x,
                y: global.y,
            },
            MONITOR_DEFAULTTONEAREST,
        )
    };
    if unsafe { GetMonitorInfoW(mon, &mut info) } == 0 {
        return desktop();
    }
    let r = info.rcWork;
    rect(r.left, r.top, r.right - r.left, r.bottom - r.top)
}
pub fn cursor() -> Point {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) };
    pt(p.x, p.y)
}
pub fn desktop() -> Rect {
    unsafe {
        rect(
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

pub fn execute(file: &str) -> bool {
    let cmd = wide(file);
    (unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            cmd.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as usize)
        > 32
}
pub fn wake(id: &str) -> bool {
    core_app::valid_id(id) && execute(&format!("codex://threads/wake/{id}"))
}
fn association(protocol: &str, kind: ASSOCSTR) -> Option<String> {
    let mut buf = [0; 2048];
    let mut n = buf.len() as u32;
    let hr = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            kind,
            wide(protocol).as_ptr(),
            null(),
            buf.as_mut_ptr(),
            &mut n,
        )
    };
    (hr == 0)
        .then(|| string(&buf))
        .filter(|s| !s.trim().is_empty())
}

pub fn file_dialog(owner: HWND, kind: &str, name: &str, save: bool) -> Option<PathBuf> {
    let mut buf = [0u16; 4096];
    for (dst, v) in buf.iter_mut().zip(name.encode_utf16()) {
        *dst = v
    }
    let filter = wide(&format!("{kind} (*.{kind})\0*.{kind}\0\0"));
    let ext = wide(kind);
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_DONTADDTORECENT
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut dlg)
        } else {
            GetOpenFileNameW(&mut dlg)
        }
    };
    (ok != 0).then(|| PathBuf::from(string(&buf)))
}

#[derive(Clone)]
pub struct Clients {
    pub codex: Option<Client>,
    pub gravity: Option<PathBuf>,
    pub gravity_home: PathBuf,
    pub registered: bool,
}
// npm installs the native payload as a platform-specific optional dependency.
// It may be hoisted beside @openai/codex or nested under it. Never invoke a
// .cmd or .ps1 shim using a shell.
fn npm_executables(prefix: &Path) -> [PathBuf; 3] {
    let openai = prefix.join("node_modules/@openai");
    let package = openai.join("codex");
    [
        package.join("node_modules/@openai/codex-win32-x64"),
        openai.join("codex-win32-x64"),
        package,
    ]
    .map(|base| base.join("vendor/x86_64-pc-windows-msvc/bin/codex.exe"))
}
impl Clients {
    pub fn discover(settings: &Settings, list: &[Window]) -> Self {
        let profile = directory("USERPROFILE")
            .or_else(|| special(CSIDL_PROFILE as i32))
            .unwrap_or_default();
        let appdata = directory("LOCALAPPDATA").unwrap_or_default();
        let dirs = [
            appdata.join("Programs"),
            directory("ProgramFiles").unwrap_or_default(),
            appdata.clone(),
        ];
        let mut cli = vec![PathBuf::from(&settings.codex_exe)];
        let mut gravity = vec![PathBuf::from(&settings.antigravity_exe)];
        let protocol = association("codex", ASSOCSTR_EXECUTABLE)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_file());
        // Packaged app handlers may expose only the registered application name.
        let registered = protocol.is_some()
            || association("codex", ASSOCSTR_FRIENDLYAPPNAME)
                .is_some_and(|name| name.to_lowercase().contains("codex"));
        for dir in &dirs {
            gravity.push(dir.join("Antigravity/Antigravity.exe"));
            gravity.push(dir.join("Google/Antigravity/Antigravity.exe"));
        }
        let mut resources = vec![];
        for path in list.iter().map(|w| &w.exe).chain(protocol.iter()) {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if name == "antigravity.exe" {
                gravity.push(path.clone())
            }
            if (name == "codex.exe" || name == "chatgpt.exe")
                && let Some(parent) = path.parent()
            {
                resources.push(parent.join("resources"));
            }
        }
        for d in &dirs {
            for client in ["Codex", "ChatGPT", "OpenAI/Codex"] {
                resources.push(d.join(client).join("resources"));
            }
        }
        for base in resources {
            for binary in ["codex-cli/bin/codex.exe", "codex.exe", "bin/codex.exe"] {
                cli.push(base.join(binary));
            }
        }
        cli.push(profile.join(".local/bin/codex.exe"));
        if let Some(data) = directory("APPDATA") {
            cli.extend(npm_executables(&data.join("npm")));
        }
        if let Some(prefix) = directory("NPM_CONFIG_PREFIX") {
            cli.extend(npm_executables(&prefix));
        }
        cli.push(appdata.join("Microsoft/WindowsApps/codex.exe"));
        // Do not probe the working directory or spawn a .cmd / shell shim.
        if let Some(path) = env::var_os("PATH") {
            for dir in env::split_paths(&path)
                .filter(|p| p.is_absolute() && !p.to_string_lossy().starts_with(r"\\"))
            {
                if dir.join("codex.cmd").is_file() {
                    cli.extend(npm_executables(&dir));
                }
                let exe = dir.join("codex.exe");
                if protocol.as_deref() != Some(&exe) && !dir.join("resources/app.asar").exists() {
                    cli.push(exe);
                }
            }
        }
        let first = |choices: Vec<PathBuf>| {
            choices.into_iter().find(|f| {
                f.is_absolute()
                    && f.is_file()
                    && f.extension().is_some_and(|s| s.eq_ignore_ascii_case("exe"))
            })
        };
        let docs = special(CSIDL_PERSONAL as i32).unwrap_or_else(|| profile.join("Documents"));
        let home = directory("CODEX_HOME").unwrap_or_else(|| profile.join(".codex"));
        let codex = first(cli)
            .filter(|_| home.is_absolute())
            .map(|exe| Client::new(exe, home, docs));
        Self {
            codex,
            gravity: first(gravity),
            gravity_home: profile.join(".gemini"),
            registered,
        }
    }
    pub fn available(&self, tool: Tool) -> bool {
        match tool {
            Tool::Codex => self.codex.is_some(),
            Tool::Antigravity => self.gravity.is_some(),
        }
    }
    pub fn preferred(&self, choice: Tool) -> Tool {
        if self.usable(choice) {
            choice
        } else if self.usable(Tool::Codex) {
            Tool::Codex
        } else if self.gravity.is_some() {
            Tool::Antigravity
        } else {
            choice
        }
    }
    pub fn usable(&self, tool: Tool) -> bool {
        self.available(tool) && (tool != Tool::Codex || self.registered)
    }
    pub fn projects(&self, tool: Tool) -> Result<Vec<Project>> {
        match tool {
            Tool::Codex => self.codex.as_ref().ok_or(Problem::NoClient)?.projects(),
            Tool::Antigravity => route::gravity_projects(&self.gravity_home),
        }
    }
    pub fn chats(&self, tool: Tool, p: &Project) -> Result<Vec<Chat>> {
        match tool {
            Tool::Codex => self.codex.as_ref().ok_or(Problem::NoClient)?.chats(p),
            Tool::Antigravity => route::gravity_chats(&self.gravity_home, p),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_npm_cli_is_discoverable_without_executing_a_shell() {
        let prefix = Path::new(r"C:\Example User\npm");
        let paths = npm_executables(prefix);
        for package in [
            "codex/node_modules/@openai/codex-win32-x64",
            "codex-win32-x64",
            "codex",
        ] {
            let file = prefix
                .join("node_modules/@openai")
                .join(package)
                .join("vendor/x86_64-pc-windows-msvc/bin/codex.exe");
            assert!(paths.contains(&file));
        }
        assert!(
            paths
                .iter()
                .all(|p| p.is_absolute() && p.ends_with("bin/codex.exe"))
        );
    }
}
