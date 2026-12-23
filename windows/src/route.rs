// SPDX-License-Identifier: GPL-3.0-or-later
//! Read only the two clients' routing indexes. Never query chat bodies or credentials.
use crate::{Chat, GENERAL, Problem, Project, Result, valid_id};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::Duration;

fn open_index(file: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| Problem::Unavailable)?;
    db.busy_timeout(Duration::from_millis(350))
        .map_err(|_| Problem::Unavailable)?;
    Ok(db)
}

pub fn str_field<'a>(obj: &'a Value, k: &str) -> &'a str {
    obj.get(k).and_then(Value::as_str).unwrap_or_default()
}
fn flag(obj: &Value, k: &str) -> bool {
    obj[k].as_bool().unwrap_or(false)
}

fn norm(raw: &str) -> String {
    let s = raw.trim_end_matches(['\\', '/']).replace('\\', "/");
    s.strip_prefix("//?/").unwrap_or(&s).to_lowercase()
}

// A Windows client can expand an 8.3 path or return a verbatim directory.
// Resolve aliases only for local drives. Never probe network shares here.
pub fn same_directory(a: &str, b: &str) -> bool {
    if !absolute(a) || !absolute(b) {
        return false;
    }
    let (left, right) = (norm(a), norm(b));
    if left == right {
        return true;
    }
    #[cfg(windows)]
    if left.as_bytes().get(1) == Some(&b':') && right.as_bytes().get(1) == Some(&b':') {
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_FLAG_BACKUP_SEMANTICS,
            GetFileInformationByHandle,
        };
        // String canonicalization can preserve the short alias. Compare the
        // directory identities while both handles are open instead.
        let identify = |path: &str| {
            let file = fs::OpenOptions::new()
                .access_mode(0)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(path)
                .ok()?;
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
                || info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0
                || (info.nFileIndexLow == 0 && info.nFileIndexHigh == 0)
            {
                return None;
            }
            Some((
                file,
                (
                    info.dwVolumeSerialNumber,
                    info.nFileIndexHigh,
                    info.nFileIndexLow,
                ),
            ))
        };
        if let (Some((_a, first)), Some((_b, second))) = (identify(a), identify(b)) {
            return first == second;
        }
    }
    false
}

pub fn absolute(s: &str) -> bool {
    let b = s.as_bytes();
    !s.contains('\0')
        && !s.split(['\\', '/']).any(|c| c == "..")
        && ((b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b"/\\".contains(&b[2]))
            || (s.starts_with(r"\\")
                && !s.starts_with(r"\\.\")
                && !s.starts_with(r"\\?\GLOBALROOT"))
            || (!cfg!(windows) && s.starts_with('/')))
}

pub fn add_project(items: &mut Vec<Project>, row: &Value) {
    let id = str_field(row, "id");
    let roots: Vec<String> = row["roots"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| str_field(v, "path"))
        .filter(|r| absolute(r))
        .map(str::to_owned)
        .collect();
    if id.is_empty() || items.iter().any(|p| p.id == id) || roots.is_empty() {
        return;
    }
    let mut name = str_field(row, "name").trim();
    if name.is_empty() {
        name = roots[0].rsplit(['\\', '/']).next().unwrap_or(&roots[0]);
    }
    items.push(Project {
        id: id.to_string(),
        name: name.to_string(),
        roots,
    });
}

pub fn check_project(all: &[Project], p: &Project) -> Result<()> {
    if !all.contains(p)
        || (!p.is_general() && !p.roots.first().is_some_and(|s| Path::new(s).is_dir()))
    {
        return Err(Problem::ProjectChanged);
    }
    Ok(())
}

#[derive(Default)]
pub struct Index {
    mapped: HashMap<String, String>,
    general: HashSet<String>,
    roots: HashMap<String, String>,
}

impl Index {
    pub fn load(home: &Path, projects: &[Project]) -> Result<Self> {
        let mut index = Self::default();
        for p in projects {
            for root in &p.roots {
                index
                    .roots
                    .entry(norm(root))
                    .and_modify(|x| {
                        if *x != p.id {
                            x.clear()
                        }
                    })
                    .or_insert_with(|| p.id.clone());
            }
        }
        let file = home.join(".codex-global-state.sqlite");
        if !file.try_exists().map_err(|_| Problem::Unavailable)? {
            return Ok(index);
        }
        let db = open_index(&file)?;
        let mut q=db.prepare("SELECT key, CAST(value AS TEXT) FROM settings WHERE scope='global' AND key IN ('thread-project-assignments','app-server-project-id-by-legacy-project-id-by-host','local-projects','projectless-thread-ids')")
            .map_err(|_|Problem::Unavailable)?;
        let mut obj = serde_json::json!({});
        let result = q
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|_| Problem::Unavailable)?;
        for entry in result {
            let (key, raw) = entry.map_err(|_| Problem::Unavailable)?;
            let data: Value = serde_json::from_str(&raw).map_err(|_| Problem::Unavailable)?;
            if key == "projectless-thread-ids" {
                let ids = data.as_array().ok_or(Problem::Unavailable)?;
                index
                    .general
                    .extend(ids.iter().filter_map(Value::as_str).map(str::to_owned));
            } else if data.is_object() {
                obj[key] = data
            } else {
                return Err(Problem::Unavailable);
            }
        }
        let host = format!("local:{}", home.display());
        let all = &obj["app-server-project-id-by-legacy-project-id-by-host"];
        let mut mapping = all[&host].as_object().cloned().unwrap_or_default();
        if let Some(local) = obj["local-projects"].as_object() {
            for (id, raw) in local {
                if mapping.contains_key(id) {
                    continue;
                }
                let roots: Vec<_> = raw["rootPaths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(norm)
                    .collect();
                if let Some(p) = projects.iter().find(|p| {
                    !p.is_general()
                        && p.roots.iter().map(|r| norm(r)).eq(roots.iter().cloned())
                        && roots.first().and_then(|r| index.roots.get(r)) == Some(&p.id)
                }) {
                    mapping.insert(id.clone(), Value::String(p.id.clone()));
                }
            }
        }
        if let Some(threads) = obj["thread-project-assignments"].as_object() {
            for (thread, item) in threads {
                let old = str_field(item, "projectId");
                let id = if item["projectKind"] == "local" {
                    mapping.get(old).and_then(Value::as_str).unwrap_or(old)
                } else {
                    ""
                };
                index.mapped.insert(thread.clone(), id.to_string());
            }
        }
        Ok(index)
    }
    pub fn assigned<'a>(&'a self, p: &'a Project) -> impl Iterator<Item = &'a str> {
        self.mapped
            .iter()
            .filter(move |(_, v)| **v == p.id)
            .map(|(id, _)| id.as_str())
            .filter(|id| valid_id(id))
    }
    pub fn accepts(&self, p: &Project, row: &Value) -> bool {
        let id = str_field(row, "id");
        let cwd = str_field(row, "cwd");
        if !valid_id(id)
            || flag(row, "ephemeral")
            || flag(row, "archived")
            || !str_field(row, "parentThreadId").is_empty()
            || !str_field(row, "attachedToThreadId").is_empty()
            || row["canAcceptDirectInput"] == false
            || !absolute(cwd)
        {
            return false;
        }
        let cwd = norm(cwd);
        let assigned = self.mapped.get(id);
        if p.is_general() {
            return row.get("projectId") == Some(&Value::Null)
                && assigned.is_none()
                && (self.general.contains(id)
                    || !self.roots.keys().any(|root| {
                        cwd == *root || cwd.strip_prefix(root).is_some_and(|s| s.starts_with('/'))
                    }));
        }
        if self.general.contains(id) || assigned.is_some_and(|v| *v != p.id) {
            return false;
        }
        if let Some(server) = row["projectId"].as_str() {
            return server == p.id;
        }
        assigned.is_some() || self.roots.get(&cwd) == Some(&p.id)
    }
}

pub fn chat(row: &Value) -> Chat {
    let id = str_field(row, "id").to_owned();
    let title = [str_field(row, "name"), str_field(row, "preview"), &id]
        .into_iter()
        .find(|v| !v.trim().is_empty())
        .unwrap_or_default();
    let name = title
        .chars()
        .take(240)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    Chat {
        id,
        name,
        cwd: str_field(row, "cwd").into(),
        updated: row["updatedAt"].as_i64().unwrap_or_default(),
    }
}

pub fn check_created(row: &Value, id: &str, project: &Project, cwd: &str) -> Result<()> {
    let correct = if project.is_general() {
        row.get("projectId") == Some(&Value::Null)
    } else {
        row["projectId"] == project.id
    };
    if !correct
        || !valid_id(id)
        || row["id"] != id
        || !same_directory(str_field(row, "cwd"), cwd)
        || flag(row, "archived")
        || flag(row, "ephemeral")
        || row["canAcceptDirectInput"] == false
    {
        return Err(Problem::ChatChanged);
    }
    Ok(())
}

fn resources(value: &Value, paths: &mut Vec<String>) {
    match value {
        Value::Array(a) => a.iter().for_each(|v| resources(v, paths)),
        Value::Object(a) => a.values().for_each(|v| resources(v, paths)),
        Value::String(s) => {
            let path = s.strip_prefix("file:///").unwrap_or(s);
            if absolute(path) && !paths.iter().any(|p| p == path) {
                paths.push(path.to_string());
            }
        }
        _ => (),
    }
}
pub fn gravity_projects(root: &Path) -> Result<Vec<Project>> {
    let dir = root.join("config/projects");
    let mut out = vec![Project::general()];
    if !dir.try_exists().map_err(|_| Problem::Unavailable)? {
        return Ok(out);
    }
    for f in fs::read_dir(dir)
        .map_err(|_| Problem::Unavailable)?
        .flatten()
    {
        let path = f.path();
        if path.extension().is_none_or(|e| e != "json")
            || !f.file_type().is_ok_and(|t| t.is_file())
            || !f.metadata().is_ok_and(|m| m.len() <= 2 * 1024 * 1024)
        {
            continue;
        }
        let Some(v) = fs::read(&path)
            .ok()
            .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
        else {
            continue;
        };
        let id = str_field(&v, "id");
        let name = str_field(&v, "name").trim();
        if name.is_empty()
            || id.is_empty()
            || id == GENERAL
            || v.get("sidecar").is_some()
            || flag(&v, "archived")
            || flag(&v, "deleted")
            || path.file_stem().and_then(|x| x.to_str()) != Some(id)
        {
            continue;
        }
        let mut roots = Vec::new();
        resources(&v["projectResources"], &mut roots);
        out.push(Project {
            id: id.into(),
            name: name.into(),
            roots,
        });
    }
    out[1..].sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(out)
}

pub fn gravity_chats(root: &Path, p: &Project) -> Result<Vec<Chat>> {
    let all = gravity_projects(root)?;
    if !all.contains(p) || all.iter().filter(|j| j.label() == p.label()).count() != 1 {
        return Err(Problem::ProjectChanged);
    }
    let file = root.join("antigravity/conversation_summaries.db");
    if !file.try_exists().map_err(|_| Problem::Unavailable)? {
        return Ok(vec![]);
    }
    let db = open_index(&file)?;
    let mut sql=String::from("SELECT conversation_id, title, CAST(strftime('%s',substr(last_modified_time,1,19)) AS INTEGER)
        FROM conversation_summaries WHERE project_id=?1 AND COALESCE(parent_conversation_id,'')=''
        AND COALESCE(nesting_depth,0)=0 AND COALESCE(not_fully_idle,0)=0 AND COALESCE(killed,0)=0
        AND status='CASCADE_RUN_STATUS_IDLE' AND app_data_dir='antigravity' AND length(trim(title))>0 ");
    if db
        .prepare("SELECT conversation_id, archived FROM conversations_fts LIMIT 0")
        .is_ok()
    {
        sql.push_str("AND conversation_id NOT IN (SELECT conversation_id FROM conversations_fts WHERE archived<>0 AND conversation_id IS NOT NULL) ");
    }
    sql.push_str("ORDER BY last_modified_time DESC LIMIT 500");
    let mut q = db.prepare(&sql).map_err(|_| Problem::Unavailable)?;
    let items = q
        .query_map([&p.id], |r| {
            Ok(Chat {
                id: r.get(0)?,
                name: r.get(1)?,
                cwd: String::new(),
                updated: r.get::<_, Option<i64>>(2)?.unwrap_or(0),
            })
        })
        .map_err(|_| Problem::Unavailable)?;
    let mut out = vec![];
    for r in items {
        let chat = r.map_err(|_| Problem::Unavailable)?;
        if valid_id(&chat.id) {
            out.push(chat)
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const ID: &str = "12345678-1111-4222-8222-000000000010";

    fn temp() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn projects() -> Vec<Project> {
        let mut all = vec![Project::general()];
        add_project(
            &mut all,
            &json!({"id":"team","name":"One","roots":[{"path":"C:\\Code\\One"}]}),
        );
        add_project(
            &mut all,
            &json!({"id":"other","name":"Two","roots":[{"path":"D:\\Two"}]}),
        );
        all
    }
    #[test]
    fn directory_matching_keeps_folders_distinct() {
        assert!(same_directory(r"C:\Demo\Work\", r"\\?\C:\Demo\Work"));
        assert!(same_directory(r"D:\Users\Demo", "d:/users/demo"));
        assert!(!same_directory("work", "work"));
        assert!(!same_directory(r"C:\Test\..\Demo", r"C:\Demo"));
        assert!(!same_directory(r"C:\Demo\One", r"C:\Demo\Two"));
    }
    #[cfg(windows)]
    #[test]
    fn native_short_and_canonical_names_match_only_the_same_folder() {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
        let dir = temp();
        let long = dir.join("Sample Workspace with spaces");
        let other = dir.join("Sample Workspace with spaces 2");
        fs::create_dir(&long).unwrap();
        fs::create_dir(&other).unwrap();
        let source: Vec<_> = long.as_os_str().encode_wide().chain([0]).collect();
        let mut buf = vec![0; 32768];
        let n = unsafe { GetShortPathNameW(source.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
        assert!(n > 0 && (n as usize) < buf.len());
        let short = String::from_utf16(&buf[..n as usize]).unwrap();
        let actual = fs::canonicalize(&long).unwrap();
        assert!(same_directory(&short, actual.to_str().unwrap()));
        assert!(same_directory(
            long.join(".").to_str().unwrap(),
            actual.to_str().unwrap()
        ));
        assert!(!same_directory(&short, other.to_str().unwrap()));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn never_confuse_general_with_project_or_children() {
        let dir = temp();
        let mut all = projects();
        let i = Index::load(&dir, &all).unwrap();
        let mut r = json!({"id":ID,"projectId":null,"cwd":"c:/code/ONE"});
        assert!(i.accepts(&all[1], &r));
        assert!(!i.accepts(&all[0], &r));
        r["cwd"] = json!("C:/code/one/src");
        assert!(!i.accepts(&all[0], &r));
        r["cwd"] = json!("C:/Code/OneMore");
        assert!(i.accepts(&all[0], &r));
        for (field, value) in [
            ("ephemeral", json!(true)),
            ("archived", json!(true)),
            ("parentThreadId", json!(ID)),
            ("canAcceptDirectInput", json!(false)),
        ] {
            let mut bad = r.clone();
            bad[field] = value;
            assert!(!i.accepts(&all[0], &bad));
        }
        all[2].roots = all[1].roots.clone();
        r["cwd"] = json!("c:/code/one");
        assert!(!Index::load(&dir, &all).unwrap().accepts(&all[1], &r));
        fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn moved_threads_prefer_explicit_metadata() {
        let dir = temp();
        let all = projects();
        let db = Connection::open(dir.join(".codex-global-state.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE settings(scope TEXT, key TEXT,value BLOB);")
            .unwrap();
        let r = json!({"id":ID,"projectId":null,"cwd":"c:/code/one"});
        db.execute(
            "INSERT INTO settings VALUES ('global','thread-project-assignments',?1)",
            [json!({ID:{"projectId":"other","projectKind":"local"}})
                .to_string()
                .as_bytes()],
        )
        .unwrap();
        let i = Index::load(&dir, &all).unwrap();
        assert!(i.accepts(&all[2], &r));
        assert!(!i.accepts(&all[1], &r));
        db.execute("DELETE FROM settings", []).unwrap();
        db.execute(
            "INSERT INTO settings VALUES ('global','projectless-thread-ids',?1)",
            [json!([ID]).to_string()],
        )
        .unwrap();
        let i = Index::load(&dir, &all).unwrap();
        assert!(i.accepts(&all[0], &r));
        assert!(!i.accepts(&all[1], &r));
        drop(db);
        fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn gravity_rejects_duplicate_names_archived_running_and_nested_rows() {
        let root = temp();
        let folder = root.join("config/projects");
        fs::create_dir_all(&folder).unwrap();
        for (id, name) in [("a", "Shared"), ("b", "Shared"), ("hidden", "Off")] {
            fs::write(
                folder.join(format!("{id}.json")),
                json!({"id":id,"name":name,"deleted":id=="hidden"}).to_string(),
            )
            .unwrap();
        }
        let items = gravity_projects(&root).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(
            gravity_chats(&root, &items[1]),
            Err(Problem::ProjectChanged)
        );
        fs::remove_file(folder.join("b.json")).unwrap();
        fs::create_dir(root.join("antigravity")).unwrap();
        let db = Connection::open(root.join("antigravity/conversation_summaries.db")).unwrap();
        db.execute_batch("CREATE TABLE conversation_summaries(conversation_id,title,last_modified_time,project_id,parent_conversation_id,nesting_depth,not_fully_idle,killed,status,app_data_dir);
            CREATE TABLE conversations_fts(conversation_id,archived);").unwrap();
        for n in 0..5 {
            let id = format!("12345678-1111-4222-8222-00000000001{n}");
            db.execute("INSERT INTO conversation_summaries VALUES (?1,'Title','2025-01-05T11:12:33','a','',?2,?3,?4,'CASCADE_RUN_STATUS_IDLE','antigravity')",
                rusqlite::params![id,n==1,n==2,n==3]).unwrap();
            if n == 4 {
                db.execute("INSERT INTO conversations_fts VALUES (?1,1)", [id])
                    .unwrap();
            }
        }
        assert_eq!(
            gravity_chats(&root, &items[1])
                .unwrap()
                .iter()
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            [ID]
        );
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
}
