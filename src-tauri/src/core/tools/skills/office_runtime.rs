//! Materialize the pinned document runtime for workspace scripts.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tauri::Manager;

use crate::core::runtime_components::Component;
use crate::core::tools::context::ToolContext;
use crate::core::tools::error::ToolError;

const API: &str = include_str!("../../../../prompts/skills/office-api.md");

pub(crate) fn disabled_marker(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    Ok(app
        .path()
        .app_data_dir()?
        .join("office-components")
        .join(".disabled"))
}

fn runtime_source(ctx: &ToolContext) -> Result<PathBuf, ToolError> {
    if let Some(app) = &ctx.app_handle {
        if disabled_marker(app).is_ok_and(|path| path.exists()) {
            return Err(ToolError::new(
                "Office is disabled. Enable it in Settings > Components.",
            ));
        }
    }
    Component::Office.ensure()
}

fn materialize(source: &Path, dest: PathBuf) -> Result<PathBuf, ToolError> {
    static MATERIALIZE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = MATERIALIZE_LOCK
        .lock()
        .map_err(|_| ToolError::new("Office runtime materialization lock failed"))?;
    use crate::core::tools::file_io::atomic_write;
    fs::create_dir_all(&dest)?;
    for filename in ["runtime.mjs", "cli.mjs", "THIRD_PARTY_LICENSES.txt"] {
        let target = dest.join(filename);
        let bytes = fs::read(source.join(filename))?;
        if fs::read(&target).is_ok_and(|existing| existing == bytes) {
            continue;
        }
        atomic_write(&target, bytes)?;
    }
    if fs::read(dest.join("API.md")).ok().as_deref() != Some(API.as_bytes()) {
        atomic_write(&dest.join("API.md"), API)?;
    }
    let config = dest.join("kit-path.json");
    let bytes = serde_json::to_vec(&serde_json::json!({
        "resourceDirectory": fs::canonicalize(source)?.to_string_lossy(),
    }))
    .map_err(|error| ToolError::new(error.to_string()))?;
    if fs::read(&config).ok().as_ref() != Some(&bytes) {
        atomic_write(&config, bytes)?;
    }
    Ok(dest)
}

pub fn prepare(ctx: &ToolContext) -> Result<String, ToolError> {
    let source = runtime_source(ctx)?;
    let deno = Component::Deno.ensure()?;
    let dir = materialize(&source, crate::core::tools::artifacts::office_dir()?)?;
    let module_url = reqwest::Url::from_file_path(dir.join("runtime.mjs"))
        .map_err(|_| ToolError::new("Cannot construct document runtime module URL"))?;
    Ok(format!(
        "## Document runtime\nDeno executable: `{}`\nRuntime import URL: `{module_url}`\nCLI: `{}/cli.mjs`\nAPI reference: `{}/API.md`\nBundled Office Node: `{}`\n\nUse these exact paths; dependencies and LibreOffice Kit are bundled, so no npm install or network is required.\nWrite task-specific JavaScript in the workspace and execute it with run_shell using the bundled Deno (`run --no-prompt --allow-read --allow-write --allow-env <script>`). Rendering, conversion and recalculation additionally need `--allow-run` for the exact bundled Office Node path and `taskkill.exe`. System LibreOffice and Poppler are not required. Use PowerShell's `&` operator before a quoted executable. Read API.md before authoring.\nNo active Office window or unsaved selection is read; operate on saved files. Do not use COM/ActiveX/PowerShell Office automation.\n",
        deno.display(), dir.display(), dir.display(), source.join(if cfg!(windows) { "node.exe" } else { "node" }).display()
    ))
}

pub fn is_office_document(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|v| v.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("docx" | "dotx" | "xlsx" | "xlsm" | "pptx")
    )
}

pub fn read_file(
    ctx: &ToolContext,
    path: &Path,
    options: &serde_json::Value,
) -> Result<String, ToolError> {
    ctx.ensure_not_cancelled()?;
    let dir = runtime_source(ctx)?;
    let deno = Component::Deno.ensure()?;
    read_snapshot(&dir, &deno, path, options, || ctx.is_cancelled())
}

struct Reader {
    child: std::process::Child,
    replies: std::sync::mpsc::Receiver<String>,
    dir: PathBuf,
    last: Instant,
}
impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
static READER: std::sync::Mutex<Option<Reader>> = std::sync::Mutex::new(None);
const IDLE: Duration = Duration::from_secs(30);

fn start_reader(dir: &Path, deno: &Path) -> Result<Reader, ToolError> {
    use std::io::{BufRead, BufReader};
    let mut command = Command::new(deno);
    command
        .args([
            "run",
            "--cached-only",
            "--no-prompt",
            "--allow-read",
            "--allow-env",
        ])
        .arg(dir.join("cli.mjs"))
        .arg("serve")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::runtime::terminal::prepare_command(&mut command);
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let (tx, replies) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let pid = child.id();
    std::thread::spawn(move || {
        let mut delay = IDLE;
        loop {
            std::thread::sleep(delay);
            let Ok(mut slot) = READER.lock() else { return };
            let Some(reader) = slot.as_ref().filter(|r| r.child.id() == pid) else {
                return;
            };
            delay = IDLE.saturating_sub(reader.last.elapsed());
            if delay.is_zero() {
                slot.take();
                return;
            }
        }
    });
    Ok(Reader {
        child,
        replies,
        dir: dir.to_owned(),
        last: Instant::now(),
    })
}

pub(crate) fn read_snapshot(
    dir: &Path,
    deno: &Path,
    path: &Path,
    options: &serde_json::Value,
    cancelled: impl Fn() -> bool,
) -> Result<String, ToolError> {
    use std::io::Write;
    let start = Instant::now();
    let check = || {
        if cancelled() {
            return Err(ToolError::cancelled());
        }
        if start.elapsed() >= Duration::from_secs(120) {
            return Err(ToolError::new("Office read timed out"));
        }
        Ok(())
    };
    let mut slot = loop {
        check()?;
        match READER.try_lock() {
            Ok(s) => break s,
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(15))
            }
            Err(_) => return Err(ToolError::new("Office reader unavailable")),
        }
    };
    let mut reader = match slot.take() {
        Some(mut r) if r.dir == dir => {
            if r.child.try_wait()?.is_none() {
                r
            } else {
                start_reader(dir, deno)?
            }
        }
        _ => start_reader(dir, deno)?,
    };
    let request = serde_json::json!({"path":path,"options":options});
    writeln!(reader.child.stdin.as_mut().unwrap(), "{request}")?;
    loop {
        check()?;
        match reader.replies.recv_timeout(Duration::from_millis(30)) {
            Ok(line) => {
                if std::env::var_os("ANYA_OFFICE_TIMING").is_some() {
                    eprintln!(
                        "Office read: {} ms, {} bytes",
                        start.elapsed().as_millis(),
                        line.len()
                    );
                }
                reader.last = Instant::now();
                if let Some(err) = line.strip_prefix('-') {
                    *slot = Some(reader);
                    return Err(ToolError::new(
                        serde_json::from_str::<String>(err).unwrap_or_default(),
                    ));
                }
                let data = line
                    .strip_prefix('+')
                    .ok_or_else(|| ToolError::new("Invalid Office reader response"))?;
                *slot = Some(reader);
                return Ok(data.to_owned());
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return Err(ToolError::new("Office reader stopped unexpectedly")),
        }
    }
}

pub(crate) fn transform(
    ctx: &ToolContext,
    tool: &str,
    input: &Path,
    args: &serde_json::Value,
) -> Result<String, ToolError> {
    let source = runtime_source(ctx)?;
    let output_dir = std::env::temp_dir().join(format!("anya-office-{}", uuid::Uuid::new_v4()));
    let format = args["format"].as_str().unwrap_or("png");
    if !matches!(
        format,
        "pdf" | "docx" | "odt" | "txt" | "xlsx" | "ods" | "csv" | "pptx" | "odp" | "png"
    ) {
        return Err(ToolError::new("Unsupported output format"));
    }
    let output = output_dir.join(format!("output.{format}"));
    let mut options = serde_json::json!({"inputPath":input});
    if tool == "office_render" {
        options["outputDir"] = serde_json::json!(output_dir.join("pages"));
    } else {
        options["outputPath"] = serde_json::json!(output);
    }
    for key in ["sheet", "pages", "range", "dpi"] {
        if let Some(value) = args.get(key) {
            options[key] = value.clone();
        }
    }
    let method = match tool {
        "office_render" => "renderImages",
        "office_convert" => "convert",
        "office_recalculate" => "recalculate",
        _ => return Err(ToolError::new("Unknown Office operation")),
    };
    fs::create_dir(&output_dir)?;
    let mut command = Command::new(source.join(if cfg!(windows) { "node.exe" } else { "node" }));
    command
        .current_dir(source.join("kit"))
        .args([
            "--input-type=module",
            "-e",
            include_str!("office-operation.mjs"),
            "--",
            method,
        ])
        .arg(options.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::runtime::terminal::prepare_command(&mut command);
    run_office(ctx, command)
}

fn run_office(ctx: &ToolContext, mut command: Command) -> Result<String, ToolError> {
    ctx.ensure_not_cancelled()?;
    let started = Instant::now();
    let mut child = command
        .spawn()
        .map_err(|error| ToolError::new(format!("Office reader failed to start: {error}")))?;
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut stdout).take(4 * 1024 * 1024).read_to_end(&mut bytes);
        bytes
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut stderr).take(64 * 1024).read_to_end(&mut bytes);
        bytes
    });
    let result = loop {
        if ctx.is_cancelled() {
            break Err(ToolError::cancelled());
        }
        if started.elapsed() >= Duration::from_secs(120) {
            break Err(ToolError::new(
                "Office operation timed out after 120 seconds",
            ));
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(error) => break Err(ToolError::new(error.to_string())),
        }
    };
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let output = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    let errors = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
    if std::env::var_os("ANYA_OFFICE_TIMING").is_some() {
        eprintln!(
            "Office process: {} ms, output {} bytes",
            started.elapsed().as_millis(),
            output.len()
        );
    }
    if !result?.success() {
        return Err(ToolError::new(format!("Office reader failed: {errors}")));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires built Office and Deno components"]
    fn reuses_offline_reader_and_discards_cancelled_process() {
        let dir = Component::Office.installed().unwrap();
        let deno = Component::Deno.installed().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("文档.docx");
        let options = serde_json::json!({});
        let mut pid = None;
        for word in ["001", "002"] {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
            zip.start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            write!(
                zip,
                "<document><body><p><t>{word}</t></p></body></document>"
            )
            .unwrap();
            zip.finish().unwrap();
            let result = read_snapshot(&dir, &deno, &path, &options, || false).unwrap();
            assert!(result.contains(word), "{result}");
            let current = READER.lock().unwrap().as_ref().unwrap().child.id();
            assert_eq!(*pid.get_or_insert(current), current);
        }
        let calls = std::cell::Cell::new(0);
        assert!(read_snapshot(&dir, &deno, &path, &options, || {
            calls.set(calls.get() + 1);
            calls.get() > 1
        })
        .is_err());
        assert!(READER.lock().unwrap().is_none());
    }

    #[test]
    fn materializes_packaged_assets_without_source_tree_dependency() {
        let temp =
            std::env::temp_dir().join(format!("anya-office-runtime-{}", uuid::Uuid::new_v4()));
        let source = temp.join("installed-resources");
        let workspace = temp.join("workspace");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&workspace).unwrap();
        for name in ["runtime.mjs", "cli.mjs", "THIRD_PARTY_LICENSES.txt"] {
            fs::write(source.join(name), format!("packaged {name}")).unwrap();
        }
        let dest = materialize(&source, temp.join("runtimes/office/v1")).unwrap();
        fs::write(dest.join("builder.mjs"), "user script").unwrap();
        materialize(&source, temp.join("runtimes/office/v1")).unwrap();
        assert_eq!(
            fs::read_to_string(dest.join("runtime.mjs")).unwrap(),
            "packaged runtime.mjs"
        );
        assert_eq!(
            fs::read_to_string(dest.join("builder.mjs")).unwrap(),
            "user script"
        );
        assert!(dest.join("API.md").is_file());
        assert!(!workspace.join(".anya").exists());
        assert!(dest.join("kit-path.json").is_file());
        fs::remove_dir_all(temp).unwrap();
    }
}
