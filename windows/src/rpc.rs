// SPDX-License-Identifier: GPL-3.0-or-later
//! A short-lived app-server client. The desktop remains the owner of queued turns.
use crate::route::{self, Index, str_field};
use crate::{Chat, Problem, Project, Result, Submission, Tool};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::{Duration, Instant};
use std::{fs, thread};

const DEADLINE: Duration = Duration::from_secs(20);
const MAX_RESPONSE: u64 = 64 * 1024 * 1024;
const PREFIX: &str = "data:image/png;base64,";

struct Rpc {
    child: Child,
    requests: Option<SyncSender<Value>>,
    replies: Receiver<Result<Value>>,
    seq: u64,
}
impl Drop for Rpc {
    fn drop(&mut self) {
        self.requests.take();
        let until = Instant::now() + Duration::from_millis(1200);
        while Instant::now() < until {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(15));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Rpc {
    fn open(mut cmd: Command, home: &Path) -> Result<Self> {
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().starts_with("CODEX_") {
                cmd.env_remove(k);
            }
        }
        if let Some(p) = home.parent() {
            cmd.current_dir(p);
        }
        cmd.env("CODEX_HOME", home)
            .arg("app-server")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = cmd.spawn().map_err(|_| Problem::NoClient)?;
        let mut stdin = std::io::BufWriter::new(child.stdin.take().unwrap());
        let mut stdout = BufReader::with_capacity(64 * 1024, child.stdout.take().unwrap());
        let (tx, write) = mpsc::sync_channel::<Value>(4);
        let (reply, rx) = mpsc::sync_channel(2);
        // Both pipe directions are bounded. A client that stops reading must not
        // pin the UI or leave an unbounded queue of large image replies.
        thread::spawn(move || {
            while let Ok(request) = write.recv() {
                if serde_json::to_writer(&mut stdin, &request).is_err()
                    || stdin.write_all(b"\n").and_then(|_| stdin.flush()).is_err()
                {
                    break;
                }
            }
        });
        thread::spawn(move || {
            loop {
                let mut line = Vec::new();
                let ok = stdout
                    .by_ref()
                    .take(MAX_RESPONSE + 1)
                    .read_until(b'\n', &mut line);
                if ok.is_err() || line.len() > MAX_RESPONSE as usize || line.last() != Some(&b'\n')
                {
                    let _ = reply.send(Err(Problem::Protocol));
                    break;
                }
                let parsed = serde_json::from_slice(&line).map_err(|_| Problem::Protocol);
                drop(line);
                if reply.send(parsed).is_err() {
                    break;
                }
            }
        });
        let mut rpc = Self {
            child,
            requests: Some(tx),
            replies: rx,
            seq: 0,
        };
        rpc.call("initialize",json!({
            "clientInfo":{"name":"codex_shot","title":"Codex Shot","version":env!("CARGO_PKG_VERSION")},
            "capabilities":{"experimentalApi":true}
        }))?;
        rpc.write(json!({"method":"initialized","params":{}}))?;
        Ok(rpc)
    }
    fn write(&self, obj: Value) -> Result<()> {
        self.requests
            .as_ref()
            .ok_or(Problem::Protocol)?
            .try_send(obj)
            .map_err(|_| Problem::Protocol)
    }
    fn call(&mut self, method: &str, mut params: Value) -> Result<Value> {
        self.seq += 1;
        let mut request = json!({"method":method,"id":self.seq});
        request["params"] = params.take();
        self.write(request)?;
        let until = Instant::now() + DEADLINE;
        loop {
            let remaining = until
                .checked_duration_since(Instant::now())
                .ok_or(Problem::Timeout)?;
            let mut msg = self.replies.recv_timeout(remaining).map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => Problem::Timeout,
                _ => Problem::Protocol,
            })??;
            if msg.get("method").is_some() {
                if let Some(id) = msg.get("id") {
                    self.write(json!({"id":id,"error":{"code":-32601,"message":"Unsupported"}}))?;
                }
                continue;
            }
            if msg["id"] != self.seq {
                continue;
            }
            if msg.get("error").is_some() {
                return Err(Problem::Rejected);
            }
            if !msg["result"].is_object() {
                return Err(Problem::Protocol);
            }
            return Ok(msg["result"].take());
        }
    }

    fn list(
        &mut self,
        method: &str,
        mut params: Value,
        mut visit: impl FnMut(&Value) -> Result<()>,
    ) -> Result<()> {
        let mut cursors = HashSet::new();
        params["limit"] = json!(100);
        let end = Instant::now() + Duration::from_secs(35);
        loop {
            if Instant::now() >= end {
                return Err(Problem::Timeout);
            }
            let result = self.call(method, params.clone())?;
            for row in result["data"].as_array().ok_or(Problem::Protocol)? {
                visit(row)?;
            }
            let cursor = str_field(&result, "nextCursor");
            if cursor.is_empty() {
                return Ok(());
            }
            if cursor.len() > 4096 || !cursors.insert(cursor.to_string()) || cursors.len() > 500 {
                return Err(Problem::Protocol);
            }
            params["cursor"] = json!(cursor);
        }
    }
    fn projects(&mut self) -> Result<Vec<Project>> {
        let mut all = vec![Project::general()];
        self.list("project/list", json!({"sortKey":"position"}), |row| {
            route::add_project(&mut all, row);
            Ok(())
        })?;
        Ok(all)
    }
}

fn filter() -> Value {
    json!({"archived":false,"sortKey":"updated_at","useStateDbOnly":true,"currentAccountOnly":true})
}
fn id_value(p: &Project) -> Value {
    if p.is_general() {
        Value::Null
    } else {
        json!(p.id)
    }
}

#[derive(Clone)]
pub struct Client {
    pub executable: PathBuf,
    pub home: PathBuf,
    pub documents: PathBuf,
    #[cfg(test)]
    fixture: bool,
}
impl Client {
    pub fn new(executable: PathBuf, home: PathBuf, documents: PathBuf) -> Self {
        Self {
            executable,
            home,
            documents,
            #[cfg(test)]
            fixture: false,
        }
    }
    fn connect(&self) -> Result<Rpc> {
        #[cfg(test)]
        if self.fixture {
            let mut cmd = Command::new(if cfg!(windows) {
                "python.exe"
            } else {
                "python3"
            });
            cmd.arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../snow_shot/tests/codex_mock.py"))
                .env("PYTHONUTF8", "1");
            return Rpc::open(cmd, &self.home);
        }
        if !self.executable.is_absolute() || !self.executable.is_file() {
            return Err(Problem::NoClient);
        }
        Rpc::open(Command::new(&self.executable), &self.home)
    }
    pub fn projects(&self) -> Result<Vec<Project>> {
        self.connect()?.projects()
    }
    pub fn chats(&self, project: &Project) -> Result<Vec<Chat>> {
        let mut rpc = self.connect()?;
        let all = rpc.projects()?;
        route::check_project(&all, project)?;
        let index = Index::load(&self.home, &all)?;
        let mut seen = HashSet::new();
        let mut chats = vec![];
        let mut filters = vec![filter()];
        filters[0]["projectId"] = id_value(project);
        if !project.is_general() {
            let mut f = filter();
            f["cwd"] = json!(project.roots);
            filters.push(f);
            for chunk in index.assigned(project).collect::<Vec<_>>().chunks(80) {
                let mut f = filter();
                f["includedThreadIds"] = json!(chunk);
                filters.push(f);
            }
        }
        for f in filters {
            rpc.list("thread/list", f, |row| {
                if index.accepts(project, row) && seen.insert(str_field(row, "id").to_owned()) {
                    chats.push(route::chat(row));
                }
                Ok(())
            })?;
        }
        chats.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| b.id.cmp(&a.id)));
        Ok(chats)
    }
    fn cwd(&self, rpc: &mut Rpc, project: &Project, day: &str) -> Result<String> {
        if !project.is_general() {
            return Ok(project.roots[0].clone());
        }
        if day.len() != 10 || !day.chars().all(|c| c.is_ascii_digit() || c == '-') {
            return Err(Problem::Invalid);
        }
        let result = rpc.call("configRequirements/read", json!({}))?;
        let root = &result["requirements"]["application"]["storage"]["projectlessWorkspaceRoot"];
        let base = if root.is_null() {
            self.documents.join("Codex")
        } else {
            PathBuf::from(root.as_str().ok_or(Problem::Io)?)
        };
        if !base.is_absolute() || !route::absolute(&base.to_string_lossy()) {
            return Err(Problem::Io);
        }
        let date = base.join(day);
        let dir = date.join(format!(
            "codex-shot-{:.12}",
            uuid::Uuid::new_v4().simple().to_string()
        ));
        fs::create_dir_all(&date)
            .and_then(|_| fs::create_dir(&dir))
            .map_err(|_| Problem::Io)?;
        dir.into_os_string().into_string().map_err(|_| Problem::Io)
    }
    fn create(&self, p: &Project, text: &str, day: &str) -> Result<(String, String)> {
        let mut creator = self.connect()?;
        route::check_project(&creator.projects()?, p)?;
        let cwd = self.cwd(&mut creator, p, day)?;
        let res = creator.call(
            "thread/start",
            json!({"cwd":cwd,"projectId":id_value(p),"threadSource":"user","ephemeral":false}),
        )?;
        let row = &res["thread"];
        let id = str_field(row, "id").to_owned();
        route::check_created(row, &id, p, &cwd)?;
        let name = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(48)
            .collect::<String>();
        creator.call("thread/name/set", json!({"threadId":id,"name":name}))?;
        creator.call("thread/unsubscribe", json!({"threadId":id}))?;
        Ok((id, cwd))
    }
    // Creation and enqueue must use separate app-server owners. A local turn
    // started on the transient creator can stop when that process goes away.
    pub fn enqueue(&self, job: &Submission, day: &str) -> Result<String> {
        job.validate()?;
        if job.target.tool != Tool::Codex {
            return Err(Problem::Invalid);
        }
        let p = &job.target.project;
        let (id, cwd) = if let Some(old) = &job.target.chat {
            (old.id.clone(), old.cwd.clone())
        } else {
            self.create(p, &job.prompt, day)?
        };
        let mut sender = self.connect()?;
        let all = sender.projects()?;
        route::check_project(&all, p)?;
        if job.target.chat.is_some() {
            let mut params = filter();
            params["includedThreadIds"] = json!([id]);
            let index = Index::load(&self.home, &all)?;
            let mut found = false;
            sender.list("thread/list", params, |row| {
                if found
                    || row["id"] != id
                    || !route::same_directory(str_field(row, "cwd"), &cwd)
                    || !index.accepts(p, row)
                {
                    return Err(Problem::ChatChanged);
                }
                found = true;
                Ok(())
            })?;
            if !found {
                return Err(Problem::ChatChanged);
            }
        } else {
            let saved = sender.call("thread/read", json!({"threadId":id,"includeTurns":false}))?;
            route::check_created(&saved["thread"], &id, p, &cwd)?;
        }
        let key = uuid::Uuid::new_v4().to_string();
        let mut input = json!({"threadId":id,"clientUserMessageId":key,"input":[{"type":"text","text":job.prompt},{"type":"image","url":""}]});
        let mut image = String::with_capacity(PREFIX.len() + job.png.len().div_ceil(3) * 4);
        image.push_str(PREFIX);
        STANDARD.encode_string(&job.png, &mut image);
        input["input"][1]["url"] = Value::String(image);
        let result = sender.call("thread/queue/add", input).map_err(|e| {
            if e == Problem::Rejected {
                e
            } else {
                Problem::Unknown
            }
        })?;
        let ack = &result["queuedSubmission"];
        let Some(parts) = ack["input"].as_array() else {
            return Err(Problem::Unknown);
        };
        if str_field(ack, "id").is_empty()
            || ack["clientUserMessageId"] != key
            || parts.len() != 2
            || parts[0]["type"] != "text"
            || parts[0]["text"] != job.prompt
            || parts[1]["type"] != "image"
            || !matches_png(str_field(&parts[1], "url"), &job.png)
        {
            return Err(Problem::Unknown);
        }
        Ok(id)
    }
}

fn matches_png(url: &str, png: &[u8]) -> bool {
    let Some(data) = url.strip_prefix(PREFIX) else {
        return false;
    };
    if data.len() != png.len().div_ceil(3) * 4 {
        return false;
    }
    // Verify without allocating another full-size image or encoded copy.
    let mut buf = [0; 8192];
    png.chunks(6144)
        .zip(data.as_bytes().chunks(8192))
        .all(|(raw, enc)| {
            STANDARD
                .encode_slice(raw, &mut buf)
                .is_ok_and(|n| &buf[..n] == enc)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Target, capture::Raster};
    struct Test(Client);
    impl Test {
        fn new(mode: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("Codex Shot {}", uuid::Uuid::new_v4()));
            for d in ["test-workspace", "other"] {
                fs::create_dir_all(dir.join(d)).unwrap();
            }
            let mut c = Client::new(PathBuf::new(), dir.clone(), dir.clone());
            c.fixture = true;
            let t = Self(c);
            t.mode(mode);
            t
        }
        fn mode(&self, mode: &str) {
            fs::write(self.0.home.join("mode"), mode).unwrap()
        }
        fn job(&self) -> Submission {
            Submission {
                target: Target::new(Tool::Codex),
                prompt: "你好\n第二行 🪟".into(),
                png: Raster::new(64, 35).unwrap().png().unwrap(),
            }
        }
    }
    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.home);
        }
    }
    #[test]
    fn detects_corrupted_partial_image_receipt() {
        for len in [2, 3, 6143, 6144, 6145, 100_000] {
            let data = vec![17; len];
            let img = format!("{PREFIX}{}", STANDARD.encode(&data));
            assert!(matches_png(&img, &data));
            let mut bad = data;
            bad[len / 2] ^= 1;
            assert!(!matches_png(&img, &bad));
            assert!(!matches_png(&img[..img.len() - 1], &bad));
        }
    }
    #[test]
    fn app_server_new_and_existing_chats_with_or_without_project() {
        let t = Test::new("split-receipt");
        let all = t.0.projects().unwrap();
        assert_eq!(all.len(), 3);
        for p in [&all[0], &all[1]] {
            let mut job = t.job();
            job.target.change_project(p.clone());
            t.0.enqueue(&job, "2026-12-23").unwrap();
            let old = t.0.chats(p).unwrap();
            let chat = old
                .into_iter()
                .find(|c| {
                    c.name
                        == if p.is_general() {
                            "General chat"
                        } else {
                            "Fix toolbar"
                        }
                })
                .unwrap();
            job.target.chat = Some(chat.clone());
            assert_eq!(t.0.enqueue(&job, "2026-12-23").unwrap(), chat.id);
            assert_eq!(fs::read(t.0.home.join("actual.png")).unwrap(), job.png);
            assert_eq!(
                fs::read_to_string(t.0.home.join("actual.txt"))
                    .unwrap()
                    .replace("\r\n", "\n"),
                job.prompt
            );
        }
        assert_eq!(
            fs::read_to_string(t.0.home.join("deliveries"))
                .unwrap()
                .lines()
                .count(),
            4
        );
    }
    #[test]
    fn moved_and_malformed_conversations_stop_before_queue() {
        let t = Test::new("normal");
        let mut job = t.job();
        job.target.chat = Some(t.0.chats(&job.target.project).unwrap()[0].clone());
        for mode in ["archived", "reassigned"] {
            t.mode(mode);
            assert_eq!(t.0.enqueue(&job, "2026-12-23"), Err(Problem::ChatChanged));
        }
        t.mode("cycle");
        assert_eq!(t.0.projects(), Err(Problem::Protocol));
        t.mode("wrong-project");
        assert_eq!(
            t.0.enqueue(&t.job(), "2026-12-23"),
            Err(Problem::ChatChanged)
        );
        assert!(!t.0.home.join("deliveries").exists());
    }
    #[test]
    fn uncertain_delivery_never_requeues() {
        let t = Test::new("normal");
        let mut job = t.job();
        job.target.chat = Some(t.0.chats(&job.target.project).unwrap()[0].clone());
        let cases = [
            "wrong-png",
            "wrong-id",
            "wrong-text",
            "disconnect",
            "missing-image",
        ];
        for mode in cases {
            t.mode(mode);
            assert_eq!(t.0.enqueue(&job, "2026-12-23"), Err(Problem::Unknown));
        }
        assert_eq!(
            fs::read_to_string(t.0.home.join("deliveries"))
                .unwrap()
                .lines()
                .count(),
            cases.len()
        );
    }
}

#[cfg(all(test, windows))]
mod offline_compatibility {
    use super::*;
    use crate::{Target, capture::Raster};

    #[test]
    #[ignore = "One-off Windows runner check. Requires a clean runner, no user credentials and a pinned CLI."]
    fn official_client_queue_offline() {
        assert_eq!(std::env::var("GITHUB_ACTIONS").unwrap(), "true");
        let root =
            std::env::temp_dir().join(format!("Codex Shot Offline {}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let home = root.join(".codex");
        let docs = root.join("Documents");
        let demo = root.join("Sample Workspace");
        for f in [&home, &docs, &demo] {
            fs::create_dir(f).unwrap();
        }
        fs::write(
            home.join("config.toml"),
            r#"
model_provider = "fixture"
check_for_update_on_startup = false
[analytics]
enabled = false
[model_providers.fixture]
name = "Offline fixture"
base_url = "http://127.0.0.1:1/v1"
wire_api = "responses"
stream_max_retries = 0
request_max_retries = 0
"#,
        )
        .unwrap();
        let exe = PathBuf::from(std::env::var_os("SHOT_FIXTURE_CLI").unwrap());
        let client = Client::new(exe, home, docs);
        assert_eq!(client.projects().unwrap(), [Project::general()]);
        let mut setup = client.connect().unwrap();
        setup.call("project/create",json!({"name":"Offline 设计","roots":[{"path":demo}],"idempotencyKey":uuid::Uuid::new_v4().to_string()})).unwrap();
        drop(setup);
        let all = client.projects().unwrap();
        assert_eq!(all.len(), 2);
        let mut image = Raster::new(96, 65).unwrap();
        image.bytes.fill(237);
        image.bytes[4..7].copy_from_slice(&[222, 34, 43]);
        for project in &all {
            let name = if project.is_general() {
                "General"
            } else {
                "Workspace"
            };
            let mut job = Submission {
                target: Target::new(Tool::Codex),
                prompt: "离线示例 · Offline image test\nSource app: Design (Design.exe)".to_owned(),
                png: image.png().unwrap(),
            };
            job.target.change_project(project.clone());
            let id = client.enqueue(&job, "2026-12-23").unwrap();
            println!("{name} new chat, PNG + text acknowledgement OK");
            let mut receiver = client.connect().unwrap();
            let read_queue = |rpc: &mut Rpc, job: &Submission| {
                let batch = rpc
                    .call("thread/queue/list", json!({"threadId":id}))
                    .unwrap();
                let data = batch["data"].as_array().unwrap();
                assert_eq!(data.len(), 1);
                assert_eq!(data[0]["input"][0]["text"], job.prompt);
                assert!(matches_png(
                    str_field(&data[0]["input"][1], "url"),
                    &job.png
                ));
            };
            read_queue(&mut receiver, &job);
            // Local queue consumer only. No authentication, no desktop wake,
            // and the only provider points to a closed local port.
            receiver
                .call("thread/resume", json!({"threadId":id,"excludeTurns":true}))
                .unwrap();
            let end = Instant::now() + Duration::from_secs(14);
            loop {
                let r = receiver
                    .call("thread/queue/list", json!({"threadId":id}))
                    .unwrap();
                if r["data"].as_array().unwrap().is_empty() {
                    break;
                }
                assert!(Instant::now() < end);
                thread::sleep(Duration::from_millis(150));
            }
            receiver
                .call("thread/unsubscribe", json!({"threadId":id}))
                .unwrap();
            drop(receiver);
            let mut selected = None;
            for _ in 0..8 {
                selected = client
                    .chats(project)
                    .unwrap()
                    .into_iter()
                    .find(|c| c.id == id);
                if selected.is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(350));
            }
            let selected = selected.expect("consumed thread should be present");
            for other in all.iter().filter(|p| p.id != project.id) {
                assert!(!client.chats(other).unwrap().iter().any(|c| c.id == id));
            }
            job.target.chat = Some(selected);
            job.prompt = "续聊 · Existing chat".into();
            image.bytes.fill(77);
            job.png = image.png().unwrap();
            let again = client.enqueue(&job, "2026-12-23").unwrap();
            assert_eq!(id, again);
            read_queue(&mut client.connect().unwrap(), &job);
            println!("{name} same chat, PNG + text read-back OK");
        }
        println!("Verified both destinations, 4 isolated offline submissions. No live service.");
    }
}
