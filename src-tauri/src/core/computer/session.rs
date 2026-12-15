//! One Windows helper process and the named-pipe session that drives it.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader as AsyncBufReader};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

use super::protocol::{Desktop, Outcome};
use crate::core::tools::context::ToolContext;
use crate::core::tools::error::ToolError;

struct Link {
    child: Child,
    incoming: tokio::sync::mpsc::Receiver<Result<String, std::io::Error>>,
    write: tokio::io::WriteHalf<NamedPipeClient>,
    log: Arc<Mutex<String>>,
}

enum CommandMsg {
    Call {
        args: Value,
        stopped: Arc<AtomicBool>,
        ctx: Option<ToolContext>,
        reply: mpsc::Sender<Result<String, ToolError>>,
    },
    Shutdown(mpsc::Sender<()>),
}

static WORKER: Mutex<Option<tokio::sync::mpsc::Sender<CommandMsg>>> = Mutex::new(None);

pub fn call(
    args: Value,
    stopped: Arc<AtomicBool>,
    ctx: Option<ToolContext>,
) -> Result<String, ToolError> {
    let tx = worker()?;
    let (reply_tx, reply_rx) = mpsc::channel();
    tx.blocking_send(CommandMsg::Call {
        args,
        stopped,
        ctx,
        reply: reply_tx,
    })
    .map_err(|_| ToolError::new("Computer Use worker stopped"))?;
    reply_rx
        .recv()
        .map_err(|_| ToolError::new("Computer Use worker stopped"))?
}

pub fn shutdown() {
    let Some(tx) = WORKER.lock().ok().and_then(|mut guard| guard.take()) else {
        return;
    };
    let (done_tx, done_rx) = mpsc::channel();
    let _ = tx.blocking_send(CommandMsg::Shutdown(done_tx));
    let _ = done_rx.recv_timeout(Duration::from_secs(5));
}

fn worker() -> Result<tokio::sync::mpsc::Sender<CommandMsg>, ToolError> {
    let mut slot = WORKER
        .lock()
        .map_err(|_| ToolError::new("Computer Use worker lock"))?;
    if let Some(tx) = slot.as_ref() {
        return Ok(tx.clone());
    }
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    thread::Builder::new()
        .name("anya-cua".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(err) => {
                    tracing::error!("Computer Use runtime failed: {err}");
                    return;
                }
            };
            runtime.block_on(serve(rx));
        })
        .map_err(|err| ToolError::new(format!("Start Computer Use worker: {err}")))?;
    *slot = Some(tx.clone());
    Ok(tx)
}

async fn serve(mut rx: tokio::sync::mpsc::Receiver<CommandMsg>) {
    let mut desktop = Desktop::new();
    let mut link: Option<Link> = None;
    while let Some(command) = rx.recv().await {
        match command {
            CommandMsg::Shutdown(done) => {
                if let Some(link) = link.take() {
                    drop_link(link);
                }
                let _ = done.send(());
                break;
            }
            CommandMsg::Call {
                args,
                stopped,
                ctx,
                reply,
            } => {
                let result = dispatch(&mut link, &mut desktop, args, &stopped, ctx.as_ref()).await;
                if result.as_ref().is_err_and(resets_connection) {
                    if let Some(failed) = link.take() {
                        tracing::warn!("Computer Use helper reset: {result:?}");
                        drop_link(failed);
                        desktop.reset_connection();
                    }
                }
                let _ = reply.send(result);
            }
        }
    }
}

async fn dispatch(
    link: &mut Option<Link>,
    desktop: &mut Desktop,
    args: Value,
    stopped: &AtomicBool,
    ctx: Option<&ToolContext>,
) -> Result<String, ToolError> {
    if stopped.load(Ordering::Acquire) {
        return Err(ToolError::cancelled());
    }
    let (mut method, mut params) = super::protocol::split_call(&args)?;
    desktop.ensure_admitted(&method, &params)?;
    params = desktop.authorize_input(ctx, &method, params)?;
    if link.is_none() {
        *link = Some(open_link().await?);
    }
    let pipe = link.as_mut().unwrap();
    let mut native = desktop.prepare(&method, &params)?;
    let mut result = request_foreground(pipe, &method, &params, &native, stopped).await?;
    loop {
        match desktop.finish(ctx, &method, &params, result)? {
            Outcome::Text(text) => return Ok(text),
            Outcome::Launch(handle) => {
                method = "launchApp".into();
                params = json!({"appHandle": handle});
                native = desktop.prepare(&method, &params)?;
                result = request_foreground(pipe, &method, &params, &native, stopped).await?;
            }
        }
    }
}

async fn request_foreground(
    link: &mut Link,
    method: &str,
    params: &Value,
    native: &Value,
    stopped: &AtomicBool,
) -> Result<Value, ToolError> {
    let _banner = crate::services::computer_use_hud::ForegroundBanner::arm(
        super::protocol::uses_foreground(method, params),
    );
    request(link, method, native, stopped).await
}

async fn request(
    link: &mut Link,
    method: &str,
    params: &Value,
    stopped: &AtomicBool,
) -> Result<Value, ToolError> {
    let _suspend =
        (method == "screenshot").then(crate::services::computer_use_hud::CaptureSuspend::enter);
    let id = uuid::Uuid::new_v4().to_string();
    write_line(
        &mut link.write,
        &json!({"id": id, "method": method, "params": params}),
    )
    .await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(90);
    let mut cancel_sent = false;
    loop {
        if tokio::time::Instant::now() >= deadline {
            return Err(ToolError::new(
                "NATIVE_TIMEOUT: Computer Use timed out. Inspect the target before retrying input",
            ));
        }
        let line = tokio::select! {
            biased;
            _ = wait_stopped(stopped), if !cancel_sent => {
                cancel_sent = true;
                let _ = write_line(&mut link.write, &json!({"type": "cancel"})).await;
                continue;
            }
            _ = tokio::time::sleep_until(deadline) => {
                return Err(ToolError::new(
                    "NATIVE_TIMEOUT: Computer Use timed out. Inspect the target before retrying input",
                ));
            }
            incoming = link.incoming.recv() => incoming,
        };
        let Some(line) = line else {
            return Err(ToolError::new(format!(
                "NATIVE_EOF: Computer Use helper closed. {}",
                log_text(&link.log)
            )));
        };
        let line = line.map_err(|err| io_error(&link.log, err))?;
        let value: Value = serde_json::from_str(&line)
            .map_err(|err| ToolError::new(format!("NATIVE_PROTOCOL: {err}")))?;
        if value["type"] == "prepare" && value["wait"] == true {
            write_line(&mut link.write, &json!({"type": "dispatch"})).await?;
            continue;
        }
        if value.get("id").and_then(Value::as_str) != Some(id.as_str()) {
            continue;
        }
        if let Some(error) = value.get("error") {
            let code = error["code"].as_str().unwrap_or("NATIVE_OPERATION");
            let message = error["message"].as_str().unwrap_or("Computer Use failed");
            if code == "NATIVE_CANCELLED" || stopped.load(Ordering::Acquire) {
                return Err(ToolError::cancelled());
            }
            return Err(ToolError::new(format!("{code}: {message}")));
        }
        return value
            .get("result")
            .cloned()
            .ok_or_else(|| ToolError::new("NATIVE_PROTOCOL: Computer Use reply has no result"));
    }
}

async fn open_link() -> Result<Link, ToolError> {
    let helper = super::helper::executable().map_err(ToolError::new)?;
    let runtime_key = super::helper::runtime_key(&helper).map_err(ToolError::new)?;
    let instance_id = uuid::Uuid::new_v4().simple().to_string();
    let mut child = Command::new(&helper)
        .args([
            "--serve",
            "--instance-id",
            &instance_id,
            "--runtime-key",
            &runtime_key,
            "--connect-timeout-ms",
            "600000",
            "--grace-ms",
            "60000",
            "--host-pid",
            &std::process::id().to_string(),
        ])
        .current_dir(helper.parent().unwrap_or(std::path::Path::new(".")))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| ToolError::new(format!("Start Computer Use helper: {err}")))?;
    let log = Arc::new(Mutex::new(String::new()));
    if let Some(stderr) = child.stderr.take() {
        let log = Arc::clone(&log);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                let Ok(mut text) = log.lock() else { break };
                if text.len() < 4000 {
                    text.push_str(&line);
                    text.push('\n');
                }
            }
        });
    }
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ToolError::new("Computer Use helper has no readiness stream"))?;
    let ready = read_ready(stdout).map_err(|err| {
        let _ = child.kill();
        ToolError::new(format!("{err} {}", log_text(&log)))
    })?;
    if ready["runtimeKey"] != runtime_key || ready["launcherId"] != instance_id {
        let _ = child.kill();
        return Err(ToolError::new(
            "NATIVE_PROTOCOL: Computer Use helper readiness has another identity",
        ));
    }
    let endpoint = ready["endpoint"]
        .as_str()
        .ok_or_else(|| {
            ToolError::new("NATIVE_PROTOCOL: Computer Use helper did not name its pipe")
        })?
        .to_string();
    let service_instance = ready["instanceId"].as_str().unwrap_or("").to_string();
    let client = open_pipe(&endpoint).await.map_err(|err| {
        let _ = child.kill();
        ToolError::new(format!("Connect Computer Use helper: {err}"))
    })?;
    let (read, mut write) = tokio::io::split(client);
    let mut lines = AsyncBufReader::new(read).lines();
    let hello = json!({
        "type": "hello",
        "protocol": 1,
        "runtimeKey": runtime_key,
        "config": {
            "maxRequestBytes": 1024 * 1024,
            "maxResponseBytes": 32 * 1024 * 1024,
            "axTimeoutMs": 60_000,
            "textEventIntervalMs": 0,
            "screenshotTimeoutMs": 60_000,
            "timeoutMs": 60_000,
            "graceMs": 60_000,
            "pollIntervalMs": 25,
            "maxClickHoldMs": 5000,
            "maxDiffNotifications": 50,
            "recentActivityWindowMs": "off",
            "inputGap": {
                "show": "off",
                "activate": {"quietForMs": 1000, "maxWaitMs": 4000, "events": "keyboard"},
                "useSystemInput": {"quietForMs": 500, "maxWaitMs": 1000, "events": "all"}
            }
        }
    });
    write_line(&mut write, &hello).await.map_err(|err| {
        let _ = child.kill();
        err
    })?;
    let accepted = lines
        .next_line()
        .await
        .map_err(|err| ToolError::new(err.to_string()))?
        .ok_or_else(|| ToolError::new("NATIVE_EOF: Computer Use helper closed during hello"))?;
    let accepted: Value = serde_json::from_str(&accepted)
        .map_err(|err| ToolError::new(format!("NATIVE_PROTOCOL: {err}")))?;
    if accepted["runtimeKey"] != runtime_key || accepted["instanceId"] != service_instance {
        let _ = child.kill();
        return Err(ToolError::new(
            "NATIVE_PROTOCOL: Computer Use pipe belongs to another helper",
        ));
    }
    let (tx, incoming) = tokio::sync::mpsc::channel(8);
    tokio::spawn(async move {
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => {
                    if tx.send(Ok(line)).await.is_err() {
                        break;
                    }
                }
                Ok(None) => {
                    let _ = tx
                        .send(Err(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            "Computer Use helper closed the pipe",
                        )))
                        .await;
                    break;
                }
                Err(err) => {
                    let _ = tx.send(Err(err)).await;
                    break;
                }
            }
        }
    });
    Ok(Link {
        child,
        incoming,
        write,
        log,
    })
}

async fn wait_stopped(stopped: &AtomicBool) {
    while !stopped.load(Ordering::Acquire) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn resets_connection(err: &ToolError) -> bool {
    let message = err.to_string();
    message.contains("NATIVE_EOF")
        || message.contains("NATIVE_TIMEOUT")
        || message.contains("pipe failed")
        || message.contains("pipe write failed")
        || message.contains("helper closed")
}

fn read_ready(stdout: std::process::ChildStdout) -> Result<Value, String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let result = BufReader::new(stdout)
            .read_line(&mut line)
            .map(|_| line)
            .map_err(|err| err.to_string());
        let _ = tx.send(result);
    });
    let line = rx
        .recv_timeout(Duration::from_secs(90))
        .map_err(|_| "Computer Use helper did not become ready".to_string())?
        .map_err(|err| format!("Computer Use helper readiness failed: {err}"))?;
    serde_json::from_str(&line).map_err(|err| format!("NATIVE_PROTOCOL: {err} in {line}"))
}

async fn open_pipe(endpoint: &str) -> Result<NamedPipeClient, String> {
    let started = tokio::time::Instant::now();
    loop {
        match ClientOptions::new().open(endpoint) {
            Ok(client) => return Ok(client),
            Err(err)
                if started.elapsed() < Duration::from_secs(10)
                    && matches!(err.raw_os_error(), Some(2 | 231)) =>
            {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(err) => return Err(err.to_string()),
        }
    }
}

async fn write_line(
    write: &mut tokio::io::WriteHalf<NamedPipeClient>,
    value: &Value,
) -> Result<(), ToolError> {
    let mut line = value.to_string();
    line.push('\n');
    write
        .write_all(line.as_bytes())
        .await
        .map_err(|err| ToolError::new(format!("Computer Use pipe write failed: {err}")))?;
    write
        .flush()
        .await
        .map_err(|err| ToolError::new(format!("Computer Use pipe write failed: {err}")))?;
    Ok(())
}

fn drop_link(mut link: Link) {
    let _ = link.child.kill();
    let _ = link.child.wait();
}

fn log_text(log: &Mutex<String>) -> String {
    log.lock()
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

fn io_error(log: &Mutex<String>, err: std::io::Error) -> ToolError {
    ToolError::new(format!(
        "Computer Use pipe failed: {err}. {}",
        log_text(log)
    ))
}
