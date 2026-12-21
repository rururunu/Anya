use super::*;
use crate::core::tools::agent::{agent_name, validate_delegation, MAX_PARALLEL_SUBAGENTS};
use serde_json::Value;
use tokio::task::JoinSet;

// Owned by a single parent turn. Only read-only calls may outlive their tool round.
#[derive(Default)]
pub(crate) struct Delegations {
    jobs: JoinSet<(usize, String, Result<Vec<ToolOutcome>, ProviderError>)>,
    active: usize,
    next_name: usize,
}

impl Delegations {
    pub fn pending(&self) -> bool {
        !self.jobs.is_empty()
    }

    fn start(
        &mut self,
        executor: &ToolExecutor,
        call: &ToolCallPayload,
        base: &ToolContext,
    ) -> Option<ToolOutcome> {
        if call.name != "subagent"
            || !base.can_spawn_subagent()
            || executor.ensure_available(&call.name).is_err()
            || (!executor.tools.is_dsh()
                && crate::core::plugins::shared_runtime().has_agent_hooks())
        {
            return None;
        }
        let mut args: Value = serde_json::from_str(&call.arguments).ok()?;
        let batch = validate_delegation(&args).ok()?;
        let items = if batch {
            args["tasks"].as_array_mut()?.as_mut_slice()
        } else {
            std::slice::from_mut(&mut args)
        };
        let count = items.len();
        if self.active + count > MAX_PARALLEL_SUBAGENTS
            || items.iter().any(|task| {
                task.get("read_only").is_some_and(|v| v != true)
                    || task.get("mode").is_some_and(|v| v != "read_only")
                    || task.get("writable_paths").is_some()
            })
        {
            return None;
        }
        let mut names = Vec::with_capacity(count);
        for item in items {
            self.next_name += 1;
            let name = agent_name(item)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("agent-{}", self.next_name));
            item["name"] = Value::String(name.clone());
            names.push(name);
        }
        let mut call = call.clone();
        call.arguments = args.to_string();
        let label = names.join(", ");
        let receipt = ToolOutcome {
            call_id: call.id.clone(),
            tool_name: call.name.clone(),
            arguments: call.arguments.clone(),
            result: format!("Started: {label}. Completion will be delivered automatically."),
            success: true,
            user_denied: false,
        };
        let mut worker = ToolExecutor::new(executor.tools.clone(), executor.tool_output_max_chars);
        worker.allowed_tools = executor.allowed_tools.clone();
        let ctx = base.clone();
        self.active += count;
        self.jobs.spawn(async move {
            let result = worker.execute_batch(&[call], &ctx, &ctx.cancelled).await;
            (count, label, result)
        });
        Some(receipt)
    }

    pub async fn collect(
        &mut self,
        wait: bool,
    ) -> Result<Vec<(String, ToolOutcome)>, ProviderError> {
        let mut done = Vec::new();
        while self.pending() {
            let next = if wait && done.is_empty() {
                self.jobs.join_next().await
            } else {
                self.jobs.try_join_next()
            };
            let Some(job) = next else { break };
            let (count, label, results) = job.map_err(|e| ProviderError::message(e.to_string()))?;
            self.active -= count;
            for result in results? {
                done.push((label.clone(), result));
            }
        }
        Ok(done)
    }

    pub async fn execute(
        &mut self,
        executor: &mut ToolExecutor,
        mut calls: &[ToolCallPayload],
        base: &ToolContext,
        cancelled: &Arc<AtomicBool>,
    ) -> Result<(Vec<ToolOutcome>, Vec<(String, ToolOutcome)>), ProviderError> {
        let mut outcomes = Vec::new();
        let mut completed = Vec::new();
        while !calls.is_empty() {
            if let Some(receipt) = self.start(executor, &calls[0], base) {
                outcomes.push(receipt);
                calls = &calls[1..];
                continue;
            }
            // Preserve the existing write barriers, approval checks and verification queues.
            let n = calls
                .iter()
                .take_while(|c| c.name != "subagent")
                .count()
                .max(1);
            let (group, rest) = calls.split_at(n);
            if group.iter().any(|c| !executor.tools.is_read_only(&c.name)) {
                while self.pending() {
                    completed.extend(self.collect(true).await?);
                }
            }
            outcomes.extend(executor.execute_batch(group, base, cancelled).await?);
            calls = rest;
        }
        Ok((outcomes, completed))
    }
}
