use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::ghost_bridge;
use crate::core::tools::{context::ToolContext, error::ToolError};
use crate::services::computer_use_hud;

struct ComputerRun {
    message_id: Option<String>,
    turn_cancelled: Option<Arc<AtomicBool>>,
    stopped: Arc<AtomicBool>,
}

// A single desktop input engine is shared by all turns. Keep its window anchor
// with the owning turn until the stop/reset command has been queued.
static ACTIVE: Mutex<Option<ComputerRun>> = Mutex::new(None);

pub(super) fn execute(
    action: &str,
    args: &Value,
    ctx: Option<&ToolContext>,
) -> Result<String, ToolError> {
    let message_id = ctx.map(|ctx| ctx.assistant_message_id.as_str());
    let stopped = {
        let mut active = ACTIVE.lock().unwrap_or_else(|err| err.into_inner());
        if let Some(ctx) = ctx {
            ctx.ensure_not_cancelled()?;
        }
        match active.as_ref() {
            Some(run) if message_id.is_some() && run.message_id.as_deref() == message_id => {
                if run.stopped.load(Ordering::Acquire) {
                    return Err(ToolError::new("Computer Use already stopped for this turn"));
                }
                Arc::clone(&run.stopped)
            }
            Some(_) => return Err(ToolError::new("Computer Use is busy in another run")),
            None => {
                let stopped = Arc::new(AtomicBool::new(false));
                *active = Some(ComputerRun {
                    message_id: message_id.map(str::to_owned),
                    turn_cancelled: ctx.map(|ctx| Arc::clone(&ctx.cancelled)),
                    stopped: Arc::clone(&stopped),
                });
                computer_use_hud::open();
                watch_escape(
                    Arc::clone(&stopped),
                    ctx.and_then(|ctx| ctx.app_handle.clone()),
                );
                stopped
            }
        }
    };
    let result = ghost_bridge::call_with_cancel(action, args, Arc::clone(&stopped), ctx);
    if ctx.is_none() || ctx.is_some_and(ToolContext::is_cancelled) {
        stop_matching(|run| Arc::ptr_eq(&run.stopped, &stopped), false);
    }
    result
}

enum EscapeHold {
    AwaitRelease,
    Ready,
    Pressed(Instant),
}

impl EscapeHold {
    fn update(&mut self, down: bool, now: Instant) -> bool {
        if !down {
            *self = Self::Ready;
            return false;
        }
        match self {
            Self::AwaitRelease => false,
            Self::Ready => {
                *self = Self::Pressed(now);
                false
            }
            Self::Pressed(start) => now.duration_since(*start) >= Duration::from_millis(800),
        }
    }
}

fn watch_escape(stopped: Arc<AtomicBool>, app: Option<tauri::AppHandle>) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};

    std::thread::spawn(move || {
        let escape_down = || unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0 };
        // A key already held when control starts belongs to the previous interaction.
        let mut hold = EscapeHold::AwaitRelease;
        let owns_run = |run: &ComputerRun| Arc::ptr_eq(&run.stopped, &stopped);
        loop {
            // A transport failure can stop Ghost while the turn still owns the HUD.
            if stopped.load(Ordering::Acquire)
                && !ACTIVE
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .as_ref()
                    .is_some_and(owns_run)
            {
                break;
            }
            if hold.update(escape_down(), Instant::now()) {
                let id = stop_matching(owns_run, true);
                if let (Some(app), Some(id)) = (app.as_ref(), id) {
                    let _ = crate::app_state::with_chat(app, |chat| chat.cancel(&id));
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });
}

pub(super) fn stop(message_id: Option<&str>) -> Option<String> {
    stop_matching(
        |run| match message_id {
            Some(id) => run.message_id.as_deref() == Some(id),
            None => true,
        },
        message_id.is_none(),
    )
}

fn stop_matching(matches: impl FnOnce(&ComputerRun) -> bool, cancel_turn: bool) -> Option<String> {
    let mut active = ACTIVE.lock().unwrap_or_else(|err| err.into_inner());
    if !active.as_ref().is_some_and(matches) {
        return None;
    }
    let run = active.take()?;
    run.stopped.store(true, Ordering::Release);
    if cancel_turn {
        if let Some(cancelled) = run.turn_cancelled {
            cancelled.store(true, Ordering::Release);
        }
    }
    ghost_bridge::stop_session(false);
    computer_use_hud::close();
    run.message_id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_requires_one_uninterrupted_hold_after_activation() {
        let mut hold = EscapeHold::AwaitRelease;
        let start = Instant::now();
        let mut sample = |ms, down| hold.update(down, start + Duration::from_millis(ms));
        assert!(!sample(0, true));
        assert!(!sample(1000, true));
        assert!(!sample(1010, false));
        assert!(!sample(1020, true));
        assert!(!sample(1620, false));
        assert!(!sample(1650, true));
        assert!(!sample(2449, true));
        assert!(sample(2450, true));
    }

    #[test]
    fn unrelated_finish_leaves_the_active_turn_running() {
        let stopped = Arc::new(AtomicBool::new(false));
        {
            let mut active = ACTIVE.lock().unwrap();
            assert!(active.is_none());
            *active = Some(ComputerRun {
                message_id: Some("current-message".into()),
                turn_cancelled: None,
                stopped: Arc::clone(&stopped),
            });
        }
        assert_eq!(stop(Some("other-message")), None);
        assert!(!stopped.load(Ordering::Acquire));
        assert_eq!(
            stop(Some("current-message")).as_deref(),
            Some("current-message")
        );
        assert!(stopped.load(Ordering::Acquire));
    }
}
