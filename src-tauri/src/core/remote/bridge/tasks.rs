use std::collections::HashMap;

use serde::Serialize;
use serde_json::{json, Value};

use super::RemoteRunState;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Phase {
    Running,
    Thinking,
    Reading,
    UsingTool,
    Waiting,
    Idle,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteTask {
    message_id: String,
    started_at_epoch_ms: u64,
    phase: Phase,
    revision: u64,
}

struct ActiveTurn {
    task: RemoteTask,
    model_phase: Phase,
    tools: HashMap<String, Phase>,
    finished_at_gate: bool,
}

impl ActiveTurn {
    fn phase(&self, state: RemoteRunState) -> Phase {
        if matches!(
            state,
            RemoteRunState::WaitingApproval | RemoteRunState::WaitingAskUser
        ) {
            return Phase::Waiting;
        }
        if self.tools.values().any(|phase| *phase == Phase::UsingTool) {
            return Phase::UsingTool;
        }
        if !self.tools.is_empty() {
            return Phase::Reading;
        }
        self.model_phase
    }
}

pub(super) enum Change<'a> {
    Start {
        id: &'a str,
        started_at: u64,
    },
    Model {
        id: &'a str,
        phase: Phase,
    },
    ToolStarted {
        id: &'a str,
        activity: &'a str,
        phase: Phase,
    },
    ToolFinished {
        id: &'a str,
        activity: &'a str,
        waiting: bool,
    },
    Wait(RemoteRunState),
    Resume,
    Finish {
        id: &'a str,
        state: RemoteRunState,
    },
}

#[derive(Default)]
struct SessionStatus {
    active: Option<ActiveTurn>,
    state: RemoteRunState,
}

impl SessionStatus {
    fn apply(&mut self, change: Change<'_>, revision: u64) {
        match change {
            Change::Start { id, started_at } => {
                if self
                    .active
                    .as_ref()
                    .is_some_and(|a| a.task.message_id == id)
                {
                    return;
                }
                self.state = RemoteRunState::Streaming;
                self.active = Some(ActiveTurn {
                    task: RemoteTask {
                        message_id: id.into(),
                        started_at_epoch_ms: started_at,
                        phase: Phase::Running,
                        revision,
                    },
                    model_phase: Phase::Running,
                    tools: HashMap::new(),
                    finished_at_gate: false,
                });
            }
            Change::Wait(state) => self.state = state,
            Change::Resume => {
                if !matches!(
                    self.state,
                    RemoteRunState::WaitingApproval | RemoteRunState::WaitingAskUser
                ) {
                    return;
                }
                if self.active.as_ref().is_none_or(|a| a.finished_at_gate) {
                    self.active = None;
                    self.state = RemoteRunState::Idle;
                } else {
                    self.state = RemoteRunState::Streaming;
                }
            }
            Change::Finish { id, state } => {
                if self
                    .active
                    .as_ref()
                    .is_some_and(|a| a.task.message_id != id)
                {
                    return;
                }
                self.state = state;
                if state == RemoteRunState::WaitingApproval {
                    if let Some(active) = self.active.as_mut() {
                        active.finished_at_gate = true;
                        active.tools.clear();
                    }
                } else {
                    self.active = None;
                }
            }
            Change::Model { id, phase } => {
                if let Some(active) = self.turn_mut(id) {
                    active.model_phase = phase;
                }
            }
            Change::ToolStarted {
                id,
                activity,
                phase,
            } => {
                if let Some(active) = self.turn_mut(id) {
                    active.model_phase = Phase::Running;
                    active.tools.insert(activity.into(), phase);
                }
            }
            Change::ToolFinished {
                id,
                activity,
                waiting,
            } => {
                if let Some(active) = self.turn_mut(id) {
                    active.tools.remove(activity);
                    if waiting {
                        self.state = RemoteRunState::WaitingApproval;
                    }
                }
            }
        }
        if let Some(active) = self.active.as_mut() {
            let next = active.phase(self.state);
            if active.task.phase != next {
                active.task.phase = next;
                active.task.revision = revision;
            }
        }
    }

    fn turn_mut(&mut self, id: &str) -> Option<&mut ActiveTurn> {
        self.active
            .as_mut()
            .filter(|a| a.task.message_id == id && !a.finished_at_gate)
    }
}

#[derive(Default)]
pub(super) struct StatusStore {
    sessions: HashMap<String, SessionStatus>,
    pub revision: u64,
}

impl StatusStore {
    pub fn state(&self, session: &str) -> RemoteRunState {
        self.sessions
            .get(session)
            .map(|s| s.state)
            .unwrap_or_default()
    }

    pub fn task(&self, session: &str) -> Option<&RemoteTask> {
        self.sessions.get(session)?.active.as_ref().map(|a| &a.task)
    }

    pub fn status(&self, session: &str) -> Value {
        match self.task(session) {
            Some(task) => json!({"sessionId": session, "messageId": task.message_id,
                "startedAtEpochMs": task.started_at_epoch_ms, "phase": task.phase, "revision": task.revision}),
            None => json!({"sessionId": session, "phase": Phase::Idle, "revision": self.revision}),
        }
    }

    /// Tokens update the model phase cheaply. Only visible transitions allocate an event.
    pub fn apply(&mut self, session: &str, change: Change<'_>) -> (bool, bool) {
        let status = if let Some(status) = self.sessions.get_mut(session) {
            status
        } else {
            match change {
                Change::Start { .. }
                | Change::Wait(_)
                | Change::Finish {
                    state: RemoteRunState::Error,
                    ..
                } => self.sessions.entry(session.into()).or_default(),
                _ => return (false, false),
            }
        };
        let previous_state = status.state;
        let previous_task = status.active.as_ref().map(|a| a.task.revision);
        let revision = self.revision + 1;
        status.apply(change, revision);
        let state_changed = previous_state != status.state;
        let task_changed = previous_task != status.active.as_ref().map(|a| a.task.revision);
        if state_changed || task_changed {
            self.revision = revision;
        }
        if status.state == RemoteRunState::Idle && status.active.is_none() {
            self.sessions.remove(session);
        }
        (state_changed, task_changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publishes_only_changes_and_keeps_parallel_tools_during_approval() {
        let mut store = StatusStore::default();
        let session = "s";
        let id = "turn";
        store.apply(session, Change::Start { id, started_at: 42 });
        store.apply(
            session,
            Change::Model {
                id,
                phase: Phase::Thinking,
            },
        );
        let first_revision = store.revision;
        for _ in 0..1000 {
            assert_eq!(
                store.apply(
                    session,
                    Change::Model {
                        id,
                        phase: Phase::Thinking
                    }
                ),
                (false, false)
            );
        }
        assert_eq!(store.revision, first_revision);
        store.apply(
            session,
            Change::ToolStarted {
                id,
                activity: "r",
                phase: Phase::Reading,
            },
        );
        store.apply(
            session,
            Change::ToolStarted {
                id,
                activity: "w",
                phase: Phase::UsingTool,
            },
        );
        assert_eq!(store.status(session)["phase"], "usingTool");
        store.apply(session, Change::Wait(RemoteRunState::WaitingAskUser));
        store.apply(
            session,
            Change::ToolFinished {
                id,
                activity: "w",
                waiting: false,
            },
        );
        assert_eq!(store.status(session)["phase"], "waiting");
        store.apply(session, Change::Resume);
        assert_eq!(store.status(session)["phase"], "reading");
        store.apply(
            session,
            Change::ToolFinished {
                id,
                activity: "r",
                waiting: false,
            },
        );
        let snapshot = store.status(session);
        assert_eq!(snapshot["phase"], "running");
        assert_eq!(snapshot["messageId"], id);
        assert_eq!(snapshot["startedAtEpochMs"], 42);
    }

    #[test]
    fn replaced_turn_and_late_fragments_cannot_reopen_finished_tasks() {
        let mut store = StatusStore::default();
        store.apply(
            "s",
            Change::Start {
                id: "one",
                started_at: 100,
            },
        );
        store.apply(
            "s",
            Change::Start {
                id: "two",
                started_at: 101,
            },
        );
        let running = store.status("s");
        store.apply(
            "s",
            Change::Finish {
                id: "one",
                state: RemoteRunState::Idle,
            },
        );
        assert_eq!(store.status("s"), running);
        store.apply(
            "s",
            Change::Finish {
                id: "two",
                state: RemoteRunState::WaitingApproval,
            },
        );
        assert_eq!(store.status("s")["phase"], "waiting");
        store.apply("s", Change::Resume);
        let idle = store.status("s");
        store.apply(
            "s",
            Change::Model {
                id: "two",
                phase: Phase::Thinking,
            },
        );
        store.apply(
            "s",
            Change::ToolFinished {
                id: "two",
                activity: "late",
                waiting: false,
            },
        );
        assert_eq!(store.status("s"), idle);
        assert_eq!(idle["phase"], "idle");
        assert!(idle["revision"].as_u64() > running["revision"].as_u64());
    }
}
