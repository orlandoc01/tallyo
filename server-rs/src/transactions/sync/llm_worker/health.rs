use anyhow::Result;
use chrono::{DateTime, Utc};

const MAX_ERROR_CHARS: usize = 300;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LlmHealth {
    pub last_error: Option<String>,
    pub last_error_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
}

impl LlmHealth {
    pub(super) fn record_failure(&mut self, error: &anyhow::Error) {
        self.last_error = Some(format!("{error:#}").chars().take(MAX_ERROR_CHARS).collect());
        self.last_error_at = Some(Utc::now());
    }

    pub(super) fn record_success(&mut self) {
        self.clear_error();
        self.last_success_at = Some(Utc::now());
    }

    pub(super) fn clear_error(&mut self) {
        self.last_error = None;
        self.last_error_at = None;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LlmHealthSnapshot {
    pub enabled: bool,
    pub health: LlmHealth,
}

#[derive(Debug, PartialEq)]
pub(super) enum Run {
    Idle,
    Probed,
    Categorized,
}

#[derive(Default)]
pub(super) struct HealthState {
    pub(super) health: LlmHealth,
    pub(super) generation: u64,
    pub(super) unverified: bool,
}

impl HealthState {
    pub(super) fn start_generation(&mut self, unverified: bool, reset: impl FnOnce(&mut LlmHealth)) {
        reset(&mut self.health);
        self.generation += 1;
        self.unverified = unverified;
    }

    pub(super) fn record(&mut self, generation: u64, outcome: &Result<Run>) -> bool {
        if self.generation != generation {
            return false;
        }
        match outcome {
            Ok(Run::Idle) => return true,
            Ok(_) => self.health.record_success(),
            Err(error) => self.health.record_failure(error),
        }
        self.unverified = false;
        true
    }
}
