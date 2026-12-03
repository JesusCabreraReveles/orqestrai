use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitBreakerConfig {
    pub max_consecutive_turns_without_progress: u32,
    pub max_tokens_per_story: i64,
    pub max_cost_per_story_usd: f64,
    pub max_global_cost_usd: f64,
    pub max_identical_failures: u32,
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            max_consecutive_turns_without_progress: 5,
            max_tokens_per_story: 100_000,
            max_cost_per_story_usd: 15.0,
            max_global_cost_usd: 50.0,
            max_identical_failures: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TripReason {
    MaxConsecutiveTurnsExceeded { story_id: String, turns: u32 },
    TokenBudgetExceeded { story_id: String, tokens: i64, limit: i64 },
    CostBudgetExceeded { story_id: String, cost_usd: String, limit_usd: String },
    GlobalCostExceeded { cost_usd: String, limit_usd: String },
    RepeatedIdenticalFailures { story_id: String, count: u32 },
    RepeatedGlobalFailures { count: u32 },
    ManualEmergencyStop { user_id: String },
}

impl std::fmt::Display for TripReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TripReason::MaxConsecutiveTurnsExceeded { story_id, turns } => {
                write!(f, "Bucle detectado: {} turnos consecutivos sin progreso en historia '{}'", turns, story_id)
            }
            TripReason::TokenBudgetExceeded { story_id, tokens, limit } => {
                write!(f, "Límite FinOps excedido: {} tokens consumidos en historia '{}' (máx: {})", tokens, story_id, limit)
            }
            TripReason::CostBudgetExceeded { story_id, cost_usd, limit_usd } => {
                write!(f, "Presupuesto FinOps excedido: ${} USD en historia '{}' (límite: ${} USD)", cost_usd, story_id, limit_usd)
            }
            TripReason::GlobalCostExceeded { cost_usd, limit_usd } => {
                write!(f, "Presupuesto Global excedido: ${} USD consumidos en la sesión (límite: ${} USD)", cost_usd, limit_usd)
            }
            TripReason::RepeatedIdenticalFailures { story_id, count } => {
                write!(f, "Fallo repetitivo detectado: {} errores idénticos consecutivos en historia '{}'", count, story_id)
            }
            TripReason::RepeatedGlobalFailures { count } => {
                write!(f, "Fallo global consecutivo: {} tareas consecutivas fallidas en el runner", count)
            }
            TripReason::ManualEmergencyStop { user_id } => {
                write!(f, "Parada de emergencia manual activada por {}", user_id)
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StoryTracker {
    pub consecutive_turns_without_progress: u32,
    pub total_tokens: i64,
    pub total_cost_usd: f64,
    pub recent_failure_hashes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CircuitBreaker {
    pub config: CircuitBreakerConfig,
    pub is_tripped: bool,
    pub active_trip_reason: Option<TripReason>,
    pub trackers: HashMap<String, StoryTracker>,
    pub global_cost_usd: f64,
    pub global_tokens: i64,
    pub global_consecutive_failures: u32,
}

impl CircuitBreaker {
    pub fn new(config: CircuitBreakerConfig) -> Self {
        Self {
            config,
            is_tripped: false,
            active_trip_reason: None,
            trackers: HashMap::new(),
            global_cost_usd: 0.0,
            global_tokens: 0,
            global_consecutive_failures: 0,
        }
    }

    pub fn check_permission(&self, story_id: &str) -> Result<(), TripReason> {
        if self.is_tripped {
            return Err(self.active_trip_reason.clone().unwrap_or(TripReason::ManualEmergencyStop {
                user_id: "system".to_string(),
            }));
        }

        if self.global_consecutive_failures >= self.config.max_identical_failures {
            return Err(TripReason::RepeatedGlobalFailures {
                count: self.global_consecutive_failures,
            });
        }

        if self.global_cost_usd >= self.config.max_global_cost_usd {
            return Err(TripReason::GlobalCostExceeded {
                cost_usd: format!("{:.2}", self.global_cost_usd),
                limit_usd: format!("{:.2}", self.config.max_global_cost_usd),
            });
        }

        if let Some(tracker) = self.trackers.get(story_id) {
            if tracker.consecutive_turns_without_progress >= self.config.max_consecutive_turns_without_progress {
                return Err(TripReason::MaxConsecutiveTurnsExceeded {
                    story_id: story_id.to_string(),
                    turns: tracker.consecutive_turns_without_progress,
                });
            }

            if tracker.total_tokens >= self.config.max_tokens_per_story {
                return Err(TripReason::TokenBudgetExceeded {
                    story_id: story_id.to_string(),
                    tokens: tracker.total_tokens,
                    limit: self.config.max_tokens_per_story,
                });
            }

            if tracker.total_cost_usd >= self.config.max_cost_per_story_usd {
                return Err(TripReason::CostBudgetExceeded {
                    story_id: story_id.to_string(),
                    cost_usd: format!("{:.2}", tracker.total_cost_usd),
                    limit_usd: format!("{:.2}", self.config.max_cost_per_story_usd),
                });
            }
        }

        Ok(())
    }

    pub fn record_turn_progress(
        &mut self,
        story_id: &str,
        made_progress: bool,
        tokens_used: i64,
        cost_usd: f64,
        failure_signature: Option<&str>,
    ) -> Result<(), TripReason> {
        self.global_tokens += tokens_used;
        self.global_cost_usd += cost_usd;

        let tracker = self.trackers.entry(story_id.to_string()).or_default();
        tracker.total_tokens += tokens_used;
        tracker.total_cost_usd += cost_usd;

        if made_progress {
            self.global_consecutive_failures = 0;
            tracker.consecutive_turns_without_progress = 0;
            tracker.recent_failure_hashes.clear();
        } else {
            self.global_consecutive_failures += 1;
            tracker.consecutive_turns_without_progress += 1;

            if tracker.consecutive_turns_without_progress >= self.config.max_consecutive_turns_without_progress {
                let reason = TripReason::MaxConsecutiveTurnsExceeded {
                    story_id: story_id.to_string(),
                    turns: tracker.consecutive_turns_without_progress,
                };
                self.trip(reason.clone());
                return Err(reason);
            }

            if self.global_consecutive_failures >= self.config.max_identical_failures {
                let reason = TripReason::RepeatedGlobalFailures {
                    count: self.global_consecutive_failures,
                };
                self.trip(reason.clone());
                return Err(reason);
            }
        }

        if let Some(sig) = failure_signature {
            tracker.recent_failure_hashes.push(sig.to_string());
            if tracker.recent_failure_hashes.len() > 10 {
                tracker.recent_failure_hashes.remove(0);
            }

            let identical_count = tracker
                .recent_failure_hashes
                .iter()
                .filter(|&h| h == sig)
                .count() as u32;

            if identical_count >= self.config.max_identical_failures {
                let reason = TripReason::RepeatedIdenticalFailures {
                    story_id: story_id.to_string(),
                    count: identical_count,
                };
                self.trip(reason.clone());
                return Err(reason);
            }
        }

        self.check_permission(story_id)
    }

    pub fn trip(&mut self, reason: TripReason) {
        self.is_tripped = true;
        self.active_trip_reason = Some(reason);
    }

    pub fn reset(&mut self) {
        self.is_tripped = false;
        self.active_trip_reason = None;
        self.global_consecutive_failures = 0;
        self.trackers.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_circuit_breaker_turns_limit() {
        let config = CircuitBreakerConfig {
            max_consecutive_turns_without_progress: 3,
            ..Default::default()
        };
        let mut cb = CircuitBreaker::new(config);

        // Turn 1: no progress
        assert!(cb.record_turn_progress("story-1", false, 100, 0.01, None).is_ok());
        // Turn 2: no progress
        assert!(cb.record_turn_progress("story-1", false, 100, 0.01, None).is_ok());
        // Turn 3: reaches limit -> trips
        let res = cb.record_turn_progress("story-1", false, 100, 0.01, None);
        assert!(res.is_err());
        assert!(matches!(res.unwrap_err(), TripReason::MaxConsecutiveTurnsExceeded { .. }));
    }

    #[test]
    fn test_circuit_breaker_progress_resets_counter() {
        let config = CircuitBreakerConfig {
            max_consecutive_turns_without_progress: 3,
            ..Default::default()
        };
        let mut cb = CircuitBreaker::new(config);

        assert!(cb.record_turn_progress("story-1", false, 100, 0.01, None).is_ok());
        assert!(cb.record_turn_progress("story-1", false, 100, 0.01, None).is_ok());
        // Turn with progress resets consecutive counter
        assert!(cb.record_turn_progress("story-1", true, 100, 0.01, None).is_ok());
        assert_eq!(cb.trackers.get("story-1").unwrap().consecutive_turns_without_progress, 0);
        // Can continue
        assert!(cb.record_turn_progress("story-1", false, 100, 0.01, None).is_ok());
    }

    #[test]
    fn test_circuit_breaker_cost_limit() {
        let config = CircuitBreakerConfig {
            max_cost_per_story_usd: 5.0,
            ..Default::default()
        };
        let mut cb = CircuitBreaker::new(config);

        assert!(cb.record_turn_progress("story-expensive", true, 1000, 4.0, None).is_ok());
        let res = cb.record_turn_progress("story-expensive", true, 1000, 1.5, None);
        assert!(res.is_err());
        assert!(matches!(res.unwrap_err(), TripReason::CostBudgetExceeded { .. }));
    }
}
