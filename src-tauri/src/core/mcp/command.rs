use std::io::BufRead;
use std::io::BufReader;
use std::thread;

use crate::core::tools::error::ToolError;
use crate::models::settings::McpServerConfig;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::remote_auth;
use super::runtime::{file_exists, find_node_exe, find_npm_js_cli, look_for_command, search_dirs};

fn resolve_mcp_program(command: &str) -> PathBuf {
    let as_path = PathBuf::from(command);
    if as_path.components().count() > 1 || file_exists(&as_path) {
        #[cfg(windows)]
        {
            return super::runtime::prefer_win32_executable(as_path);
        }
        #[cfg(not(windows))]
        {
            return as_path;
        }
    }

    if let Some(found) = look_for_command(command, &search_dirs()) {
        return found;
    }

    as_path
}

fn apply_mcp_env(cmd: &mut Command, config: &McpServerConfig) {
    if let Some(path) = super::runtime::enriched_path_value() {
        cmd.env("PATH", &path);
        #[cfg(windows)]
        cmd.env("Path", &path);
    }
    for (k, v) in &config.env {
        cmd.env(k, v);
    }
    if remote_auth::uses_mcp_remote(config)
        && !config
            .env
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case("MCP_REMOTE_CONFIG_DIR"))
    {
        if let Some(dir) = remote_auth::mcp_remote_config_dir() {
            cmd.env("MCP_REMOTE_CONFIG_DIR", dir);
        }
    }
}

pub(super) fn google_client_id() -> Option<&'static str> {
    option_env!("ANYA_GOOGLE_DESKTOP_CLIENT_ID").filter(|id| !id.trim().is_empty())
}

fn sign_in_to_google(endpoint: &str, id: &str) -> Result<(), ToolError> {
    let root = remote_auth::mcp_remote_config_dir()
        .ok_or_else(|| ToolError::new("MCP credentials directory unavailable"))?;
    let file = root
        .join(format!(
            "mcp-remote-{}",
            remote_auth::MCP_REMOTE_PINNED_VERSION
        ))
        .join(format!(
            "{}_tokens.json",
            remote_auth::server_url_hash(endpoint)
        ));
    let mut cmd = Command::new(super::runtime::builtin_runtime()?.0);
    cmd.arg("-e")
        .arg(include_str!("google-login.cjs"))
        .env("ANYA_GOOGLE_DESKTOP_CLIENT_ID", id)
        .env(
            "ANYA_GOOGLE_DESKTOP_CLIENT_SECRET",
            option_env!("ANYA_GOOGLE_DESKTOP_CLIENT_SECRET").unwrap_or(""),
        )
        .env("ANYA_GOOGLE_TOKEN_FILE", file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::runtime::terminal::prepare_command(&mut cmd);
    match cmd.status()?.code() {
        Some(0) => Ok(()),
        Some(2) => Err(ToolError::new("ANYA_MCP_TIMEOUT")),
        Some(3) => Err(ToolError::new("ANYA_MCP_DENIED")),
        _ => Err(ToolError::new("ANYA_GOOGLE_LOGIN_FAILED")),
    }
}

pub(super) fn spawn_config(config: &McpServerConfig) -> Result<McpServerConfig, ToolError> {
    let mut next = config.clone();
    let Some(raw) = remote_auth::mcp_remote_server_url(config) else {
        return Ok(next);
    };
    let _ = remote_auth::pin_mcp_remote_args(&mut next.args);
    let url = url::Url::parse(&raw).map_err(|_| ToolError::new("Invalid MCP URL"))?;
    let host = url.host_str().unwrap_or("").trim_end_matches('.');
    if [
        "api.smithery.ai",
        "server.smithery.ai",
        "smithery.run",
        "run.tools",
    ]
    .iter()
    .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
    {
        return Err(ToolError::new("Smithery Connect has retired. Open MCP settings and select Connect to migrate this service."));
    }
    // Only supply Anya's public desktop registration to the bundled Gmail preset.
    if matches!(config.source.as_deref(), Some("smithery" | "builtin"))
        && config.qualified_name.as_deref() == Some("gmail")
        && config.command == "npx"
        && next.args
            == [
                "-y",
                &remote_auth::mcp_remote_package_spec(),
                "https://gmailmcp.googleapis.com/mcp/v1self",
            ]
        && config.env.is_empty()
    {
        let id =
            google_client_id().ok_or_else(|| ToolError::new("ANYA_GOOGLE_LOGIN_UNAVAILABLE"))?;
        sign_in_to_google(&raw, id)?;
        let mut info = serde_json::json!({ "client_id": id });
        if let Some(secret) =
            option_env!("ANYA_GOOGLE_DESKTOP_CLIENT_SECRET").filter(|s| !s.is_empty())
        {
            info["client_secret"] = secret.into();
        }
        next.args
            .extend(["--static-oauth-client-info".into(), info.to_string()]);
    }
    if !next
        .args
        .iter()
        .any(|arg| arg == "--static-oauth-client-metadata")
    {
        next.args.extend([
            "--static-oauth-client-metadata".into(),
            r#"{"client_name":"Anya"}"#.into(),
        ]);
    }
    if !next.args.iter().any(|arg| arg == "--auth-timeout") {
        next.args.extend(["--auth-timeout".into(), "180".into()]);
    }
    Ok(next)
}

/// The OAuth bridge already opens the browser and owns the callback listener.
/// Do not open URLs a second time or print OAuth parameters and headers from stderr.
pub(super) fn forward_mcp_stderr(
    stderr: std::process::ChildStderr,
    server_id: String,
    is_bridge: bool,
    on_bridge_message: impl Fn(&str) + Send + 'static,
) {
    thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if is_bridge {
                if let Some((_, message)) = line.split_once("] ") {
                    on_bridge_message(message);
                }
            } else if !line.trim().is_empty() {
                eprintln!("[mcp:{server_id}] {line}");
            }
        }
    });
}

pub(super) fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
    }
}

fn quote_cmd_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".to_string();
    }
    if arg.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("\"{}\"", arg.replace('"', "\"\""))
    } else {
        arg.to_string()
    }
}

fn node_script_command(node: PathBuf, script: PathBuf) -> Command {
    // Tauri's canonical Windows path works for CreateProcess, but Node's
    // module loader rejects the verbatim prefix on its entry script.
    #[cfg(windows)]
    let script = crate::runtime::terminal::strip_verbatim_path(script);
    let mut cmd = Command::new(node);
    cmd.arg(script);
    cmd
}

/// Build a spawnable command. On Windows, prefer `node.exe npx-cli.js` so we never
/// CreateProcess the extensionless nvm `npx` shim (os error 193).
pub(crate) fn build_mcp_command(config: &McpServerConfig) -> Result<(Command, String), ToolError> {
    let command = config.command.trim();
    let lower = command.to_ascii_lowercase();

    if remote_auth::is_builtin_github(config) {
        let name = if cfg!(windows) {
            "github-mcp-server.exe"
        } else {
            "github-mcp-server"
        };
        let binary = super::runtime::resource_roots()
            .into_iter()
            .map(|root| root.join("mcp").join(name))
            .find(|path| path.is_file())
            .ok_or_else(|| ToolError::new("ANYA_MCP_BUILTIN_MISSING"))?;
        let mut cmd = Command::new(binary);
        cmd.args([
            "stdio",
            "--toolsets",
            "context,repos,issues,pull_requests",
            "--oauth-scopes",
            "repo,read:org",
        ]);
        // The built-in uses github.com and the account chosen in the consent window.
        for (key, _) in std::env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GITHUB_")
            {
                cmd.env_remove(key);
            }
        }
        return Ok((cmd, "GitHub MCP".into()));
    }
    if config.source.as_deref() == Some("builtin")
        && lower == "npx"
        && config.args.get(1) == Some(&remote_auth::mcp_remote_package_spec())
        && config.args.first().map(String::as_str) == Some("-y")
    {
        let (node, proxy) = super::runtime::builtin_runtime()?;
        let mut cmd = node_script_command(node, proxy);
        cmd.args(&config.args[2..]);
        apply_mcp_env(&mut cmd, config);
        return Ok((cmd, "Anya MCP".into()));
    }

    #[cfg(windows)]
    {
        if lower == "npx" {
            if let (Some(node), Some(cli)) = (find_node_exe(), find_npm_js_cli("npx-cli.js")) {
                let summary = format!("{} {}", node.display(), cli.display());
                let mut cmd = Command::new(&node);
                cmd.arg(&cli);
                cmd.args(&config.args);
                apply_mcp_env(&mut cmd, config);
                return Ok((cmd, summary));
            }
        }
        if lower == "npm" {
            if let (Some(node), Some(cli)) = (find_node_exe(), find_npm_js_cli("npm-cli.js")) {
                let summary = format!("{} {}", node.display(), cli.display());
                let mut cmd = Command::new(&node);
                cmd.arg(&cli);
                cmd.args(&config.args);
                apply_mcp_env(&mut cmd, config);
                return Ok((cmd, summary));
            }
        }
    }

    #[cfg(not(windows))]
    {
        if lower == "npx" {
            if let (Some(node), Some(cli)) = (find_node_exe(), find_npm_js_cli("npx-cli.js")) {
                let summary = format!("{} {}", node.display(), cli.display());
                let mut cmd = Command::new(&node);
                cmd.arg(&cli);
                cmd.args(&config.args);
                apply_mcp_env(&mut cmd, config);
                return Ok((cmd, summary));
            }
        }
    }

    let program = resolve_mcp_program(command);

    #[cfg(windows)]
    {
        let ext = program
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let need_cmd = matches!(ext.as_str(), "cmd" | "bat")
            || matches!(
                lower.as_str(),
                "npx" | "npm" | "uvx" | "pnpm" | "yarn" | "bun" | "deno"
            );
        if need_cmd && remote_auth::uses_mcp_remote(config) {
            return Err(ToolError::new("ANYA_MCP_RUNTIME_MISSING"));
        }
        if need_cmd {
            let launch = if matches!(ext.as_str(), "cmd" | "bat" | "exe" | "com") {
                program.clone()
            } else if let Some(found) = look_for_command(command, &search_dirs()) {
                found
            } else {
                PathBuf::from(format!("{command}.cmd"))
            };
            let mut parts = vec![quote_cmd_arg(&launch.to_string_lossy())];
            parts.extend(config.args.iter().map(|a| quote_cmd_arg(a)));
            let line = parts.join(" ");
            let summary = format!("cmd.exe /C {}", launch.display());
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/D", "/S", "/C", &line]);
            apply_mcp_env(&mut cmd, config);
            return Ok((cmd, summary));
        }
    }

    if !file_exists(&program) && program.components().count() == 1 {
        return Err(ToolError::new(format!(
            "cannot find MCP program `{command}` on PATH (looked in Node/nvm dirs). Install Node.js or set a full path in MCP settings."
        )));
    }

    let summary = program.display().to_string();
    let mut cmd = Command::new(&program);
    cmd.args(&config.args);
    apply_mcp_env(&mut cmd, config);
    Ok((cmd, summary))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn node_loads_bridge_entry_from_canonical_windows_resource_path() {
        let path = std::env::temp_dir().join(format!("Anya MCP {}.mjs", uuid::Uuid::new_v4()));
        std::fs::write(&path, "process.stdout.write('bridge ready')").unwrap();
        let canonical = path.canonicalize().unwrap();
        let output = node_script_command(find_node_exe().unwrap(), canonical).output();
        std::fs::remove_file(path).unwrap();
        let output = output.unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.stdout, b"bridge ready");
    }
}
