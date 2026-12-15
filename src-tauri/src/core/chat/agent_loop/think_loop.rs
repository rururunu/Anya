//! Stops DeepSeek thinking loops on the dsh path.
//!
//! A thin round is long reasoning plus a tiny read or shell call. Eight of
//! those in a row turn thinking off for the rest of the turn. Six further
//! explore-only rounds without a write end the turn. A round whose entire
//! completion is reasoning (`finish_reason = length`, empty answer, no tools)
//! is retried once with thinking off, then stopped.

use crate::core::runtime::ToolCallPayload;

/// Reasoning chars that count as a heavy think (~800 tokens).
pub const THIN_REASONING_CHARS: usize = 3_200;
/// Answer plus tool-call chars below this count as a tiny body (~250 tokens).
pub const THIN_BODY_CHARS: usize = 1_000;
/// Consecutive thin explore rounds before thinking is turned off.
pub const THIN_STREAK_LIMIT: u32 = 8;
/// Explore-only rounds allowed after thinking was turned off.
pub const EXPLORE_AFTER_SUPPRESS: u32 = 6;

const THINK_LOOP_CHALLENGE: &str = concat!(
    "[System] Thinking loop: many rounds of long reasoning produced only small ",
    "read or shell calls and no file was written. Stop exploring. Write the ",
    "deliverable or give the final answer now. Do not restate prior reasoning.",
);

const THINK_CUTOFF_CHALLENGE: &str = concat!(
    "[System] Thinking was cut off by the output limit before any answer or tool call. ",
    "Do not continue that reasoning. Reply with the deliverable or the next tool call now.",
);

const THINK_LOOP_STOP: &str = "已停止：模型连续多轮只在长时间思考后做很小的查看，没有写入交付物。任务尚未完成。可以发送「继续」，并说明要直接生成的结果。";

const THINK_CUTOFF_STOP: &str = "⚠️ 模型深度思考耗尽了单次输出上限（Token Limit Exceeded），未能生成正文与执行计划。建议在输入时给出明确的分析目标，或输入“请直接输出分析结论与方案”继续。";

/// What the loop should do after a tool round.
#[derive(Debug, PartialEq, Eq)]
pub enum ToolRoundAction {
    Continue,
    Challenge {
        message: &'static str,
    },
    Stop {
        content: String,
        finish_reason: &'static str,
    },
}

/// What the loop should do when the model returned no tool calls.
#[derive(Debug, PartialEq, Eq)]
pub enum NoToolAction {
    /// Keep the model's own answer.
    Finish,
    Challenge {
        message: &'static str,
    },
    Stop {
        content: String,
        finish_reason: &'static str,
    },
}

/// Per-turn memory for the thinking-loop brake.
#[derive(Debug, Default)]
pub struct ThinkLoopGuard {
    streak: u32,
    /// Thinking stays off for every later round of this turn.
    suppress_rest: bool,
    /// Thinking is off for the next round only (length cutoff retry).
    suppress_once: bool,
    explore_after: u32,
    wrote: bool,
    length_retries: u32,
}

impl ThinkLoopGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the upcoming provider call must disable thinking.
    pub fn thinking_suppressed(&self) -> bool {
        self.suppress_rest || self.suppress_once
    }

    /// Record one round that called tools.
    pub fn on_tool_round(
        &mut self,
        content: &str,
        reasoning: &str,
        calls: &[ToolCallPayload],
    ) -> ToolRoundAction {
        self.suppress_once = false;
        if calls.is_empty() {
            return ToolRoundAction::Continue;
        }
        if calls.iter().any(|call| !is_explore(&call.name)) {
            self.streak = 0;
            self.explore_after = 0;
            self.wrote = true;
            return ToolRoundAction::Continue;
        }
        if calls.iter().any(shell_is_work) {
            self.streak = 0;
            self.explore_after = 0;
            return ToolRoundAction::Continue;
        }
        if self.wrote {
            return ToolRoundAction::Continue;
        }
        if self.suppress_rest {
            self.explore_after += 1;
            if self.explore_after >= EXPLORE_AFTER_SUPPRESS {
                return ToolRoundAction::Stop {
                    content: THINK_LOOP_STOP.to_string(),
                    finish_reason: "think_loop",
                };
            }
            return ToolRoundAction::Continue;
        }
        if is_thin(content, reasoning, calls) {
            self.streak += 1;
            if self.streak >= THIN_STREAK_LIMIT {
                self.suppress_rest = true;
                self.explore_after = 0;
                return ToolRoundAction::Challenge {
                    message: THINK_LOOP_CHALLENGE,
                };
            }
        } else {
            self.streak = 0;
        }
        ToolRoundAction::Continue
    }

    /// Record a round with no tool calls.
    pub fn on_no_tools(&mut self, content: &str, finish_reason: Option<&str>) -> NoToolAction {
        self.suppress_once = false;
        let cut = content.trim().is_empty() && finish_reason == Some("length");
        if !cut {
            return NoToolAction::Finish;
        }
        if self.length_retries >= 1 {
            return NoToolAction::Stop {
                content: THINK_CUTOFF_STOP.to_string(),
                finish_reason: "length",
            };
        }
        self.length_retries += 1;
        self.suppress_once = true;
        NoToolAction::Challenge {
            message: THINK_CUTOFF_CHALLENGE,
        }
    }
}

fn is_explore(name: &str) -> bool {
    matches!(
        name,
        "read"
            | "read_image"
            | "glob"
            | "grep"
            | "skill"
            | "pwsh"
            | "bash"
            | "job_output"
            | "job_list"
            | "job_kill"
    )
}

fn shell_is_work(call: &ToolCallPayload) -> bool {
    matches!(call.name.as_str(), "pwsh" | "bash")
        && call.arguments.chars().count() >= THIN_BODY_CHARS
}

fn is_thin(content: &str, reasoning: &str, calls: &[ToolCallPayload]) -> bool {
    let body = content.chars().count()
        + calls
            .iter()
            .map(|call| call.name.chars().count() + call.arguments.chars().count())
            .sum::<usize>();
    reasoning.chars().count() >= THIN_REASONING_CHARS && body < THIN_BODY_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str, arguments: &str) -> ToolCallPayload {
        ToolCallPayload {
            id: "c".into(),
            name: name.into(),
            arguments: arguments.into(),
            thought_signature: None,
        }
    }

    fn thin_read() -> ToolCallPayload {
        call("read", r#"{"file_path":"a.xlsx"}"#)
    }

    fn heavy() -> String {
        "想".repeat(THIN_REASONING_CHARS)
    }

    #[test]
    fn eighth_thin_explore_round_turns_thinking_off() {
        let mut guard = ThinkLoopGuard::new();
        let read = [thin_read()];
        for _ in 0..7 {
            assert_eq!(
                guard.on_tool_round("", &heavy(), &read),
                ToolRoundAction::Continue
            );
            assert!(!guard.thinking_suppressed());
        }
        assert_eq!(
            guard.on_tool_round("", &heavy(), &read),
            ToolRoundAction::Challenge {
                message: THINK_LOOP_CHALLENGE,
            }
        );
        assert!(guard.thinking_suppressed());
    }

    #[test]
    fn a_short_reasoning_round_resets_the_streak() {
        let mut guard = ThinkLoopGuard::new();
        let read = [thin_read()];
        for _ in 0..7 {
            guard.on_tool_round("", &heavy(), &read);
        }
        assert_eq!(
            guard.on_tool_round("", "short", &read),
            ToolRoundAction::Continue
        );
        assert!(!guard.thinking_suppressed());
        assert_eq!(
            guard.on_tool_round("", &heavy(), &read),
            ToolRoundAction::Continue
        );
    }

    #[test]
    fn write_ends_the_explore_streak() {
        let mut guard = ThinkLoopGuard::new();
        let read = [thin_read()];
        for _ in 0..7 {
            guard.on_tool_round("", &heavy(), &read);
        }
        assert_eq!(
            guard.on_tool_round("", &heavy(), &[call("write", r#"{"file_path":"a.xlsx"}"#)]),
            ToolRoundAction::Continue
        );
        for _ in 0..THIN_STREAK_LIMIT {
            assert_eq!(
                guard.on_tool_round("", &heavy(), &read),
                ToolRoundAction::Continue
            );
        }
        assert!(!guard.thinking_suppressed());
    }

    #[test]
    fn a_file_mutation_ends_the_explore_streak() {
        let mut guard = ThinkLoopGuard::new();
        assert_eq!(
            guard.on_tool_round("", &heavy(), &[call("write_file", "{}")]),
            ToolRoundAction::Continue
        );
        for _ in 0..THIN_STREAK_LIMIT {
            assert_eq!(
                guard.on_tool_round("", &heavy(), &[thin_read()]),
                ToolRoundAction::Continue
            );
        }
        assert!(!guard.thinking_suppressed());
    }

    #[test]
    fn six_more_explore_rounds_stop_the_turn() {
        let mut guard = ThinkLoopGuard::new();
        let read = [thin_read()];
        for _ in 0..THIN_STREAK_LIMIT {
            guard.on_tool_round("", &heavy(), &read);
        }
        for _ in 0..(EXPLORE_AFTER_SUPPRESS - 1) {
            assert_eq!(
                guard.on_tool_round("next", "", &read),
                ToolRoundAction::Continue
            );
        }
        assert_eq!(
            guard.on_tool_round("next", "", &read),
            ToolRoundAction::Stop {
                content: THINK_LOOP_STOP.to_string(),
                finish_reason: "think_loop",
            }
        );
    }

    #[test]
    fn a_long_shell_script_resets_the_post_suppress_counter() {
        let mut guard = ThinkLoopGuard::new();
        let read = [thin_read()];
        for _ in 0..THIN_STREAK_LIMIT {
            guard.on_tool_round("", &heavy(), &read);
        }
        for _ in 0..3 {
            guard.on_tool_round("next", "", &read);
        }
        let script = format!(r#"{{"command":"{}"}}"#, "a".repeat(THIN_BODY_CHARS));
        assert_eq!(
            guard.on_tool_round("", "", &[call("pwsh", &script)]),
            ToolRoundAction::Continue
        );
        for _ in 0..(EXPLORE_AFTER_SUPPRESS - 1) {
            assert_eq!(
                guard.on_tool_round("", "", &read),
                ToolRoundAction::Continue
            );
        }
        assert!(guard.thinking_suppressed());
    }

    #[test]
    fn empty_length_retries_once_with_thinking_off_then_stops() {
        let mut guard = ThinkLoopGuard::new();
        assert_eq!(
            guard.on_no_tools("", Some("length")),
            NoToolAction::Challenge {
                message: THINK_CUTOFF_CHALLENGE,
            }
        );
        assert!(guard.thinking_suppressed());
        assert_eq!(
            guard.on_no_tools("", Some("length")),
            NoToolAction::Stop {
                content: THINK_CUTOFF_STOP.to_string(),
                finish_reason: "length",
            }
        );
        assert!(!guard.thinking_suppressed());
    }

    #[test]
    fn a_real_answer_finishes_even_after_suppression() {
        let mut guard = ThinkLoopGuard::new();
        let read = [thin_read()];
        for _ in 0..THIN_STREAK_LIMIT {
            guard.on_tool_round("", &heavy(), &read);
        }
        assert_eq!(
            guard.on_no_tools("表已经写好了", Some("stop")),
            NoToolAction::Finish
        );
    }

    #[test]
    fn length_with_an_answer_is_not_a_cutoff() {
        let mut guard = ThinkLoopGuard::new();
        assert_eq!(
            guard.on_no_tools("partial answer", Some("length")),
            NoToolAction::Finish
        );
        assert!(!guard.thinking_suppressed());
    }

    #[test]
    fn one_shot_suppression_clears_after_the_retry_round() {
        let mut guard = ThinkLoopGuard::new();
        guard.on_no_tools("", Some("length"));
        assert!(guard.thinking_suppressed());
        guard.on_tool_round("", "short", &[thin_read()]);
        assert!(!guard.thinking_suppressed());
    }
}
