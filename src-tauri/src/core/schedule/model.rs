//! Session schedule types, plus when the next run is due.

use chrono::{DateTime, Datelike, Days, Local, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

/// When a task should run. Times are the machine's local clock.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ScheduleSpec {
    Once {
        #[serde(rename = "atMs", alias = "at_ms")]
        at_ms: i64,
    },
    Interval {
        #[serde(rename = "everyMinutes", alias = "every_minutes")]
        every_minutes: u32,
    },
    Daily {
        time: String,
    },
    Weekdays {
        time: String,
    },
    Weekly {
        weekday: u8,
        time: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DayRun {
    pub at_ms: i64,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PausedSchedule {
    pub start_ms: i64,
    pub end_ms: Option<i64>,
    pub next_run_ms: i64,
    pub spec: ScheduleSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTask {
    pub id: String,
    pub session_id: String,
    /// Origin can be archived or deleted independently. Empty in legacy catalogs.
    #[serde(default)]
    pub source_session_id: String,
    pub title: String,
    pub instruction: String,
    pub spec: ScheduleSpec,
    pub enabled: bool,
    pub next_run_ms: i64,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub skipped_dates: std::collections::BTreeSet<chrono::NaiveDate>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub day_runs: std::collections::BTreeMap<chrono::NaiveDate, DayRun>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pauses: Vec<PausedSchedule>,
    pub last_run_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_message_id: Option<String>,
    pub last_status: String,
    pub last_result: String,
    pub created_at: i64,
}

impl ScheduledTask {
    pub fn skips(&self, ms: i64) -> bool {
        self.skipped_dates
            .contains(&millis_to_local(ms).date_naive())
    }

    pub fn next_enabled_run(&self) -> Result<Option<i64>, String> {
        if !self.enabled {
            return Ok(None);
        }
        let mut next = self.next_run_ms;
        while self.skips(next) {
            if matches!(self.spec, ScheduleSpec::Once { .. }) {
                return Ok(None);
            }
            next = next_run_after(&self.spec, next)?;
        }
        Ok(Some(next))
    }

    pub fn introduction(&self) -> String {
        let timing = match &self.spec {
            ScheduleSpec::Once { at_ms } => format!(
                "{} 执行一次",
                millis_to_local(*at_ms).format("%Y-%m-%d %H:%M")
            ),
            ScheduleSpec::Interval { every_minutes } => format!("每隔 {every_minutes} 分钟"),
            ScheduleSpec::Weekdays { time } => format!("每个工作日（周一至周五）{time}"),
            ScheduleSpec::Daily { time } => format!("每天 {time}"),
            ScheduleSpec::Weekly { weekday, time } => {
                let day = ["一", "二", "三", "四", "五", "六", "日"][*weekday as usize];
                format!("每周{day} {time}")
            }
        };
        format!("我已创建「{}」。执行时间为{}（本地时间）。\n\n到时我会执行以下任务：\n\n{}\n\n你可以直接在这里告诉我新的执行时间或任务内容，也可以让我暂停这个任务。", self.title, timing, self.instruction)
    }
}

/// Next instant strictly after `after_ms`, except `once`, which stays at `at_ms`.
pub fn next_run_after(spec: &ScheduleSpec, after_ms: i64) -> Result<i64, String> {
    match spec {
        ScheduleSpec::Once { at_ms } => Ok(*at_ms),
        ScheduleSpec::Interval { every_minutes } => {
            let minutes = (*every_minutes).clamp(1, 7 * 24 * 60) as i64;
            Ok(after_ms.saturating_add(minutes * 60_000))
        }
        ScheduleSpec::Daily { time } => next_clock(after_ms, time, |_| true),
        ScheduleSpec::Weekdays { time } => next_clock(after_ms, time, |day| day < 5),
        ScheduleSpec::Weekly { weekday, time } => {
            next_clock(after_ms, time, |day| day == u32::from(*weekday))
        }
    }
}

pub fn validate_spec(spec: &ScheduleSpec) -> Result<(), String> {
    match spec {
        ScheduleSpec::Once { at_ms } if *at_ms <= 0 => {
            Err("atMs must be a unix millisecond timestamp".into())
        }
        ScheduleSpec::Once { .. } => Ok(()),
        ScheduleSpec::Interval { every_minutes } if !(1..=10080).contains(every_minutes) => {
            Err("everyMinutes must be between 1 and 10080".into())
        }
        ScheduleSpec::Interval { .. } => Ok(()),
        ScheduleSpec::Daily { time } | ScheduleSpec::Weekdays { time } => {
            parse_hhmm(time)?;
            Ok(())
        }
        ScheduleSpec::Weekly { weekday, time } => {
            if *weekday > 6 {
                return Err("weekday must be 0 (Monday) through 6 (Sunday)".into());
            }
            parse_hhmm(time)?;
            Ok(())
        }
    }
}

fn parse_hhmm(time: &str) -> Result<NaiveTime, String> {
    let mut parts = time.trim().split(':');
    let hour: u32 = parts
        .next()
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| "time must be HH:MM".to_string())?;
    let minute: u32 = parts
        .next()
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| "time must be HH:MM".to_string())?;
    if parts.next().is_some() || hour > 23 || minute > 59 {
        return Err("time must be HH:MM".into());
    }
    NaiveTime::from_hms_opt(hour, minute, 0).ok_or_else(|| "time must be HH:MM".to_string())
}

fn next_clock(
    after_ms: i64,
    time: &str,
    includes_day: impl Fn(u32) -> bool,
) -> Result<i64, String> {
    let clock = parse_hhmm(time)?;
    let after = millis_to_local(after_ms);
    let mut day = after.date_naive();
    for _ in 0..8 {
        let candidate = day.and_time(clock);
        if let Some(dt) = candidate.and_local_timezone(Local).earliest() {
            if includes_day(dt.weekday().num_days_from_monday()) && dt > after {
                return Ok(dt.timestamp_millis());
            }
        }
        day = day.checked_add_days(Days::new(1)).unwrap_or(day);
    }
    Err("could not find a future run time".into())
}

pub fn millis_to_local(ms: i64) -> DateTime<Local> {
    DateTime::from_timestamp_millis(ms)
        .map(|utc| utc.with_timezone(&Local))
        .unwrap_or_else(Local::now)
}

pub fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

pub fn truncate_chars(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_steps_forward_from_now() {
        let spec = ScheduleSpec::Interval { every_minutes: 15 };
        assert_eq!(next_run_after(&spec, 1_000).unwrap(), 1_000 + 15 * 60_000);
    }

    #[test]
    fn once_keeps_its_timestamp() {
        let spec = ScheduleSpec::Once { at_ms: 50 };
        assert_eq!(next_run_after(&spec, 1_000).unwrap(), 50);
    }

    #[test]
    fn daily_lands_on_the_requested_clock() {
        let spec = ScheduleSpec::Daily {
            time: "09:30".into(),
        };
        let now = now_ms();
        let next = next_run_after(&spec, now).unwrap();
        assert!(next > now);
        let local = millis_to_local(next);
        assert_eq!(local.hour(), 9);
        assert_eq!(local.minute(), 30);
    }

    #[test]
    fn weekdays_skip_the_weekend_and_keep_the_local_clock() {
        use chrono::TimeZone;
        let stamp = |day, hour, minute| {
            Local
                .with_ymd_and_hms(2026, 11, day, hour, minute, 0)
                .single()
                .unwrap()
                .timestamp_millis()
        };
        let spec = ScheduleSpec::Weekdays {
            time: "08:30".into(),
        };
        for (after, expected) in [
            (stamp(26, 8, 30), stamp(27, 8, 30)),
            (stamp(27, 8, 29), stamp(27, 8, 30)),
            (stamp(27, 8, 30), stamp(30, 8, 30)),
            (stamp(28, 9, 0), stamp(30, 8, 30)),
            (stamp(29, 9, 0), stamp(30, 8, 30)),
        ] {
            assert_eq!(next_run_after(&spec, after).unwrap(), expected);
        }
    }

    #[test]
    fn weekly_rejects_a_bad_weekday() {
        let spec = ScheduleSpec::Weekly {
            weekday: 9,
            time: "08:00".into(),
        };
        assert!(validate_spec(&spec).is_err());
    }
}
