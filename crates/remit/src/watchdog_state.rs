//! Recovery decisions, independent of HTTP, launchd and the clock.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Starting,
    Healthy,
    Unhealthy,
    Backoff,
    Recovering,
    RecoveryFailed,
    Maintenance,
    Stopped,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    pub phase: Phase,
    pub pid: Option<u32>,
    pub checked_at: u64,
    pub started_at: u64,
    pub healthy_since: Option<u64>,
    pub ready: bool,
    pub failures: u32,
    pub attempts: u32,
    pub next_retry_at: u64,
    pub reason: String,
}

pub struct Sample {
    pub loaded: bool,
    pub maintenance: bool,
    pub pid: Option<u32>,
    pub healthy: bool,
}

/// True means a recovery attempt was reserved; persist the state before issuing its command.
pub fn observe(s: &mut State, sample: Sample, now: u64) -> bool {
    s.checked_at = now;
    if sample.maintenance || !sample.loaded {
        s.phase = if sample.maintenance {
            Phase::Maintenance
        } else {
            Phase::Stopped
        };
        s.pid = sample.pid;
        s.failures = 0;
        s.ready = false;
        s.healthy_since = None;
        return false;
    }
    if s.pid != sample.pid {
        s.pid = sample.pid;
        s.started_at = now;
        s.ready = false;
        s.healthy_since = None;
        s.failures = 0;
    }
    if sample.healthy {
        s.phase = Phase::Healthy;
        s.ready = true;
        s.failures = 0;
        let since = *s.healthy_since.get_or_insert(now);
        if now.saturating_sub(since) >= 120 {
            s.attempts = 0;
            s.next_retry_at = 0;
        }
        return false;
    }
    s.healthy_since = None;
    if !s.ready && now.saturating_sub(s.started_at) < 90 {
        s.phase = Phase::Starting;
        return false;
    }
    s.failures = s.failures.saturating_add(1);
    if now < s.next_retry_at {
        s.phase = Phase::Backoff;
        return false;
    }
    if s.failures < 3 {
        s.phase = Phase::Unhealthy;
        return false;
    }
    s.attempts = s.attempts.saturating_add(1);
    let delay = 30_u64
        .saturating_mul(1_u64.checked_shl(s.attempts.saturating_sub(1)).unwrap_or(u64::MAX))
        .min(300);
    s.next_retry_at = now.saturating_add(delay);
    s.failures = 0;
    s.phase = Phase::Recovering;
    true
}

/// launchctl prints enabled/disabled overrides; an absent label inherits the enabled default.
/// Unknown output fails closed so a changed supervisor format cannot override an intentional stop.
pub fn disabled(text: &str, label: &str) -> Result<bool, String> {
    let text = text.trim();
    if !text.starts_with("disabled services = {") || !text.ends_with('}') {
        return Err("unrecognized launchctl print-disabled output; nothing is restarted".to_owned());
    }
    let key = format!("\"{label}\"");
    for line in text.lines() {
        if let Some((name, state)) = line.trim().split_once("=>")
            && name.trim() == key
        {
            return match state.trim() {
                "disabled" => Ok(true),
                "enabled" => Ok(false),
                _ => Err(format!("unrecognized disabled state for {label}; nothing is restarted")),
            };
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launchd_disabled_overrides_are_read_from_the_actual_macos_output() {
        let text = "disabled services = {\n \"other\" => disabled\n \"remit\" => disabled\n}";
        assert_eq!(disabled(text, "remit"), Ok(true));
        assert_eq!(
            disabled(&text.replace("\"remit\" => disabled", "\"remit\" => enabled"), "remit"),
            Ok(false)
        );
        assert_eq!(disabled(text, "absent"), Ok(false));
        assert!(disabled(&text.replace("=> disabled", "=> unknown"), "remit").is_err());
        assert!(disabled("unknown output", "remit").is_err());
    }
    fn sample(healthy: bool) -> Sample {
        Sample {
            loaded: true,
            maintenance: false,
            pid: Some(42),
            healthy,
        }
    }

    #[test]
    fn a_health_failure_recovers_after_three_checks_and_backs_off_across_reloads() {
        let mut s = State::default();
        assert!(!observe(&mut s, sample(true), 100));
        assert!(!observe(&mut s, sample(false), 110));
        assert!(!observe(&mut s, sample(false), 120));
        assert!(observe(&mut s, sample(false), 130));
        let saved = serde_json::to_vec(&s).unwrap();
        let mut s: State = serde_json::from_slice(&saved).unwrap();
        for now in [140, 150, 159] {
            assert!(!observe(&mut s, sample(false), now));
        }
        assert!(observe(&mut s, sample(false), 160));
        assert_eq!(s.next_retry_at, 220);
        assert!(!observe(&mut s, sample(true), 170));
        assert!(!observe(&mut s, sample(true), 290));
        assert_eq!(s.attempts, 0);
    }

    #[test]
    fn maintenance_and_an_unloaded_job_never_recover_and_a_new_process_gets_startup_grace() {
        let mut s = State {
            ready: true,
            failures: 20,
            ..State::default()
        };
        assert!(!observe(
            &mut s,
            Sample {
                maintenance: true,
                ..sample(false)
            },
            100
        ));
        assert_eq!(s.phase, Phase::Maintenance);
        assert!(!observe(
            &mut s,
            Sample {
                loaded: false,
                pid: None,
                ..sample(false)
            },
            200
        ));
        assert_eq!(s.phase, Phase::Stopped);
        assert!(!observe(&mut s, sample(false), 201));
        assert_eq!(s.phase, Phase::Starting);
        assert!(!observe(&mut s, sample(false), 290));
        assert!(!observe(&mut s, sample(false), 291));
        assert!(!observe(&mut s, sample(false), 301));
        assert!(observe(&mut s, sample(false), 311));
    }
}
