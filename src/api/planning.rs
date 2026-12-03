//! Sprint Planning bajo demanda: cola de desgloses que ejecuta el agente Tech Lead.
//!
//! - `POST /api/stories/{id}/plan` y `POST /api/sprints/{id}/plan` (botón de Sprint Planning) y la herramienta MCP
//!   `planning_request` (agente Architect) solo **encolan** en `planning_requests`.
//! - El hub procesa la cola de una en una (`start_planning_worker`), aunque la autonomía esté apagada.
//! - Solo se aceptan historias desbloqueadas, sin tareas y no asignadas a humanos: planificar una historia bloqueada
//!   sería hacerlo sobre código que todavía no existe.
//! - El Tech Lead lee la **rama del sprint** (se crea desde el tronco si aún no existe, como hace el runner), nunca la
//!   rama que la persona tenga abierta en su carpeta.

use crate::api::events::{AppEvent, EventBroadcaster};
use crate::api::handlers::AppState;
use crate::db::models::{Agent, Story};
use crate::db::repo;
use crate::runner::{dispatcher, git_flow, planner};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sqlx::SqlitePool;
use std::sync::Arc;

/// Motivo por el que una historia no se puede planificar ahora, o `Ok` si se puede.
pub async fn can_plan(pool: &SqlitePool, story: &Story) -> Result<(), String> {
    if !matches!(story.status.as_str(), "backlog" | "ready") {
        return Err(format!("está en '{}': solo se planifican historias en backlog o ready", story.status));
    }
    if story.assigned_agent_id.as_deref().map_or(false, |a| a.starts_with("user-")) {
        return Err("está asignada a una persona".into());
    }
    let tasks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE story_id = ?")
        .bind(&story.id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    if tasks > 0 {
        return Err(format!("ya tiene {} tareas", tasks));
    }
    let pending: Vec<String> = sqlx::query_scalar(
        "SELECT p.title FROM task_dependencies d JOIN stories p ON p.id = d.prerequisite_story_id
         WHERE d.dependent_story_id = ? AND p.status NOT IN ('review', 'done')",
    )
    .bind(&story.id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    if !pending.is_empty() {
        return Err(format!(
            "espera a {} (se planificará cuando se desbloquee, sobre el código ya integrado)",
            pending.join(", ")
        ));
    }
    let queued: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM planning_requests WHERE story_id = ? AND status IN ('pending', 'running')",
    )
    .bind(&story.id)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    if queued > 0 {
        return Err("ya está en la cola de planificación".into());
    }
    Ok(())
}

/// Encola el desglose de una historia si se puede planificar.
pub async fn enqueue(pool: &SqlitePool, story_id: &str, requested_by: &str) -> Result<String, String> {
    let story = repo::get_story(pool, story_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("La historia {} no existe", story_id))?;
    can_plan(pool, &story).await.map_err(|why| format!("'{}' no se puede planificar: {}", story.title, why))?;
    let id = format!("plan-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    sqlx::query("INSERT INTO planning_requests (id, project_id, story_id, requested_by) VALUES (?, ?, ?, ?)")
        .bind(&id)
        .bind(&story.project_id)
        .bind(&story.id)
        .bind(requested_by)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(id)
}

async fn tech_lead_for(pool: &SqlitePool, project_id: &str) -> Option<Agent> {
    let agents = repo::list_agents(pool, project_id).await.ok()?;
    agents
        .iter()
        .find(|a| a.role == "tech_lead")
        .or_else(|| agents.iter().find(|a| a.role.to_lowercase().contains("lead")))
        .cloned()
}

async fn log(pool: &SqlitePool, bc: &EventBroadcaster, story: &Story, agent: Option<&str>, event: &str, msg: &str, tokens: i64) {
    let cost = (tokens as f64 / 1_000_000.0) * 3.0;
    let _ = repo::add_daemon_log(pool, Some(&story.id), None, agent, Some("tech_lead"), event, &story.status, msg, tokens, cost).await;
    bc.broadcast(AppEvent {
        event_type: "daemon_activity".to_string(),
        payload: serde_json::json!({ "story_id": story.id, "role": "tech_lead", "event_type": event, "message": msg }),
    });
}

/// Rama que debe leer el planificador: la del sprint de la historia en ese repo (creándola desde el tronco o
/// sus bases si todavía no existe, igual que el runner). Si no hay sprint, el tronco del repo.
async fn planning_ref(pool: &SqlitePool, story: &Story, repo: &dispatcher::RepoRef) -> Result<String, String> {
    let repo_path = std::path::Path::new(&repo.local_path);
    let Some(sprint_id) = story.sprint_id.as_deref() else {
        return Ok(repo.default_branch.clone());
    };
    let existing: Option<String> =
        sqlx::query_scalar("SELECT sprint_branch FROM story_git WHERE story_id = ? AND repo_path = ?")
            .bind(&story.id)
            .bind(&repo.local_path)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?;
    let sprint_branch = match existing {
        Some(b) => b,
        None => {
            let name: String = sqlx::query_scalar("SELECT name FROM sprints WHERE id = ?")
                .bind(sprint_id)
                .fetch_optional(pool)
                .await
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            git_flow::sprint_branch_name(&name, sprint_id)
        }
    };
    let base_refs: Vec<String> = repo
        .sprint_base_refs
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
        .collect();
    git_flow::ensure_sprint_branch_with_base(repo_path, &repo.default_branch, &sprint_branch, &base_refs).await?;
    Ok(sprint_branch)
}

/// Planifica una historia. Devuelve el mensaje de resultado (Ok) o el motivo del fallo (Err).
pub async fn plan_one(pool: &SqlitePool, bc: &EventBroadcaster, story_id: &str) -> Result<String, String> {
    let story = repo::get_story(pool, story_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("La historia ya no existe")?;
    // Puede haber cambiado desde que se encoló (otra planificación, tareas a mano, dependencias nuevas)
    if let Err(why) = can_plan_ignoring_queue(pool, &story).await {
        return Err(format!("No se planificó '{}': {}", story.title, why));
    }
    let tl = tech_lead_for(pool, &story.project_id).await.ok_or("No hay un agente Tech Lead en el proyecto")?;

    let repos = dispatcher::load_repos(pool, &story.project_id).await;
    let repo = if repos.is_empty() {
        None
    } else {
        let idx = dispatcher::pick_repo(
            &story.title,
            story.tags.as_deref().unwrap_or(""),
            story.description.as_deref().unwrap_or(""),
            &repos,
        )
        .map(|(i, _)| i)
        .unwrap_or_else(|| dispatcher::fallback_repo(story.assigned_agent_id.as_deref(), &repos));
        Some(repos[idx].clone())
    };

    let (tmp, read_ref) = match &repo {
        Some(r) => {
            let git_ref = planning_ref(pool, &story, r).await.map_err(|e| format!("No se pudo preparar la rama del sprint en {}: {}", r.name, e))?;
            let dir = planner::temp_worktree(std::path::Path::new(&r.local_path), &git_ref)
                .await
                .ok_or_else(|| format!("No se pudo abrir un worktree de {} en '{}'", r.name, git_ref))?;
            (Some(dir), Some(git_ref))
        }
        None => (None, None),
    };

    log(pool, bc, &story, Some(&tl.id), "planning_started",
        &format!("📋 {} está planificando '{}'{}", tl.name, story.title,
            match (&repo, &read_ref) {
                (Some(r), Some(b)) => format!(" sobre {} (rama {})", r.name, b),
                _ => String::new(),
            }), 0).await;

    let (plan, tokens, why) = planner::run_planner(pool, &tl, &story, tmp.as_deref(), repo.as_ref().map(|r| r.name.as_str())).await;

    if let (Some(r), Some(t)) = (&repo, &tmp) {
        planner::remove_temp_worktree(std::path::Path::new(&r.local_path), t).await;
    }

    let Some(p) = plan else {
        let msg = format!("⚠️ No se planificó '{}': {}. Puedes reintentar o crear las tareas a mano.", story.title, why);
        log(pool, bc, &story, Some(&tl.id), "planning_failed", &msg, tokens).await;
        return Err(msg);
    };
    let n = planner::apply_plan(pool, &story, &p, story.assigned_agent_id.as_deref(), &tl).await?;
    if let Ok(tasks) = repo::list_tasks_for_story(pool, &story.id).await {
        for t in tasks {
            bc.broadcast(AppEvent { event_type: "task_updated".to_string(), payload: serde_json::json!(t) });
        }
    }
    let _ = sqlx::query("UPDATE stories SET consumed_tokens = consumed_tokens + ?, consumed_cost_usd = consumed_cost_usd + ? WHERE id = ?")
        .bind(tokens)
        .bind((tokens as f64 / 1_000_000.0) * 3.0)
        .bind(&story.id)
        .execute(pool)
        .await;
    let msg = format!(
        "✅ {} planificó '{}'{}: {} tareas, {} puntos fuera del desarrollo.",
        tl.name,
        story.title,
        read_ref.map(|b| format!(" (rama {})", b)).unwrap_or_default(),
        n,
        p.non_dev.len()
    );
    log(pool, bc, &story, Some(&tl.id), "tasks_planned", &msg, tokens).await;
    Ok(msg)
}

async fn can_plan_ignoring_queue(pool: &SqlitePool, story: &Story) -> Result<(), String> {
    match can_plan(pool, story).await {
        Err(e) if e.contains("cola de planificación") => Ok(()),
        other => other,
    }
}

/// Procesa la cola de planificación de una en una. Arranca con el hub.
pub fn start_planning_worker(pool: SqlitePool, bc: EventBroadcaster) {
    tokio::spawn(async move {
        // Peticiones que quedaron a medias si el hub se detuvo
        let _ = sqlx::query("UPDATE planning_requests SET status = 'pending', updated_at = CURRENT_TIMESTAMP WHERE status = 'running'")
            .execute(&pool)
            .await;
        loop {
            let next: Option<(String, String)> = sqlx::query_as(
                "SELECT id, story_id FROM planning_requests WHERE status = 'pending' ORDER BY created_at, id LIMIT 1",
            )
            .fetch_optional(&pool)
            .await
            .unwrap_or(None);
            let Some((req_id, story_id)) = next else {
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                continue;
            };
            let _ = sqlx::query("UPDATE planning_requests SET status = 'running', updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(&req_id)
                .execute(&pool)
                .await;
            let (status, msg) = match plan_one(&pool, &bc, &story_id).await {
                Ok(m) => ("done", m),
                Err(e) => ("failed", e),
            };
            if status == "failed" && !msg.starts_with("⚠️") {
                // Fallos previos a ejecutar al agente (validación, rama): que también se vean en la UI
                if let Ok(Some(story)) = repo::get_story(&pool, &story_id).await {
                    log(&pool, &bc, &story, None, "planning_failed", &msg, 0).await;
                }
            }
            let _ = sqlx::query("UPDATE planning_requests SET status = ?, message = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(status)
                .bind(&msg)
                .bind(&req_id)
                .execute(&pool)
                .await;
        }
    });
}

// ---------------------------------------------------------------- handlers

pub async fn plan_story_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    enqueue(&state.db, &story_id, &crate::api::auth::actor_id())
        .await
        .map(|_| (StatusCode::ACCEPTED, Json(serde_json::json!({ "queued": [story_id], "skipped": [] }))))
        .map_err(|e| (StatusCode::CONFLICT, e))
}

/// Encola las historias del sprint que se pueden planificar ahora y explica las demás.
pub async fn plan_sprint_handler(
    State(state): State<Arc<AppState>>,
    Path(sprint_id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    let stories: Vec<Story> = sqlx::query_as::<_, Story>(
        "SELECT * FROM stories WHERE sprint_id = ? AND status IN ('backlog', 'ready')
           AND NOT EXISTS (SELECT 1 FROM tasks t WHERE t.story_id = stories.id)
         ORDER BY title",
    )
    .bind(&sprint_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let (mut queued, mut skipped) = (Vec::new(), Vec::new());
    for s in stories {
        if s.assigned_agent_id.as_deref().map_or(false, |a| a.starts_with("user-")) {
            continue; // historias humanas: no se planifican ni se listan
        }
        match can_plan(&state.db, &s).await {
            Ok(()) => match enqueue(&state.db, &s.id, &crate::api::auth::actor_id()).await {
                Ok(_) => queued.push(s.id),
                Err(e) => skipped.push(serde_json::json!({ "story_id": s.id, "title": s.title, "reason": e })),
            },
            Err(why) => skipped.push(serde_json::json!({ "story_id": s.id, "title": s.title, "reason": why })),
        }
    }
    Ok((StatusCode::ACCEPTED, Json(serde_json::json!({ "queued": queued, "skipped": skipped }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for q in [
            "INSERT INTO projects (id, name, slug) VALUES ('p1', 'P1', 'p1')",
            "INSERT INTO stories (id, project_id, title, status) VALUES ('a', 'p1', 'A', 'ready'), ('b', 'p1', 'B', 'ready'), ('c', 'p1', 'C', 'in_progress'), ('h', 'p1', 'H', 'ready')",
            "INSERT INTO agents (id, project_id, name, role, provider, model_name, status) VALUES ('user-po', 'p1', 'PO', 'product_owner', 'human', 'human', 'active')",
            "UPDATE stories SET assigned_agent_id = 'user-po' WHERE id = 'h'",
            "INSERT INTO task_dependencies (id, project_id, prerequisite_story_id, dependent_story_id, condition_kind) VALUES ('d1', 'p1', 'a', 'b', 'qa_passed')",
        ] {
            sqlx::query(q).execute(&pool).await.unwrap();
        }
        pool
    }

    #[tokio::test]
    async fn only_unblocked_unplanned_agent_stories_are_queued() {
        let pool = pool().await;
        assert!(enqueue(&pool, "a", "user-po").await.is_ok());
        assert!(enqueue(&pool, "a", "user-po").await.unwrap_err().contains("cola"), "no se encola dos veces");
        assert!(enqueue(&pool, "b", "user-po").await.unwrap_err().contains("espera a A"), "bloqueada por dependencia");
        assert!(enqueue(&pool, "c", "user-po").await.unwrap_err().contains("in_progress"));
        assert!(enqueue(&pool, "h", "user-po").await.unwrap_err().contains("persona"));
        assert!(enqueue(&pool, "zz", "user-po").await.unwrap_err().contains("no existe"));

        // Cuando A llega a review, B ya se puede planificar
        sqlx::query("UPDATE stories SET status = 'review' WHERE id = 'a'").execute(&pool).await.unwrap();
        assert!(enqueue(&pool, "b", "agent-architect").await.is_ok());

        // Con tareas ya no se planifica
        sqlx::query("INSERT INTO tasks (id, story_id, title) VALUES ('t', 'c', 'x')").execute(&pool).await.unwrap();
        sqlx::query("UPDATE stories SET status = 'ready' WHERE id = 'c'").execute(&pool).await.unwrap();
        assert!(enqueue(&pool, "c", "user-po").await.unwrap_err().contains("ya tiene 1 tareas"));
    }
}
