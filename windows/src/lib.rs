// SPDX-License-Identifier: GPL-3.0-or-later
//! Reusable Windows capture, annotation and desktop-routing logic.

pub mod capture;
pub mod route;
pub mod rpc;

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const MAX_PNG: usize = 20 * 1024 * 1024;
pub const GENERAL: &str = "outside-of-project";
pub type Result<T> = std::result::Result<T, Problem>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Invalid,
    Oversize,
    Io,
    Capture,
    NoClient,
    Protocol,
    Timeout,
    Rejected,
    ProjectChanged,
    ChatChanged,
    Unknown,
    Wake,
    Busy,
    Staged,
    Clipboard,
    Unavailable,
    NotFound,
    Empty,
    TooLong,
    Hotkey,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    #[default]
    Codex,
    Antigravity,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub roots: Vec<String>,
}

impl Project {
    pub fn general() -> Self {
        Self {
            id: GENERAL.to_owned(),
            ..Self::default()
        }
    }
    pub fn is_general(&self) -> bool {
        self.id == GENERAL
    }
    pub fn label(&self) -> &str {
        if self.is_general() {
            "No Project"
        } else {
            &self.name
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub cwd: String,
    pub updated: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub tool: Tool,
    pub project: Project,
    pub chat: Option<Chat>,
}

impl Target {
    pub fn new(tool: Tool) -> Self {
        Self {
            tool,
            project: Project::general(),
            chat: None,
        }
    }
    pub fn change_project(&mut self, p: Project) {
        if self.project != p {
            self.project = p;
            self.chat = None;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub process: String,
}

pub fn with_source(text: &str, source: Option<&Source>, label: &str) -> String {
    let text = text.trim();
    if let Some(s) = source.filter(|s| !s.name.trim().is_empty()) {
        let line = |x: &str| {
            x.chars()
                .filter(|c| !c.is_control())
                .take(100)
                .collect::<String>()
        };
        format!(
            "{text}\n\n{label}: {} ({})",
            line(&s.name),
            line(&s.process)
        )
    } else {
        text.to_owned()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    System,
    English,
    #[default]
    Simplified,
    Traditional,
    Russian,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tool: Tool,
    pub language: Language,
    pub include_source: bool,
    pub shortcut: u8,
    pub delay: u8,
    pub codex: String,
    pub antigravity: String,
    pub codex_exe: String,
    pub antigravity_exe: String,
    pub start_hidden: bool,
    pub archive: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tool: Tool::Codex,
            language: Language::default(),
            include_source: true,
            shortcut: 0,
            delay: 0,
            codex: GENERAL.into(),
            antigravity: GENERAL.into(),
            codex_exe: String::new(),
            antigravity_exe: String::new(),
            start_hidden: false,
            archive: false,
        }
    }
}

impl Settings {
    pub fn load(file: &Path) -> Self {
        let mut cfg: Self = fs::metadata(file)
            .ok()
            .filter(|s| s.len() < 65_536)
            .and_then(|_| fs::read(file).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if cfg.shortcut > 3 {
            cfg.shortcut = 0;
        }
        if ![0, 3, 5, 10].contains(&cfg.delay) {
            cfg.delay = 0;
        }
        cfg
    }
    pub fn save(&self, file: &Path) -> Result<()> {
        fs::create_dir_all(file.parent().ok_or(Problem::Io)?).map_err(|_| Problem::Io)?;
        let tmp = file.with_extension("tmp");
        fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).map_err(|_| Problem::Io)?,
        )
        .and_then(|_| fs::rename(&tmp, file))
        .map_err(|_| Problem::Io)
    }
    pub fn last_project(&self, tool: Tool) -> &str {
        match tool {
            Tool::Codex => &self.codex,
            Tool::Antigravity => &self.antigravity,
        }
    }
    pub fn remember(&mut self, target: &Target) {
        match target.tool {
            Tool::Codex => self.codex.clone_from(&target.project.id),
            Tool::Antigravity => self.antigravity.clone_from(&target.project.id),
        }
    }
}

pub struct Submission {
    pub target: Target,
    pub prompt: String,
    pub png: Vec<u8>,
}

impl Submission {
    pub fn validate(&self) -> Result<()> {
        if self.png.len() > MAX_PNG {
            return Err(Problem::Oversize);
        }
        if self.prompt.trim().is_empty()
            || self.prompt.len() > 128 * 1024
            || !self.png.starts_with(b"\x89PNG\r\n\x1a\n")
            || self.png.len() < 33
        {
            return Err(Problem::Invalid);
        }
        if let Some(chat) = &self.target.chat
            && !valid_id(&chat.id)
        {
            return Err(Problem::ChatChanged);
        }
        Ok(())
    }
}

pub fn valid_id(id: &str) -> bool {
    uuid::Uuid::try_parse(id).is_ok_and(|u| !u.is_nil() && u.to_string() == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chinese_on_first_launch_and_explicit_language_survives_restart() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let file = dir.join("settings.json");
        let mut cfg = Settings::load(&file);
        assert_eq!(cfg.language, Language::Simplified);
        assert_eq!(Language::default(), cfg.language);
        assert_eq!(
            serde_json::from_str::<Settings>(r#"{"archive":true}"#)
                .unwrap()
                .language,
            Language::Simplified
        );
        for language in [Language::English, Language::System, Language::Simplified] {
            cfg.language = language;
            cfg.save(&file).unwrap();
            assert_eq!(Settings::load(&file).language, language);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn remember_only_routing_per_tool() {
        let mut cfg = Settings::default();
        let mut t = Target::new(Tool::Antigravity);
        t.chat = Some(Chat {
            name: "private message".into(),
            ..Chat::default()
        });
        t.change_project(Project {
            id: "new".into(),
            ..Project::default()
        });
        assert!(t.chat.is_none());
        cfg.remember(&t);
        assert_eq!(cfg.last_project(Tool::Codex), GENERAL);
        assert_eq!(cfg.last_project(t.tool), "new");
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let file = dir.join("settings.json");
        cfg.save(&file).unwrap();
        cfg.language = Language::Traditional;
        cfg.save(&file).unwrap();
        assert_eq!(cfg, Settings::load(&file));
        assert!(
            !fs::read_to_string(&file)
                .unwrap()
                .contains("private message")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn source_is_optional_and_limited_to_a_single_line() {
        let source = Source {
            name: "Messages\n".into(),
            process: "Messages.exe".into(),
        };
        assert_eq!(with_source("  test ", None, "From"), "test");
        assert_eq!(
            with_source(" test ", Some(&source), "From"),
            "test\n\nFrom: Messages (Messages.exe)"
        );
    }
}
