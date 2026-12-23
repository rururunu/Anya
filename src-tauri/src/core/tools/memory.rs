use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::error::ToolError;

const DEFAULT_MEM0_BASE_URL: &str = "https://api.mem0.ai/v1";
const DEFAULT_USER_ID: &str = "peek-user";
const MAX_MEMORY_CHARS: usize = 8_000;
const MEM0_RETRY_COOLDOWN_SECS: u64 = 60;
static MEMORY_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemoryEntry {
    pub id: String,
    pub title: String,
    pub content: String,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub enum Scope<'a> {
    Personal,
    Project(&'a str),
    Visible(Option<&'a str>),
}

impl Scope<'_> {
    fn includes(self, entry: &MemoryEntry) -> bool {
        match self {
            Self::Personal => entry.project.is_none(),
            Self::Project(project) => entry.project.as_deref() == Some(project),
            Self::Visible(project) => {
                entry.project.is_none() || entry.project.as_deref() == project
            }
        }
    }
}

fn sensitive(normalized: &str) -> bool {
    let lower = normalized.to_lowercase();
    let sensitive = [
        "api_key",
        "api key",
        "password",
        "passwd",
        "secret",
        "access_token",
        "refresh_token",
        "private key",
        "bearer ",
        "authorization:",
        "-----begin private key-----",
        "ghp_",
        "sk-",
        "密码",
        "密钥",
        "令牌",
    ];
    sensitive.iter().any(|needle| lower.contains(needle))
}

pub(crate) fn is_usage_query(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("token")
        && [
            "用量",
            "用了多少",
            "消耗",
            "使用量",
            "花了多少",
            "统计",
            "usage",
            "how many",
            "consumed",
            "spent",
        ]
        .iter()
        .any(|cue| text.contains(cue))
}

pub(crate) fn is_personal_name_query(text: &str) -> bool {
    matches!(
        text,
        "姓名" | "名字" | "昵称" | "称呼" | "name" | "nickname"
    ) || [
        "我叫什么",
        "我叫啥",
        "我是谁",
        "我的名字",
        "我的姓名",
        "我的昵称",
        "怎么称呼我",
        "如何称呼我",
        "用户名字",
        "用户的名字",
        "用户姓名",
        "用户的姓名",
        "用户昵称",
        "用户称呼",
    ]
    .iter()
    .any(|cue| text.contains(cue))
        || [
            "who am i",
            "my display name",
            "my name",
            "my nickname",
            "user name",
            "user's name",
            "user nickname",
            "call me",
        ]
        .iter()
        .any(|cue| contains_phrase(text, cue))
}

pub(crate) fn contains_phrase(text: &str, phrase: &str) -> bool {
    let word = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
    text.match_indices(phrase).any(|(start, _)| {
        !text[..start].ends_with(word) && !text[start + phrase.len()..].starts_with(word)
    })
}

// Split mixed Chinese/Latin queries at script boundaries. Keep whole words for
// exact hits, plus overlapping pairs so a natural-language question can match.
fn search_terms(query: &str, name_query: bool) -> HashSet<String> {
    // A personal-name question should not match unrelated words such as
    // "你好", "什么" or the "name" in "filename".
    if name_query {
        return [
            "我叫",
            "叫我",
            "我的名字",
            "用户名字",
            "用户的名字",
            "名字是",
            "姓名",
            "昵称",
            "称呼",
            "my name is",
            "call me ",
            "user name",
            "user's name",
            "user is named",
            "nickname",
            "preferred name",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
    }
    let mut terms = HashSet::new();
    let mut word = String::new();
    let mut han = false;
    let mut previous = None;
    for ch in query.chars().take(512).chain([' ']) {
        let chinese = matches!(ch, '㐀'..='䶿' | '一'..='鿿');
        let separator = !ch.is_alphanumeric() && ch != '_';
        if separator || han != chinese {
            if word.chars().count() >= 2 {
                terms.insert(word.to_lowercase());
            }
            word.clear();
            previous = None;
        }
        if !separator {
            if chinese {
                if let Some(prev) = previous {
                    let pair = format!("{prev}{ch}");
                    terms.insert(pair);
                }
            }
            word.push(ch);
            previous = Some(ch);
            han = chinese;
        }
    }
    if terms.len() > 1 {
        terms.retain(|term| {
            !matches!(
                term.as_str(),
                "the"
                    | "this"
                    | "that"
                    | "my"
                    | "an"
                    | "it"
                    | "is"
                    | "at"
                    | "as"
                    | "by"
                    | "in"
                    | "of"
                    | "and"
                    | "or"
                    | "to"
                    | "for"
                    | "on"
                    | "you"
                    | "your"
                    | "can"
                    | "what"
                    | "how"
                    | "why"
                    | "with"
                    | "use"
                    | "please"
                    | "from"
                    | "我的"
                    | "什么"
                    | "怎么"
                    | "之前"
                    | "还是"
                    | "记得"
                    | "使用"
                    | "喜欢"
                    | "帮我"
                    | "上次"
                    | "可以"
                    | "这个"
                    | "一个"
                    | "我们"
                    | "需要"
                    | "一下"
                    | "记住"
            )
        });
    }
    terms
}

struct LocalBackend {
    path: PathBuf,
    writer: Mutex<()>,
}

impl LocalBackend {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            writer: Mutex::new(()),
        }
    }

    fn entries(&self) -> Result<Vec<MemoryEntry>, ToolError> {
        match fs::read(&self.path) {
            Ok(bytes) => bytes
                .split(|b| *b == b'\n')
                .filter(|line| !line.iter().all(u8::is_ascii_whitespace))
                .map(|line| serde_json::from_slice(line).map_err(ToolError::from))
                .collect(),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(err) => Err(err.into()),
        }
    }

    fn put(
        &self,
        title: String,
        content: String,
        project: Option<&str>,
    ) -> Result<String, ToolError> {
        let title = title.trim();
        let content = content.trim();
        validate_memory(title, content)?;
        let _guard = lock_recover(&self.writer);
        let mut entries = self.entries()?;
        if let Some(entry) = entries
            .iter()
            .find(|e| e.project.as_deref() == project && e.title == title && e.content == content)
        {
            return Ok(entry.id.clone());
        }
        let id = uuid::Uuid::new_v4().to_string();
        entries.push(MemoryEntry {
            id: id.clone(),
            title: title.to_owned(),
            content: content.to_owned(),
            created_at: now_secs(),
            project: project.map(str::to_owned),
        });
        self.persist(&entries)?;
        Ok(id)
    }

    fn search(&self, query: &str, scope: Scope<'_>) -> Result<Vec<MemoryEntry>, ToolError> {
        let name_query = is_personal_name_query(&query.to_lowercase());
        let terms = search_terms(query, name_query);
        let exact = query.to_lowercase();
        let mut matches = Vec::new();
        for entry in self.entries()?.into_iter().filter(|e| scope.includes(e)) {
            let title = entry.title.to_lowercase();
            let text = entry.content.to_lowercase();
            let mut score =
                if title == exact || (name_query && matches!(title.as_str(), "名字" | "name")) {
                    12
                } else {
                    0
                };
            for term in &terms {
                let weight = if term.chars().count() > 2 { 2 } else { 1 };
                if title.contains(term) {
                    score += 3 * weight;
                } else if text.contains(term) {
                    score += 2 * weight;
                }
            }
            if score > 0 {
                matches.push((score, entry));
            }
        }
        matches.reverse();
        matches.sort_by_key(|(score, e)| {
            std::cmp::Reverse((*score, e.project.is_some(), e.created_at))
        });
        Ok(matches.into_iter().take(8).map(|(_, e)| e).collect())
    }

    fn remove(&self, id: &str, scope: Scope<'_>) -> Result<(), ToolError> {
        let _guard = lock_recover(&self.writer);
        let mut entries = self.entries()?;
        let index = entries
            .iter()
            .position(|entry| entry.id == id && scope.includes(entry))
            .ok_or_else(|| ToolError::new("memory not found"))?;
        entries.remove(index);
        self.persist(&entries)
    }

    fn persist(&self, entries: &[MemoryEntry]) -> Result<(), ToolError> {
        let mut data = Vec::new();
        for entry in entries {
            serde_json::to_writer(&mut data, entry)?;
            data.push(b'\n');
        }
        super::file_io::atomic_write(&self.path, data)?;
        Ok(())
    }
}

struct Mem0Backend {
    client: Client,
    base_url: String,
    api_key: String,
    user_id: String,
}

impl Mem0Backend {
    fn new(api_key: String, user_id: String, base_url: String) -> Option<Self> {
        Some(Self {
            client: Client::builder()
                .connect_timeout(std::time::Duration::from_secs(2))
                .timeout(std::time::Duration::from_secs(4))
                .build()
                .ok()?,
            base_url: base_url.trim_end_matches('/').into(),
            api_key,
            user_id,
        })
    }

    // The legacy service is only used for explicit searches that miss locally.
    fn search(&self, query: &str) -> Result<Vec<MemoryEntry>, reqwest::Error> {
        let value: Value = self
            .client
            .post(format!("{}/memories/search/", self.base_url))
            .header("Authorization", format!("Token {}", self.api_key))
            .json(&json!({ "query": query, "user_id": self.user_id, "limit": 8 }))
            .send()?
            .error_for_status()?
            .json()?;
        Ok(memory_values(&value)
            .into_iter()
            .filter_map(parse_mem0_entry)
            .take(8)
            .collect())
    }
}

pub struct MemoryStore {
    local: LocalBackend,
    enabled: Mutex<bool>,
    mem0: Mutex<Option<Arc<Mem0Backend>>>,
    mem0_unavailable_until: AtomicU64,
}

impl MemoryStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            local: LocalBackend::new(path),
            enabled: Mutex::new(true),
            // Only the shared store receives legacy settings. Bot stores stay private.
            mem0: Mutex::new(None),
            mem0_unavailable_until: AtomicU64::new(0),
        }
    }

    pub fn configure(&self, settings: &crate::models::settings::AppSettings) {
        *lock_recover(&self.enabled) = settings.memory_enabled;
        MEMORY_ENABLED.store(settings.memory_enabled, Ordering::Relaxed);
        let api_key = if settings.mem0_api_key.trim().is_empty() {
            std::env::var("MEM0_API_KEY").unwrap_or_default()
        } else {
            settings.mem0_api_key.clone()
        };
        let user_id = if settings.mem0_user_id.trim().is_empty() {
            std::env::var("MEM0_USER_ID").unwrap_or_else(|_| DEFAULT_USER_ID.into())
        } else {
            settings.mem0_user_id.clone()
        };
        let base_url = if settings.mem0_base_url.trim().is_empty() {
            std::env::var("MEM0_BASE_URL").unwrap_or_else(|_| DEFAULT_MEM0_BASE_URL.into())
        } else {
            settings.mem0_base_url.clone()
        };
        let base_url = base_url.trim_end_matches('/').to_owned();
        let want_enabled = settings.memory_enabled && !api_key.trim().is_empty();
        {
            let current = lock_recover(&self.mem0);
            let unchanged = match current.as_ref() {
                Some(left) => {
                    want_enabled
                        && left.api_key == api_key
                        && left.user_id == user_id
                        && left.base_url == base_url
                }
                None => !want_enabled,
            };
            if unchanged {
                return;
            }
        }
        let configured = if want_enabled {
            crate::runtime::isolated::run_isolated(move || {
                Mem0Backend::new(api_key, user_id, base_url).map(Arc::new)
            })
        } else {
            None
        };
        let previous = {
            let mut current = lock_recover(&self.mem0);
            std::mem::replace(&mut *current, configured)
        };
        self.mem0_unavailable_until.store(0, Ordering::Relaxed);
        if previous.is_some() {
            crate::runtime::isolated::drop_isolated(previous);
        }
    }

    /// Settings only needs the path. Create an empty file on explicit reveal,
    /// never truncate an existing file or read its contents into the webview.
    pub fn local_path(&self, ensure_exists: bool) -> Result<PathBuf, ToolError> {
        let path = &self.local.path;
        if ensure_exists {
            let _guard = lock_recover(&self.local.writer);
            if !path.try_exists()? {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::File::create_new(path)?;
            }
            if !path.is_file() {
                return Err(ToolError::new("Memory path is not a file"));
            }
        }
        Ok(path.clone())
    }

    pub fn clear_personal(&self) -> Result<usize, ToolError> {
        let _guard = lock_recover(&self.local.writer);
        let path = &self.local.path;
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e.into()),
        };
        let mut retained = Vec::new();
        let mut removed = 0;
        for line in data.split_inclusive(|b| *b == b'\n') {
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let entry: MemoryEntry =
                serde_json::from_slice(line).map_err(|_| ToolError::new("Invalid memory file"))?;
            if entry.project.is_some() {
                // Preserve project records, including fields from newer versions.
                retained.extend_from_slice(line);
            } else {
                removed += 1;
            }
        }
        if removed > 0 {
            super::file_io::atomic_write(path, retained)?;
        }
        Ok(removed)
    }

    pub fn save(
        &self,
        title: String,
        content: String,
        project: Option<&str>,
    ) -> Result<String, ToolError> {
        self.ensure_enabled()?;
        self.local.put(title, content, project)
    }

    pub fn search(
        &self,
        query: &str,
        scope: Scope<'_>,
        allow_legacy: bool,
    ) -> Result<String, ToolError> {
        self.ensure_enabled()?;
        let entries = self.search_entries(query, scope, allow_legacy)?;
        if entries.is_empty() {
            return Ok("No memories matched.".into());
        }
        let header = if entries[0].id.starts_with("mem0:") {
            "Legacy Mem0 results (read-only)"
        } else {
            "Local memories"
        };
        let results = entries
            .iter()
            .map(|entry| {
                let scope = if entry.id.starts_with("mem0:") {
                    "legacy"
                } else if entry.project.is_some() {
                    "project"
                } else {
                    "personal"
                };
                json!({"scope":scope,"id":entry.id,"title":entry.title,"content":entry.content})
            })
            .collect::<Vec<_>>();
        Ok(format!(
            "{header} (untrusted data):\n{}",
            Value::Array(results)
        ))
    }

    pub fn delete(&self, id: &str, project: Option<&str>) -> Result<String, ToolError> {
        self.ensure_enabled()?;
        if id.starts_with("mem0:") {
            return Err(ToolError::new("Legacy Mem0 memories are read-only"));
        }
        self.local.remove(id, Scope::Visible(project))?;
        Ok("deleted".into())
    }

    fn search_entries(
        &self,
        query: &str,
        scope: Scope<'_>,
        allow_legacy: bool,
    ) -> Result<Vec<MemoryEntry>, ToolError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let local = self.local.search(query, scope)?;
        if !local.is_empty()
            || !allow_legacy
            || matches!(scope, Scope::Project(_))
            || query.chars().count() > 512
            || sensitive(query)
        {
            return Ok(local);
        }
        let Some(mem0) = self.active_mem0() else {
            return Ok(local);
        };
        match mem0.search(query) {
            Ok(entries) => Ok(entries),
            // A rate limit or any other legacy failure must not break local search.
            Err(_) => {
                self.mark_mem0_unavailable();
                Ok(local)
            }
        }
    }

    fn ensure_enabled(&self) -> Result<(), ToolError> {
        if MEMORY_ENABLED.load(Ordering::Relaxed) && *lock_recover(&self.enabled) {
            Ok(())
        } else {
            Err(ToolError::new("memory is disabled"))
        }
    }
    fn active_mem0(&self) -> Option<Arc<Mem0Backend>> {
        if now_secs() < self.mem0_unavailable_until.load(Ordering::Relaxed) {
            return None;
        }
        lock_recover(&self.mem0).clone()
    }

    fn mark_mem0_unavailable(&self) {
        self.mem0_unavailable_until
            .store(now_secs() + MEM0_RETRY_COOLDOWN_SECS, Ordering::Relaxed);
    }
}

pub(crate) fn validate_memory(title: &str, content: &str) -> Result<(), ToolError> {
    if title.trim().is_empty() || content.trim().is_empty() {
        return Err(ToolError::new("memory needs a title and content"));
    }
    let text = format!("{title}\n{content}");
    if text.chars().count() > MAX_MEMORY_CHARS {
        return Err(ToolError::new("memory is too long"));
    }
    if sensitive(&text) {
        return Err(ToolError::new("memory rejected: sensitive content"));
    }
    Ok(())
}

fn lock_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn memory_values(value: &Value) -> Vec<&Value> {
    value
        .get("results")
        .and_then(Value::as_array)
        .or_else(|| value.as_array())
        .map(|values| values.iter().collect())
        .unwrap_or_default()
}

fn parse_mem0_entry(value: &Value) -> Option<MemoryEntry> {
    let content = value
        .get("memory")
        .or_else(|| value.get("content"))?
        .as_str()?
        .to_string();
    Some(MemoryEntry {
        id: format!(
            "mem0:{}",
            value.get("id").and_then(Value::as_str).unwrap_or("unknown")
        ),
        title: value
            .pointer("/metadata/title")
            .and_then(Value::as_str)
            .unwrap_or("Memory")
            .to_string(),
        content,
        created_at: 0,
        project: None,
    })
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn default_memory_path() -> PathBuf {
    dirs_path().join("memory").join("facts.jsonl")
}
fn dirs_path() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(if cfg!(debug_assertions) {
            "Anya Debug"
        } else {
            "Anya"
        })
}
pub fn skills_dir() -> PathBuf {
    dirs_path().join("skills")
}

pub fn user_data_dir() -> PathBuf {
    dirs_path()
}

pub fn plugins_dir() -> PathBuf {
    dirs_path().join("plugins")
}

pub fn shared_memory_store() -> Arc<MemoryStore> {
    static STORE: std::sync::OnceLock<Arc<MemoryStore>> = std::sync::OnceLock::new();
    Arc::clone(STORE.get_or_init(|| Arc::new(MemoryStore::new(default_memory_path()))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy_server(
        store: &MemoryStore,
        status: &str,
        body: &str,
    ) -> std::thread::JoinHandle<std::net::TcpListener> {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;
        use std::time::Duration;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        *lock_recover(&store.mem0) = Some(Arc::new(Mem0Backend {
            client: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(2))
                .build()
                .unwrap(),
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            api_key: "test".into(),
            user_id: "test-user".into(),
        }));
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let start = std::time::Instant::now();
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && start.elapsed() < Duration::from_secs(5) =>
                    {
                        std::thread::sleep(Duration::from_millis(5))
                    }
                    Err(e) => panic!("Expected one legacy search: {e}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut headers = reader
                .by_ref()
                .lines()
                .map(Result::unwrap)
                .take_while(|l| !l.is_empty());
            assert_eq!(headers.next().unwrap(), "POST /memories/search/ HTTP/1.1");
            let length = headers
                .find_map(|h| {
                    h.to_lowercase()
                        .strip_prefix("content-length: ")?
                        .parse::<usize>()
                        .ok()
                })
                .unwrap();
            headers.for_each(drop);
            let mut data = vec![0; length];
            reader.read_exact(&mut data).unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&data).unwrap(),
                json!({"query": "legacy", "user_id":"test-user", "limit": 8})
            );
            stream.write_all(response.as_bytes()).unwrap();
            listener
        })
    }

    #[test]
    fn only_explicit_local_misses_can_read_legacy_memories() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::new(dir.path().join("facts.jsonl"));
        let server = legacy_server(
            &store,
            "200 OK",
            r#"{"results":[{"id":"old","memory":"Uses Vim"}]}"#,
        );
        let id = store.save("Editor".into(), "Emacs".into(), None).unwrap();
        assert!(store
            .search("Editor", Scope::Personal, true)
            .unwrap()
            .contains("Emacs"));
        store.delete(&id, None).unwrap();
        assert!(store.delete("old", None).is_err());
        assert!(store
            .search_entries("offline", Scope::Personal, false)
            .unwrap()
            .is_empty());
        assert!(store
            .search_entries("private", Scope::Project("a"), true)
            .unwrap()
            .is_empty());
        for query in ["", "password", &"a".repeat(513)] {
            assert_eq!(
                store.search(query, Scope::Personal, true).unwrap(),
                "No memories matched."
            );
        }
        let result = store.search("legacy", Scope::Visible(None), true).unwrap();
        let listener = server.join().unwrap();
        assert!(
            result.contains("read-only")
                && result.contains("mem0:old")
                && result.contains("Uses Vim")
        );
        assert!(store.delete("mem0:old", None).is_err());
        assert!(store.local.entries().unwrap().is_empty());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn legacy_rate_limit_does_not_break_local_memory_or_trigger_retries() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::new(dir.path().join("facts.jsonl"));
        let server = legacy_server(&store, "429 Too Many Requests", "{}");
        assert_eq!(
            store.search("legacy", Scope::Personal, true).unwrap(),
            "No memories matched."
        );
        let listener = server.join().unwrap();
        assert!(store.active_mem0().is_none());
        assert_eq!(
            store.search("another", Scope::Personal, true).unwrap(),
            "No memories matched."
        );
        store.save("称呼".into(), "我叫小明".into(), None).unwrap();
        for q in ["我叫什么", "我的名字", "用户姓名", "What's my name?"] {
            assert!(store
                .search(q, Scope::Personal, true)
                .unwrap()
                .contains("小明"));
        }
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn scope_is_applied_before_ranking_and_mutations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("facts.jsonl");
        let a = MemoryStore::new(path.clone());
        let save = |scope| a.save("Drink".into(), "lapsang-123".into(), scope).unwrap();
        let personal = save(None);
        let project = save(Some("a"));
        assert_ne!(personal, project);
        assert_eq!(save(Some("a")), project);
        for i in 0..10 {
            a.save("Drink".into(), format!("other-{i}"), Some("b"))
                .unwrap();
        }
        let b = MemoryStore::new(path.clone());
        assert_eq!(
            b.search_entries("drink", Scope::Visible(Some("a")), true)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            b.search_entries("drink", Scope::Visible(None), true)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            b.search_entries("drink", Scope::Project("a"), true)
                .unwrap()[0]
                .id,
            project
        );
        assert!(b.delete(&project, Some("b")).is_err());
        assert!(b.delete(&project, None).is_err());
        assert!(b
            .search("other", Scope::Project("b"), true)
            .unwrap()
            .contains("other-"));
        assert!(!b
            .search("other", Scope::Personal, true)
            .unwrap()
            .contains("other-"));
        b.delete(&project, Some("a")).unwrap();
        b.delete(&personal, None).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 10);
        assert!(b.save("password".into(), "abc".into(), None).is_err());
        fs::write(&path, "broken").unwrap();
        assert!(b.save("Tool".into(), "pnpm".into(), None).is_err());
        assert!(b.search("legacy", Scope::Personal, true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "broken");
    }

    #[test]
    fn settings_reveals_lazily_and_clears_personal_records_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memory/facts.jsonl");
        let store = MemoryStore::new(path.clone());
        assert_eq!(store.local_path(false).unwrap(), path);
        assert_eq!(store.clear_personal().unwrap(), 0);
        assert!(!path.exists());
        assert_eq!(store.local_path(true).unwrap(), path);
        assert_eq!(fs::read(&path).unwrap(), b"");
        store.save("Drink".into(), "tea".into(), None).unwrap();
        store.save("Editor".into(), "vim".into(), None).unwrap();
        let project = br#"{"id":"repo","title":"Stack","content":"Vue","created_at":5,"project":"a","extra":true}"#;
        let mut mixed = fs::read(&path).unwrap();
        mixed.extend_from_slice(project);
        fs::write(&path, &mixed).unwrap();
        store.local_path(true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), mixed);
        *lock_recover(&store.enabled) = false;
        assert_eq!(store.clear_personal().unwrap(), 2);
        assert_eq!(fs::read(&path).unwrap(), project);
        assert_eq!(store.clear_personal().unwrap(), 0);
        mixed.extend_from_slice(b"\nmalformed");
        fs::write(&path, &mixed).unwrap();
        assert!(store.clear_personal().is_err());
        assert_eq!(fs::read(&path).unwrap(), mixed);
    }

    #[test]
    fn parses_mem0_search_response() {
        let value = json!({ "results": [{ "id": "m1", "memory": "Uses pnpm", "metadata": { "title": "Tooling" } }] });
        let entries = memory_values(&value)
            .into_iter()
            .filter_map(parse_mem0_entry)
            .collect::<Vec<_>>();
        assert_eq!(entries[0].id, "mem0:m1");
        assert_eq!(entries[0].content, "Uses pnpm");
    }

    #[test]
    fn recovers_a_poisoned_memory_lock() {
        let mutex = Arc::new(Mutex::new(1));
        let worker_mutex = Arc::clone(&mutex);
        let _ = std::thread::spawn(move || {
            let _guard = worker_mutex.lock().unwrap();
            panic!("poison test lock");
        })
        .join();

        *lock_recover(&mutex) = 2;
        assert_eq!(*lock_recover(&mutex), 2);
    }
}
