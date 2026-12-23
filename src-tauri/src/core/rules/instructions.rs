//! DSH agent-instructions for Anya's local execution host.
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const CHAIN_BYTES: usize = 65_536;
const SOURCE_BYTES: usize = 1_048_576;
const CANDIDATES: [&str; 4] = [
    "AGENTS.md",
    "Anya.md",
    "AGENTS.local.md",
    "Anya.local.md",
];

pub fn project_root(cwd: &Path) -> Option<PathBuf> {
    let cwd = fs::canonicalize(cwd).ok()?;
    if !cwd.is_dir() {
        return None;
    }
    for dir in cwd.ancestors() {
        match fs::symlink_metadata(dir.join(".git")) {
            Ok(_) => return Some(dir.to_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(cwd)
}

fn global_roots() -> Vec<PathBuf> {
    [("DSH_HOME", ".dsh"), ("DSH_AGENTS_HOME", ".agents")]
        .into_iter()
        .filter_map(|(key, default)| {
            std::env::var_os(key)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .or_else(|| dirs::home_dir().map(|h| h.join(default)))
        })
        .filter_map(|p| fs::canonicalize(p).ok())
        .collect()
}

// Keep Anya's @file imports, confined to the same root even through symlinks.
fn source(
    root: &Path,
    path: &Path,
    visited: &mut HashSet<PathBuf>,
    depth: usize,
) -> Option<String> {
    if depth > 3 || visited.len() >= 8 {
        return None;
    }
    let resolved = fs::canonicalize(path).ok()?;
    if !resolved.starts_with(root) || !visited.insert(resolved.clone()) {
        return None;
    }
    let meta = fs::metadata(&resolved).ok()?;
    if !meta.is_file() || meta.len() > SOURCE_BYTES as u64 {
        return None;
    }
    let mut text = String::new();
    fs::File::open(&resolved)
        .ok()?
        .take(SOURCE_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() > SOURCE_BYTES || text.trim().is_empty() {
        return None;
    }
    let mut body = text.trim().to_owned();
    for line in text.lines() {
        if body.len() >= CHAIN_BYTES || visited.len() >= 8 {
            break;
        }
        let Some(name) = line.trim().strip_prefix('@').map(str::trim) else {
            continue;
        };
        if name.is_empty() || name.contains("..") || Path::new(name).is_absolute() {
            continue;
        }
        let file = resolved.parent()?.join(name);
        if let Some(contents) = source(root, &file, visited, depth + 1) {
            body.push_str(&format!("\n\n## {name}\n{contents}"));
        }
    }
    Some(body)
}

#[derive(Default)]
struct Chain {
    blocks: VecDeque<String>,
    bytes: usize,
    omitted: bool,
}

impl Chain {
    fn add(&mut self, root: &Path, file: &Path, label: &Path, seen: &mut HashSet<String>) {
        let Some(text) = source(root, file, &mut HashSet::new(), 0) else {
            return;
        };
        if !seen.insert(text.clone()) {
            return;
        }
        let block = format!("Instructions from: {}\n\n{text}\n\n", label.display());
        self.bytes += block.len();
        self.blocks.push_back(block);
        // Retain the most specific files first, including at least part of the last one.
        while self.blocks.len() > 1 && self.bytes > CHAIN_BYTES {
            self.bytes -= self.blocks.pop_front().unwrap().len();
            self.omitted = true;
        }
    }

    fn finish(self) -> String {
        let mut text = self.blocks.into_iter().collect::<String>();
        if self.omitted || text.len() > CHAIN_BYTES {
            let marker = "[Some instructions omitted or truncated to fit the byte budget]\n";
            let max = CHAIN_BYTES - marker.len();
            if self.omitted && (max + 1..=CHAIN_BYTES).contains(&text.len()) {
                return text;
            }
            if text.len() > max {
                let mut cut = max;
                while !text.is_char_boundary(cut) {
                    cut -= 1;
                }
                text.truncate(cut);
            }
            text.insert_str(0, marker);
        }
        text
    }
}

pub fn load(cwd: Option<&Path>, touched: &BTreeSet<PathBuf>) -> Option<String> {
    render(&global_roots(), cwd, touched)
}

pub(super) fn render(
    globals: &[PathBuf],
    cwd: Option<&Path>,
    touched: &BTreeSet<PathBuf>,
) -> Option<String> {
    let mut personal = Chain::default();
    let mut seen = HashSet::new();
    for home in globals {
        let path = home.join("AGENTS.md");
        personal.add(home, &path, &path, &mut seen);
    }
    let mut project = Chain::default();
    if let Some(cwd) = cwd.and_then(|p| fs::canonicalize(p).ok()) {
        if let Some(root) = project_root(&cwd) {
            let mut dirs = BTreeSet::new();
            for dir in std::iter::once(cwd.clone())
                .chain(touched.iter().filter_map(|p| fs::canonicalize(p).ok()))
            {
                if dir.starts_with(&cwd) {
                    dirs.extend(
                        dir.ancestors()
                            .take_while(|p| p.starts_with(&root))
                            .map(Path::to_owned),
                    );
                }
            }
            let mut dirs = dirs.into_iter().collect::<Vec<_>>();
            dirs.sort_by_key(|dir| dir.components().count());
            for dir in dirs {
                let mut seen = HashSet::new();
                for name in CANDIDATES {
                    let path = dir.join(name);
                    project.add(&root, &path, path.strip_prefix(&root).unwrap(), &mut seen);
                }
                // Legacy Anya projects may have only a singular agent.md.
                if seen.is_empty() {
                    for name in ["agent.md", "Agent.md", "agents.md"] {
                        let path = dir.join(name);
                        project.add(&root, &path, path.strip_prefix(&root).unwrap(), &mut seen);
                        if !seen.is_empty() {
                            break;
                        }
                    }
                }
            }
        }
    }
    let text = personal.finish() + &project.finish();
    (!text.is_empty()).then_some(text)
}

pub fn file_target(name: &str, args: &serde_json::Value) -> Option<PathBuf> {
    let key = match name {
        "read" | "write" | "edit" => "file_path",
        "read_file" | "write_file" | "replace_in_file" | "replace_many_in_file" => "path",
        _ => return None,
    };
    args[key]
        .as_str()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

// Only the execution host supplies the absolute path. Never replay a relative
// path against a different workspace when recovering a conversation.
pub fn target_dir(cwd: &Path, name: &str, args: &serde_json::Value) -> Option<PathBuf> {
    let path = cwd.join(file_target(name, args)?);
    path.parent().map(Path::to_owned)
}

pub fn history_dirs(messages: &[crate::core::runtime::ChatMessage]) -> BTreeSet<PathBuf> {
    messages
        .iter()
        .flat_map(|m| m.tool_activities.iter().flatten())
        .filter(|a| a.success && a.status == "done" && a.subagent_id.is_none())
        .filter_map(|a| {
            let args = a.arguments.as_ref()?;
            file_target(&a.tool_name, args)?;
            let dir = PathBuf::from(args["_instructionDir"].as_str()?);
            dir.is_absolute().then_some(dir)
        })
        .collect()
}

pub fn replace_rules(
    messages: &mut Vec<crate::core::runtime::ChatMessage>,
    session: &str,
    rules: Option<String>,
) -> bool {
    use crate::core::runtime::{MessageStatus, Role};
    let id = format!("rules-{session}");
    let index = messages
        .iter()
        .position(|m| m.role == Role::System && m.id == id);
    let content = rules.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if index.map(|i| messages[i].content.as_str()) == content {
        return false;
    }
    if let Some(i) = index {
        messages.remove(i);
    }
    if let Some(text) = content {
        let mut message = crate::core::chat::conversation_manager::create_message(
            session,
            Role::System,
            text.to_owned(),
            MessageStatus::Done,
        );
        message.id = id;
        let pos = index.unwrap_or_else(|| {
            messages
                .iter()
                .take_while(|m| m.role == Role::System)
                .count()
        });
        messages.insert(pos, message);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scoped_rules_follow_successful_tools_and_disappear_on_switch() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let cwd = root.join("app");
        let nested = cwd.join("src");
        let other = root.join("other");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir(&other).unwrap();
        fs::write(root.join(".git"), "gitdir: test").unwrap();
        fs::write(root.join("AGENTS.md"), "root rule").unwrap();
        fs::write(root.join("Anya.md"), " root rule\n").unwrap();
        fs::write(cwd.join("Anya.md"), "anya rule").unwrap();
        fs::write(cwd.join("AGENTS.local.md"), "local rule").unwrap();
        fs::write(cwd.join("Anya.local.md"), "overlay").unwrap();
        fs::write(nested.join("AGENTS.md"), "child rule").unwrap();
        let initial = render(&[], Some(&cwd), &Default::default()).unwrap();
        assert_eq!(initial.matches("root rule").count(), 1);
        assert!(initial.find("root rule").unwrap() < initial.find("anya rule").unwrap());
        assert!(initial.find("anya rule").unwrap() < initial.find("local rule").unwrap());
        assert!(initial.find("local rule") < initial.find("overlay"));
        assert!(!initial.contains("child rule"));
        let args = json!({"file_path":"src/lib.rs"});
        assert!(target_dir(&cwd, "bash", &args).is_none());
        for name in ["read", "write", "edit"] {
            assert_eq!(target_dir(&cwd, name, &args).unwrap(), nested);
        }
        let dirs = BTreeSet::from([
            target_dir(&cwd, "write_file", &json!({"path":"src/lib.rs"})).unwrap(),
        ]);
        let mut messages = vec![];
        let snapshot = || render(&[], Some(&cwd), &dirs);
        assert!(replace_rules(&mut messages, "test", snapshot()));
        assert!(!replace_rules(&mut messages, "test", snapshot()));
        assert!(messages[0].content.contains("child rule"));
        fs::write(nested.join("AGENTS.md"), "new child").unwrap();
        assert!(replace_rules(&mut messages, "test", snapshot()));
        assert_eq!(messages.len(), 1);
        assert!(messages[0].content.contains("new child"));
        assert!(!render(&[], Some(&other), &dirs)
            .unwrap()
            .contains("new child"));
        fs::remove_file(nested.join("AGENTS.md")).unwrap();
        assert!(replace_rules(&mut messages, "test", snapshot()));
        assert!(!messages[0].content.contains("new child"));
        assert!(replace_rules(&mut messages, "test", None));
        assert!(messages.is_empty());
    }

    #[test]
    fn resume_uses_only_successful_main_agent_directories() {
        use crate::core::runtime::{MessageStatus, Role, ToolActivity};
        let temp = tempfile::tempdir().unwrap();
        let mut message = crate::core::chat::conversation_manager::create_message(
            "session",
            Role::Assistant,
            String::new(),
            MessageStatus::Done,
        );
        let activity = |status: &str, name: &str, subagent: Option<String>| ToolActivity {
            id: name.into(),
            subagent_id: subagent,
            parent_activity_id: None,
            tool_name: "read".into(),
            title: "read".into(),
            kind: "read".into(),
            detail: None,
            arguments: Some(
                json!({"file_path":"src/file.txt","_instructionDir":temp.path().join(name)}),
            ),
            result: None,
            preview: None,
            success: status != "error",
            status: status.into(),
        };
        message.tool_activities = Some(vec![
            activity("done", "good", None),
            activity("error", "failed", None),
            activity("running", "running", None),
            activity("done", "child", Some("helper".into())),
        ]);
        assert_eq!(
            history_dirs(&[message]),
            BTreeSet::from([temp.path().join("good")])
        );
    }

    #[test]
    fn globals_and_project_have_independent_byte_limits() {
        let temp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        let a = root.join("a");
        let b = root.join("b");
        let child = root.join("repo");
        for dir in [&a, &b, &child] {
            fs::create_dir(dir).unwrap();
        }
        for dir in [&a, &b] {
            fs::write(dir.join("AGENTS.md"), "global".repeat(9000)).unwrap();
        }
        fs::create_dir(root.join(".git")).unwrap();
        fs::write(root.join("AGENTS.md"), "broad").unwrap();
        fs::write(child.join("AGENTS.md"), "具体".repeat(20000)).unwrap();
        fs::write(child.join("Anya.md"), "x".repeat(SOURCE_BYTES + 1)).unwrap();
        let rules = render(&[a, b], Some(&child), &Default::default()).unwrap();
        assert_eq!(rules.matches("global").count(), 9000);
        assert!(rules.contains("具体") && !rules.contains("broad"));
        assert!(rules.len() > CHAIN_BYTES && rules.len() <= 2 * CHAIN_BYTES);
        assert!(!rules.contains("Anya.md"));
    }
}
