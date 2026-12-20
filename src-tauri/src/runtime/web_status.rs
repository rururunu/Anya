//! Back off per configured provider instance. Reconfiguration resets the cooldown.
use crate::core::tools::error::{ErrorCategory, ToolError};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct WebStatus(Mutex<Option<(Instant, ErrorCategory)>>);

impl WebStatus {
    pub fn check(&self, name: &str) -> Result<(), ToolError> {
        let mut cooldown = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((until, kind)) = *cooldown {
            let left = until.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                return Err(blocked(name, kind, left.as_secs() + 1));
            }
            *cooldown = None;
        }
        Ok(())
    }

    pub fn response(
        &self,
        name: &str,
        response: reqwest::blocking::Response,
    ) -> Result<reqwest::blocking::Response, ToolError> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|h| h.to_str().ok());
        Err(self.failure(name, status.as_u16(), after))
    }

    fn failure(&self, name: &str, status: u16, after: Option<&str>) -> ToolError {
        let (kind, seconds) = match status {
            401 => (ErrorCategory::Authentication, 60),
            429 => {
                let delay = after
                    .and_then(|s| {
                        s.trim().parse::<u64>().ok().or_else(|| {
                            let time = chrono::DateTime::parse_from_rfc2822(s).ok()?;
                            Some((time.timestamp() - chrono::Utc::now().timestamp()).max(1) as u64)
                        })
                    })
                    .unwrap_or(15);
                (ErrorCategory::RateLimited, delay.clamp(1, 86400))
            }
            _ => return ToolError::new(format!("{name} request failed (HTTP {status})")),
        };
        let mut cooldown = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let until = Instant::now() + Duration::from_secs(seconds);
        if cooldown.is_none_or(|(old, _)| old < until) {
            *cooldown = Some((until, kind));
        }
        blocked(name, kind, seconds)
    }
}
fn blocked(name: &str, kind: ErrorCategory, seconds: u64) -> ToolError {
    let issue = if kind == ErrorCategory::Authentication {
        "authentication failed (401)"
    } else {
        "rate limited (429)"
    };
    ToolError::classified(
        format!("{name} {issue}. Requests paused for {seconds}s."),
        kind,
        Some(seconds),
    )
}

#[test]
fn rate_limit_and_auth_are_not_immediate_transient_retries() {
    let a = WebStatus::default();
    let b = WebStatus::default();
    assert_eq!(a.failure("a", 429, Some("30")).retry_after_secs, Some(30));
    assert_eq!(
        a.check("a").unwrap_err().category(),
        ErrorCategory::RateLimited
    );
    assert!(b.check("b").is_ok());
    assert_eq!(
        b.failure("b", 401, None).category(),
        ErrorCategory::Authentication
    );
    assert_eq!(
        b.check("b").unwrap_err().category(),
        ErrorCategory::Authentication
    );
    assert_eq!(
        WebStatus::default().failure("a", 503, None).category(),
        ErrorCategory::Transient
    );
}
