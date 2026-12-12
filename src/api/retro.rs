//! API de la retrospectiva basada en evidencia.
//!
//! - GET  /api/retro/causes                             causas de retrabajo (clave y etiqueta)
//! - GET  /api/projects/{project_id}/retrospectives     sprints con retrospectiva (resumen)
//! - GET  /api/sprints/{sprint_id}/retrospective        informe del sprint
//! - POST /api/stories/{story_id}/rework                el PO registra un rechazo con su causa (Sprint Review)
//! - GET  /api/roles/{role_id}/versions                 historial de las reglas del rol
//! - POST /api/roles/{role_id}/versions/{version}/restore  vuelve a una versión (crea una nueva)

use crate::api::events::AppEvent;
use crate::api::handlers::AppState;
use crate::retro::{self, report, role_versions};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize)]
pub struct CauseInfo {
    pub key: &'static str,
    pub label: &'static str,
}

pub async fn causes_handler() -> Json<Vec<CauseInfo>> {
    Json(retro::CAUSES.iter().map(|(key, label)| CauseInfo { key, label }).collect())
}

pub async fn list_handler(State(state): State<Arc<AppState>>, Path(project_id): Path<String>) -> Json<Vec<report::SprintSummary>> {
    Json(report::list_for_project(&state.db, &project_id).await)
}

pub async fn report_handler(
    State(state): State<Arc<AppState>>,
    Path(sprint_id): Path<String>,
) -> Result<Json<report::RetroReport>, StatusCode> {
    report::get(&state.db, &sprint_id).await.map(Json).ok_or(StatusCode::NOT_FOUND)
}

#[derive(Deserialize)]
pub struct ReworkRequest {
    pub cause: Option<String>,
    pub reason: String,
}

/// Rechazo del PO fuera de la API de revisión (observación en Sprint Review): solo deja la evidencia.
pub async fn record_po_rework_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(body): Json<ReworkRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    if body.reason.trim().chars().count() < 3 {
        return Err((StatusCode::BAD_REQUEST, "Escribe el motivo del rechazo.".into()));
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM stories WHERE id = ?)")
        .bind(&story_id)
        .fetch_one(&state.db)
        .await
        .unwrap_or(false);
    if !exists {
        return Err((StatusCode::NOT_FOUND, format!("No existe la historia {}", story_id)));
    }
    let cause = body.cause.as_deref().map(retro::normalize_cause).unwrap_or_else(|| retro::UNCLASSIFIED.into());
    let actor = crate::api::auth::actor_id();
    retro::record_rework(&state.db, &story_id, "po", &cause, body.reason.trim(), Some(&actor)).await;
    Ok(StatusCode::CREATED)
}

pub async fn role_versions_handler(
    State(state): State<Arc<AppState>>,
    Path(role_id): Path<String>,
) -> Result<Json<Vec<role_versions::RoleVersion>>, (StatusCode, String)> {
    role_versions::list(&state.db, &role_id)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

#[derive(Serialize)]
pub struct RestoreResult {
    pub role: crate::db::models::ProjectRole,
    pub version: i64,
}

pub async fn restore_role_version_handler(
    State(state): State<Arc<AppState>>,
    Path((role_id, version)): Path<(String, i64)>,
) -> Result<Json<RestoreResult>, (StatusCode, String)> {
    let actor = crate::api::auth::actor_id();
    match role_versions::restore(&state.db, &role_id, version, Some(&actor)).await {
        Ok(Some((role, version))) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "project_role_updated".to_string(),
                payload: serde_json::to_value(&role).unwrap_or_default(),
            });
            Ok(Json(RestoreResult { role, version }))
        }
        Ok(None) => Err((StatusCode::NOT_FOUND, format!("El rol '{}' no tiene la versión {}", role_id, version))),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
}
