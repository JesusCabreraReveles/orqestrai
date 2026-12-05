pub mod agent_spawner;
pub mod circuit_breaker;
pub mod dispatcher;
pub mod git_flow;
pub mod planner;
pub mod scrum_guard;
pub mod sessions;
pub mod supervisor;
pub mod verify;

pub use agent_spawner::AgentSpawner;
pub use circuit_breaker::{CircuitBreaker, CircuitBreakerConfig, TripReason};
pub use dispatcher::{DispatchResult, RunnerDispatcher};
pub use scrum_guard::{ScrumGovernanceVerdict, ScrumMasterGuard};
pub use supervisor::RunnerSupervisor;

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn test_runner_initialization() {
        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();

        sqlx::query(
            "CREATE TABLE daemon_state (
                id TEXT PRIMARY KEY DEFAULT 'global',
                is_enabled BOOLEAN NOT NULL DEFAULT 0,
                active_runs INTEGER NOT NULL DEFAULT 0,
                max_parallel_agents INTEGER NOT NULL DEFAULT 2,
                circuit_breaker_tripped BOOLEAN NOT NULL DEFAULT 0,
                trip_reason TEXT,
                total_runs_completed INTEGER NOT NULL DEFAULT 0,
                total_tokens_consumed INTEGER NOT NULL DEFAULT 0,
                total_cost_usd REAL NOT NULL DEFAULT 0.0,
                last_heartbeat TIMESTAMP,
                updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                active_agent_name TEXT,
                active_story_title TEXT,
                active_task_title TEXT,
                active_working_dir TEXT,
                active_started_at TIMESTAMP,
                autonomy_scope TEXT DEFAULT 'all',
                target_project_id TEXT
            );
            INSERT INTO daemon_state (id, is_enabled) VALUES ('global', 0);"
        )
        .execute(&pool)
        .await
        .unwrap();

        let supervisor = RunnerSupervisor::new(pool.clone(), None);
        let state = supervisor.toggle_autonomy(true, None, None).await.unwrap();
        assert!(state.is_enabled);

        let state_off = supervisor.toggle_autonomy(false, None, None).await.unwrap();
        assert!(!state_off.is_enabled);
    }
}
