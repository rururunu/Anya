use crate::core::tools::error::ToolError;
use crate::models::settings::McpServerConfig;
use crate::runtime::terminal::prepare_command;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::command::{build_mcp_command, forward_mcp_stderr, kill_process_tree, spawn_config};
use super::remote_auth;

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(30);
type HandshakeResult = Result<(McpProcess, Vec<Value>), ToolError>;

enum HandshakeEvent {
    Authorized,
    Ready,
    Finished(HandshakeResult),
}

pub(super) struct McpProcess {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<std::process::ChildStdout>,
    next_id: u64,
}

impl McpProcess {
    pub(in crate::core::mcp) fn spawn(
        config: &McpServerConfig,
    ) -> Result<(Self, Vec<Value>), ToolError> {
        let config = spawn_config(config)?;
        let timeout =
            if remote_auth::uses_mcp_remote(&config) || remote_auth::is_builtin_github(&config) {
                Duration::from_secs(200)
            } else {
                Duration::from_secs(60)
            };

        let mut authorized = false;
        let result = Self::spawn_once(&config, timeout, &mut authorized);
        if result.is_err() && authorized {
            // A fresh grant is on disk. Restart the stalled bridge once with that grant.
            return Self::spawn_once(&config, DISCOVERY_TIMEOUT, &mut authorized);
        }
        result
    }

    fn spawn_once(
        config: &McpServerConfig,
        mut timeout: Duration,
        authorized: &mut bool,
    ) -> HandshakeResult {
        let config = config.clone();
        let pid_slot: Arc<Mutex<Option<u32>>> = Arc::new(Mutex::new(None));
        let pid_for_thread = Arc::clone(&pid_slot);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = Self::spawn_and_handshake(config, pid_for_thread, tx.clone());
            let _ = tx.send(HandshakeEvent::Finished(result));
        });

        loop {
            match rx.recv_timeout(timeout) {
                Ok(HandshakeEvent::Authorized) => {
                    *authorized = true;
                    timeout = DISCOVERY_TIMEOUT;
                }
                Ok(HandshakeEvent::Ready) => timeout = DISCOVERY_TIMEOUT,
                Ok(HandshakeEvent::Finished(result)) => return result,
                Err(_) => {
                    if let Ok(guard) = pid_slot.lock() {
                        if let Some(pid) = *guard {
                            kill_process_tree(pid);
                        }
                    }
                    return Err(ToolError::new(if timeout == DISCOVERY_TIMEOUT {
                        "ANYA_MCP_DISCOVERY_TIMEOUT"
                    } else {
                        "ANYA_MCP_TIMEOUT"
                    }));
                }
            }
        }
    }

    fn spawn_and_handshake(
        config: McpServerConfig,
        pid_slot: Arc<Mutex<Option<u32>>>,
        events: mpsc::Sender<HandshakeEvent>,
    ) -> Result<(Self, Vec<Value>), ToolError> {
        let (mut cmd, resolved) = build_mcp_command(&config)?;
        eprintln!("MCP `{}` launching via {resolved}", config.id);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        prepare_command(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| {
            ToolError::new(format!(
                "failed to start MCP `{}` via `{resolved}`: {e}",
                config.command
            ))
        })?;
        if let Ok(mut guard) = pid_slot.lock() {
            *guard = Some(child.id());
        }
        if let Some(stderr) = child.stderr.take() {
            let bundled_remote = config.source.as_deref() == Some("builtin")
                && remote_auth::uses_mcp_remote(&config);
            forward_mcp_stderr(
                stderr,
                config.id.clone(),
                remote_auth::uses_mcp_remote(&config) || remote_auth::is_builtin_github(&config),
                move |message| {
                    if bundled_remote {
                        // These messages come from the pinned mcp-remote bridge.
                        let event = match message {
                            "Recursively reconnecting for reason: authentication-needed" => {
                                HandshakeEvent::Authorized
                            }
                            "Local STDIO server running" => HandshakeEvent::Ready,
                            _ => return,
                        };
                        let _ = events.send(event);
                    }
                },
            );
        }
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ToolError::new("MCP stdin unavailable"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ToolError::new("MCP stdout unavailable"))?;
        let mut proc = Self {
            child,
            stdin,
            reader: BufReader::new(stdout),
            next_id: 1,
        };
        let _ = proc.request(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "Anya", "version": "0.1.2" }
            }),
        )?;
        proc.notify("notifications/initialized", json!({}))?;
        if remote_auth::is_builtin_github(&config) {
            // The official server authorizes lazily on the first tool call.
            let account = proc.request("tools/call", json!({"name":"get_me","arguments":{}}))?;
            let signed_in = account["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| item["text"].as_str())
                .filter_map(|text| serde_json::from_str::<Value>(text).ok())
                .any(|user| user["login"].is_string());
            if !signed_in {
                return Err(ToolError::new("ANYA_GITHUB_LOGIN_FAILED"));
            }
        }
        let tools = proc.list_tools()?;
        Ok((proc, tools))
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, ToolError> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        self.write_message(&msg)?;
        loop {
            let response = self.read_message()?;
            if response.get("id").and_then(|v| v.as_u64()) == Some(id)
                || response.get("id").and_then(|v| v.as_i64()) == Some(id as i64)
            {
                if let Some(error) = response.get("error") {
                    return Err(ToolError::new(format!("MCP error: {error}")));
                }
                return Ok(response.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), ToolError> {
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }))
    }

    fn write_message(&mut self, msg: &Value) -> Result<(), ToolError> {
        let mut body = serde_json::to_vec(msg)?;
        if body.contains(&b'\n') {
            return Err(ToolError::new(
                "MCP message must not contain embedded newlines",
            ));
        }
        body.push(b'\n');
        self.stdin
            .write_all(&body)
            .map_err(|e| ToolError::new(e.to_string()))?;
        self.stdin
            .flush()
            .map_err(|e| ToolError::new(e.to_string()))
    }

    fn read_message(&mut self) -> Result<Value, ToolError> {
        loop {
            let mut line = String::new();
            let n = self
                .reader
                .read_line(&mut line)
                .map_err(|e| ToolError::new(e.to_string()))?;
            if n == 0 {
                return Err(ToolError::new("MCP stdout closed"));
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            if lower.starts_with("content-length:") {
                continue;
            }
            return serde_json::from_str(trimmed).map_err(|e| {
                ToolError::new(format!("invalid MCP JSON line: {e}; line={trimmed}"))
            });
        }
    }

    pub(in crate::core::mcp) fn list_tools(&mut self) -> Result<Vec<Value>, ToolError> {
        let result = self.request("tools/list", json!({}))?;
        result
            .get("tools")
            .and_then(|t| t.as_array())
            .cloned()
            .ok_or_else(|| ToolError::new("MCP tools/list returned an invalid response"))
    }

    pub(super) fn call_tool(&mut self, name: &str, arguments: Value) -> Result<String, ToolError> {
        let result = self.request(
            "tools/call",
            json!({
                "name": name,
                "arguments": arguments
            }),
        )?;
        Ok(serde_json::to_string_pretty(&result)?)
    }
}

impl Drop for McpProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_after_authorization_when_first_tool_list_fails() {
        let grant = std::env::temp_dir().join(format!("anya-mcp-grant-{}", uuid::Uuid::new_v4()));
        let script = r#"
            const fs = require('node:fs');
            const grant = process.env.TEST_GRANT;
            const first = !fs.existsSync(grant);
            if (first) {
                fs.writeFileSync(grant, 'saved');
                console.error('[1] Recursively reconnecting for reason: authentication-needed');
            }
            require('node:readline').createInterface({input: process.stdin}).on('line', line => {
                const {method, id} = JSON.parse(line);
                if (!id) return;
                if (method === 'tools/list' && first) {
                    setTimeout(() => process.exit(1), 100);
                    return;
                }
                const result = method === 'tools/list' ? {tools: [{name: 'example'}]} : {};
                console.log(JSON.stringify({jsonrpc: '2.0', id, result}));
            });
        "#;
        let config = McpServerConfig {
            source: Some("builtin".into()),
            command: "node".into(),
            args: [
                "-e",
                script,
                "--",
                "mcp-remote",
                "https://example.invalid/mcp",
            ]
            .map(String::from)
            .to_vec(),
            env: vec![("TEST_GRANT".into(), grant.to_string_lossy().into_owned())],
            ..Default::default()
        };
        let result = McpProcess::spawn(&config);
        let _ = std::fs::remove_file(grant);
        let (_, tools) = result.unwrap();
        assert_eq!(tools, vec![json!({"name": "example"})]);
    }
}
