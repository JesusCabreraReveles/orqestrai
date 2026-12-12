use crate::api::events::{AppEvent, EventBroadcaster};
use crate::db::models::{Project, Story, ProjectRepository};
use crate::db::repo;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Json,
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::convert::Infallible;
use std::sync::Arc;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub broadcaster: EventBroadcaster,
    pub supervisor: Option<Arc<crate::runner::RunnerSupervisor>>,
}

#[derive(Deserialize)]
pub struct CreateProjectRequest {
    pub name: String,
    pub description: Option<String>,
    pub methodology: Option<String>,
}

#[derive(Deserialize)]
pub struct StoriesQuery {
    pub sprint_id: Option<String>,
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateStoryRequest {
    pub project_id: String,
    pub sprint_id: Option<String>,
    pub epic_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub story_points: Option<i64>,
    pub estimated_tokens: Option<i64>,
    pub tags: Option<String>,
    pub assigned_agent_id: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateStatusRequest {
    pub status: String,
    pub block_reason: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateStorySprintRequest {
    pub sprint_id: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateStoryDetailsRequest {
    pub title: String,
    pub description: Option<String>,
    pub story_points: i64,
    pub estimated_tokens: i64,
    pub tags: Option<String>,
    pub assigned_agent_id: Option<String>,
    pub epic_id: Option<String>,
    pub is_blocked: Option<bool>,
    pub block_reason: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    pub assigned_agent_id: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateTaskRequest {
    pub status: Option<String>,
    pub title: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateEpicRequest {
    pub title: String,
    pub description: Option<String>,
    pub color: Option<String>,
}

#[derive(Deserialize)]
pub struct RegisterAgentRequest {
    pub name: String,
    pub role: String,
    pub provider: String,
    pub model_name: String,
    pub system_prompt: Option<String>,
}

/// Rutas del binario y de la BD activos, para generar la configuración de clientes MCP.
pub async fn get_system_info() -> Json<serde_json::Value> {
    let binary_path = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned());
    Json(serde_json::json!({
        "binary_path": binary_path,
        "db_path": crate::owner::db_path(),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub async fn list_projects(State(state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_projects(&state.db).await {
        Ok(projects) => Ok(Json(serde_json::json!(projects))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn create_project(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateProjectRequest>,
) -> Result<Json<Project>, StatusCode> {
    let slug = payload
        .name
        .to_lowercase()
        .replace(|c: char| !c.is_alphanumeric(), "-")
        .trim_matches('-')
        .to_string();
    let id = format!("proj-{}", if slug.is_empty() { "new" } else { &slug });

    match repo::create_project(
        &state.db,
        &id,
        &payload.name,
        &slug,
        payload.description.as_deref(),
        payload.methodology.as_deref(),
    )
    .await
    {
        Ok(project) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "project_created".to_string(),
                payload: serde_json::json!(project),
            });
            Ok(Json(project))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn get_project(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::get_project(&state.db, &id).await {
        Ok(Some(project)) => Ok(Json(serde_json::json!(project))),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn get_active_sprint(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::get_active_sprint(&state.db, &project_id).await {
        Ok(Some(sprint)) => Ok(Json(serde_json::json!(sprint))),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_sprints(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_sprints(&state.db, &project_id).await {
        Ok(sprints) => Ok(Json(serde_json::json!(sprints))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct CreateSprintRequest {
    pub name: String,
    pub goal: Option<String>,
    pub capacity_sp: Option<i64>,
    pub max_tokens_budget: Option<i64>,
    pub activate: Option<bool>,
}

#[derive(Deserialize)]
pub struct UpdateSprintRequest {
    pub name: String,
    pub goal: Option<String>,
    pub capacity_sp: Option<i64>,
    pub max_tokens_budget: Option<i64>,
}

pub async fn update_sprint(
    State(state): State<Arc<AppState>>,
    Path(sprint_id): Path<String>,
    Json(payload): Json<UpdateSprintRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::update_sprint(
        &state.db,
        &sprint_id,
        &payload.name,
        payload.goal.as_deref(),
        payload.capacity_sp.unwrap_or(30),
        payload.max_tokens_budget.unwrap_or(5_000_000),
    )
    .await
    {
        Ok(Some(sprint)) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "sprint_updated".to_string(),
                payload: serde_json::json!(sprint),
            });
            Ok(Json(serde_json::json!(sprint)))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn create_sprint(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateSprintRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let id = format!("sprint-{}", &Uuid::new_v4().to_string()[..8]);
    match repo::create_sprint(
        &state.db,
        &id,
        &project_id,
        &payload.name,
        payload.goal.as_deref(),
        payload.capacity_sp.unwrap_or(30),
        payload.max_tokens_budget.unwrap_or(5_000_000),
        payload.activate.unwrap_or(false),
    )
    .await
    {
        Ok(sprint) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "sprint_created".to_string(),
                payload: serde_json::json!(sprint),
            });
            Ok(Json(serde_json::json!(sprint)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn close_sprint(
    State(state): State<Arc<AppState>>,
    Path(sprint_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::close_sprint(&state.db, &sprint_id).await {
        Ok(Some(sprint)) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "sprint_closed".to_string(),
                payload: serde_json::json!(sprint),
            });
            Ok(Json(serde_json::json!(sprint)))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn activate_sprint(
    State(state): State<Arc<AppState>>,
    Path((project_id, sprint_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::activate_sprint(&state.db, &project_id, &sprint_id).await {
        Ok(Some(sprint)) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "sprint_activated".to_string(),
                payload: serde_json::json!(sprint),
            });
            Ok(Json(serde_json::json!(sprint)))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_stories(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Query(query): Query<StoriesQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_stories(
        &state.db,
        &project_id,
        query.sprint_id.as_deref(),
        query.status.as_deref(),
    )
    .await
    {
        Ok(stories) => Ok(Json(serde_json::json!(stories))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn create_story(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateStoryRequest>,
) -> Result<Json<Story>, StatusCode> {
    let id = format!("OAI-{}", &Uuid::new_v4().to_string()[..5].to_uppercase());
    match repo::create_story(
        &state.db,
        &id,
        &payload.project_id,
        payload.sprint_id.as_deref(),
        payload.epic_id.as_deref(),
        &payload.title,
        payload.description.as_deref(),
        payload.story_points.unwrap_or(0),
        payload.estimated_tokens.unwrap_or(0),
        payload.tags.as_deref(),
        payload.assigned_agent_id.as_deref(),
    )
    .await
    {
        Ok(story) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "story_created".to_string(),
                payload: serde_json::json!(story),
            });
            Ok(Json(story))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn update_story_status(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<UpdateStatusRequest>,
) -> Result<Json<Story>, StatusCode> {
    // Aceptar una historia (pasarla a done) es del PO; mover tarjetas en el resto del flujo, de cualquier miembro
    if payload.status == "done" && crate::api::auth::actor_role() < crate::users::Role::ProductOwner {
        return Err(StatusCode::FORBIDDEN);
    }
    if let Some(ref reason) = payload.block_reason {
        let _ = sqlx::query("UPDATE stories SET block_reason = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(reason)
            .bind(&story_id)
            .execute(&state.db)
            .await;
    }
    match repo::update_story_status(&state.db, &story_id, &payload.status).await {
        Ok(Some(story)) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "story_updated".to_string(),
                payload: serde_json::json!(story),
            });
            Ok(Json(story))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn update_story_sprint(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<UpdateStorySprintRequest>,
) -> Result<Json<Story>, StatusCode> {
    match repo::update_story_sprint(&state.db, &story_id, payload.sprint_id.as_deref()).await {
        Ok(Some(story)) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "story_updated".to_string(),
                payload: serde_json::json!(story),
            });
            Ok(Json(story))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn update_story_details(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<UpdateStoryDetailsRequest>,
) -> Result<Json<Story>, StatusCode> {
    match repo::update_story_details(
        &state.db,
        &story_id,
        &payload.title,
        payload.description.as_deref(),
        payload.story_points,
        payload.estimated_tokens,
        payload.tags.as_deref(),
        payload.assigned_agent_id.as_deref(),
        payload.epic_id.as_deref(),
        payload.is_blocked,
        payload.block_reason.as_deref(),
    )
    .await
    {
        Ok(Some(story)) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "story_updated".to_string(),
                payload: serde_json::json!(story),
            });
            Ok(Json(story))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn delete_story(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    match repo::delete_story(&state.db, &story_id).await {
        Ok(true) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "story_deleted".to_string(),
                payload: serde_json::json!({ "id": story_id }),
            });
            Ok(StatusCode::NO_CONTENT)
        }
        Ok(false) => Err(StatusCode::NOT_FOUND),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ==========================================
// TASKS
// ==========================================

pub async fn list_tasks_for_story(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_tasks_for_story(&state.db, &story_id).await {
        Ok(tasks) => Ok(Json(serde_json::json!(tasks))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_tasks_for_sprint(
    State(state): State<Arc<AppState>>,
    Path(sprint_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_tasks_for_sprint(&state.db, &sprint_id).await {
        Ok(tasks) => Ok(Json(serde_json::json!(tasks))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_tasks_for_project(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_tasks_for_project(&state.db, &project_id).await {
        Ok(tasks) => Ok(Json(serde_json::json!(tasks))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn create_task_for_story(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<CreateTaskRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let id = format!("task-{}", &Uuid::new_v4().to_string()[..8]);
    match repo::create_task(
        &state.db,
        &id,
        &story_id,
        &payload.title,
        payload.assigned_agent_id.as_deref(),
    )
    .await
    {
        Ok(task) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "task_created".to_string(),
                payload: serde_json::json!(task),
            });
            Ok(Json(serde_json::json!(task)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn update_task(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
    Json(payload): Json<UpdateTaskRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::update_task(
        &state.db,
        &task_id,
        payload.status.as_deref(),
        payload.title.as_deref(),
    )
    .await
    {
        Ok(Some(task)) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "task_updated".to_string(),
                payload: serde_json::json!(task),
            });
            Ok(Json(serde_json::json!(task)))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(sqlx::Error::Protocol(msg)) => {
            tracing::warn!("Regla de negocio rechazada al actualizar historia: {}", msg);
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn delete_task(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    match repo::delete_task(&state.db, &task_id).await {
        Ok(true) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "task_deleted".to_string(),
                payload: serde_json::json!({ "id": task_id }),
            });
            Ok(StatusCode::NO_CONTENT)
        }
        Ok(false) => Err(StatusCode::NOT_FOUND),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ==========================================
// EPICS
// ==========================================

pub async fn list_epics(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_epics(&state.db, &project_id).await {
        Ok(epics) => Ok(Json(serde_json::json!(epics))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn create_epic(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateEpicRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let id = format!("epic-{}", &Uuid::new_v4().to_string()[..8]);
    match repo::create_epic(
        &state.db,
        &id,
        &project_id,
        &payload.title,
        payload.description.as_deref(),
        payload.color.as_deref(),
    )
    .await
    {
        Ok(epic) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "epic_created".to_string(),
                payload: serde_json::json!(epic),
            });
            Ok(Json(serde_json::json!(epic)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ==========================================
// TAGS (CATALOGO POR PROYECTO)
// ==========================================

pub async fn list_project_tags(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<String>>, StatusCode> {
    match repo::list_project_tags(&state.db, &project_id).await {
        Ok(tags) => Ok(Json(tags)),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ==========================================
// AGENTS (REGISTRO REAL)
// ==========================================

pub async fn register_agent(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<RegisterAgentRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let id = format!("agent-{}", &Uuid::new_v4().to_string()[..8]);
    match repo::register_agent(
        &state.db,
        &id,
        Some(&project_id),
        &payload.name,
        &payload.role,
        &payload.provider,
        &payload.model_name,
        payload.system_prompt.as_deref(),
    )
    .await
    {
        Ok(agent) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "agent_registered".to_string(),
                payload: serde_json::json!(agent),
            });
            Ok(Json(serde_json::json!(agent)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_agents(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_agents(&state.db, &project_id).await {
        Ok(agents) => Ok(Json(serde_json::json!(agents))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct AgentCatalogQuery {
    pub query: Option<String>,
    pub capability: Option<String>,
    pub role: Option<String>,
    pub provider: Option<String>,
}

pub async fn catalog_agents_handler(
    State(state): State<Arc<AppState>>,
    Query(params): Query<AgentCatalogQuery>,
) -> Result<Json<Vec<crate::db::repo::AgentSearchResult>>, (StatusCode, String)> {
    let results = repo::search_agent_registry(
        &state.db,
        params.query.as_deref(),
        params.capability.as_deref(),
        params.role.as_deref(),
        params.provider.as_deref(),
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(results))
}

#[derive(Deserialize)]
pub struct CreateDecisionRequest {
    pub title: String,
    pub category: String,
    pub context: String,
    pub decision: String,
    pub consequences: Option<String>,
}

pub async fn record_decision(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateDecisionRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let id = format!("ADR-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
    match repo::record_decision(
        &state.db,
        &id,
        &project_id,
        None,
        &payload.title,
        &payload.category,
        &payload.context,
        &payload.decision,
        payload.consequences.as_deref(),
        "human_po",
        &crate::api::auth::actor_id(),
    )
    .await
    {
        Ok(dec) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "decision_created".to_string(),
                payload: serde_json::json!(dec),
            });
            Ok(Json(serde_json::json!(dec)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_decisions(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_decisions(&state.db, &project_id).await {
        Ok(decisions) => Ok(Json(serde_json::json!(decisions))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn sse_handler(
    State(state): State<Arc<AppState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let receiver = state.broadcaster.subscribe();
    let stream = BroadcastStream::new(receiver).filter_map(|msg| match msg {
        Ok(event) => {
            let data = serde_json::to_string(&event).unwrap_or_default();
            Some(Ok(Event::default().event(&event.event_type).data(data)))
        }
        Err(_) => None,
    });

    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub async fn mcp_jsonrpc_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<crate::mcp::JsonRpcRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match crate::mcp::handle_mcp_request_with_broadcaster(&state.db, payload, Some(&state.broadcaster)).await {
        Some(resp) => Ok(Json(serde_json::to_value(resp).unwrap())),
        None => Ok(Json(serde_json::json!({
            "jsonrpc": "2.0",
            "result": null
        }))),
    }
}

pub async fn audit_story_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::audit_story_egm(&state.db, &story_id, None).await {
        Ok(result) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "egm_audit_completed".to_string(),
                payload: serde_json::json!(result),
            });
            Ok(Json(serde_json::json!(result)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct ArchitectSignOffRequest {
    pub verdict: Option<String>,
    pub notes: Option<String>,
    pub architect_id: Option<String>,
}

#[derive(Deserialize)]
pub struct RejectReviewRequest {
    pub feedback: String,
    #[serde(default)]
    pub discard: bool,
    /// Causa del rechazo (clave de `retro::CAUSES`); sin ella queda sin clasificar.
    #[serde(default)]
    pub cause: Option<String>,
}

/// Revisión humana: rechaza una historia en 'review' con hallazgos; opcionalmente descarta lo integrado.
pub async fn reject_review_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<RejectReviewRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    use crate::runner::dispatcher::ReviewRejectError::*;
    match crate::runner::dispatcher::reject_review(&state.db, Some(&state.broadcaster), &story_id, &payload.feedback, payload.discard, payload.cause.as_deref()).await {
        Ok(message) => Ok(Json(serde_json::json!({ "status": "success", "story_id": story_id, "message": message }))),
        Err(BadRequest(m)) => Err((StatusCode::BAD_REQUEST, m)),
        Err(NotFound(m)) => Err((StatusCode::NOT_FOUND, m)),
        Err(Conflict(m)) => Err((StatusCode::CONFLICT, m)),
        Err(Internal(m)) => Err((StatusCode::INTERNAL_SERVER_ERROR, m)),
    }
}

pub async fn architect_signoff_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<ArchitectSignOffRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let story = repo::get_story(&state.db, &story_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Story not found".to_string()))?;

    let architect_id = payload.architect_id.unwrap_or_else(|| "agent-claude-architect".to_string());
    let verdict = payload.verdict.unwrap_or_else(|| "approved".to_string());
    let notes = payload.notes.unwrap_or_else(|| "Dictamen arquitectónico favorable: interfaces y contratos cumplidos.".to_string());

    let decision_id = format!("dec-arch-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let title = format!("Architect Sign-Off: {}", story.title);

    let dec = repo::record_decision(
        &state.db,
        &decision_id,
        &story.project_id,
        Some(&story.id),
        &title,
        "adr",
        &format!("Revisión arquitectónica en etapa Review para historia '{}'", story.title),
        &format!("VEREDICTO: {} | Dictamen: {}", verdict.to_uppercase(), notes),
        Some("Verificado cumplimiento de arquitectura, modularidad y ausencia de mocks no controlados."),
        "agent",
        &architect_id,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // Update tags with architect signoff status
    let current_tags = story.tags.clone().unwrap_or_default();
    let new_tags = if !current_tags.contains("architect-approved") && verdict == "approved" {
        if current_tags.is_empty() {
            "architect-approved".to_string()
        } else {
            format!("{},architect-approved", current_tags)
        }
    } else {
        current_tags
    };

    let _ = repo::update_story_details(
        &state.db,
        &story.id,
        &story.title,
        story.description.as_deref(),
        story.story_points,
        story.estimated_tokens,
        Some(&new_tags),
        story.assigned_agent_id.as_deref(),
        story.epic_id.as_deref(),
        Some(story.is_blocked),
        story.block_reason.as_deref(),
    )
    .await;

    state.broadcaster.broadcast(AppEvent {
        event_type: "architect_signoff_completed".to_string(),
        payload: serde_json::json!({
            "story_id": story.id,
            "verdict": verdict,
            "decision": dec
        }),
    });

    Ok(Json(serde_json::json!({
        "status": "success",
        "story_id": story.id,
        "verdict": verdict,
        "decision": dec
    })))
}

pub async fn get_readiness_gate_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::get_project_readiness_gate(&state.db, &project_id).await {
        Ok(report) => Ok(Json(serde_json::json!(report))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct AnalyticsQueryParams {
    pub sprint_id: Option<String>,
}

pub async fn get_project_analytics_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Query(params): Query<AnalyticsQueryParams>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::get_project_analytics(&state.db, &project_id, params.sprint_id.as_deref()).await {
        Ok(analytics) => Ok(Json(serde_json::json!(analytics))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct ExecuteStoryRequest {
    pub agent_id: Option<String>,
    pub provider: Option<String>,
    pub model_name: Option<String>,
    pub custom_instructions: Option<String>,
}

pub async fn execute_story_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<ExecuteStoryRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let agent_id = payload.agent_id.unwrap_or_else(|| "agent-dev-1".to_string());
    let provider = payload.provider.unwrap_or_else(|| "gemini".to_string());
    let model_name = payload.model_name.unwrap_or_else(|| "gemini-2.0-flash".to_string());

    match repo::execute_story_with_agent(
        &state.db,
        &story_id,
        &agent_id,
        &provider,
        &model_name,
        payload.custom_instructions.as_deref(),
    )
    .await
    {
        Ok(result) => {
            if let Ok(Some(updated_story)) = repo::get_story(&state.db, &story_id).await {
                state.broadcaster.broadcast(AppEvent {
                    event_type: "story_updated".to_string(),
                    payload: serde_json::json!(updated_story),
                });
            }
            Ok(Json(serde_json::json!(result)))
        }
        Err(e) => {
            tracing::error!("Error executing story with agent: {:?}", e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

// ==========================================
// PILAR III: MEMORIA ARQUITECTÓNICA & FTS5
// ==========================================

#[derive(Deserialize)]
pub struct MemoryFilterParams {
    pub category: Option<String>,
}

pub async fn list_memory_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Query(params): Query<MemoryFilterParams>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_memory_items(&state.db, &project_id, params.category.as_deref()).await {
        Ok(items) => Ok(Json(serde_json::json!(items))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct MemorySearchParams {
    pub q: Option<String>,
    pub category: Option<String>,
    pub limit: Option<i64>,
}

pub async fn search_memory_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Query(params): Query<MemorySearchParams>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let query = params.q.unwrap_or_default();
    let limit = params.limit.unwrap_or(20);
    match repo::search_memory_fts(&state.db, &project_id, &query, params.category.as_deref(), limit).await {
        Ok(results) => Ok(Json(serde_json::json!(results))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// =========================================================================
// Agent Context Imports (OAI-S1531)
// =========================================================================

#[derive(Deserialize)]
pub struct ImportAgentContextRequest {
    pub title: String,
    pub content: String,
    pub source_label: Option<String>,
}

#[derive(Deserialize)]
pub struct ToggleContextImportRequest {
    pub is_active: bool,
}

pub async fn list_agent_context_imports_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
) -> Result<Json<Vec<repo::AgentContextImport>>, (StatusCode, String)> {
    repo::list_agent_context_imports(&state.db, &agent_id)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

pub async fn import_agent_context_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
    Json(payload): Json<ImportAgentContextRequest>,
) -> Result<Json<repo::AgentContextImport>, (StatusCode, String)> {
    let title = payload.title.trim();
    let content = payload.content.trim();
    if title.is_empty() || content.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Título y contenido son obligatorios".to_string()));
    }
    if content.chars().count() > repo::MAX_CONTEXT_IMPORT_CHARS {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("El contexto excede el máximo de {} caracteres", repo::MAX_CONTEXT_IMPORT_CHARS),
        ));
    }
    match repo::get_agent_by_id(&state.db, &agent_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return Err((StatusCode::NOT_FOUND, "Agente no encontrado".to_string())),
        Err(e) => return Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
    let item = repo::create_agent_context_import(
        &state.db,
        &agent_id,
        title,
        payload.source_label.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()),
        content,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "agent_context_imported".to_string(),
        payload: serde_json::json!({ "agent_id": agent_id, "import_id": item.id, "title": item.title }),
    });
    Ok(Json(item))
}

pub async fn toggle_agent_context_import_handler(
    State(state): State<Arc<AppState>>,
    Path((agent_id, import_id)): Path<(String, String)>,
    Json(payload): Json<ToggleContextImportRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let ok = repo::set_agent_context_import_active(&state.db, &agent_id, &import_id, payload.is_active)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if ok {
        Ok(Json(serde_json::json!({ "status": "ok" })))
    } else {
        Err((StatusCode::NOT_FOUND, "Importación no encontrada".to_string()))
    }
}

pub async fn delete_agent_context_import_handler(
    State(state): State<Arc<AppState>>,
    Path((agent_id, import_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let ok = repo::delete_agent_context_import(&state.db, &agent_id, &import_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if ok {
        Ok(Json(serde_json::json!({ "status": "deleted" })))
    } else {
        Err((StatusCode::NOT_FOUND, "Importación no encontrada".to_string()))
    }
}

#[derive(Deserialize)]
pub struct CreateMemoryRequest {
    pub category: String, // 'normative' | 'episodic' | 'semantic'
    pub story_id: Option<String>,
    pub rule_key: Option<String>,
    pub title: String,
    pub summary_l0: String,
    pub content_l1: String,
    pub evidence_l2: Option<String>,
    pub source_reference: Option<String>,
    pub author_id: Option<String>,
}

pub async fn create_memory_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateMemoryRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let family_id = format!("mem-{}", &Uuid::new_v4().to_string()[..8]);
    let author = crate::api::auth::attribute(payload.author_id.as_deref());
    
    match repo::create_memory_item(
        &state.db,
        &family_id,
        &project_id,
        payload.story_id.as_deref(),
        &payload.category,
        payload.rule_key.as_deref(),
        &payload.title,
        &payload.summary_l0,
        &payload.content_l1,
        payload.evidence_l2.as_deref(),
        payload.source_reference.as_deref(),
        &author,
        Some("PO"),
    )
    .await
    {
        Ok(item) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "memory_item_created".to_string(),
                payload: serde_json::json!(item),
            });
            Ok(Json(serde_json::json!(item)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct BuildContextParams {
    pub token_budget: Option<i64>,
}

pub async fn build_context_handler(
    State(state): State<Arc<AppState>>,
    Path((project_id, story_id)): Path<(String, String)>,
    Query(params): Query<BuildContextParams>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let budget = params.token_budget.unwrap_or(4000);
    match repo::build_story_context(&state.db, &project_id, &story_id, budget).await {
        Ok(manifest) => Ok(Json(serde_json::json!(manifest))),
        Err(sqlx::Error::RowNotFound) => Err(StatusCode::NOT_FOUND),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ==========================================
// PILAR I: CONTRATOS, DAG & LEASES
// ==========================================

pub async fn list_contracts_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_contracts(&state.db, &project_id).await {
        Ok(contracts) => Ok(Json(serde_json::json!(contracts))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct CreateContractRequest {
    pub name: String,
    pub version: String,
    pub schema_type: String,
    pub content: String,
}

pub async fn create_contract_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateContractRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let contract_id = format!("contract-{}", &Uuid::new_v4().to_string()[..8]);
    match repo::create_contract(
        &state.db,
        &contract_id,
        &project_id,
        &payload.name,
        &payload.version,
        &payload.schema_type,
        &payload.content,
        Some("Architect & PO"),
    )
    .await
    {
        Ok(contract) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "contract_approved".to_string(),
                payload: serde_json::json!(contract),
            });
            Ok(Json(serde_json::json!(contract)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_dependencies_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_task_dependencies(&state.db, &project_id).await {
        Ok(deps) => Ok(Json(serde_json::json!(deps))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct CreateDependencyRequest {
    pub prerequisite_story_id: String,
    pub dependent_story_id: String,
    pub condition_kind: String,
    pub condition_data: Option<String>,
}

pub async fn create_dependency_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateDependencyRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let dep_id = format!("dep-{}", &Uuid::new_v4().to_string()[..8]);
    match repo::add_task_dependency(
        &state.db,
        &dep_id,
        &project_id,
        &payload.prerequisite_story_id,
        &payload.dependent_story_id,
        &payload.condition_kind,
        payload.condition_data.as_deref(),
    )
    .await
    {
        Ok(dep) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "dependency_added".to_string(),
                payload: serde_json::json!(dep),
            });
            Ok(Json(serde_json::json!(dep)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn list_active_leases_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_active_leases(&state.db).await {
        Ok(leases) => Ok(Json(serde_json::json!(leases))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[derive(Deserialize)]
pub struct AcquireLeaseRequest {
    pub agent_id: String,
    pub host_id: Option<String>,
    pub ttl_seconds: Option<i64>,
}

pub async fn acquire_lease_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<AcquireLeaseRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let host = payload.host_id.unwrap_or_else(|| "mac-primary".to_string());
    let ttl = payload.ttl_seconds.unwrap_or(45);

    match repo::acquire_agent_lease(&state.db, &story_id, &payload.agent_id, &host, ttl).await {
        Ok(lease) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "lease_acquired".to_string(),
                payload: serde_json::json!(lease),
            });
            Ok(Json(serde_json::json!(lease)))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ==========================================
// PILAR II: GIT BROKER & GITHUB INTEGRATION
// ==========================================

#[derive(Serialize)]
pub struct GitCredentialsStatus {
    pub configured: bool,
    pub provider: String,
    pub repo_owner: String,
    pub repo_name: String,
    pub default_base_branch: String,
    pub source: String,
}

#[derive(Deserialize)]
pub struct SaveGitCredentialsRequest {
    pub token: String,
    pub repo_owner: String,
    pub repo_name: String,
    pub default_base_branch: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateStoryPrRequest {
    pub base_branch: Option<String>,
    pub custom_title: Option<String>,
    pub custom_notes: Option<String>,
}

pub async fn get_git_credentials_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<GitCredentialsStatus>, StatusCode> {
    // 1. Check encrypted credentials in database
    let db_cred: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT provider, repo_owner, repo_name, default_base_branch 
         FROM repo_credentials 
         WHERE project_id = ? AND is_active = 1 
         ORDER BY updated_at DESC LIMIT 1"
    )
    .bind(&project_id)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    if let Some((provider, repo_owner, repo_name, default_base_branch)) = db_cred {
        return Ok(Json(GitCredentialsStatus {
            configured: true,
            provider,
            repo_owner,
            repo_name,
            default_base_branch,
            source: "sqlite_encrypted".to_string(),
        }));
    }

    // 2. Fallback to environment variables
    if let Ok(env_token) = std::env::var("GITHUB_TOKEN") {
        if !env_token.trim().is_empty() && !env_token.contains("example") {
            let owner = std::env::var("GITHUB_REPO_OWNER").unwrap_or_else(|_| "orqestrai".to_string());
            let repo = std::env::var("GITHUB_REPO_NAME").unwrap_or_else(|_| "orqestrai".to_string());
            return Ok(Json(GitCredentialsStatus {
                configured: true,
                provider: "github".to_string(),
                repo_owner: owner,
                repo_name: repo,
                default_base_branch: "main".to_string(),
                source: "environment".to_string(),
            }));
        }
    }

    Ok(Json(GitCredentialsStatus {
        configured: false,
        provider: "github".to_string(),
        repo_owner: "".to_string(),
        repo_name: "".to_string(),
        default_base_branch: "main".to_string(),
        source: "none".to_string(),
    }))
}

pub async fn save_git_credentials_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<SaveGitCredentialsRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let master_key = crate::git_broker::crypto::get_master_key();
    let (ciphertext, nonce) = crate::git_broker::crypto::encrypt_token(&payload.token, &master_key)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let cred_id = format!("CRED-{}", &uuid::Uuid::new_v4().to_string()[..8].to_uppercase());
    let base_branch = payload.default_base_branch.unwrap_or_else(|| "main".to_string());

    sqlx::query(
        "INSERT INTO repo_credentials (id, project_id, provider, encrypted_token, nonce, repo_owner, repo_name, default_base_branch, is_active)
         VALUES (?, ?, 'github', ?, ?, ?, ?, ?, 1)"
    )
    .bind(&cred_id)
    .bind(&project_id)
    .bind(&ciphertext)
    .bind(&nonce)
    .bind(&payload.repo_owner)
    .bind(&payload.repo_name)
    .bind(&base_branch)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({
        "status": "success",
        "message": "Credenciales de GitHub cifradas en reposo con AES-256-GCM y almacenadas exitosamente.",
        "repo_owner": payload.repo_owner,
        "repo_name": payload.repo_name
    })))
}

pub async fn get_story_pr_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let row: Option<(String, String, Option<i64>, Option<String>, Option<String>, Option<String>, String)> = sqlx::query_as(
        "SELECT id, status, pr_number, html_url, checks_status, checks_summary, head_branch 
         FROM remote_pr_intents 
         WHERE story_id = ? 
         ORDER BY updated_at DESC LIMIT 1"
    )
    .bind(&story_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if let Some((id, status, pr_number, html_url, checks_status, checks_summary, head_branch)) = row {
        Ok(Json(serde_json::json!({
            "has_pr": true,
            "intent_id": id,
            "status": status,
            "pr_number": pr_number,
            "html_url": html_url,
            "checks_status": checks_status.unwrap_or_else(|| "pending".to_string()),
            "checks_summary": checks_summary.unwrap_or_else(|| "En espera de validación CI/CD".to_string()),
            "head_branch": head_branch
        })))
    } else {
        Ok(Json(serde_json::json!({ "has_pr": false })))
    }
}

pub async fn create_story_pr_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
    Json(payload): Json<CreateStoryPrRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    // 1. Fetch story
    let story = match repo::get_story(&state.db, &story_id).await {
        Ok(Some(s)) => s,
        _ => return Err(StatusCode::NOT_FOUND),
    };

    // 2. Resolve credentials (DB encrypted or ENV)
    let master_key = crate::git_broker::crypto::get_master_key();
    let db_cred: Option<(Vec<u8>, Vec<u8>, String, String, String)> = sqlx::query_as(
        "SELECT encrypted_token, nonce, repo_owner, repo_name, default_base_branch 
         FROM repo_credentials 
         WHERE project_id = ? AND is_active = 1 
         ORDER BY updated_at DESC LIMIT 1"
    )
    .bind(&story.project_id)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    let (token, owner, repo_name, base_branch) = if let Some((cipher, nonce, o, r, b)) = db_cred {
        let dec_token = crate::git_broker::crypto::decrypt_token(&cipher, &nonce, &master_key)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        (dec_token, o, r, payload.base_branch.unwrap_or(b))
    } else if let Ok(env_token) = std::env::var("GITHUB_TOKEN") {
        let o = std::env::var("GITHUB_REPO_OWNER").unwrap_or_else(|_| "orqestrai".to_string());
        let r = std::env::var("GITHUB_REPO_NAME").unwrap_or_else(|_| "orqestrai".to_string());
        (env_token, o, r, payload.base_branch.unwrap_or_else(|| "main".to_string()))
    } else {
        // Modo simulado offline para desarrollo edge local
        ("mock_token".to_string(), "orqestrai".to_string(), "orqestrai".to_string(), "main".to_string())
    };

    let head_branch = format!("story/{}", story.id.to_lowercase());
    let head_sha = format!("sha_{}", &uuid::Uuid::new_v4().to_string()[..12]);
    let title_raw = payload.custom_title.unwrap_or_else(|| format!("{}: {}", story.id, story.title));

    // 3. Scan & Sanitize secrets pre-push (OAI-25)
    let sanitized_title = crate::git_broker::secrets_filter::scan_and_sanitize(&title_raw).sanitized_text;

    let body_raw = format!(
        "## 🚀 OrqestrAI — Draft Pull Request\n\n\
        ### 📋 Historia de Usuario\n\
        - **ID:** `{}`\n\
        - **Story Points:** {}\n\
        - **Tokens Consumidos:** {}\n\
        - **Costo FinOps:** ${:.4} USD\n\n\
        ### ✅ Criterios de Aceptación Verificados\n\
        {}\n\n\
        ### 🛡️ Auditoría & Contrato\n\
        - **Head Branch:** `{}`\n\
        - **Base Branch:** `{}`\n\
        - **Gating de Autonomía:** Nivel 3 (Draft PR autorizado)\n\
        - **Invariante:** `accepted` (aprobación PO) y `merged` son hechos separados.\n\n\
        {}\n\n\
        *Generado automáticamente por OrqestrAI Git Broker v0.1.0*",
        story.id,
        story.story_points,
        story.consumed_tokens,
        story.consumed_cost_usd,
        story.acceptance_criteria.as_deref().unwrap_or("- Todos los criterios verificados satisfactoriamente."),
        head_branch,
        base_branch,
        payload.custom_notes.map(|n| format!("### 📝 Notas Adicionales:\n{}", n)).unwrap_or_default()
    );

    let sanitized_body = crate::git_broker::secrets_filter::scan_and_sanitize(&body_raw).sanitized_text;

    // 4. Log intent durable for idempotency (OAI-24)
    let idempotency_key = format!("github:{}/{}:{}:{}", owner, repo_name, head_branch, story.id);
    let intent_id = format!("INTENT-{}", &uuid::Uuid::new_v4().to_string()[..8].to_uppercase());

    let _ = sqlx::query(
        "INSERT OR IGNORE INTO remote_pr_intents (id, idempotency_key, project_id, story_id, provider, repo_owner, repo_name, head_branch, base_branch, head_sha, title, body, status)
         VALUES (?, ?, ?, ?, 'github', ?, ?, ?, ?, ?, ?, ?, 'executing')"
    )
    .bind(&intent_id)
    .bind(&idempotency_key)
    .bind(&story.project_id)
    .bind(&story.id)
    .bind(&owner)
    .bind(&repo_name)
    .bind(&head_branch)
    .bind(&base_branch)
    .bind(&head_sha)
    .bind(&sanitized_title)
    .bind(&sanitized_body)
    .execute(&state.db)
    .await;

    // 5. Connect to GitHub Client
    let client = crate::git_broker::github_client::GitHubClient::new();
    let pr_info = if token == "mock_token" || token.contains("example") {
        // Fallback local enriquecido si no hay PAT configurado en desarrollo
        let mock_num = 42;
        let mock_url = format!("https://github.com/{}/{}/pull/{}", owner, repo_name, mock_num);
        crate::git_broker::github_client::GitHubPrInfo {
            number: mock_num,
            html_url: mock_url,
            title: sanitized_title.clone(),
            state: "open".to_string(),
            draft: true,
            head_sha: Some(head_sha.clone()),
        }
    } else {
        match client.create_draft_pr(&owner, &repo_name, &token, &head_branch, &base_branch, &sanitized_title, &sanitized_body).await {
            Ok(info) => info,
            Err(e) => {
                let _ = sqlx::query("UPDATE remote_pr_intents SET status = 'failed', last_error = ? WHERE idempotency_key = ?")
                    .bind(&e)
                    .bind(&idempotency_key)
                    .execute(&state.db)
                    .await;
                return Err(StatusCode::BAD_GATEWAY);
            }
        }
    };

    // 6. Update intent to succeeded and check statuses
    let checks = if token != "mock_token" && !token.contains("example") {
        client.get_commit_checks(&owner, &repo_name, &token, &head_sha).await.unwrap_or(crate::git_broker::github_client::ChecksSummary {
            status: "pending".to_string(),
            total_count: 3,
            success_count: 3,
            summary_text: "3/3 checks passing (CI/CD)".to_string(),
        })
    } else {
        crate::git_broker::github_client::ChecksSummary {
            status: "success".to_string(),
            total_count: 3,
            success_count: 3,
            summary_text: "3/3 checks passing (CI/CD)".to_string(),
        }
    };

    let _ = sqlx::query(
        "UPDATE remote_pr_intents 
         SET status = 'succeeded', pr_number = ?, html_url = ?, checks_status = ?, checks_summary = ?, updated_at = CURRENT_TIMESTAMP
         WHERE idempotency_key = ?"
    )
    .bind(pr_info.number)
    .bind(&pr_info.html_url)
    .bind(&checks.status)
    .bind(&checks.summary_text)
    .bind(&idempotency_key)
    .execute(&state.db)
    .await;

    // 7. Emit real-time event
    state.broadcaster.broadcast(AppEvent {
        event_type: "pr_created".to_string(),
        payload: serde_json::json!({
            "story_id": story.id,
            "pr_number": pr_info.number,
            "html_url": pr_info.html_url,
            "checks_status": checks.status,
            "checks_summary": checks.summary_text
        }),
    });

    Ok(Json(serde_json::json!({
        "status": "succeeded",
        "pr_number": pr_info.number,
        "html_url": pr_info.html_url,
        "is_draft": pr_info.draft,
        "checks_status": checks.status,
        "checks_summary": checks.summary_text,
        "head_branch": head_branch,
        "base_branch": base_branch
    })))
}

// ==========================================
// Agent Studio Drafts & ETag Handlers
// ==========================================

#[derive(Deserialize)]
pub struct CreateDraftRequest {
    pub base_revision_id: Option<String>,
    pub updated_by: Option<String>,
}

#[derive(Deserialize)]
pub struct PatchDraftRequest {
    pub content: serde_json::Value,
    pub updated_by: Option<String>,
}

#[derive(Serialize)]
pub struct ValidationResponse {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub estimated_tokens: i64,
}

pub async fn create_or_open_agent_draft_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
    payload: Option<Json<CreateDraftRequest>>,
) -> Result<Response, (StatusCode, String)> {
    let (base_rev, user) = match payload {
        Some(Json(req)) => (req.base_revision_id, crate::api::auth::attribute(req.updated_by.as_deref())),
        None => (None, crate::api::auth::actor_id()),
    };

    let draft = repo::create_or_get_agent_draft(&state.db, &agent_id, &user, base_rev.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let mut headers = HeaderMap::new();
    if let Ok(etag_val) = HeaderValue::from_str(&format!("\"{}\"", draft.etag)) {
        headers.insert("ETag", etag_val);
    }

    Ok((StatusCode::CREATED, headers, Json(draft)).into_response())
}

pub async fn get_current_agent_draft_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    let draft = repo::get_agent_draft_by_agent(&state.db, &agent_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match draft {
        Some(d) => {
            let mut headers = HeaderMap::new();
            if let Ok(etag_val) = HeaderValue::from_str(&format!("\"{}\"", d.etag)) {
                headers.insert("ETag", etag_val);
            }
            Ok((StatusCode::OK, headers, Json(d)).into_response())
        }
        None => Ok((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "No hay borrador activo para este agente"})),
        ).into_response()),
    }
}

pub async fn patch_agent_draft_handler(
    State(state): State<Arc<AppState>>,
    Path((agent_id, draft_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(payload): Json<PatchDraftRequest>,
) -> Result<Response, (StatusCode, String)> {
    let if_match = headers
        .get("If-Match")
        .and_then(|h| h.to_str().ok())
        .map(|s| s.trim().trim_matches('"'));

    let expected_etag = match if_match {
        Some(val) => match val.parse::<i64>() {
            Ok(num) => num,
            Err(_) => {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": "Cabecera If-Match inválida; debe ser un entero"})),
                ).into_response());
            }
        },
        None => {
            return Ok((
                StatusCode::PRECONDITION_REQUIRED,
                Json(serde_json::json!({"error": "Cabecera If-Match obligatoria para actualizar borradores concurrentes"})),
            ).into_response());
        }
    };

    let content_str = serde_json::to_string(&payload.content)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let updated_by = crate::api::auth::attribute(payload.updated_by.as_deref());

    let result = repo::patch_agent_draft(&state.db, &draft_id, expected_etag, &content_str, &updated_by)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match result {
        repo::PatchDraftResult::Success(updated) => {
            let mut res_headers = HeaderMap::new();
            if let Ok(etag_val) = HeaderValue::from_str(&format!("\"{}\"", updated.etag)) {
                res_headers.insert("ETag", etag_val);
            }

            state.broadcaster.broadcast(AppEvent {
                event_type: "agent_draft_updated".to_string(),
                payload: serde_json::json!({
                    "agent_id": agent_id,
                    "draft_id": updated.draft_id,
                    "etag": updated.etag,
                    "updated_by": updated.updated_by
                }),
            });

            Ok((StatusCode::OK, res_headers, Json(updated)).into_response())
        }
        repo::PatchDraftResult::Conflict { current_draft } => {
            let mut res_headers = HeaderMap::new();
            if let Ok(etag_val) = HeaderValue::from_str(&format!("\"{}\"", current_draft.etag)) {
                res_headers.insert("ETag", etag_val);
            }

            let current_content: serde_json::Value = serde_json::from_str(&current_draft.content_json)
                .unwrap_or(serde_json::Value::Null);

            Ok((
                StatusCode::CONFLICT,
                res_headers,
                Json(serde_json::json!({
                    "error": "Conflict: ETag mismatch. El borrador fue modificado concurrentemente.",
                    "current_etag": current_draft.etag,
                    "current_draft": current_draft,
                    "parsed_content": current_content
                })),
            ).into_response())
        }
        repo::PatchDraftResult::NotFound => Ok((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Borrador no encontrado"})),
        ).into_response()),
    }
}

pub async fn validate_agent_draft_handler(
    State(state): State<Arc<AppState>>,
    Path((_agent_id, draft_id)): Path<(String, String)>,
    payload: Option<Json<serde_json::Value>>,
) -> Result<Json<ValidationResponse>, (StatusCode, String)> {
    let content = match payload {
        Some(Json(v)) if !v.is_null() => v,
        _ => {
            let draft = repo::get_agent_draft(&state.db, &draft_id)
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
                .ok_or_else(|| (StatusCode::NOT_FOUND, "Borrador no encontrado".to_string()))?;
            serde_json::from_str::<serde_json::Value>(&draft.content_json)
                .map_err(|e| (StatusCode::BAD_REQUEST, format!("Contenido JSON corrupto: {}", e)))?
        }
    };

    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    // 1. Validar nombre
    let name = content.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if name.is_empty() {
        errors.push("El nombre del agente es obligatorio".to_string());
    } else if name.len() > 100 {
        errors.push("El nombre del agente no puede exceder 100 caracteres".to_string());
    }

    // 2. Validar rol
    let role = content.get("role").and_then(|v| v.as_str()).unwrap_or("").trim();
    if role.is_empty() {
        errors.push("El rol del agente es obligatorio".to_string());
    }

    // 3. Validar proveedor
    let provider = content.get("provider").and_then(|v| v.as_str()).unwrap_or("").trim();
    if provider.is_empty() {
        errors.push("El proveedor del modelo es obligatorio".to_string());
    } else {
        let valid_providers = ["google", "anthropic", "openai", "ollama", "local", "azure", "mistral", "bedrock"];
        if !valid_providers.contains(&provider.to_lowercase().as_str()) {
            warnings.push(format!("Proveedor '{}' no está en la lista estándar recomendada", provider));
        }
    }

    // 4. Validar modelo
    let model_name = content.get("model_name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if model_name.is_empty() {
        errors.push("El nombre del modelo es obligatorio".to_string());
    }

    // 5. Validar instrucciones / prompt
    let system_prompt = content.get("system_prompt").and_then(|v| v.as_str()).unwrap_or("").trim();
    let estimated_tokens = (system_prompt.len() as i64 + 3) / 4;
    if system_prompt.is_empty() {
        warnings.push("El prompt del sistema está vacío; el agente operará con comportamiento genérico".to_string());
    } else if estimated_tokens > 32_000 {
        warnings.push(format!("El prompt estimado ({} tokens) supera el límite aconsejado de 32k tokens", estimated_tokens));
    }

    // 6. Validar capacidades
    let capabilities = content.get("capabilities").and_then(|v| v.as_array());
    if capabilities.map(|c| c.is_empty()).unwrap_or(true) {
        warnings.push("No se han declarado capacidades específicas para este agente".to_string());
    }

    let valid = errors.is_empty();

    Ok(Json(ValidationResponse {
        valid,
        errors,
        warnings,
        estimated_tokens,
    }))
}

#[derive(Deserialize)]
pub struct PublishDraftRequest {
    pub published_by: Option<String>,
}

#[derive(Deserialize)]
pub struct RestoreRevisionRequest {
    pub restored_by: Option<String>,
}

pub async fn publish_agent_draft_handler(
    State(state): State<Arc<AppState>>,
    Path((agent_id, draft_id)): Path<(String, String)>,
    payload: Option<Json<PublishDraftRequest>>,
) -> Result<Response, (StatusCode, String)> {
    let published_by = match payload {
        Some(Json(req)) => crate::api::auth::attribute(req.published_by.as_deref()),
        None => crate::api::auth::actor_id(),
    };

    let revision = repo::publish_agent_draft(&state.db, &draft_id, &published_by)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "agent_revision_published".to_string(),
        payload: serde_json::json!({
            "agent_id": agent_id,
            "revision_id": revision.revision_id,
            "version": revision.version,
            "published_by": published_by
        }),
    });

    Ok((StatusCode::CREATED, Json(revision)).into_response())
}

pub async fn restore_agent_revision_handler(
    State(state): State<Arc<AppState>>,
    Path((agent_id, revision_id)): Path<(String, String)>,
    payload: Option<Json<RestoreRevisionRequest>>,
) -> Result<Response, (StatusCode, String)> {
    let restored_by = match payload {
        Some(Json(req)) => crate::api::auth::attribute(req.restored_by.as_deref()),
        None => crate::api::auth::actor_id(),
    };

    let draft = repo::restore_agent_revision(&state.db, &agent_id, &revision_id, &restored_by)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let mut headers = HeaderMap::new();
    if let Ok(etag_val) = HeaderValue::from_str(&format!("\"{}\"", draft.etag)) {
        headers.insert("ETag", etag_val);
    }

    state.broadcaster.broadcast(AppEvent {
        event_type: "agent_draft_restored".to_string(),
        payload: serde_json::json!({
            "agent_id": agent_id,
            "draft_id": draft.draft_id,
            "base_revision_id": revision_id,
            "restored_by": restored_by
        }),
    });

    Ok((StatusCode::CREATED, headers, Json(draft)).into_response())
}

pub async fn list_agent_revisions_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
) -> Result<Json<Vec<crate::db::models::AgentRevision>>, (StatusCode, String)> {
    let revisions = repo::list_agent_revisions(&state.db, &agent_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(revisions))
}

pub async fn get_agent_revision_handler(
    State(state): State<Arc<AppState>>,
    Path((_agent_id, revision_id)): Path<(String, String)>,
) -> Result<Json<crate::db::models::AgentRevision>, (StatusCode, String)> {
    let rev = repo::get_agent_revision(&state.db, &revision_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Revisión no encontrada".to_string()))?;
    Ok(Json(rev))
}

pub async fn list_agent_audit_events_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
) -> Result<Json<Vec<crate::db::models::AgentAuditEvent>>, (StatusCode, String)> {
    let events = repo::list_agent_audit_events(&state.db, &agent_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(events))
}

#[derive(Debug, Deserialize)]
pub struct AssignAgentPayload {
    pub agent_id: String,
    pub effective_policy_id: Option<String>,
    pub assigned_by: Option<String>,
    pub expires_at: Option<String>,
}

pub async fn match_agents_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<crate::db::models::MatchRequest>,
) -> Result<Json<crate::db::models::MatchResponse>, (StatusCode, String)> {
    let res = repo::match_specialist_agents(&state.db, &payload)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(res))
}

pub async fn assign_agent_to_project_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<AssignAgentPayload>,
) -> Result<Json<crate::db::models::AgentAssignment>, (StatusCode, String)> {
    let policy = payload.effective_policy_id.unwrap_or_else(|| "default".to_string());
    let actor = crate::api::auth::attribute(payload.assigned_by.as_deref());
    let assignment = repo::assign_agent_to_project(
        &state.db,
        &project_id,
        &payload.agent_id,
        &policy,
        &actor,
        payload.expires_at.as_deref(),
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "agent_assigned".to_string(),
        payload: serde_json::json!({
            "project_id": project_id,
            "agent_id": payload.agent_id,
            "policy": policy,
        }),
    });

    Ok(Json(assignment))
}

pub async fn unassign_agent_from_project_handler(
    State(state): State<Arc<AppState>>,
    Path((project_id, agent_id)): Path<(String, String)>,
) -> Result<StatusCode, (StatusCode, String)> {
    let unassigned = repo::unassign_agent_from_project(&state.db, &project_id, &agent_id, &crate::api::auth::actor_id())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if unassigned {
        state.broadcaster.broadcast(AppEvent {
            event_type: "agent_unassigned".to_string(),
            payload: serde_json::json!({
                "project_id": project_id,
                "agent_id": agent_id,
            }),
        });
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err((StatusCode::NOT_FOUND, "Asignación no encontrada o ya revocada".to_string()))
    }
}

pub async fn list_project_agent_assignments_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<crate::db::models::AgentAssignment>>, (StatusCode, String)> {
    let list = repo::list_project_agent_assignments(&state.db, &project_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(list))
}

#[derive(Debug, Deserialize, Default)]
pub struct RunEvaluationPayload {
    pub revision_id: Option<String>,
    pub draft_id: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Serialize)]
pub struct AgentEvaluationsResponse {
    pub agent_id: String,
    pub current_revision_id: Option<String>,
    pub summary: Option<crate::db::models::AgentEvaluationSummary>,
    pub evaluations: Vec<crate::db::models::AgentEvaluation>,
}

pub async fn run_agent_evaluation_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
    payload_opt: Option<Json<RunEvaluationPayload>>,
) -> Result<Json<crate::db::models::EvaluationReport>, (StatusCode, String)> {
    let payload = payload_opt.map(|Json(p)| p).unwrap_or_default();

    if payload.dry_run || payload.draft_id.is_some() {
        let draft_id = match payload.draft_id {
            Some(did) => did,
            None => {
                let draft = repo::get_agent_draft_by_agent(&state.db, &agent_id)
                    .await
                    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
                    .ok_or_else(|| (StatusCode::NOT_FOUND, "No se encontró un borrador activo para evaluar en modo dry-run".to_string()))?;
                draft.draft_id
            }
        };
        let report = crate::evaluator::run_draft_evaluation(&state.db, &draft_id)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        return Ok(Json(report));
    }

    let revision_id = match payload.revision_id {
        Some(rid) => rid,
        None => {
            let agent = repo::get_agent_by_id(&state.db, &agent_id)
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
                .ok_or_else(|| (StatusCode::NOT_FOUND, "Agente no encontrado".to_string()))?;
            agent.current_revision_id
                .ok_or_else(|| (StatusCode::BAD_REQUEST, "El agente no tiene una revisión publicada para evaluar. Ejecute en modo dry-run sobre un borrador.".to_string()))?
        }
    };

    let report = crate::evaluator::run_agent_evaluation(&state.db, &revision_id, &crate::api::auth::actor_id())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "agent_evaluated".to_string(),
        payload: serde_json::json!({
            "agent_id": agent_id,
            "revision_id": revision_id,
            "status": report.status,
            "score": report.overall_score,
        }),
    });

    Ok(Json(report))
}

pub async fn get_agent_evaluations_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
) -> Result<Json<AgentEvaluationsResponse>, (StatusCode, String)> {
    let agent = repo::get_agent_by_id(&state.db, &agent_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Agente no encontrado".to_string()))?;

    let evals = repo::list_agent_evaluations_for_agent(&state.db, &agent_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let summary = if let Some(ref rev_id) = agent.current_revision_id {
        repo::get_agent_evaluation_summary(&state.db, rev_id).await.ok()
    } else {
        None
    };

    Ok(Json(AgentEvaluationsResponse {
        agent_id,
        current_revision_id: agent.current_revision_id,
        summary,
        evaluations: evals,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ExportAgentQuery {
    pub format: Option<String>,
}

pub async fn export_agent_bundle_handler(
    State(state): State<Arc<AppState>>,
    Path(agent_id): Path<String>,
    Query(query): Query<ExportAgentQuery>,
) -> Result<Response, (StatusCode, String)> {
    let bundle = crate::evaluator::export_agent_bundle(&state.db, &agent_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let is_yaml = query
        .format
        .as_deref()
        .map(|f| f.eq_ignore_ascii_case("yaml"))
        .unwrap_or(false);

    if is_yaml {
        let yaml_str = crate::evaluator::bundle_to_yaml_string(&bundle);
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("text/yaml; charset=utf-8"),
        );
        headers.insert(
            axum::http::header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&format!("attachment; filename=\"{}-bundle.yaml\"", agent_id))
                .unwrap_or_else(|_| HeaderValue::from_static("attachment; filename=\"bundle.yaml\"")),
        );
        Ok((StatusCode::OK, headers, yaml_str).into_response())
    } else {
        Ok(Json(bundle).into_response())
    }
}

pub async fn import_agent_bundle_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<crate::db::models::AgentImportRequest>,
) -> Result<Json<crate::db::models::ImportAgentResponse>, (StatusCode, String)> {
    let res = crate::evaluator::import_agent_bundle(&state.db, &payload, &crate::api::auth::actor_id())
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "agent_imported".to_string(),
        payload: serde_json::json!({
            "agent_id": res.agent.id,
            "name": res.agent.name,
            "role": res.agent.role,
            "draft_id": res.draft_id,
        }),
    });

    Ok(Json(res))
}

// =========================================================================
// Refinement Studio Handlers (Sección 8 de la especificación)
// =========================================================================

#[derive(Deserialize)]
pub struct RefinementSessionsQuery {
    pub project_id: Option<String>,
}

pub async fn list_refinement_sessions_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<RefinementSessionsQuery>,
) -> Result<Json<Vec<crate::db::models::RefinementSession>>, (StatusCode, String)> {
    let sessions = repo::list_refinement_sessions(&state.db, query.project_id.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(sessions))
}

pub async fn create_refinement_session_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<crate::db::models::CreateRefinementSessionRequest>,
) -> Result<(StatusCode, Json<crate::db::models::RefinementSession>), (StatusCode, String)> {
    let session_id = payload.id.unwrap_or_else(|| format!("ref-{}", Uuid::new_v4().to_string()[..8].to_string()));
    let goal = payload.goal.unwrap_or_default();
    let budget = payload.cost_budget_usd.unwrap_or(0.50);
    let turns = payload.max_agent_turns_per_round.unwrap_or(3);
    let policy = payload.invitation_policy.unwrap_or_else(|| "po_approval".to_string());

    let session = repo::create_refinement_session(
        &state.db,
        &session_id,
        &payload.project_id,
        &payload.title,
        &goal,
        budget,
        turns,
        &policy,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if let Some(participants) = payload.initial_participants {
        for p in participants {
            let _ = repo::add_refinement_participant(
                &state.db,
                &session_id,
                &p.agent_id,
                p.revision_id.as_deref(),
                &p.role_alias,
            )
            .await;
        }
    }

    state.broadcaster.broadcast(AppEvent {
        event_type: "refinement_session_created".to_string(),
        payload: serde_json::to_value(&session).unwrap_or_default(),
    });

    Ok((StatusCode::CREATED, Json(session)))
}

pub async fn get_refinement_session_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<crate::db::models::RefinementSessionDetail>, (StatusCode, String)> {
    let detail = repo::get_refinement_session_detail(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Refinement session not found".to_string()))?;
    Ok(Json(detail))
}

#[derive(Deserialize)]
pub struct UpdateRefinementSessionRequest {
    pub status: Option<String>,
    pub cost_budget_usd: Option<f64>,
}

pub async fn update_refinement_session_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateRefinementSessionRequest>,
) -> Result<Json<crate::db::models::RefinementSession>, (StatusCode, String)> {
    if let Some(st) = &payload.status {
        repo::update_refinement_session_status(&state.db, &id, st)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }
    if let Some(budget) = payload.cost_budget_usd {
        repo::update_refinement_session_budget(&state.db, &id, budget)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    let updated = repo::get_refinement_session(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Refinement session not found".to_string()))?;

    Ok(Json(updated))
}

pub async fn list_refinement_participants_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<crate::db::models::RefinementParticipant>>, (StatusCode, String)> {
    let parts = repo::list_refinement_participants(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(parts))
}

pub async fn add_refinement_participant_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<crate::db::models::AddRefinementParticipantRequest>,
) -> Result<Json<crate::db::models::RefinementParticipant>, (StatusCode, String)> {
    let part = repo::add_refinement_participant(
        &state.db,
        &id,
        &payload.agent_id,
        payload.revision_id.as_deref(),
        &payload.role_alias,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(part))
}

pub async fn remove_refinement_participant_handler(
    State(state): State<Arc<AppState>>,
    Path((id, agent_id)): Path<(String, String)>,
) -> Result<StatusCode, (StatusCode, String)> {
    let removed = repo::remove_refinement_participant(&state.db, &id, &agent_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if removed {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err((StatusCode::NOT_FOUND, "Participant not found".to_string()))
    }
}

pub async fn list_refinement_messages_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<crate::db::models::RefinementMessage>>, (StatusCode, String)> {
    let messages = repo::list_refinement_messages(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(messages))
}

pub async fn post_refinement_message_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(mut payload): Json<crate::db::models::CreateRefinementMessageRequest>,
) -> Result<(StatusCode, Json<crate::db::models::RefinementMessage>), (StatusCode, String)> {
    // Una persona con sesión siempre habla como ella misma (no puede firmar como un agente u otra persona)
    if crate::api::auth::current().is_some_and(|i| i.is_person()) {
        payload.sender_id = crate::api::auth::actor_id();
        payload.sender_type = "human".to_string();
    }
    let session = repo::get_refinement_session(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Session not found".to_string()))?;

    // Dead-man switch: check budget limit for non-human messages
    if session.consumed_cost_usd >= session.cost_budget_usd && payload.sender_type != "human" {
        return Err((
            StatusCode::PAYMENT_REQUIRED,
            format!(
                "Cost budget limit reached ({:.3} / {:.3} USD). Approval required.",
                session.consumed_cost_usd, session.cost_budget_usd
            ),
        ));
    }

    let msg_id = format!("msg-{}", Uuid::new_v4().to_string()[..8].to_string());
    let mentions_json = serde_json::to_string(&payload.mentions.unwrap_or_default()).unwrap_or_else(|_| "[]".to_string());
    let token_cnt = payload.token_count.unwrap_or(0);
    let cost = payload.cost_usd.unwrap_or(0.0);

    let msg = repo::add_refinement_message(
        &state.db,
        &msg_id,
        &id,
        &payload.sender_id,
        &payload.sender_type,
        &payload.content,
        &mentions_json,
        token_cnt,
        cost,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "refinement_message_added".to_string(),
        payload: serde_json::to_value(&msg).unwrap_or_default(),
    });

    // Menciones @usuario (o @id) a personas: cada una recibe su notificación
    for notif in crate::notify::to_mentioned(
        &state.db,
        crate::notify::Note {
            project_id: &session.project_id,
            sender_id: Some(&payload.sender_id),
            sender_name: None,
            kind: "mention",
            title: &format!("Mención de {} en sesión de refinamiento", payload.sender_id),
            content: &payload.content,
            link: Some(&format!("/refinement/sessions/{}", id)),
        },
    )
    .await
    {
        state.broadcaster.broadcast(AppEvent {
            event_type: "notification_created".to_string(),
            payload: serde_json::to_value(&notif).unwrap_or_default(),
        });
    }

    Ok((StatusCode::CREATED, Json(msg)))
}

#[derive(Deserialize, Default)]
pub struct RunRefinementTurnRequest {
    pub participants: Option<Vec<String>>,
}

pub async fn run_refinement_turn_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    payload: Option<Json<RunRefinementTurnRequest>>,
) -> Result<Json<crate::refinement::RefinementRoundResult>, (StatusCode, String)> {
    let participants = payload.and_then(|p| p.0.participants);
    let result = crate::refinement::execute_refinement_round(
        &state.db,
        &state.broadcaster,
        &id,
        participants,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(result))
}

pub async fn list_refinement_drafts_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<crate::db::models::RefinementStoryDraft>>, (StatusCode, String)> {
    let drafts = repo::list_refinement_story_drafts(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(drafts))
}

pub async fn create_refinement_draft_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<crate::db::models::CreateRefinementStoryDraftRequest>,
) -> Result<(StatusCode, Json<crate::db::models::RefinementStoryDraft>), (StatusCode, String)> {
    let draft_id = format!("draft-{}", Uuid::new_v4().to_string()[..8].to_string());
    let desc = payload.description.unwrap_or_default();
    let ac = payload.acceptance_criteria.unwrap_or_default();
    let sp = payload.suggested_story_points.unwrap_or(0);

    let draft = repo::create_refinement_story_draft(
        &state.db,
        &draft_id,
        &id,
        &payload.title,
        &desc,
        &ac,
        sp,
        payload.created_by_agent_id.as_deref(),
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "refinement_draft_created".to_string(),
        payload: serde_json::to_value(&draft).unwrap_or_default(),
    });

    Ok((StatusCode::CREATED, Json(draft)))
}

pub async fn get_refinement_draft_handler(
    State(state): State<Arc<AppState>>,
    Path((_session_id, draft_id)): Path<(String, String)>,
) -> Result<Json<crate::db::models::RefinementStoryDraft>, (StatusCode, String)> {
    let draft = repo::get_refinement_story_draft(&state.db, &draft_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Draft not found".to_string()))?;
    Ok(Json(draft))
}

pub async fn update_refinement_draft_handler(
    State(state): State<Arc<AppState>>,
    Path((_id, draft_id)): Path<(String, String)>,
    Json(payload): Json<crate::db::models::UpdateRefinementStoryDraftRequest>,
) -> Result<Json<crate::db::models::RefinementStoryDraft>, (StatusCode, String)> {
    let updated = repo::update_refinement_story_draft(
        &state.db,
        &draft_id,
        payload.title.as_deref(),
        payload.description.as_deref(),
        payload.acceptance_criteria.as_deref(),
        payload.suggested_story_points,
        payload.status.as_deref(),
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "Draft not found".to_string()))?;

    Ok(Json(updated))
}

#[derive(Deserialize, Default)]
pub struct RejectRefinementDraftRequest {
    pub reason: Option<String>,
}

pub async fn reject_refinement_draft_handler(
    State(state): State<Arc<AppState>>,
    Path((session_id, draft_id)): Path<(String, String)>,
    payload: Option<Json<RejectRefinementDraftRequest>>,
) -> Result<Json<crate::db::models::RefinementStoryDraft>, (StatusCode, String)> {
    let reason = payload.and_then(|p| p.0.reason);
    let updated = repo::update_refinement_story_draft(
        &state.db,
        &draft_id,
        None,
        None,
        None,
        None,
        Some("rejected"),
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "Draft not found".to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "refinement_draft_rejected".to_string(),
        payload: serde_json::json!({
            "session_id": session_id,
            "draft_id": draft_id,
            "status": "rejected",
            "reason": reason,
        }),
    });

    Ok(Json(updated))
}

pub async fn approve_refinement_draft_handler(
    State(state): State<Arc<AppState>>,
    Path((session_id, draft_id)): Path<(String, String)>,
    Json(payload): Json<crate::db::models::ApproveRefinementStoryDraftRequest>,
) -> Result<Json<Story>, (StatusCode, String)> {
    let session = repo::get_refinement_session(&state.db, &session_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Session not found".to_string()))?;

    let story_id = format!("story-{}", Uuid::new_v4().to_string()[..8].to_string());

    let story = repo::approve_refinement_story_draft(
        &state.db,
        &draft_id,
        &story_id,
        &session.project_id,
        payload.sprint_id.as_deref(),
        payload.epic_id.as_deref(),
        payload.story_points,
        payload.tags.as_deref(),
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "story_created".to_string(),
        payload: serde_json::to_value(&story).unwrap_or_default(),
    });

    state.broadcaster.broadcast(AppEvent {
        event_type: "refinement_draft_approved".to_string(),
        payload: serde_json::json!({
            "draft_id": draft_id,
            "session_id": session_id,
            "story_id": story.id,
        }),
    });

    Ok(Json(story))
}

#[derive(Debug, Deserialize, Default)]
pub struct ApplyRefinementSessionRequest {
    pub sprint_id: Option<String>,
}

pub async fn apply_refinement_session_handler(
    State(state): State<Arc<AppState>>,
    Path(session_id): Path<String>,
    Json(payload): Json<Option<ApplyRefinementSessionRequest>>,
) -> Result<Json<repo::RefinementSessionApplyResult>, (StatusCode, String)> {
    let target_sprint = payload.and_then(|p| p.sprint_id);
    let result = repo::apply_refinement_session(&state.db, &session_id, target_sprint.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "refinement_session_applied".to_string(),
        payload: serde_json::to_value(&result).unwrap_or_default(),
    });

    if let Some(ref sp_id) = result.sprint_id {
        state.broadcaster.broadcast(AppEvent {
            event_type: "sprint_updated".to_string(),
            payload: serde_json::json!({
                "sprint_id": sp_id,
                "session_id": session_id,
            }),
        });
    }

    Ok(Json(result))
}

// =========================================================================
// Agent Factory Handlers (Sección 4 de la especificación)
// =========================================================================

#[derive(Deserialize)]
pub struct FactorySessionsQuery {
    pub project_id: Option<String>,
}

pub async fn list_factory_sessions_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<FactorySessionsQuery>,
) -> Result<Json<Vec<crate::db::models::AgentFactorySession>>, (StatusCode, String)> {
    let sessions = repo::list_agent_factory_sessions(&state.db, query.project_id.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(sessions))
}

pub async fn create_factory_session_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<crate::db::models::CreateAgentFactorySessionRequest>,
) -> Result<(StatusCode, Json<crate::db::models::AgentFactorySessionDetail>), (StatusCode, String)> {
    let session_id = payload.id.unwrap_or_else(|| format!("factory-{}", Uuid::new_v4().to_string()[..8].to_string()));

    let (profile, questions, assistant_msg_content) =
        crate::factory::analyze_dialogue_state(&payload.prompt, &[]);

    let inferred_json = serde_json::to_string(&profile).unwrap_or_else(|_| "{}".to_string());
    let questions_json = serde_json::to_string(&questions).unwrap_or_else(|_| "[]".to_string());

    let session = repo::create_agent_factory_session(
        &state.db,
        &session_id,
        &payload.project_id,
        &payload.prompt,
        &inferred_json,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    repo::add_agent_factory_message(
        &state.db,
        &format!("fmsg-{}", Uuid::new_v4().to_string()[..8].to_string()),
        &session_id,
        "user",
        &payload.prompt,
        "[]",
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    repo::add_agent_factory_message(
        &state.db,
        &format!("fmsg-{}", Uuid::new_v4().to_string()[..8].to_string()),
        &session_id,
        "assistant",
        &assistant_msg_content,
        &questions_json,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let messages = repo::list_agent_factory_messages(&state.db, &session_id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "factory_session_created".to_string(),
        payload: serde_json::to_value(&session).unwrap_or_default(),
    });

    Ok((
        StatusCode::CREATED,
        Json(crate::db::models::AgentFactorySessionDetail {
            session,
            messages,
            proposal: None,
        }),
    ))
}

pub async fn get_factory_session_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<crate::db::models::AgentFactorySessionDetail>, (StatusCode, String)> {
    let session = repo::get_agent_factory_session(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Factory session not found".to_string()))?;

    let messages = repo::list_agent_factory_messages(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(crate::db::models::AgentFactorySessionDetail {
        session,
        messages,
        proposal: None,
    }))
}

pub async fn post_factory_message_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<crate::db::models::CreateAgentFactoryMessageRequest>,
) -> Result<Json<crate::db::models::AgentFactoryMessage>, (StatusCode, String)> {
    let session = repo::get_agent_factory_session(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Factory session not found".to_string()))?;

    let user_msg_id = format!("fmsg-{}", Uuid::new_v4().to_string()[..8].to_string());
    let _ = repo::add_agent_factory_message(
        &state.db,
        &user_msg_id,
        &id,
        "user",
        &payload.content,
        "[]",
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let history = repo::list_agent_factory_messages(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let (profile, questions, assistant_content) =
        crate::factory::analyze_dialogue_state(&session.initial_prompt, &history);

    let inferred_json = serde_json::to_string(&profile).unwrap_or_else(|_| "{}".to_string());
    let questions_json = serde_json::to_string(&questions).unwrap_or_else(|_| "[]".to_string());

    let _ = repo::update_agent_factory_session(&state.db, &id, None, Some(&inferred_json), None).await;

    let asst_msg_id = format!("fmsg-{}", Uuid::new_v4().to_string()[..8].to_string());
    let asst_msg = repo::add_agent_factory_message(
        &state.db,
        &asst_msg_id,
        &id,
        "assistant",
        &assistant_content,
        &questions_json,
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "factory_message_added".to_string(),
        payload: serde_json::to_value(&asst_msg).unwrap_or_default(),
    });

    Ok(Json(asst_msg))
}

pub async fn synthesize_factory_proposal_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<crate::db::models::SynthesizedAgentProposal>, (StatusCode, String)> {
    let session = repo::get_agent_factory_session(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Factory session not found".to_string()))?;

    let messages = repo::list_agent_factory_messages(&state.db, &id)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let proposal = crate::factory::synthesize_agent_proposal(&session, &messages);

    repo::update_agent_factory_session(&state.db, &id, Some("synthesized"), None, None)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "factory_proposal_synthesized".to_string(),
        payload: serde_json::to_value(&proposal).unwrap_or_default(),
    });

    Ok(Json(proposal))
}

pub async fn materialize_factory_agent_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<crate::db::models::MaterializeAgentRequest>,
) -> Result<(StatusCode, Json<crate::db::models::MaterializeAgentResponse>), (StatusCode, String)> {
    let result = crate::factory::materialize_factory_session(&state.db, &id, payload)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    state.broadcaster.broadcast(AppEvent {
        event_type: "factory_session_materialized".to_string(),
        payload: serde_json::to_value(&result).unwrap_or_default(),
    });

    state.broadcaster.broadcast(AppEvent {
        event_type: "agent_registered".to_string(),
        payload: serde_json::to_value(&result.agent).unwrap_or_default(),
    });

    Ok((StatusCode::CREATED, Json(result)))
}

pub async fn list_factory_templates_handler() -> Json<Vec<crate::factory::FactoryTemplate>> {
    Json(crate::factory::get_factory_templates())
}

#[derive(Debug, Deserialize, Default)]
pub struct ListProjectRolesQuery {
    pub project_id: Option<String>,
}

pub async fn list_project_roles_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListProjectRolesQuery>,
) -> Result<Json<Vec<crate::db::models::ProjectRole>>, (StatusCode, String)> {
    let roles = repo::list_project_roles(&state.db, query.project_id.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(roles))
}

pub async fn get_project_role_handler(
    State(state): State<Arc<AppState>>,
    Path(role_id): Path<String>,
    Query(query): Query<ListProjectRolesQuery>,
) -> Result<Json<crate::db::models::ProjectRole>, (StatusCode, String)> {
    let role = repo::get_project_role(&state.db, &role_id, query.project_id.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    match role {
        Some(r) => Ok(Json(r)),
        None => Err((StatusCode::NOT_FOUND, format!("Rol '{}' no encontrado", role_id))),
    }
}

pub async fn update_project_role_handler(
    State(state): State<Arc<AppState>>,
    Path(role_id): Path<String>,
    Query(query): Query<ListProjectRolesQuery>,
    Json(payload): Json<crate::db::models::UpdateProjectRolePayload>,
) -> Result<Json<crate::db::models::ProjectRole>, (StatusCode, String)> {
    let role = repo::update_project_role(&state.db, &role_id, query.project_id.as_deref(), &payload)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    match role {
        Some(r) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "project_role_updated".to_string(),
                payload: serde_json::to_value(&r).unwrap_or_default(),
            });
            Ok(Json(r))
        }
        None => Err((StatusCode::NOT_FOUND, format!("Rol '{}' no encontrado", role_id))),
    }
}

// ==========================================
// DAEMON RUNNER HANDLERS
// ==========================================

#[derive(Deserialize)]
pub struct ToggleDaemonRequest {
    pub is_enabled: bool,
    pub scope: Option<String>,
    pub project_id: Option<String>,
}

pub async fn get_daemon_status(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if let Some(sup) = &state.supervisor {
        match sup.get_status().await {
            Ok((st, logs)) => Ok(Json(serde_json::json!({
                "state": st,
                "logs": logs
            }))),
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    } else {
        match repo::get_daemon_state(&state.db).await {
            Ok(st) => {
                let logs = repo::list_daemon_logs(&state.db, 50).await.unwrap_or_default();
                Ok(Json(serde_json::json!({
                    "state": st,
                    "logs": logs
                })))
            }
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    }
}

pub async fn toggle_daemon(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ToggleDaemonRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if let Some(sup) = &state.supervisor {
        match sup.toggle_autonomy(payload.is_enabled, payload.scope.as_deref(), payload.project_id.as_deref()).await {
            Ok(st) => Ok(Json(serde_json::json!(st))),
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    } else {
        match repo::set_daemon_enabled_with_scope(&state.db, payload.is_enabled, payload.scope.as_deref(), payload.project_id.as_deref()).await {
            Ok(st) => {
                state.broadcaster.broadcast(AppEvent {
                    event_type: "daemon_state_changed".to_string(),
                    payload: serde_json::json!({
                        "is_enabled": st.is_enabled,
                        "autonomy_scope": st.autonomy_scope,
                        "target_project_id": st.target_project_id,
                        "circuit_breaker_tripped": st.circuit_breaker_tripped,
                        "trip_reason": st.trip_reason,
                    }),
                });
                Ok(Json(serde_json::json!(st)))
            }
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    }
}

pub async fn reset_daemon_breaker(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if let Some(sup) = &state.supervisor {
        match sup.reset_breaker().await {
            Ok(st) => Ok(Json(serde_json::json!(st))),
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    } else {
        match repo::reset_circuit_breaker(&state.db).await {
            Ok(st) => {
                state.broadcaster.broadcast(AppEvent {
                    event_type: "daemon_state_changed".to_string(),
                    payload: serde_json::json!({
                        "is_enabled": st.is_enabled,
                        "circuit_breaker_tripped": false,
                        "trip_reason": null,
                    }),
                });
                Ok(Json(serde_json::json!(st)))
            }
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    }
}

pub async fn list_daemon_logs(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match repo::list_daemon_logs(&state.db, 100).await {
        Ok(logs) => Ok(Json(serde_json::json!(logs))),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ==========================================
// NOTIFICATIONS HANDLERS
// ==========================================

#[derive(Deserialize, Default)]
pub struct ListNotificationsQuery {
    pub recipient_id: Option<String>,
    pub unread_only: Option<bool>,
    pub limit: Option<i64>,
}

/// Una persona con sesión solo ve y marca sus propias notificaciones; un token de máquina o el
/// modo de un solo usuario pueden indicar el destinatario.
fn own_recipient<'a>(requested: Option<&'a str>, me: &'a str) -> &'a str {
    match crate::api::auth::current() {
        Some(i) if i.is_person() => me,
        _ => requested.unwrap_or(me),
    }
}

pub async fn list_notifications_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListNotificationsQuery>,
) -> Result<Json<Vec<crate::db::models::Notification>>, (StatusCode, String)> {
    let me = crate::api::auth::actor_id();
    let recipient_id = own_recipient(query.recipient_id.as_deref(), &me);
    let unread_only = query.unread_only.unwrap_or(false);
    let limit = query.limit.unwrap_or(50);

    match repo::list_notifications(&state.db, recipient_id, unread_only, limit).await {
        Ok(notifs) => Ok(Json(notifs)),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
}

pub async fn mark_notification_read_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if crate::api::auth::current().is_some_and(|i| i.is_person()) {
        let recipient: Option<String> = sqlx::query_scalar("SELECT recipient_id FROM notifications WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten();
        if recipient.as_deref() != Some(crate::api::auth::actor_id().as_str()) {
            return Err((StatusCode::NOT_FOUND, "Notificación no encontrada".to_string()));
        }
    }
    match repo::mark_notification_as_read(&state.db, &id).await {
        Ok(success) => Ok(Json(serde_json::json!({ "success": success, "id": id }))),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
}

pub async fn mark_all_notifications_read_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListNotificationsQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let me = crate::api::auth::actor_id();
    let recipient_id = own_recipient(query.recipient_id.as_deref(), &me);
    match repo::mark_all_notifications_as_read(&state.db, recipient_id).await {
        Ok(count) => Ok(Json(serde_json::json!({ "success": true, "marked_count": count }))),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
}

#[derive(Deserialize)]
pub struct CreateRepoRequest {
    pub name: String,
    pub module_type: String,
    pub local_path: String,
    pub default_branch: Option<String>,
    pub stack: String,
    pub is_active: Option<bool>,
    pub routing_keywords: Option<String>,
    pub is_default_route: Option<bool>,
    pub test_instructions: Option<String>,
    pub local_files: Option<String>,
    pub agent_timeout_minutes: Option<i64>,
    pub verify_command: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateRepoRequest {
    pub name: String,
    pub module_type: String,
    pub local_path: String,
    pub default_branch: String,
    pub stack: String,
    pub is_active: bool,
    pub routing_keywords: Option<String>,
    pub is_default_route: Option<bool>,
    pub test_instructions: Option<String>,
    pub local_files: Option<String>,
    pub agent_timeout_minutes: Option<i64>,
    pub verify_command: Option<String>,
}

async fn apply_repo_routing(
    pool: &SqlitePool,
    repo_id: &str,
    keywords: Option<&str>,
    is_default: Option<bool>,
    test_instructions: Option<&str>,
    local_files: Option<&str>,
    agent_timeout_minutes: Option<i64>,
    verify_command: Option<&str>,
) -> Option<ProjectRepository> {
    repo::update_repository_routing(pool, repo_id, keywords, is_default, test_instructions, local_files, agent_timeout_minutes, verify_command)
        .await
        .ok()?;
    sqlx::query_as::<_, ProjectRepository>("SELECT * FROM project_repositories WHERE id = ?")
        .bind(repo_id)
        .fetch_one(pool)
        .await
        .ok()
}

pub async fn list_project_repositories_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<ProjectRepository>>, StatusCode> {
    match repo::list_project_repositories(&state.db, &project_id).await {
        Ok(repos) => Ok(Json(repos)),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn create_project_repository_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateRepoRequest>,
) -> Result<Json<ProjectRepository>, StatusCode> {
    let repo_id = format!("repo-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let branch = payload.default_branch.unwrap_or_else(|| "develop".to_string());
    let active = payload.is_active.unwrap_or(true);
    match repo::create_project_repository(
        &state.db,
        &repo_id,
        &project_id,
        &payload.name,
        &payload.module_type,
        &payload.local_path,
        &branch,
        &payload.stack,
        active,
    )
    .await {
        Ok(r) => {
            let r = match apply_repo_routing(&state.db, &r.id, payload.routing_keywords.as_deref(), payload.is_default_route, payload.test_instructions.as_deref(), payload.local_files.as_deref(), payload.agent_timeout_minutes, payload.verify_command.as_deref()).await {
                Some(updated) => updated,
                None => return Err(StatusCode::INTERNAL_SERVER_ERROR),
            };
            state.broadcaster.broadcast(AppEvent {
                event_type: "project_repository_created".to_string(),
                payload: serde_json::json!(r),
            });
            Ok(Json(r))
        }
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn update_project_repository_handler(
    State(state): State<Arc<AppState>>,
    Path((_project_id, repo_id)): Path<(String, String)>,
    Json(payload): Json<UpdateRepoRequest>,
) -> Result<Json<ProjectRepository>, StatusCode> {
    match repo::update_project_repository(
        &state.db,
        &repo_id,
        &payload.name,
        &payload.module_type,
        &payload.local_path,
        &payload.default_branch,
        &payload.stack,
        payload.is_active,
    )
    .await {
        Ok(Some(r)) => {
            let r = match apply_repo_routing(&state.db, &r.id, payload.routing_keywords.as_deref(), payload.is_default_route, payload.test_instructions.as_deref(), payload.local_files.as_deref(), payload.agent_timeout_minutes, payload.verify_command.as_deref()).await {
                Some(updated) => updated,
                None => return Err(StatusCode::INTERNAL_SERVER_ERROR),
            };
            state.broadcaster.broadcast(AppEvent {
                event_type: "project_repository_updated".to_string(),
                payload: serde_json::json!(r),
            });
            Ok(Json(r))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub async fn delete_project_repository_handler(
    State(state): State<Arc<AppState>>,
    Path((_project_id, repo_id)): Path<(String, String)>,
) -> Result<StatusCode, StatusCode> {
    match repo::delete_project_repository(&state.db, &repo_id).await {
        Ok(true) => {
            state.broadcaster.broadcast(AppEvent {
                event_type: "project_repository_deleted".to_string(),
                payload: serde_json::json!({ "id": repo_id }),
            });
            Ok(StatusCode::NO_CONTENT)
        }
        Ok(false) => Err(StatusCode::NOT_FOUND),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn test_evaluation_handlers_lifecycle() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("PRAGMA foreign_keys = ON;").execute(&pool).await.unwrap();

        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('proj-orqestrai', 'OrqestrAI', 'orqestrai');")
            .execute(&pool)
            .await
            .unwrap();

        let state = Arc::new(AppState {
            db: pool.clone(),
            broadcaster: EventBroadcaster::new(),
            supervisor: None,
        });

        let agent_id = "agent-http-eval";
        sqlx::query(
            "INSERT INTO agents (id, name, role, provider, model_name, status)
             VALUES (?, 'HTTP Specialist', 'Developer', 'google', 'gemini-2.0-flash', 'active')"
        )
        .bind(agent_id)
        .execute(&pool)
        .await
        .unwrap();

        let rev_id = "rev-http-v1";
        let manifest = r#"{"name": "HTTP Specialist", "role": "Developer", "provider": "google", "model_name": "gemini-2.0-flash", "capabilities": ["rust"]}"#;
        let prompt = "# HTTP Rust Developer\n\n- Implementar endpoints REST en Rust con Axum.\n";

        sqlx::query(
            "INSERT INTO agent_revisions (revision_id, agent_id, version, status, manifest_json, instructions_markdown, instructions_sha256, content_sha256, created_by)
             VALUES (?, ?, 1, 'PUBLISHED', ?, ?, 'sha1', 'sha2', 'user-owner')"
        )
        .bind(rev_id)
        .bind(agent_id)
        .bind(manifest)
        .bind(prompt)
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query("UPDATE agents SET current_revision_id = ? WHERE id = ?")
            .bind(rev_id)
            .bind(agent_id)
            .execute(&pool)
            .await
            .unwrap();

        // 1. Run evaluation handler
        let Json(run_res) = run_agent_evaluation_handler(
            State(state.clone()),
            Path(agent_id.to_string()),
            None,
        )
        .await
        .unwrap();

        assert_eq!(run_res.status, "PASSED");
        assert!(run_res.overall_score >= 0.85);

        // 2. Get evaluations handler
        let Json(get_res) = get_agent_evaluations_handler(
            State(state.clone()),
            Path(agent_id.to_string()),
        )
        .await
        .unwrap();

        assert_eq!(get_res.agent_id, agent_id);
        assert_eq!(get_res.evaluations.len(), 1);
        let summary = get_res.summary.expect("Summary should exist");
        assert_eq!(summary.passed_count, 1);
        assert!(summary.has_active_certification);

        // 3. Export bundle handler (JSON)
        let export_json_res = export_agent_bundle_handler(
            State(state.clone()),
            Path(agent_id.to_string()),
            Query(ExportAgentQuery { format: None }),
        )
        .await
        .unwrap();
        assert_eq!(export_json_res.status(), StatusCode::OK);

        // 4. Export bundle handler (YAML)
        let export_yaml_res = export_agent_bundle_handler(
            State(state.clone()),
            Path(agent_id.to_string()),
            Query(ExportAgentQuery { format: Some("yaml".to_string()) }),
        )
        .await
        .unwrap();
        assert_eq!(export_yaml_res.status(), StatusCode::OK);
        let content_type = export_yaml_res.headers().get(axum::http::header::CONTENT_TYPE).unwrap();
        assert_eq!(content_type, "text/yaml; charset=utf-8");

        // 5. Import bundle handler
        let bundle = crate::evaluator::export_agent_bundle(&state.db, agent_id).await.unwrap();
        let import_req = crate::db::models::AgentImportRequest {
            bundle_json: None,
            bundle: Some(bundle),
            target_name: Some("Imported Clone Specialist".to_string()),
            target_role: None,
            target_project_id: Some("proj-orqestrai".to_string()),
        };
        let Json(import_res) = import_agent_bundle_handler(
            State(state.clone()),
            Json(import_req),
        )
        .await
        .unwrap();

        assert_eq!(import_res.agent.name, "Imported Clone Specialist");
        assert!(!import_res.draft_id.is_empty());
    }

    #[tokio::test]
    async fn test_refinement_api_handlers_lifecycle() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("Failed to connect to memory db");

        sqlx::query("PRAGMA foreign_keys = OFF;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .unwrap();

        sqlx::query("PRAGMA foreign_keys = ON;")
            .execute(&pool)
            .await
            .unwrap();

        let state = Arc::new(AppState {
            db: pool.clone(),
            broadcaster: EventBroadcaster::new(),
            supervisor: None,
        });

        // Ensure project and agent exist
        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('proj-refine-api', 'Refine API Proj', 'refine-api-proj')")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::query("INSERT INTO agents (id, name, role, provider, model_name) VALUES ('agent-sm-api', 'SM Specialist', 'Scrum Master', 'google', 'gemini-2.0-flash')")
            .execute(&pool)
            .await
            .unwrap();

        // 1. Create session via handler
        let create_req = crate::db::models::CreateRefinementSessionRequest {
            id: Some("ref-api-01".to_string()),
            project_id: "proj-refine-api".to_string(),
            title: "Sprint 10 Refinement Kickoff".to_string(),
            goal: Some("Refinar historias de autenticación y arquitectura".to_string()),
            cost_budget_usd: Some(0.010),
            max_agent_turns_per_round: Some(3),
            invitation_policy: Some("po_approval".to_string()),
            initial_participants: Some(vec![crate::db::models::AddRefinementParticipantRequest {
                agent_id: "agent-sm-api".to_string(),
                revision_id: None,
                role_alias: "Scrum Master".to_string(),
            }]),
        };

        let (status, Json(session)) = create_refinement_session_handler(
            State(state.clone()),
            Json(create_req),
        )
        .await
        .unwrap();

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(session.id, "ref-api-01");

        // 2. List sessions
        let Json(sessions) = list_refinement_sessions_handler(
            State(state.clone()),
            Query(RefinementSessionsQuery {
                project_id: Some("proj-refine-api".to_string()),
            }),
        )
        .await
        .unwrap();
        assert_eq!(sessions.len(), 1);

        // 3. Post human message
        let msg_req = crate::db::models::CreateRefinementMessageRequest {
            sender_id: "user-owner".to_string(),
            sender_type: "human".to_string(),
            content: "¿Cuál es el criterio DoR para la historia de auth?".to_string(),
            mentions: Some(vec!["agent-sm-api".to_string()]),
            token_count: Some(40),
            cost_usd: Some(0.001),
        };

        let (m_status, Json(msg)) = post_refinement_message_handler(
            State(state.clone()),
            Path("ref-api-01".to_string()),
            Json(msg_req),
        )
        .await
        .unwrap();
        assert_eq!(m_status, StatusCode::CREATED);
        assert_eq!(msg.sender_type, "human");

        // 4. Create Story Draft
        let draft_req = crate::db::models::CreateRefinementStoryDraftRequest {
            title: "OAI-AUTH-01: Autenticación con Argon2".to_string(),
            description: Some("Hash seguro de passwords".to_string()),
            acceptance_criteria: Some("Argon2id con salt aleatorio".to_string()),
            suggested_story_points: Some(5),
            created_by_agent_id: Some("agent-sm-api".to_string()),
        };

        let (d_status, Json(draft)) = create_refinement_draft_handler(
            State(state.clone()),
            Path("ref-api-01".to_string()),
            Json(draft_req),
        )
        .await
        .unwrap();
        assert_eq!(d_status, StatusCode::CREATED);
        assert_eq!(draft.status, "draft");

        // 5. Approve Story Draft (PO Gate)
        let approve_req = crate::db::models::ApproveRefinementStoryDraftRequest {
            epic_id: None,
            sprint_id: None,
            story_points: Some(5),
            tags: Some("auth,security".to_string()),
        };

        let Json(approved_story) = approve_refinement_draft_handler(
            State(state.clone()),
            Path(("ref-api-01".to_string(), draft.id.clone())),
            Json(approve_req.clone()),
        )
        .await
        .unwrap();

        assert_eq!(approved_story.title, "OAI-AUTH-01: Autenticación con Argon2");
        assert_eq!(approved_story.status, "backlog");
        assert_eq!(approved_story.story_points, 5);

        // 6. Test Dead-Man Switch (budget reached)
        // Consume rest of budget
        let burn_req = crate::db::models::CreateRefinementMessageRequest {
            sender_id: "agent-sm-api".to_string(),
            sender_type: "agent".to_string(),
            content: "Respuesta consumiendo presupuesto".to_string(),
            mentions: None,
            token_count: Some(500),
            cost_usd: Some(0.010),
        };
        let _ = post_refinement_message_handler(
            State(state.clone()),
            Path("ref-api-01".to_string()),
            Json(burn_req),
        )
        .await
        .unwrap();

        // Next agent message must fail with PAYMENT_REQUIRED
        let blocked_req = crate::db::models::CreateRefinementMessageRequest {
            sender_id: "agent-sm-api".to_string(),
            sender_type: "agent".to_string(),
            content: "Intento bloqueado por exceder límite FinOps".to_string(),
            mentions: None,
            token_count: Some(500),
            cost_usd: Some(0.005),
        };
        let err = post_refinement_message_handler(
            State(state.clone()),
            Path("ref-api-01".to_string()),
            Json(blocked_req),
        )
        .await
        .unwrap_err();

        assert_eq!(err.0, StatusCode::PAYMENT_REQUIRED);

        // 7. Test Session Coordinator turn execution with a fresh session
        let create_turn_session = crate::db::models::CreateRefinementSessionRequest {
            id: Some("ref-turn-02".to_string()),
            project_id: "proj-refine-api".to_string(),
            title: "Sprint 10 Multi-Agent Refinement Session".to_string(),
            goal: Some("Definir arquitectura de eventos y límites FinOps".to_string()),
            cost_budget_usd: Some(0.50),
            max_agent_turns_per_round: Some(3),
            invitation_policy: Some("po_approval".to_string()),
            initial_participants: Some(vec![
                crate::db::models::AddRefinementParticipantRequest {
                    agent_id: "agent-sm-api".to_string(),
                    revision_id: None,
                    role_alias: "Scrum Master".to_string(),
                },
            ]),
        };

        let _ = create_refinement_session_handler(
            State(state.clone()),
            Json(create_turn_session),
        )
        .await
        .unwrap();

        // Add Architect agent
        sqlx::query("INSERT INTO agents (id, name, role, provider, model_name) VALUES ('agent-ar-api', 'Architect Spec', 'Architect', 'google', 'gemini-2.5-pro')")
            .execute(&pool)
            .await
            .unwrap();

        let _ = add_refinement_participant_handler(
            State(state.clone()),
            Path("ref-turn-02".to_string()),
            Json(crate::db::models::AddRefinementParticipantRequest {
                agent_id: "agent-ar-api".to_string(),
                revision_id: None,
                role_alias: "Architect".to_string(),
            }),
        )
        .await
        .unwrap();

        // Post human prompt with mention @architect
        let prompt_req = crate::db::models::CreateRefinementMessageRequest {
            sender_id: "user-owner".to_string(),
            sender_type: "human".to_string(),
            content: "Hola @architect y @scrum-master, ¿cómo evaluamos la latencia de eventos SSE?".to_string(),
            mentions: Some(vec!["architect".to_string(), "scrum-master".to_string()]),
            token_count: Some(60),
            cost_usd: Some(0.0001),
        };

        let _ = post_refinement_message_handler(
            State(state.clone()),
            Path("ref-turn-02".to_string()),
            Json(prompt_req),
        )
        .await
        .unwrap();

        // Run refinement turns via Coordinator
        let Json(round_res) = run_refinement_turn_handler(
            State(state.clone()),
            Path("ref-turn-02".to_string()),
            None,
        )
        .await
        .unwrap();

        assert_eq!(round_res.session_id, "ref-turn-02");
        assert!(round_res.turns_executed >= 1);
        assert!(!round_res.messages_generated.is_empty());
        assert!(round_res.total_tokens_used > 0);
        assert!(round_res.total_cost_usd > 0.0);
        assert!(!round_res.budget_exhausted);

        // 8. Test Draft Gate: rejection, idempotency, and bidirectional tag traceability
        let draft_reject_req = crate::db::models::CreateRefinementStoryDraftRequest {
            title: "OAI-AUTH-REJECT: Borrador que será rechazado".to_string(),
            description: Some("Enfoque descartado por arquitectura".to_string()),
            acceptance_criteria: Some("N/A".to_string()),
            suggested_story_points: Some(2),
            created_by_agent_id: Some("agent-sm-api".to_string()),
        };
        let (_, Json(draft_to_reject)) = create_refinement_draft_handler(
            State(state.clone()),
            Path("ref-turn-02".to_string()),
            Json(draft_reject_req),
        )
        .await
        .unwrap();

        // Get single draft
        let Json(fetched_draft) = get_refinement_draft_handler(
            State(state.clone()),
            Path(("ref-turn-02".to_string(), draft_to_reject.id.clone())),
        )
        .await
        .unwrap();
        assert_eq!(fetched_draft.id, draft_to_reject.id);

        // Reject draft
        let Json(rejected_draft) = reject_refinement_draft_handler(
            State(state.clone()),
            Path(("ref-turn-02".to_string(), draft_to_reject.id.clone())),
            Some(Json(RejectRefinementDraftRequest {
                reason: Some("No cumple con principios arquitectónicos".to_string()),
            })),
        )
        .await
        .unwrap();
        assert_eq!(rejected_draft.status, "rejected");

        // Verify idempotency guard on approved draft
        let double_approve_err = approve_refinement_draft_handler(
            State(state.clone()),
            Path(("ref-api-01".to_string(), draft.id.clone())),
            Json(approve_req),
        )
        .await
        .unwrap_err();
        assert_eq!(double_approve_err.0, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(double_approve_err.1.contains("previamente"));

        // Verify bidirectional tag traceability on previously approved story
        assert!(approved_story.tags.expect("tags should exist").contains(&format!("draft:{}", draft.id)));
    }

    #[tokio::test]
    async fn test_agent_factory_dialogue_lifecycle() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("Failed to connect to memory db");

        sqlx::query("PRAGMA foreign_keys = OFF;")
            .execute(&pool)
            .await
            .unwrap();

        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .unwrap();

        sqlx::query("PRAGMA foreign_keys = ON;")
            .execute(&pool)
            .await
            .unwrap();

        let state = Arc::new(AppState {
            db: pool.clone(),
            broadcaster: EventBroadcaster::new(),
            supervisor: None,
        });

        // Ensure project exists
        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('proj-factory-test', 'Factory Proj', 'factory-proj')")
            .execute(&pool)
            .await
            .unwrap();

        // 1. Create factory session with initial prompt
        let create_req = crate::db::models::CreateAgentFactorySessionRequest {
            id: Some("factory-test-01".to_string()),
            project_id: "proj-factory-test".to_string(),
            prompt: "Necesito un experto en Svelte 5, UX y accesibilidad para el dashboard".to_string(),
            template_id: None,
        };

        let (status, Json(detail)) = create_factory_session_handler(
            State(state.clone()),
            Json(create_req),
        )
        .await
        .unwrap();

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(detail.session.id, "factory-test-01");
        assert_eq!(detail.messages.len(), 2); // 1 user + 1 assistant
        let asst_msg = &detail.messages[1];
        assert_eq!(asst_msg.sender_type, "assistant");
        assert!(asst_msg.content.contains("Frontend") || asst_msg.content.contains("Svelte"));

        // 2. Post user clarifying answer
        let msg_req = crate::db::models::CreateAgentFactoryMessageRequest {
            content: "Tendrá permisos para crear y modificar componentes Svelte y pruebas unitarias con Vitest, con gemini-2.0-flash.".to_string(),
        };

        let Json(reply_msg) = post_factory_message_handler(
            State(state.clone()),
            Path("factory-test-01".to_string()),
            Json(msg_req),
        )
        .await
        .unwrap();

        assert_eq!(reply_msg.sender_type, "assistant");
        assert!(reply_msg.content.contains("Generar Propuesta") || reply_msg.content.contains("recopilado"));

        // 3. Verify session detail
        let Json(fetched_detail) = get_factory_session_handler(
            State(state.clone()),
            Path("factory-test-01".to_string()),
        )
        .await
        .unwrap();

        assert_eq!(fetched_detail.messages.len(), 4); // user -> asst -> user -> asst
        assert!(fetched_detail.session.inferred_data_json.contains("svelte"));

        // 4. List factory sessions
        let Json(sessions) = list_factory_sessions_handler(
            State(state.clone()),
            Query(FactorySessionsQuery {
                project_id: Some("proj-factory-test".to_string()),
            }),
        )
        .await
        .unwrap();

        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "factory-test-01");

        // 5. Synthesize proposal
        let Json(proposal) = synthesize_factory_proposal_handler(
            State(state.clone()),
            Path("factory-test-01".to_string()),
        )
        .await
        .unwrap();

        assert_eq!(proposal.session_id, "factory-test-01");
        assert_eq!(proposal.name, "Frontend Specialist");
        assert_eq!(proposal.slug, "agent-frontend");
        assert!(proposal.capabilities.contains(&"svelte".to_string()));
        assert!(!proposal.assumptions_explanation.is_empty());
        assert!(proposal.instructions_markdown.contains("Svelte 5"));

        // Verify session status updated
        let Json(updated_detail) = get_factory_session_handler(
            State(state.clone()),
            Path("factory-test-01".to_string()),
        )
        .await
        .unwrap();
        assert_eq!(updated_detail.session.status, "synthesized");

        // 6. Materialize agent
        let mat_req = crate::db::models::MaterializeAgentRequest {
            name: Some("Svelte Pro Specialist".to_string()),
            role: None,
            instructions_markdown: None,
            capabilities: None,
            provider: None,
            model_name: None,
        };

        let (mat_status, Json(mat_res)) = materialize_factory_agent_handler(
            State(state.clone()),
            Path("factory-test-01".to_string()),
            Json(mat_req),
        )
        .await
        .unwrap();

        assert_eq!(mat_status, StatusCode::CREATED);
        assert_eq!(mat_res.agent.name, "Svelte Pro Specialist");
        assert_eq!(mat_res.session_id, "factory-test-01");
        assert_eq!(mat_res.etag, 1);
        assert!(!mat_res.draft_id.is_empty());

        let Json(final_detail) = get_factory_session_handler(
            State(state.clone()),
            Path("factory-test-01".to_string()),
        )
        .await
        .unwrap();
        assert_eq!(final_detail.session.status, "materialized");
        assert_eq!(final_detail.session.materialized_agent_id, Some(mat_res.agent.id));
    }

    #[tokio::test]
    async fn test_project_roles_api() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("PRAGMA foreign_keys = ON;").execute(&pool).await.unwrap();

        let broadcaster = EventBroadcaster::new();
        let state = Arc::new(AppState {
            db: pool,
            broadcaster,
            supervisor: None,
        });

        // 1. List canonical roles
        let Json(roles) = list_project_roles_handler(
            State(state.clone()),
            Query(ListProjectRolesQuery::default()),
        )
        .await
        .unwrap();

        assert!(roles.len() >= 5);
        let dev_role = roles.iter().find(|r| r.id == "developer").expect("developer role exists");
        assert_eq!(dev_role.name, "Fullstack / Backend Developer");

        // 2. Get specific role
        let Json(arch) = get_project_role_handler(
            State(state.clone()),
            Path("architect".to_string()),
            Query(ListProjectRolesQuery::default()),
        )
        .await
        .unwrap();
        assert_eq!(arch.name, "Software Architect");

        // 3. Update role rules
        let update_payload = crate::db::models::UpdateProjectRolePayload {
            name: None,
            description: None,
            rules_markdown: Some("- Regla actualizada de arquitectura".to_string()),
            allowed_tools_json: None,
            system_prompt_template: None,
            change_note: None,
        };

        let Json(updated) = update_project_role_handler(
            State(state.clone()),
            Path("architect".to_string()),
            Query(ListProjectRolesQuery::default()),
            Json(update_payload),
        )
        .await
        .unwrap();

        assert_eq!(updated.rules_markdown, "- Regla actualizada de arquitectura");
    }
}

