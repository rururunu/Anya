use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::mpsc;

use crate::core::ai::provider::{AIProvider, ProviderError};
use crate::core::chat::agent::AgentRunner;
use crate::core::chat::conversation_manager::ConversationManager;
use crate::core::chat::limits::{MAX_CONSECUTIVE_TOOL_FAILURES, TOOL_OUTPUT_MAX_CHARS};
use crate::core::event::{BusEvent, EventBus};
use crate::core::runtime::{
    ChatMessage, ChatRequest, MessageStatus, RequestContext, Role, StreamEvent, ToolCallPayload,
};
use crate::core::tools::context::{AskStore, PathPermissionStore, Tool, ToolContext};
use crate::core::tools::error::ToolError;
use crate::core::tools::registry::ToolRegistry;
use crate::runtime::ToolManager;

struct NullEventBus;

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn named_subagents_run_in_background_and_wake_parent_in_both_modes() {
    struct Parent {
        dsh: bool,
        rounds: AtomicUsize,
        release: tokio::sync::Semaphore,
    }
    #[async_trait]
    impl AIProvider for Parent {
        fn id(&self) -> &'static str { "test" }
        fn uses_dsh_tools(&self) -> bool { self.dsh }
        async fn stream(&self, request: ChatRequest, tx: mpsc::Sender<StreamEvent>) -> Result<(), ProviderError> {
            let mut tool_calls = vec![];
            let content = if request.session_id.contains("-sub-") {
                assert!(!request.tools.iter().any(|t| t["function"]["name"] == "subagent"));
                self.release.acquire().await.unwrap().forget();
                let identity = request.messages.iter().find(|m| m.id.starts_with("identity-")).unwrap();
                if identity.content.contains("星河") {
                    "result-alpha"
                } else {
                    assert!(identity.content.contains("海洋"));
                    "result-beta"
                }
            } else if self.rounds.fetch_add(1, Ordering::SeqCst) == 0 {
                for (id, name) in [("a", "星河"), ("b", "海洋")] {
                    let args = serde_json::json!({"name":name,"description":"check evidence","prompt":"Check the supplied data."});
                    tool_calls.push(tool_call_args(id, "subagent", &args.to_string()));
                }
                ""
            } else {
                let text = request.messages.iter().map(|m| m.content.as_str()).collect::<Vec<_>>().join("\n");
                assert!(text.contains("Started: 星河") && text.contains("Started: 海洋"));
                if text.contains("result-alpha") && text.contains("result-beta") {
                    "combined results"
                } else {
                    self.release.add_permits(2);
                    tx.send(StreamEvent::Delta("premature".into())).await.unwrap();
                    "premature"
                }
            };
            tx.send(StreamEvent::TurnComplete {
                content: content.into(), reasoning: None, tool_calls, finish_reason: Some("stop".into()),
            }).await.unwrap();
            Ok(())
        }
    }
    for dsh in [false, true] {
        let mut registry = ToolRegistry::new();
        crate::core::tools::agent::register_all(&mut registry);
        let tools = Arc::new(ToolManager::new(registry));
        let (mut ctx, db) = make_ctx(tools.registry());
        let provider = Arc::new(Parent { dsh, rounds: AtomicUsize::new(0), release: tokio::sync::Semaphore::new(0) });
        ctx.provider = Some(provider.clone());
        ctx.max_subagent_depth = 1;
        let runner = AgentRunner::new(provider.clone(), tools);
        let (tx, mut rx) = mpsc::channel(128);
        let run = runner.run(base_request(), ctx.clone(), tx, ctx.cancelled.clone(), Default::default());
        tokio::time::timeout(std::time::Duration::from_secs(12), run).await.unwrap().unwrap();
        let mut answer = String::new();
        while let Some(event) = rx.recv().await {
            match event {
                StreamEvent::Delta(text) => assert!(!text.contains("premature")),
                StreamEvent::TurnComplete { content, .. } => answer = content,
                _ => {}
            }
        }
        assert_eq!(answer, "combined results");
        drop(ctx);
        let _ = std::fs::remove_file(db);
    }
}

struct RecoveringProvider {
    calls: AtomicUsize,
    fail_forever: bool,
    error: &'static str,
}

#[tokio::test]
async fn context_error_event_is_compacted_before_the_outer_turn_is_failed() {
    struct ContextProvider(AtomicUsize);
    #[async_trait]
    impl AIProvider for ContextProvider {
        fn id(&self) -> &'static str {
            "custom-compatible"
        }
        async fn stream(
            &self,
            request: ChatRequest,
            tx: mpsc::Sender<StreamEvent>,
        ) -> Result<(), ProviderError> {
            let _ = tx.send(StreamEvent::Start).await;
            if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
                let error = "API 400: maximum context length exceeded";
                let _ = tx.send(StreamEvent::Error(error.into())).await;
                return Err(ProviderError::message(error));
            }
            assert!(request
                .messages
                .iter()
                .any(|m| m.id.starts_with("compact-")));
            assert!(request
                .messages
                .iter()
                .any(|m| m.content.contains("Preserved task state")));
            let _ = tx
                .send(StreamEvent::TurnComplete {
                    content: "continued after compact".into(),
                    reasoning: None,
                    tool_calls: vec![],
                    finish_reason: Some("stop".into()),
                })
                .await;
            let _ = tx.send(StreamEvent::Finish).await;
            Ok(())
        }
    }
    let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
    let (ctx, db) = make_ctx(tools.registry());
    let mut request = base_request();
    let mut large = request.messages[0].clone();
    large.id = "large-round".into();
    large.role = Role::Assistant;
    large.content = "x".repeat(200_000);
    request.messages.push(large);
    let (tx, mut rx) = mpsc::channel(64);
    AgentRunner::new(Arc::new(ContextProvider(AtomicUsize::new(0))), tools)
        .with_max_turn_tokens(1_000_000)
        .run(
            request,
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    while let Some(event) = rx.recv().await {
        assert!(!matches!(event, StreamEvent::Error(_)));
    }
    let _ = std::fs::remove_file(db);
}

#[async_trait]
impl AIProvider for RecoveringProvider {
    fn id(&self) -> &'static str {
        "recovering-test"
    }
    async fn stream(
        &self,
        request: ChatRequest,
        tx: mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        let _ = tx.send(StreamEvent::Start).await;
        if !self.fail_forever && call == 0 {
            let _ = tx
                .send(StreamEvent::ToolCall(tool_call("committed", "read_a")))
                .await;
            let _ = tx.send(StreamEvent::Finish).await;
            return Ok(());
        }
        if self.fail_forever || call == 1 {
            // An uncommitted tool delta must never be executed, even if it is
            // complete JSON when the stream breaks.
            let _ = tx
                .send(StreamEvent::Delta("interrupted draft".into()))
                .await;
            let _ = tx
                .send(StreamEvent::ToolCall(tool_call("partial", "read_a")))
                .await;
            let _ = tx.send(StreamEvent::Error(self.error.into())).await;
            return Err(ProviderError::message(self.error));
        }
        assert_eq!(
            request
                .messages
                .iter()
                .filter(|m| m.role == Role::Tool)
                .count(),
            1
        );
        let _ = tx
            .send(StreamEvent::TurnComplete {
                content: "recovered result".into(),
                reasoning: None,
                tool_calls: vec![],
                finish_reason: Some("stop".into()),
            })
            .await;
        let _ = tx.send(StreamEvent::Finish).await;
        Ok(())
    }
}

#[tokio::test]
async fn pending_round_recovery_does_not_reexecute_committed_tools() {
    let counter = Arc::new(AtomicUsize::new(0));
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "read_a",
        read_only: true,
        counter: counter.clone(),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "committed evidence".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(RecoveringProvider {
        calls: AtomicUsize::new(0),
        fail_forever: false,
        error: "Connection interrupted, please retry",
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider.clone(), tools);
    let (tx, mut rx) = mpsc::channel(64);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    assert_eq!(counter.load(Ordering::SeqCst), 1);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 3);
    let mut recovered = false;
    while let Some(event) = rx.recv().await {
        assert!(
            !matches!(event, StreamEvent::Error(_)),
            "recoverable errors must stay internal"
        );
        if let StreamEvent::TurnComplete { content, .. } = event {
            recovered = content == "recovered result";
        }
    }
    assert!(recovered);
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn recovery_is_bounded_and_authentication_errors_are_not_retried() {
    for (error, expected_calls) in [
        ("Connection interrupted, please retry", 4),
        ("API 401: invalid credentials", 1),
    ] {
        let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
        let provider = Arc::new(RecoveringProvider {
            calls: AtomicUsize::new(0),
            fail_forever: true,
            error,
        });
        let (ctx, db) = make_ctx(tools.registry());
        let (tx, _rx) = mpsc::channel(64);
        let result = AgentRunner::new(provider.clone(), tools)
            .run(
                base_request(),
                ctx,
                tx,
                Arc::new(AtomicBool::new(false)),
                Arc::new(Mutex::new(std::collections::VecDeque::new())),
            )
            .await;
        assert!(result.is_err());
        assert_eq!(provider.calls.load(Ordering::SeqCst), expected_calls);
        let _ = std::fs::remove_file(db);
    }
}

#[tokio::test]
async fn cancellation_interrupts_recovery_wait() {
    let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
    let provider = Arc::new(RecoveringProvider {
        calls: AtomicUsize::new(0),
        fail_forever: true,
        error: "API 503: unavailable",
    });
    let (ctx, db) = make_ctx(tools.registry());
    let cancelled = ctx.cancelled.clone();
    let cancel = cancelled.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        cancel.store(true, Ordering::Relaxed);
    });
    let (tx, _rx) = mpsc::channel(64);
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        AgentRunner::new(provider.clone(), tools).run(
            base_request(),
            ctx,
            tx,
            cancelled,
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        ),
    )
    .await
    .unwrap();
    assert!(matches!(result, Err(ProviderError::Cancelled)));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn transient_retry_is_bounded_and_only_applies_to_reads() {
    struct FlakyTool {
        read_only: bool,
        attempts: Arc<AtomicUsize>,
    }
    impl Tool for FlakyTool {
        fn name(&self) -> &str {
            "flaky_tool"
        }
        fn description(&self) -> &str {
            "transient test"
        }
        fn parameters_schema(&self) -> Value {
            serde_json::json!({"type":"object"})
        }
        fn read_only(&self) -> bool {
            self.read_only
        }
        fn execute(&self, _ctx: &ToolContext, _args: Value) -> Result<String, ToolError> {
            if self.attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                Err(ToolError::new("connection reset"))
            } else {
                Ok("recovered".into())
            }
        }
    }
    for read_only in [true, false] {
        let attempts = Arc::new(AtomicUsize::new(0));
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(FlakyTool {
            read_only,
            attempts: Arc::clone(&attempts),
        }));
        let tools = Arc::new(ToolManager::new(registry));
        let (ctx, db) = make_ctx(tools.registry());
        let mut executor = super::agent_loop::tools::ToolExecutor::new(tools, 12_000);
        let result = executor
            .execute_batch(&[tool_call("retry", "flaky_tool")], &ctx, &ctx.cancelled)
            .await
            .unwrap();
        assert_eq!(
            attempts.load(Ordering::SeqCst),
            if read_only { 2 } else { 1 }
        );
        assert_eq!(result[0].success, read_only);
        let previous_attempts = attempts.load(Ordering::SeqCst);
        executor.set_allowed_tools(Vec::<String>::new());
        let calls = [tool_call("hidden", "flaky_tool")];
        let serial = executor
            .execute_batch(&calls, &ctx, &ctx.cancelled)
            .await
            .unwrap();
        let parallel = executor
            .execute_batch(
                &[tool_call("one", "flaky_tool"), tool_call("two", "flaky_tool")],
                &ctx,
                &ctx.cancelled,
            )
            .await
            .unwrap();
        assert!(!serial[0].success);
        assert!(parallel.iter().all(|item| !item.success));
        assert_eq!(attempts.load(Ordering::SeqCst), previous_attempts);
        drop(ctx);
        let _ = std::fs::remove_file(db);
    }
}
impl EventBus for NullEventBus {
    fn emit(&self, _event: BusEvent) {}
}

struct ScriptedProvider {
    scripts: Mutex<Vec<ProviderTurn>>,
}

struct ProviderTurn {
    content: String,
    tool_calls: Vec<ToolCallPayload>,
}

impl ScriptedProvider {
    /// Pop the next scripted turn without holding the lock across any await.
    fn take_turn(&self) -> ProviderTurn {
        self.scripts
            .lock()
            .ok()
            .and_then(|mut scripts| {
                if scripts.is_empty() {
                    None
                } else {
                    Some(scripts.remove(0))
                }
            })
            .unwrap_or(ProviderTurn {
                content: "done".into(),
                tool_calls: vec![],
            })
    }
}

#[async_trait]
impl AIProvider for ScriptedProvider {
    fn id(&self) -> &'static str {
        "scripted"
    }

    async fn stream(
        &self,
        _request: ChatRequest,
        tx: mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        let turn = self.take_turn();

        let _ = tx.send(StreamEvent::Start).await;
        if !turn.content.is_empty() {
            let _ = tx.send(StreamEvent::Delta(turn.content.clone())).await;
        }
        for call in &turn.tool_calls {
            let _ = tx.send(StreamEvent::ToolCall(call.clone())).await;
        }
        let _ = tx
            .send(StreamEvent::TurnComplete {
                content: turn.content,
                reasoning: None,
                tool_calls: turn.tool_calls,
                finish_reason: Some("stop".into()),
            })
            .await;
        let _ = tx.send(StreamEvent::Finish).await;
        Ok(())
    }
}

struct CountingTool {
    name: &'static str,
    read_only: bool,
    counter: Arc<AtomicUsize>,
    parallel_peak: Arc<AtomicUsize>,
    active: Arc<AtomicUsize>,
    payload: String,
}

struct CancellationAwareTool;

impl Tool for CancellationAwareTool {
    fn name(&self) -> &str {
        "slow_scan"
    }
    fn description(&self) -> &str {
        "test cancellation-aware scan"
    }
    fn parameters_schema(&self) -> Value {
        serde_json::json!({ "type": "object" })
    }
    fn execute(&self, ctx: &ToolContext, _args: Value) -> Result<String, ToolError> {
        loop {
            ctx.ensure_not_cancelled()?;
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

impl Tool for CountingTool {
    fn name(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        "test tool"
    }
    fn parameters_schema(&self) -> Value {
        serde_json::json!({ "type": "object" })
    }
    fn read_only(&self) -> bool {
        self.read_only
    }
    fn execute(&self, _ctx: &ToolContext, _args: Value) -> Result<String, ToolError> {
        let current = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.parallel_peak.fetch_max(current, Ordering::SeqCst);
        self.counter.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(30));
        self.active.fetch_sub(1, Ordering::SeqCst);
        Ok(self.payload.clone())
    }
}

fn tool_call(id: &str, name: &str) -> ToolCallPayload {
    tool_call_args(id, name, "{}")
}

fn tool_call_args(id: &str, name: &str, arguments: &str) -> ToolCallPayload {
    ToolCallPayload {
        id: id.into(),
        name: name.into(),
        arguments: arguments.into(),
        thought_signature: None,
    }
}

fn make_ctx(registry: Arc<ToolRegistry>) -> (ToolContext, std::path::PathBuf) {
    let db_path = std::env::temp_dir().join(format!("peek-agent-loop-{}.db", uuid::Uuid::new_v4()));
    let session_id = "s1".to_string();
    crate::core::tools::tool_approval::shared_tool_approval_store().set_session_mode(
        &session_id,
        Some(crate::models::settings::ToolApprovalMode::AlwaysAllow),
    );
    let ctx = ToolContext {
        workspace_root: std::env::temp_dir(),
        request_context: RequestContext::default(),
        session_id,
        assistant_message_id: "a1".into(),
        conversation: Arc::new(ConversationManager::new(db_path.clone())),
        event_bus: Arc::new(NullEventBus),
        tasks: Arc::new(Mutex::new(Vec::new())),
        ask_store: Arc::new(AskStore::new()),
        path_permission_store: Arc::new(PathPermissionStore::new()),
        registry: Some(registry),
        provider: None,
        subagent_depth: 0,
        max_subagent_depth: 0,
        subagent_id: None,
        parent_activity_id: None,
        app_handle: None,
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    (ctx, db_path)
}

fn base_request() -> ChatRequest {
    ChatRequest {
        request_id: "r1".into(),
        session_id: "s1".into(),
        messages: vec![ChatMessage {
            id: "u1".into(),
            session_id: "s1".into(),
            role: Role::User,
            content: "hello".into(),
            reasoning: None,
            work_timeline: None,
            tool_activities: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
            status: MessageStatus::Done,
            timestamp: 1,
            estimated_tokens: None,
        }],
        context: RequestContext::default(),
        provider: None,
        stream: true,
        tools: std::sync::Arc::from([]),
        temperature: None,
        max_tokens: None,
        suppress_thinking: false,
        session_title: false,
    }
}

async fn collect_finish(rx: &mut mpsc::Receiver<StreamEvent>) -> Option<StreamEvent> {
    let mut last = None;
    while let Some(event) = rx.recv().await {
        if matches!(event, StreamEvent::TurnComplete { .. }) {
            last = Some(event);
        }
    }
    last
}

struct InjectAwareProvider {
    scripts: Mutex<Vec<ProviderTurn>>,
    saw_inject: Arc<AtomicBool>,
    delay: std::time::Duration,
}

#[async_trait]
impl AIProvider for InjectAwareProvider {
    fn id(&self) -> &'static str {
        "inject-aware"
    }

    async fn stream(
        &self,
        request: ChatRequest,
        tx: mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        if request.messages.iter().any(|message| {
            matches!(message.role, Role::User) && message.content.contains("INJECT-ME")
        }) {
            self.saw_inject.store(true, Ordering::SeqCst);
        }

        let turn = self
            .scripts
            .lock()
            .ok()
            .and_then(|mut scripts| {
                if scripts.is_empty() {
                    None
                } else {
                    Some(scripts.remove(0))
                }
            })
            .unwrap_or(ProviderTurn {
                content: "done".into(),
                tool_calls: vec![],
            });

        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }

        let _ = tx.send(StreamEvent::Start).await;
        if !turn.content.is_empty() {
            let _ = tx.send(StreamEvent::Delta(turn.content.clone())).await;
        }
        for call in &turn.tool_calls {
            let _ = tx.send(StreamEvent::ToolCall(call.clone())).await;
        }
        let _ = tx
            .send(StreamEvent::TurnComplete {
                content: turn.content,
                reasoning: None,
                tool_calls: turn.tool_calls,
                finish_reason: Some("stop".into()),
            })
            .await;
        let _ = tx.send(StreamEvent::Finish).await;
        Ok(())
    }
}

#[tokio::test]
async fn soft_inject_applies_at_tool_boundary() {
    use std::collections::VecDeque;

    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "read_a",
        read_only: true,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "a".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let saw_inject = Arc::new(AtomicBool::new(false));
    let provider = Arc::new(InjectAwareProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "read_a")],
            },
            ProviderTurn {
                content: "after inject".into(),
                tool_calls: vec![],
            },
        ]),
        saw_inject: Arc::clone(&saw_inject),
        delay: std::time::Duration::ZERO,
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(32);
    let soft_queue = Arc::new(Mutex::new(VecDeque::new()));
    let soft_queue_push = Arc::clone(&soft_queue);
    let pusher = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        if let Ok(mut queue) = soft_queue_push.lock() {
            queue.push_back("INJECT-ME now".into());
        }
    });

    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            soft_queue,
        )
        .await
        .unwrap();
    let _ = pusher.await;
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete { content, .. } => assert_eq!(content, "after inject"),
        _ => panic!("unexpected"),
    }
    assert!(
        saw_inject.load(Ordering::SeqCst),
        "second provider call should see soft-injected user message"
    );
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn soft_inject_continues_when_model_would_stop() {
    use std::collections::VecDeque;

    let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
    let saw_inject = Arc::new(AtomicBool::new(false));
    let provider = Arc::new(InjectAwareProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: "draft answer".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: "after inject".into(),
                tool_calls: vec![],
            },
        ]),
        saw_inject: Arc::clone(&saw_inject),
        delay: std::time::Duration::from_millis(40),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(32);
    let soft_queue = Arc::new(Mutex::new(VecDeque::new()));
    let soft_queue_push = Arc::clone(&soft_queue);
    let pusher = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        if let Ok(mut queue) = soft_queue_push.lock() {
            queue.push_back("INJECT-ME now".into());
        }
    });

    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            soft_queue,
        )
        .await
        .unwrap();
    let _ = pusher.await;
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete { content, .. } => assert_eq!(content, "after inject"),
        _ => panic!("unexpected"),
    }
    assert!(
        saw_inject.load(Ordering::SeqCst),
        "finalizing turn should keep going after a late soft-inject"
    );
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn finishes_without_tools() {
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![ProviderTurn {
            content: "final answer".into(),
            tool_calls: vec![],
        }]),
    });
    let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete { content, .. } => assert_eq!(content, "final answer"),
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

/// A task-like request whose final answer claims completion without any
/// successful modifying tool is rejected as unverified.
#[tokio::test]
async fn completion_claim_without_mutation_is_rejected() {
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: "已完成修改，超时已更新为30秒".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: "已完成修改，超时已更新为30秒".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: "已完成修改，超时已更新为30秒".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    let mut request = base_request();
    request.messages[0].content = "修改配置文件，把超时改成30秒".into();
    runner
        .run(
            request,
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert!(!content.contains("已完成修改"), "claim leaked: {content}");
            assert!(content.contains("未完成"), "rejection missing: {content}");
            assert_eq!(finish_reason.as_deref(), Some("unverified_completion"));
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

/// An unverified completion claim is challenged and sent back; the model must
/// actually run a modifying tool before a "done" summary is accepted as-is.
#[tokio::test]
async fn completion_claim_without_mutation_forces_actual_work() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "write_file",
        read_only: false,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "ok".into(),
    }));
    registry.register(Arc::new(CountingTool {
        name: "read_file",
        read_only: true,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "verified".into(),
    }));
    registry.register(Arc::new(CountingTool {
        name: "share_to_companion",
        read_only: true,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "shared".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call_args(
                    "1",
                    "write_file",
                    r#"{"path":"config.txt","content":"timeout=30"}"#,
                )],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call_args("2", "read_file", r#"{"path":"config.txt"}"#)],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("3", "share_to_companion")],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    let mut request = base_request();
    request.messages[0].content = "修改配置文件，把超时改成30秒".into();
    runner
        .run(
            request,
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete { content, .. } => {
            assert_eq!(content, "已完成修改");
            assert!(
                !content.contains("未完成"),
                "rejection should not appear: {content}"
            );
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

/// Updating task bookkeeping is not evidence that the requested file change
/// happened, even though the tool itself mutates runtime state.
#[tokio::test]
async fn task_update_does_not_verify_completion() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "update_tasks",
        read_only: false,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "ok".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "update_tasks")],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    let mut request = base_request();
    request.messages[0].content = "修改配置文件".into();
    runner
        .run(
            request,
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert!(content.contains("未完成"), "rejection missing: {content}");
            assert_eq!(finish_reason.as_deref(), Some("unverified_completion"));
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

/// A modifying tool plus a successful read-back allows a completion summary.
#[tokio::test]
async fn completion_claim_after_mutation_and_verification_is_kept() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "write_file",
        read_only: false,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "ok".into(),
    }));
    registry.register(Arc::new(CountingTool {
        name: "read_file",
        read_only: true,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "verified".into(),
    }));
    registry.register(Arc::new(CountingTool {
        name: "share_to_companion",
        read_only: true,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "shared".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call_args(
                    "1",
                    "write_file",
                    r#"{"path":"config.txt","content":"timeout=30"}"#,
                )],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call_args("2", "read_file", r#"{"path":"config.txt"}"#)],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("3", "share_to_companion")],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    let mut request = base_request();
    request.messages[0].content = "修改配置文件，把超时改成30秒".into();
    runner
        .run(
            request,
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete { content, .. } => {
            assert_eq!(content, "已完成修改");
            assert!(!content.contains("未完成"));
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

/// Running a modifying tool is not enough: completion is rejected until the
/// model checks the resulting state.
#[tokio::test]
async fn completion_claim_after_mutation_without_verification_is_rejected() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "write_file",
        read_only: false,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "ok".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "write_file")],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
            ProviderTurn {
                content: "已完成修改".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    let mut request = base_request();
    request.messages[0].content = "修改配置文件".into();
    runner
        .run(
            request,
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert!(
                content.contains("未验证完成"),
                "rejection missing: {content}"
            );
            assert_eq!(finish_reason.as_deref(), Some("unverified_completion"));
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

/// Pure questions may legitimately answer "done" without tools — no caveat.
#[tokio::test]
async fn question_only_request_with_completion_answer_has_no_caveat() {
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![ProviderTurn {
            content: "已完成回答：Rust 是一种系统编程语言。".into(),
            tool_calls: vec![],
        }]),
    });
    let tools = Arc::new(ToolManager::new(ToolRegistry::new()));
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    let mut request = base_request();
    request.messages[0].content = "介绍一下Rust".into();
    runner
        .run(
            request,
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete { content, .. } => {
            assert!(content.starts_with("已完成回答"));
            assert!(!content.contains("未完成"));
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn cancellation_during_tool_stops_before_next_provider_turn() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CancellationAwareTool));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "slow_scan")],
            },
            ProviderTurn {
                content: "must not run".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let cancelled = Arc::clone(&ctx.cancelled);
    let cancel_signal = Arc::clone(&cancelled);
    let runner = AgentRunner::new(provider.clone(), tools);
    let (tx, _rx) = mpsc::channel(32);
    let canceller = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        cancel_signal.store(true, Ordering::Relaxed);
    });

    let result = runner
        .run(
            base_request(),
            ctx,
            tx,
            cancelled,
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await;
    canceller.await.unwrap();

    assert!(matches!(result, Err(ProviderError::Cancelled)));
    assert_eq!(provider.scripts.lock().unwrap().len(), 1);
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn mixed_batch_bounds_concurrency_and_preserves_barriers() {
    use super::agent_loop::tools::{ToolExecutor, MAX_PARALLEL_TOOLS};
    let peak = Arc::new(AtomicUsize::new(0));
    let active = Arc::new(AtomicUsize::new(0));
    let counter = Arc::new(AtomicUsize::new(0));
    let mut registry = ToolRegistry::new();
    for (name, read_only) in [("scan", true), ("boundary", false)] {
        registry.register(Arc::new(CountingTool {
            name,
            read_only,
            counter: counter.clone(),
            parallel_peak: peak.clone(),
            active: active.clone(),
            payload: name.into(),
        }));
    }
    let tools = Arc::new(ToolManager::new(registry));
    let (ctx, db) = make_ctx(tools.registry());
    let mut executor = ToolExecutor::new(tools, 12000);
    let mut calls: Vec<_> = (0..9).map(|i| tool_call(&i.to_string(), "scan")).collect();
    calls.insert(2, tool_call("stop", "boundary"));
    assert_eq!(executor.group_len(&calls, &ctx), 2);
    assert_eq!(executor.group_len(&calls[2..], &ctx), 1);
    assert_eq!(executor.group_len(&calls[3..], &ctx), MAX_PARALLEL_TOOLS);
    let started = std::time::Instant::now();
    let mut serial = Vec::new();
    for call in &calls {
        serial.extend(
            executor
                .execute_batch(std::slice::from_ref(call), &ctx, &ctx.cancelled)
                .await
                .unwrap(),
        );
    }
    let baseline = started.elapsed();
    assert_eq!(peak.swap(0, Ordering::SeqCst), 1);
    assert_eq!(counter.swap(0, Ordering::SeqCst), calls.len());
    let started = std::time::Instant::now();
    let results = executor
        .execute_batch(&calls, &ctx, &ctx.cancelled)
        .await
        .unwrap();
    let observed = peak.load(Ordering::SeqCst);
    eprintln!(
        "mixed batch: serial={baseline:?}, grouped={:?}, peak={observed}",
        started.elapsed()
    );
    assert!(results
        .iter()
        .map(|o| (&o.result, o.success))
        .eq(serial.iter().map(|o| (&o.result, o.success))));
    assert!((2..=MAX_PARALLEL_TOOLS).contains(&observed));
    assert_eq!(counter.load(Ordering::SeqCst), calls.len());
    assert!(results
        .iter()
        .map(|o| &o.call_id)
        .eq(calls.iter().map(|c| &c.id)));
    ctx.cancelled.store(true, Ordering::Relaxed);
    assert!(executor
        .execute_batch(&calls, &ctx, &ctx.cancelled)
        .await
        .is_err());
    assert_eq!(counter.load(Ordering::SeqCst), calls.len());
    drop(ctx);
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn mixed_batch_native_writes_and_readback_in_both_modes() {
    use super::agent_loop::tools::ToolExecutor;
    use serde_json::json;
    for dsh in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let (mut ctx, db) = make_ctx(Arc::new(ToolRegistry::new()));
        ctx.workspace_root = root.path().to_owned();
        let tools = Arc::new(ToolManager::new(crate::core::tools::default_registry(
            ctx.conversation.clone(),
            ctx.event_bus.clone(),
        )));
        let tools = if dsh {
            Arc::new(tools.dsh_contract())
        } else {
            tools
        };
        ctx.registry = Some(tools.registry());
        let mut executor = ToolExecutor::new(tools, 12000);
        let (write, read, key) = if dsh {
            ("write", "read", "file_path")
        } else {
            ("write_file", "read_file", "path")
        };
        let put = |id: &str, path: &str| {
            tool_call_args(
                id,
                write,
                &json!({(key):path, "content":format!("payload-{id}")}).to_string(),
            )
        };
        let get = |id: &str, path: &str| tool_call_args(id, read, &json!({(key):path}).to_string());
        let calls = [
            put("a", "a.txt"),
            put("b", "b.txt"),
            get("c", "a.txt"),
            get("d", "b.txt"),
        ];
        assert_eq!(executor.group_len(&calls, &ctx), 2);
        assert_eq!(executor.group_len(&calls[2..], &ctx), 2);
        for path in ["./a.txt", "a.txt/child", "../x", ".git/test", " .//a.txt "] {
            assert_eq!(
                executor.group_len(&[calls[0].clone(), put("x", path)], &ctx),
                1
            );
        }
        #[cfg(windows)]
        assert_eq!(
            executor.group_len(&[calls[0].clone(), put("x", "A.TXT")], &ctx),
            1
        );
        for name in ["run_shell", "bash", "pwsh", "apply_patch", "unknown"] {
            assert_eq!(
                executor.group_len(&[tool_call("x", name), calls[0].clone()], &ctx),
                1
            );
        }
        let results = executor
            .execute_batch(&calls, &ctx, &ctx.cancelled)
            .await
            .unwrap();
        for outcome in &results {
            assert!(
                outcome.success,
                "dsh={dsh} {}: {}",
                outcome.tool_name, outcome.result
            );
        }
        assert_eq!(results.len(), 4);
        assert!(results[2].result.contains("payload-a"));
        assert!(results[3].result.contains("payload-b"));
        drop(ctx);
        let _ = std::fs::remove_file(db);
    }
}

#[tokio::test]
async fn runs_read_only_tools_in_parallel() {
    let counter = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let active = Arc::new(AtomicUsize::new(0));
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "read_a",
        read_only: true,
        counter: Arc::clone(&counter),
        parallel_peak: Arc::clone(&peak),
        active: Arc::clone(&active),
        payload: "a".into(),
    }));
    registry.register(Arc::new(CountingTool {
        name: "read_b",
        read_only: true,
        counter: Arc::clone(&counter),
        parallel_peak: Arc::clone(&peak),
        active: Arc::clone(&active),
        payload: "b".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "read_a"), tool_call("2", "read_b")],
            },
            ProviderTurn {
                content: "done".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let _ = collect_finish(&mut rx).await;
    assert_eq!(counter.load(Ordering::SeqCst), 2);
    assert!(
        peak.load(Ordering::SeqCst) >= 2,
        "expected parallel peak >= 2, got {}",
        peak.load(Ordering::SeqCst)
    );
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn stops_at_max_steps() {
    let mut registry = ToolRegistry::new();
    let counter = Arc::new(AtomicUsize::new(0));
    registry.register(Arc::new(CountingTool {
        name: "read_a",
        read_only: true,
        counter: Arc::clone(&counter),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "a".into(),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "read_a")],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("2", "read_a")],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("3", "read_a")],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::with_limits(provider, tools, 2, 200_000, TOOL_OUTPUT_MAX_CHARS);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert_eq!(finish_reason.as_deref(), Some("max_steps"));
            assert!(content.contains("最大工具步数"));
        }
        _ => panic!("unexpected"),
    }
    assert_eq!(counter.load(Ordering::SeqCst), 2);
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn truncates_tool_output_for_model() {
    let mut registry = ToolRegistry::new();
    let huge = "X".repeat(20_000);
    registry.register(Arc::new(CountingTool {
        name: "read_huge",
        read_only: true,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: huge,
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "read_huge")],
            },
            ProviderTurn {
                content: "done".into(),
                tool_calls: vec![],
            },
        ]),
    });
    // Capture messages via a inspecting second provider stream: check request after tool.
    // Instead, re-run with a recorder provider... simpler: low tool_output_max and verify finish.
    let (ctx, db) = make_ctx(tools.registry());
    let recorder = Arc::new(RecordingProvider {
        inner: provider,
        seen_tool_chars: Mutex::new(None),
    });
    let runner = AgentRunner::with_limits(recorder.clone(), tools, 30, 200_000, 100);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let _ = collect_finish(&mut rx).await;
    let seen = recorder
        .seen_tool_chars
        .lock()
        .ok()
        .and_then(|g| *g)
        .expect("tool message seen");
    assert!(seen <= 200, "tool output should be truncated, got {seen}");
    let _ = std::fs::remove_file(db);
}

struct RecordingProvider {
    inner: Arc<ScriptedProvider>,
    seen_tool_chars: Mutex<Option<usize>>,
}

#[async_trait]
impl AIProvider for RecordingProvider {
    fn id(&self) -> &'static str {
        "recording"
    }

    async fn stream(
        &self,
        request: ChatRequest,
        tx: mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        if let Some(tool_msg) = request
            .messages
            .iter()
            .rev()
            .find(|message| message.role == Role::Tool)
        {
            if let Ok(mut guard) = self.seen_tool_chars.lock() {
                *guard = Some(tool_msg.content.chars().count());
            }
        }
        self.inner.stream(request, tx).await
    }
}

#[tokio::test]
async fn continues_when_token_budget_exceeded_without_hard_stop() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "read_a",
        read_only: true,
        counter: Arc::new(AtomicUsize::new(0)),
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "y".repeat(4_000),
    }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: "x".repeat(4_000),
                tool_calls: vec![tool_call("1", "read_a")],
            },
            ProviderTurn {
                content: "continued after compact threshold".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    // Tiny window trips mid-turn compact path; without prior history to fold,
    // Codex-style behavior is to keep going instead of hard-stopping.
    let runner = AgentRunner::with_limits(provider, tools, 30, 50, TOOL_OUTPUT_MAX_CHARS);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert_ne!(finish_reason.as_deref(), Some("max_turn_tokens"));
            assert!(content.contains("continued after compact threshold"));
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

struct FailingTool {
    name: &'static str,
}

impl Tool for FailingTool {
    fn name(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        "always fails"
    }
    fn parameters_schema(&self) -> Value {
        serde_json::json!({ "type": "object" })
    }
    fn execute(&self, _ctx: &ToolContext, _args: Value) -> Result<String, ToolError> {
        Err(ToolError::new("boom"))
    }
}

#[tokio::test]
async fn stops_after_repeated_identical_tool_error() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(FailingTool { name: "flaky" }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "flaky")],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("2", "flaky")],
            },
            // After the identical-error challenge, the model retries once more
            // with the same args — that is when the breaker hard-stops.
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("3", "flaky")],
            },
            ProviderTurn {
                content: "unreachable".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert_eq!(finish_reason.as_deref(), Some("tool_failure_breaker"));
            assert!(content.contains("相同参数"), "{content}");
            assert!(content.contains("已停止"), "{content}");
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn challenges_then_continues_after_consecutive_failures() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(FailingTool { name: "fail_a" }));
    registry.register(Arc::new(FailingTool { name: "fail_b" }));
    registry.register(Arc::new(FailingTool { name: "fail_c" }));
    let tools = Arc::new(ToolManager::new(registry));
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(vec![
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("1", "fail_a")],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("2", "fail_b")],
            },
            ProviderTurn {
                content: String::new(),
                tool_calls: vec![tool_call("3", "fail_c")],
            },
            ProviderTurn {
                content: "switched strategy after the consecutive-failure challenge".into(),
                tool_calls: vec![],
            },
        ]),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert_ne!(finish_reason.as_deref(), Some("tool_failure_breaker"));
            assert!(!content.contains("连续失败"), "{content}");
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn stops_after_consecutive_failures() {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(FailingTool { name: "flaky" }));
    let tools = Arc::new(ToolManager::new(registry));
    let mut scripts = Vec::new();
    for i in 1..=MAX_CONSECUTIVE_TOOL_FAILURES {
        scripts.push(ProviderTurn {
            content: String::new(),
            tool_calls: vec![tool_call_args(
                &format!("{i}"),
                "flaky",
                &format!(r#"{{"n":{i}}}"#),
            )],
        });
    }
    scripts.push(ProviderTurn {
        content: "unreachable".into(),
        tool_calls: vec![],
    });
    let provider = Arc::new(ScriptedProvider {
        scripts: Mutex::new(scripts),
    });
    let (ctx, db) = make_ctx(tools.registry());
    let runner = AgentRunner::new(provider, tools);
    let (tx, mut rx) = mpsc::channel(128);
    runner
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert_eq!(finish_reason.as_deref(), Some("tool_failure_breaker"));
            assert!(content.contains("连续失败"), "{content}");
        }
        _ => panic!("unexpected"),
    }
    let _ = std::fs::remove_file(db);
}

fn dsh_read_tools(counter: Arc<AtomicUsize>) -> Arc<ToolManager> {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(CountingTool {
        name: "read",
        read_only: true,
        counter,
        parallel_peak: Arc::new(AtomicUsize::new(0)),
        active: Arc::new(AtomicUsize::new(0)),
        payload: "sheet".into(),
    }));
    Arc::new(ToolManager::from_registry(Arc::new(registry)))
}

struct ThinkLoopProvider {
    calls: AtomicUsize,
    mode: ThinkLoopMode,
}

enum ThinkLoopMode {
    LengthThenAnswer,
    LengthForever,
    ThinReadsThenAnswer,
}

#[async_trait]
impl AIProvider for ThinkLoopProvider {
    fn id(&self) -> &'static str {
        "think-loop"
    }

    async fn stream(
        &self,
        request: ChatRequest,
        tx: mpsc::Sender<StreamEvent>,
    ) -> Result<(), ProviderError> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        let _ = tx.send(StreamEvent::Start).await;
        let turn = match self.mode {
            ThinkLoopMode::LengthThenAnswer if call == 0 => {
                assert!(!request.suppress_thinking);
                (String::new(), Some("x".repeat(64)), Vec::new(), "length")
            }
            ThinkLoopMode::LengthThenAnswer => {
                assert!(request.suppress_thinking);
                assert!(request
                    .messages
                    .iter()
                    .any(|message| message.content.contains("Thinking was cut off")));
                ("表在这里".into(), None, Vec::new(), "stop")
            }
            ThinkLoopMode::LengthForever => {
                (String::new(), Some("x".repeat(64)), Vec::new(), "length")
            }
            ThinkLoopMode::ThinReadsThenAnswer if call < 8 => (
                String::new(),
                Some("x".repeat(super::agent_loop::think_loop::THIN_REASONING_CHARS)),
                vec![tool_call_args(
                    &format!("read-{call}"),
                    "read",
                    &format!(r#"{{"file_path":"f{call}.xlsx"}}"#),
                )],
                "tool_calls",
            ),
            ThinkLoopMode::ThinReadsThenAnswer => {
                assert!(request.suppress_thinking);
                assert!(request
                    .messages
                    .iter()
                    .any(|message| message.content.contains("Thinking loop")));
                ("表已经写好".into(), None, Vec::new(), "stop")
            }
        };
        let (content, reasoning, tool_calls, finish_reason) = turn;
        let _ = tx
            .send(StreamEvent::TurnComplete {
                content,
                reasoning,
                tool_calls,
                finish_reason: Some(finish_reason.into()),
            })
            .await;
        let _ = tx.send(StreamEvent::Finish).await;
        Ok(())
    }
}

async fn run_think_loop(mode: ThinkLoopMode) -> (StreamEvent, usize, std::path::PathBuf) {
    let counter = Arc::new(AtomicUsize::new(0));
    let tools = dsh_read_tools(counter);
    let provider = Arc::new(ThinkLoopProvider {
        calls: AtomicUsize::new(0),
        mode,
    });
    let (ctx, db) = make_ctx(tools.registry());
    let (tx, mut rx) = mpsc::channel(64);
    AgentRunner::new(provider.clone(), tools)
        .run(
            base_request(),
            ctx,
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(std::collections::VecDeque::new())),
        )
        .await
        .unwrap();
    let finish = collect_finish(&mut rx).await.expect("finish");
    (finish, provider.calls.load(Ordering::SeqCst), db)
}

#[tokio::test]
async fn dsh_empty_length_retries_once_without_thinking() {
    let (finish, calls, db) = run_think_loop(ThinkLoopMode::LengthThenAnswer).await;
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert_eq!(content, "表在这里");
            assert_eq!(finish_reason.as_deref(), Some("stop"));
        }
        _ => panic!("unexpected"),
    }
    assert_eq!(calls, 2);
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn dsh_repeated_empty_length_stops_after_one_retry() {
    let (finish, calls, db) = run_think_loop(ThinkLoopMode::LengthForever).await;
    match finish {
        StreamEvent::TurnComplete {
            content,
            finish_reason,
            ..
        } => {
            assert!(content.contains("深度思考"), "{content}");
            assert_eq!(finish_reason.as_deref(), Some("length"));
        }
        _ => panic!("unexpected"),
    }
    assert_eq!(calls, 2);
    let _ = std::fs::remove_file(db);
}

#[tokio::test]
async fn dsh_thin_explore_streak_turns_thinking_off() {
    let (finish, calls, db) = run_think_loop(ThinkLoopMode::ThinReadsThenAnswer).await;
    match finish {
        StreamEvent::TurnComplete { content, .. } => assert_eq!(content, "表已经写好"),
        _ => panic!("unexpected"),
    }
    assert_eq!(calls, 9);
    let _ = std::fs::remove_file(db);
}
