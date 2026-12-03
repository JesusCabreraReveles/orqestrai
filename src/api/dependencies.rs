//! Dependencias entre historias (orden dentro del sprint), con validación.
//!
//! Una dependencia `prerequisite -> dependent` hace que `dependent` no arranque hasta que `prerequisite`
//! llegue a review/done. La usan la API (UI de Sprint Planning) y el MCP (Architect y Tech Lead).

use crate::api::events::AppEvent;
use crate::api::handlers::AppState;
use crate::db::models::TaskDependency;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::sync::Arc;

pub const CONDITION_KINDS: [&str; 4] = ["qa_passed", "task_completed", "contract_approved", "artifact_available"];

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct DependencyView {
    pub id: String,
    pub prerequisite_story_id: String,
    pub prerequisite_title: String,
    pub prerequisite_status: String,
    pub dependent_story_id: String,
    pub dependent_title: String,
    pub condition_kind: String,
}

pub async fn list(pool: &SqlitePool, project_id: &str, story_id: Option<&str>) -> Result<Vec<DependencyView>, sqlx::Error> {
    sqlx::query_as::<_, DependencyView>(
        "SELECT d.id, d.prerequisite_story_id, p.title AS prerequisite_title, p.status AS prerequisite_status,
                d.dependent_story_id, s.title AS dependent_title, d.condition_kind
         FROM task_dependencies d
         JOIN stories p ON p.id = d.prerequisite_story_id
         JOIN stories s ON s.id = d.dependent_story_id
         WHERE d.project_id = ?1 AND (?2 IS NULL OR ?2 IN (d.prerequisite_story_id, d.dependent_story_id))
         ORDER BY s.title, p.title",
    )
    .bind(project_id)
    .bind(story_id)
    .fetch_all(pool)
    .await
}

/// Crea la dependencia si es válida. Devuelve un error legible si no.
pub async fn add(
    pool: &SqlitePool,
    project_id: &str,
    prerequisite: &str,
    dependent: &str,
    condition_kind: Option<&str>,
) -> Result<TaskDependency, String> {
    let kind = condition_kind.unwrap_or("qa_passed");
    if !CONDITION_KINDS.contains(&kind) {
        return Err(format!("condition_kind debe ser uno de {:?}", CONDITION_KINDS));
    }
    if prerequisite == dependent {
        return Err("Una historia no puede depender de sí misma".into());
    }
    for id in [prerequisite, dependent] {
        let pid: Option<String> = sqlx::query_scalar("SELECT project_id FROM stories WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?;
        match pid {
            None => return Err(format!("La historia {} no existe", id)),
            Some(p) if p != project_id => return Err(format!("La historia {} es de otro proyecto ({})", id, p)),
            _ => {}
        }
    }
    let dup: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM task_dependencies WHERE prerequisite_story_id = ? AND dependent_story_id = ?",
    )
    .bind(prerequisite)
    .bind(dependent)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    if dup > 0 {
        return Err("Esa dependencia ya existe".into());
    }
    // Ciclo: si `dependent` ya es (directa o indirectamente) prerrequisito de `prerequisite`
    let cycle: i64 = sqlx::query_scalar(
        "WITH RECURSIVE up(id, depth) AS (
             SELECT prerequisite_story_id, 1 FROM task_dependencies WHERE dependent_story_id = ?1
             UNION
             SELECT d.prerequisite_story_id, up.depth + 1 FROM task_dependencies d JOIN up ON d.dependent_story_id = up.id
             WHERE up.depth < 100
         )
         SELECT COUNT(*) FROM up WHERE id = ?2",
    )
    .bind(prerequisite)
    .bind(dependent)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    if cycle > 0 {
        return Err(format!(
            "Crearía un ciclo: {} ya depende (directa o indirectamente) de {}",
            prerequisite, dependent
        ));
    }
    let id = format!("dep-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    crate::db::repo::add_task_dependency(pool, &id, project_id, prerequisite, dependent, kind, None)
        .await
        .map_err(|e| e.to_string())
}

pub async fn remove(pool: &SqlitePool, project_id: &str, dependency_id: &str) -> Result<bool, String> {
    sqlx::query("DELETE FROM task_dependencies WHERE id = ? AND project_id = ?")
        .bind(dependency_id)
        .bind(project_id)
        .execute(pool)
        .await
        .map(|r| r.rows_affected() > 0)
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- handlers

#[derive(Deserialize)]
pub struct CreateDependencyRequest {
    pub prerequisite_story_id: String,
    pub dependent_story_id: String,
    pub condition_kind: Option<String>,
}

pub async fn list_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<DependencyView>>, (StatusCode, String)> {
    list(&state.db, &project_id, None)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

pub async fn create_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(req): Json<CreateDependencyRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, String)> {
    let dep = add(&state.db, &project_id, &req.prerequisite_story_id, &req.dependent_story_id, req.condition_kind.as_deref())
        .await
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?;
    state.broadcaster.broadcast(AppEvent { event_type: "dependency_added".to_string(), payload: serde_json::json!(dep) });
    Ok((StatusCode::CREATED, Json(serde_json::json!(dep))))
}

pub async fn delete_handler(
    State(state): State<Arc<AppState>>,
    Path((project_id, dependency_id)): Path<(String, String)>,
) -> Result<StatusCode, (StatusCode, String)> {
    match remove(&state.db, &project_id, &dependency_id).await {
        Ok(true) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "dependency_removed".to_string(),
                payload: serde_json::json!({ "id": dependency_id, "project_id": project_id }),
            });
            Ok(StatusCode::NO_CONTENT)
        }
        Ok(false) => Err((StatusCode::NOT_FOUND, "Dependencia no encontrada".into())),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for q in [
            "INSERT INTO projects (id, name, slug) VALUES ('p1', 'P1', 'p1')",
            "INSERT INTO projects (id, name, slug) VALUES ('p2', 'P2', 'p2')",
            "INSERT INTO stories (id, project_id, title) VALUES ('a', 'p1', 'A'), ('b', 'p1', 'B'), ('c', 'p1', 'C'), ('x', 'p2', 'X')",
        ] {
            sqlx::query(q).execute(&pool).await.unwrap();
        }
        pool
    }

    #[tokio::test]
    async fn validates_and_prevents_cycles() {
        let pool = pool().await;
        add(&pool, "p1", "a", "b", None).await.unwrap();
        add(&pool, "p1", "b", "c", None).await.unwrap();
        assert!(add(&pool, "p1", "c", "a", None).await.unwrap_err().contains("ciclo"), "a->b->c->a");
        assert!(add(&pool, "p1", "b", "a", None).await.unwrap_err().contains("ciclo"));
        assert!(add(&pool, "p1", "a", "b", None).await.unwrap_err().contains("ya existe"));
        assert!(add(&pool, "p1", "a", "a", None).await.is_err());
        assert!(add(&pool, "p1", "a", "x", None).await.unwrap_err().contains("otro proyecto"));
        assert!(add(&pool, "p1", "a", "c", Some("magia")).await.is_err());
        assert!(add(&pool, "p1", "a", "c", None).await.is_ok(), "atajo sin ciclo es válido");

        let deps = list(&pool, "p1", Some("b")).await.unwrap();
        assert_eq!(deps.len(), 2);
        let ab = deps.iter().find(|d| d.prerequisite_story_id == "a").unwrap().id.clone();
        assert!(remove(&pool, "p1", &ab).await.unwrap());
        assert!(!remove(&pool, "p2", &ab).await.unwrap());
        assert!(add(&pool, "p1", "b", "a", None).await.is_ok(), "sin a->b ya no hay ciclo");
    }
}
