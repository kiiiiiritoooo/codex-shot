// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::{collections::HashMap, sync::OnceLock};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

const MESSAGES: &str = include_str!("../../i18n/messages.tsv");
type Catalog = HashMap<&'static str, [&'static str; 3]>;
pub const LANGUAGES: [Language; 5] = [
    Language::System,
    Language::English,
    Language::Simplified,
    Language::Traditional,
    Language::Russian,
];
pub fn lang_name(lang: Language, l: Language) -> &'static str {
    match lang {
        Language::System => tr(l, "System"),
        Language::English => "English",
        Language::Simplified => "简体中文",
        Language::Traditional => "繁體中文",
        Language::Russian => "Русский",
    }
}
pub fn effective(lang: Language) -> Language {
    if lang != Language::System {
        return lang;
    }
    let id = unsafe { GetUserDefaultUILanguage() };
    match id {
        0x0404 | 0x0c04 | 0x1404 => Language::Traditional,
        _ if id & 1023 == 4 => Language::Simplified,
        _ if id & 1023 == 25 => Language::Russian,
        _ => Language::English,
    }
}
pub fn tr(lang: Language, key: &'static str) -> &'static str {
    static TABLE: OnceLock<Catalog> = OnceLock::new();
    let col = match effective(lang) {
        Language::Simplified => 0,
        Language::Traditional => 1,
        Language::Russian => 2,
        _ => return key,
    };
    let map = TABLE.get_or_init(|| {
        MESSAGES
            .lines()
            .map(|s| {
                let mut fields = s.split('\t');
                let key = fields.next().unwrap();
                (key, std::array::from_fn(|_| fields.next().unwrap()))
            })
            .collect()
    });
    map.get(key).map_or(key, |translations| translations[col])
}
pub fn message(l: Language, e: Problem) -> &'static str {
    tr(
        l,
        match e {
            Problem::Invalid => "Select a region and type a request first.",
            Problem::Oversize => "The image exceeds the size limit. Select a smaller region.",
            Problem::Io => "Could not read or write the selected file.",
            Problem::Capture => "Capture failed. Check the display and try again.",
            Problem::NoClient => "Select an installed AI client in Settings.",
            Problem::Protocol => "Check the Codex CLI version and login.",
            Problem::Timeout => "No response from the desktop client.",
            Problem::Rejected => {
                "Codex declined the request. Check the client version and account."
            }
            Problem::ProjectChanged => "Project changed or ambiguous. Select it again.",
            Problem::ChatChanged => "Chat changed or cannot be verified. Check the desktop app.",
            Problem::Unknown => "Delivery uncertain. Check the chat before sending again.",
            Problem::Wake => "Queued. Open Codex to continue. Do not send again.",
            Problem::Busy => "Finish the current task or draft in Antigravity first.",
            Problem::Staged => "Draft may be staged. Review it in Antigravity.",
            Problem::Clipboard => "Clipboard busy or cannot be restored safely.",
            Problem::Unavailable => {
                "This feature is unavailable. Check the app and system settings."
            }
            Problem::NotFound => "No readable text or code found.",
            Problem::Empty => "The selection is empty.",
            Problem::TooLong => "Capture limit reached.",
            Problem::Hotkey => "Shortcut in use. Pick another combination.",
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_complete_catalogs() {
        let mut keys = std::collections::HashSet::new();
        for s in MESSAGES.lines() {
            let fields: Vec<_> = s.split('\t').collect();
            assert_eq!(fields.len(), 4);
            assert!(fields.iter().all(|x| !x.is_empty()));
            assert!(keys.insert(fields[0]));
            assert_eq!(tr(Language::Traditional, fields[0]), fields[2]);
        }
    }
}
