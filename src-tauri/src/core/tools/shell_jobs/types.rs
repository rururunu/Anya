use super::constants::*;
use super::output::{
    append_bounded, format_job_status, format_job_status_with_output, spawn_output_reader,
};
use super::process::terminate_process_tree;
use crate::core::tools::context::ToolContext;
use crate::core::tools::error::ToolError;
#[cfg(windows)]
use crate::core::tools::sandbox::restricted_process;
use crate::core::tools::shell_judge::{judge_shell_completion, CompletionVerdict};
use crate::runtime::terminal::prepare_powershell;
use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug)]
pub struct ShellJob {
    #[allow(dead_code)]
    pub id: String,
    #[allow(dead_code)]
    pub command: String,
    pub output: String,
    pub(super) discarded_chars: usize,
    pub(super) retained_chars: usize,
    session: Option<String>,
    stop: Arc<AtomicBool>,
    pub done: bool,
    pub exit_code: Option<i32>,
    pub(super) cwd: Option<std::path::PathBuf>,
    pub(super) child: Option<Child>,
    pub(super) cancelled: Arc<AtomicBool>,
    pub(super) started: Instant,
    pub(super) last_output_at: Option<Instant>,
}

pub struct ShellJobStore {
    pub(in crate::core::tools::shell_jobs) jobs: Mutex<HashMap<String, ShellJob>>,
    next_id: Mutex<u32>,
}

impl ShellJobStore {
    /// Creates a new empty shell job store.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            jobs: Mutex::new(HashMap::new()),
            next_id: Mutex::new(1),
        })
    }

    /// Spawns a command in the background and returns its job id.
    pub fn spawn_background(
        self: &Arc<Self>,
        command: String,
        cwd: Option<&std::path::Path>,
        cancelled: Arc<AtomicBool>,
        judge: Option<ToolContext>,
    ) -> Result<String, ToolError> {
        let mut child = if crate::core::tools::sandbox::restricted_shell() {
            #[cfg(windows)]
            {
                restricted_process::spawn_powershell(&command, cwd, &cancelled)?
            }
            #[cfg(not(windows))]
            {
                let mut cmd = Command::new("powershell");
                prepare_powershell(&mut cmd, &command);
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                if let Some(dir) = cwd {
                    cmd.current_dir(dir);
                }
                cmd.spawn()?
            }
        } else {
            let mut cmd = Command::new("powershell");
            prepare_powershell(&mut cmd, &command);
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            if let Some(dir) = cwd {
                cmd.current_dir(dir);
            }
            cmd.spawn()?
        };
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let id = {
            let mut guard = self
                .next_id
                .lock()
                .map_err(|_| ToolError::new("job lock"))?;
            let id = format!("job-{}", *guard);
            *guard += 1;
            id
        };

        {
            let mut guard = self.jobs.lock().map_err(|_| ToolError::new("job lock"))?;
            guard.insert(
                id.clone(),
                ShellJob {
                    id: id.clone(),
                    command,
                    output: String::new(),
                    discarded_chars: 0,
                    retained_chars: 0,
                    session: judge.as_ref().map(|ctx| ctx.session_id.clone()),
                    stop: Arc::new(AtomicBool::new(false)),
                    done: false,
                    exit_code: None,
                    cwd: cwd.map(std::path::Path::to_path_buf),
                    child: Some(child),
                    cancelled,
                    started: Instant::now(),
                    last_output_at: None,
                },
            );
        }

        let stdout_reader =
            stdout.map(|stream| spawn_output_reader(Arc::clone(self), id.clone(), stream));
        let stderr_reader =
            stderr.map(|stream| spawn_output_reader(Arc::clone(self), id.clone(), stream));
        let store = Arc::clone(self);
        let job_id = id.clone();
        std::thread::spawn(move || {
            store.finish_job(&job_id, stdout_reader, stderr_reader, judge);
        });

        Ok(id)
    }

    /// Take the child under a short lock, wait outside the lock, then publish.
    fn finish_job(
        &self,
        job_id: &str,
        stdout_reader: Option<std::thread::JoinHandle<()>>,
        stderr_reader: Option<std::thread::JoinHandle<()>>,
        judge: Option<ToolContext>,
    ) {
        let (mut child, cancelled, stop, command) = {
            let mut guard = match self.jobs.lock() {
                Ok(guard) => guard,
                Err(_) => return,
            };
            let job = match guard.get_mut(job_id) {
                Some(job) => job,
                None => return,
            };
            match job.child.take() {
                Some(child) => (
                    child,
                    Arc::clone(&job.cancelled),
                    job.stop.clone(),
                    job.command.clone(),
                ),
                None => return,
            }
        };

        let was_cancelled = loop {
            if cancelled.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) {
                terminate_process_tree(&mut child);
                break true;
            }
            match child.try_wait() {
                Ok(Some(_)) => break false,
                Ok(None) => std::thread::sleep(WAIT_POLL),
                Err(_) => break false,
            }
        };
        let exit_code = child.wait().ok().and_then(|status| status.code());

        let drained = || {
            stdout_reader.as_ref().is_none_or(|h| h.is_finished())
                && stderr_reader.as_ref().is_none_or(|h| h.is_finished())
        };
        let mut clean = false;
        let grace_deadline = Instant::now() + DRAIN_GRACE;
        while Instant::now() < grace_deadline {
            if drained() {
                clean = true;
                break;
            }
            std::thread::sleep(WAIT_POLL);
        }
        let mut note = String::new();
        if !clean && !was_cancelled {
            let mut rounds = 0;
            while rounds < JUDGE_ROUNDS {
                if drained() {
                    clean = true;
                    break;
                }
                rounds += 1;
                let verdict = match &judge {
                    Some(ctx) => {
                        let output = {
                            let guard = match self.jobs.lock() {
                                Ok(guard) => guard,
                                Err(_) => return,
                            };
                            guard
                                .get(job_id)
                                .map(|job| job.output.clone())
                                .unwrap_or_default()
                        };
                        judge_shell_completion(ctx, &command, &output)
                    }
                    None => CompletionVerdict::Unknown,
                };
                match verdict {
                    CompletionVerdict::Finished => {
                        note = NOTE_JUDGED_FINISHED.to_string();
                        break;
                    }
                    CompletionVerdict::Running if rounds < JUDGE_ROUNDS => {
                        std::thread::sleep(JUDGE_RECHECK);
                    }
                    CompletionVerdict::Running => {
                        note = NOTE_JUDGED_RUNNING.to_string();
                        break;
                    }
                    CompletionVerdict::Unknown => {
                        note = NOTE_JUDGED_UNKNOWN.to_string();
                        break;
                    }
                }
            }
        }

        if clean {
            if let Some(reader) = stdout_reader {
                let _ = reader.join();
            }
            if let Some(reader) = stderr_reader {
                let _ = reader.join();
            }
        }

        if let Ok(mut guard) = self.jobs.lock() {
            if let Some(job) = guard.get_mut(job_id) {
                if was_cancelled {
                    append_bounded(job, "\n[cancelled]\n");
                }
                if !note.is_empty() {
                    append_bounded(job, &note);
                }
                job.exit_code = if was_cancelled { Some(-1) } else { exit_code };
                job.done = true;
                crate::core::context::provider::environment_provider::record_shell_execution(
                    &job.command,
                    job.cwd.as_deref(),
                    &format_job_status(job),
                );
            }
        }
    }

    fn with_job<T>(
        &self,
        id: &str,
        ctx: &ToolContext,
        read: impl FnOnce(&ShellJob) -> Result<T, ToolError>,
    ) -> Result<T, ToolError> {
        let jobs = self.jobs.lock().map_err(|_| ToolError::new("job lock"))?;
        let job = jobs
            .get(id)
            .filter(|j| j.session.as_ref().is_none_or(|sid| sid == &ctx.session_id))
            .ok_or_else(|| ToolError::new(format!("unknown job: {id}")))?;
        read(job)
    }

    pub fn read_page(
        &self,
        ctx: &ToolContext,
        id: &str,
        cursor: Option<usize>,
        lines: Option<usize>,
        limit: Option<usize>,
    ) -> Result<String, ToolError> {
        self.with_job(id, ctx, |job| {
            let (output, next, lost) =
                super::output::page(&job.output, job.discarded_chars, cursor, lines, limit)?;
            let value = format!("next_cursor: {next}\ndropped_chars: {lost}\n{output}");
            Ok(format_job_status_with_output(job, &value))
        })
    }

    // Keep the same child and id when a foreground budget expires.
    pub fn yield_or_finish(
        &self,
        ctx: &ToolContext,
        id: &str,
        millis: u64,
    ) -> Result<String, ToolError> {
        let deadline = Instant::now() + std::time::Duration::from_millis(millis.min(120_000));
        loop {
            ctx.ensure_not_cancelled()?;
            if let Some(result) = self.with_job(id, ctx, |j| {
                Ok(j.done
                    .then(|| format!("exit_code: {}\n{}", j.exit_code.unwrap_or(-1), j.output)))
            })? {
                self.jobs
                    .lock()
                    .map_err(|_| ToolError::new("job lock"))?
                    .remove(id);
                return Ok(result);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(id.to_owned());
            }
            std::thread::sleep(remaining.min(WAIT_POLL));
        }
    }

    /// Blocks until a background job finishes or the wait timeout expires.
    pub fn wait_job(
        &self,
        job_id: &str,
        context: &crate::core::tools::context::ToolContext,
    ) -> Result<String, ToolError> {
        self.with_job(job_id, context, |_| Ok(()))?;
        let deadline = Instant::now() + WAIT_TIMEOUT;
        loop {
            context.ensure_not_cancelled()?;
            {
                let guard = self.jobs.lock().map_err(|_| ToolError::new("job lock"))?;
                let job = guard
                    .get(job_id)
                    .ok_or_else(|| ToolError::new(format!("unknown job: {job_id}")))?;
                if job.done {
                    return Ok(format_job_status(job));
                }
            }
            if Instant::now() >= deadline {
                let guard = self.jobs.lock().map_err(|_| ToolError::new("job lock"))?;
                let job = guard
                    .get(job_id)
                    .ok_or_else(|| ToolError::new(format!("unknown job: {job_id}")))?;
                return Ok(format!(
                    "status: still running after waiting {}s\n{}",
                    WAIT_TIMEOUT.as_secs(),
                    format_job_status_with_output(job, &job.output),
                ));
            }
            std::thread::sleep(WAIT_POLL);
        }
    }

    /// The worker owns the child. Signal only this job, never the whole turn.
    pub fn kill(&self, ctx: &ToolContext, id: &str) -> Result<String, ToolError> {
        self.with_job(id, ctx, |job| {
            if !job.done {
                job.stop.store(true, Ordering::Relaxed);
            }
            Ok(())
        })?;
        self.wait_job(id, ctx)
    }
}
