use crate::db::models::{Sprint, Story};
use crate::db::repo;
use sqlx::SqlitePool;
use tracing::{info, warn};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScrumGovernanceVerdict {
    Approved { message: String },
    CapacityExceeded {
        story_id: String,
        story_sp: i64,
        committed_sp: i64,
        capacity_sp: i64,
        excess_sp: i64,
    },
    ScopeLocked { sprint_id: String, reason: String },
}

pub struct ScrumMasterGuard;

impl ScrumMasterGuard {
    /// Validates whether a story can be admitted into an active sprint according to capacity rules
    pub async fn check_admission(
        _pool: &SqlitePool,
        sprint: &Sprint,
        story: &Story,
    ) -> Result<ScrumGovernanceVerdict, sqlx::Error> {
        let capacity = sprint.capacity_sp;
        let committed = sprint.committed_sp;
        let story_points = story.story_points;

        if committed + story_points > capacity {
            let excess = (committed + story_points) - capacity;
            warn!(
                "🛑 [Scrum Master Gate] Intento de admitir historia '{}' ({} SP) excede capacidad de sprint '{}' ({}/{} SP, exceso: {} SP)",
                story.id, story_points, sprint.name, committed, capacity, excess
            );
            return Ok(ScrumGovernanceVerdict::CapacityExceeded {
                story_id: story.id.clone(),
                story_sp: story_points,
                committed_sp: committed,
                capacity_sp: capacity,
                excess_sp: excess,
            });
        }

        Ok(ScrumGovernanceVerdict::Approved {
            message: format!(
                "Scrum Master aprobó admisión de '{}' ({} SP). Capacidad restante: {} SP",
                story.id, story_points, capacity - (committed + story_points)
            ),
        })
    }

    /// Evaluates if an active sprint has all stories completed and should be formally closed
    pub async fn check_sprint_completion(
        pool: &SqlitePool,
        sprint: &Sprint,
    ) -> Result<Option<i64>, sqlx::Error> {
        let stories = repo::list_stories(pool, &sprint.project_id, Some(&sprint.id), None).await?;

        if stories.is_empty() {
            return Ok(None);
        }

        // 1. All stories must be 'done'
        let all_done = stories.iter().all(|s| s.status == "done");
        if !all_done {
            return Ok(None);
        }

        // 2. Strict Invariant: No pending tasks in any story of this sprint
        let pending_tasks = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM tasks t JOIN stories s ON t.story_id = s.id WHERE s.sprint_id = ? AND t.status != 'done'"
        )
        .bind(&sprint.id)
        .fetch_one(pool)
        .await
        .unwrap_or(0);

        if pending_tasks > 0 {
            warn!(
                "🛑 [Scrum Master Gate] Intento de cierre de sprint '{}' bloqueado: existen {} subtareas técnicas pendientes",
                sprint.name, pending_tasks
            );
            return Ok(None);
        }

        let velocity: i64 = stories.iter().map(|s| s.story_points).sum();
        info!(
            "🎉 [Scrum Master] Todas las historias del Sprint '{}' ({}) concluidas. Velocidad final: {} SP. Procediendo a cierre automático",
            sprint.name, sprint.id, velocity
        );

        // Close sprint in DB
        sqlx::query(
            "UPDATE sprints SET status = 'completed', ended_at = COALESCE(ended_at, CURRENT_TIMESTAMP), velocity_sp = ?, committed_sp = ? WHERE id = ?"
        )
        .bind(velocity)
        .bind(velocity)
        .bind(&sprint.id)
        .execute(pool)
        .await?;
        crate::retro::report::snapshot(pool, &sprint.id).await;

        Ok(Some(velocity))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scrum_guard_verdicts() {
        let sprint = Sprint {
            id: "sprint-1".to_string(),
            project_id: "proj-1".to_string(),
            name: "Sprint 1".to_string(),
            status: "active".to_string(),
            goal: None,
            capacity_sp: 20,
            committed_sp: 18,
            velocity_sp: 0,
            estimated_tokens: 0,
            max_tokens_budget: 0,
            estimated_cost_usd: 0.0,
            start_date: None,
            end_date: None,
            created_at: None,
            started_at: None,
            ended_at: None,
            duration_seconds: None,
        };

        let story_ok = Story {
            id: "story-ok".to_string(),
            project_id: "proj-1".to_string(),
            sprint_id: Some("sprint-1".to_string()),
            epic_id: None,
            title: "Task 1".to_string(),
            description: None,
            acceptance_criteria: None,
            status: "backlog".to_string(),
            story_points: 2,
            estimated_tokens: 1000,
            consumed_tokens: 0,
            estimated_cost_usd: 0.0,
            consumed_cost_usd: 0.0,
            assigned_agent_id: None,
            tags: None,
            is_blocked: false,
            block_reason: None,
            created_at: None,
            updated_at: None,
        };

        let story_excess = Story {
            id: "story-excess".to_string(),
            story_points: 5,
            ..story_ok.clone()
        };

        // Within capacity (18 + 2 <= 20)
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let pool = sqlx::sqlite::SqlitePoolOptions::new()
                .connect("sqlite::memory:")
                .await
                .unwrap();
            let verdict = ScrumMasterGuard::check_admission(&pool, &sprint, &story_ok).await.unwrap();
            assert!(matches!(verdict, ScrumGovernanceVerdict::Approved { .. }));

            let verdict_fail = ScrumMasterGuard::check_admission(&pool, &sprint, &story_excess).await.unwrap();
            assert!(matches!(verdict_fail, ScrumGovernanceVerdict::CapacityExceeded { excess_sp: 3, .. }));
        });
    }
}
