pub mod auth;
pub mod deliverables;
pub mod dependencies;
pub mod planning;
pub mod rework;
pub mod inbox;
pub mod retro;
pub mod events;
pub mod handlers;
pub mod permissions;
#[cfg(test)]
mod auth_flow_tests;
pub mod webhooks;
pub mod containment_handlers;
pub mod analytics_handlers;

use crate::api::events::EventBroadcaster;
use crate::api::handlers::AppState;
use crate::frontend::static_handler;
use axum::{
    routing::{delete, get, patch, post, put},
    Router,
};
use sqlx::SqlitePool;
use std::sync::Arc;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::trace::TraceLayer;

pub fn create_router(pool: SqlitePool, broadcaster: EventBroadcaster) -> Router {
    create_router_with_supervisor(pool, broadcaster, None)
}

pub fn create_router_with_supervisor(
    pool: SqlitePool,
    broadcaster: EventBroadcaster,
    supervisor: Option<Arc<crate::runner::RunnerSupervisor>>,
) -> Router {
    let state = Arc::new(AppState {
        db: pool,
        broadcaster,
        supervisor,
    });

    // CORS: la UI se sirve desde el mismo origen (y Vite usa proxy en desarrollo), así que por
    // defecto no se permite ningún origen externo. ORQESTRAI_CORS_ORIGINS="https://a,https://b"
    // habilita orígenes concretos.
    let cors_origins: Vec<axum::http::HeaderValue> = std::env::var("ORQESTRAI_CORS_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|o| !o.is_empty())
        .filter_map(|o| o.parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(cors_origins))
        .allow_methods(Any)
        .allow_headers(Any);

    let api_router = Router::new()
        .route("/auth/status", get(auth::auth_status))
        .route("/auth/session", post(auth::install_token_login).delete(auth::logout))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/setup", post(auth::setup))
        .route("/auth/password", post(auth::change_password))
        .route("/auth/recover", post(auth::recover))
        .route("/auth/recovery-codes", get(auth::recovery_codes_status).post(auth::regenerate_recovery_codes))
        .route("/auth/tokens", get(auth::list_tokens).post(auth::create_token))
        .route("/auth/tokens/{id}", delete(auth::revoke_token))
        .route("/users", get(auth::list_users_handler).post(auth::create_user_handler))
        .route("/users/{id}", patch(auth::update_user_handler))
        .route("/users/{id}/reset-password", post(auth::reset_user_password_handler))
        .route("/me", get(auth::me))
        .route("/system/info", get(handlers::get_system_info))
        .route("/projects", get(handlers::list_projects).post(handlers::create_project))
        .route("/projects/{id}", get(handlers::get_project))
        .route("/projects/{project_id}/sprints", get(handlers::list_sprints).post(handlers::create_sprint))
        .route("/projects/{project_id}/sprints/active", get(handlers::get_active_sprint))
        .route("/projects/{project_id}/sprints/{sprint_id}/activate", post(handlers::activate_sprint))
        .route("/projects/{project_id}/sprints/{sprint_id}/analytics", get(analytics_handlers::get_sprint_analytics))
        .route("/sprints/{sprint_id}", put(handlers::update_sprint))
        .route("/sprints/{sprint_id}/close", post(handlers::close_sprint))
        .route("/sprints/{sprint_id}/deliverables", get(deliverables::list_handler).post(deliverables::create_handler))
        .route("/deliverables/{id}", put(deliverables::update_handler).delete(deliverables::delete_handler))
        .route("/projects/{project_id}/stories", get(handlers::list_stories))
        .route("/projects/{project_id}/tasks", get(handlers::list_tasks_for_project))
        .route("/sprints/{sprint_id}/tasks", get(handlers::list_tasks_for_sprint))
        .route("/stories", post(handlers::create_story))
        .route("/stories/{story_id}", put(handlers::update_story_details).delete(handlers::delete_story))
        .route("/stories/{story_id}/status", patch(handlers::update_story_status))
        .route("/stories/{story_id}/sprint", patch(handlers::update_story_sprint))
        .route("/stories/{story_id}/tasks", get(handlers::list_tasks_for_story).post(handlers::create_task_for_story))
        .route("/stories/{story_id}/plan", post(planning::plan_story_handler))
        .route("/sprints/{sprint_id}/plan", post(planning::plan_sprint_handler))
        .route("/stories/{story_id}/audit", post(handlers::audit_story_handler))
        .route("/stories/{story_id}/architect-signoff", post(handlers::architect_signoff_handler))
        .route("/stories/{story_id}/review/reject", post(handlers::reject_review_handler))
        .route("/stories/{story_id}/execute", post(handlers::execute_story_handler))
        .route("/tasks/{task_id}", patch(handlers::update_task).delete(handlers::delete_task))
        .route("/projects/{project_id}/epics", get(handlers::list_epics).post(handlers::create_epic))
        .route("/projects/{project_id}/rework", get(rework::list_rework_handler))
        .route("/projects/{project_id}/inbox", get(inbox::inbox_handler))
        .route("/retro/causes", get(retro::causes_handler))
        .route("/projects/{project_id}/retrospectives", get(retro::list_handler))
        .route("/sprints/{sprint_id}/retrospective", get(retro::report_handler))
        .route("/stories/{story_id}/rework", post(retro::record_po_rework_handler))
        .route("/roles/{role_id}/versions", get(retro::role_versions_handler))
        .route("/roles/{role_id}/versions/{version}/restore", post(retro::restore_role_version_handler))
        .route("/projects/{project_id}/repositories", get(handlers::list_project_repositories_handler).post(handlers::create_project_repository_handler))
        .route("/projects/{project_id}/repositories/{repo_id}", put(handlers::update_project_repository_handler).delete(handlers::delete_project_repository_handler))
        .route("/projects/{project_id}/tags", get(handlers::list_project_tags))
        .route("/projects/{project_id}/agents", get(handlers::list_agents).post(handlers::register_agent))
        .route("/agents/catalog", get(handlers::catalog_agents_handler))
        .route("/agents/match", post(handlers::match_agents_handler))
        .route("/projects/{project_id}/agent-assignments", get(handlers::list_project_agent_assignments_handler).post(handlers::assign_agent_to_project_handler))
        .route("/projects/{project_id}/agent-assignments/{agent_id}", delete(handlers::unassign_agent_from_project_handler))
        .route("/agents/{agent_id}/drafts", post(handlers::create_or_open_agent_draft_handler))
        .route("/agents/{agent_id}/drafts/current", get(handlers::get_current_agent_draft_handler))
        .route("/agents/{agent_id}/drafts/{draft_id}", patch(handlers::patch_agent_draft_handler))
        .route("/agents/{agent_id}/drafts/{draft_id}/validate", post(handlers::validate_agent_draft_handler))
        .route("/agents/{agent_id}/drafts/{draft_id}/publish", post(handlers::publish_agent_draft_handler))
        .route("/agents/{agent_id}/revisions", get(handlers::list_agent_revisions_handler))
        .route("/agents/{agent_id}/revisions/{revision_id}", get(handlers::get_agent_revision_handler))
        .route("/agents/{agent_id}/revisions/{revision_id}/restore", post(handlers::restore_agent_revision_handler))
        .route("/agents/{agent_id}/evaluations/run", post(handlers::run_agent_evaluation_handler))
        .route("/agents/{agent_id}/evaluations", get(handlers::get_agent_evaluations_handler))
        .route("/agents/{agent_id}/export", get(handlers::export_agent_bundle_handler))
        .route("/agents/import", post(handlers::import_agent_bundle_handler))
        .route("/agents/{agent_id}/audit", get(handlers::list_agent_audit_events_handler))
        .route("/agents/{agent_id}/context-imports", get(handlers::list_agent_context_imports_handler).post(handlers::import_agent_context_handler))
        .route("/agents/{agent_id}/context-imports/{import_id}", patch(handlers::toggle_agent_context_import_handler).delete(handlers::delete_agent_context_import_handler))
        .route("/projects/{project_id}/decisions", get(handlers::list_decisions).post(handlers::record_decision))
        .route("/projects/{project_id}/memory", get(handlers::list_memory_handler).post(handlers::create_memory_handler))
        .route("/projects/{project_id}/memory/search", get(handlers::search_memory_handler))
        .route("/projects/{project_id}/stories/{story_id}/context", get(handlers::build_context_handler))
        .route("/projects/{project_id}/contracts", get(handlers::list_contracts_handler).post(handlers::create_contract_handler))
        .route("/projects/{project_id}/dependencies", get(dependencies::list_handler).post(dependencies::create_handler))
        .route("/projects/{project_id}/dependencies/{dependency_id}", delete(dependencies::delete_handler))
        .route("/leases/active", get(handlers::list_active_leases_handler))
        .route("/stories/{story_id}/lease", post(handlers::acquire_lease_handler))
        .route("/projects/{project_id}/readiness-gate", get(handlers::get_readiness_gate_handler))
        .route("/projects/{project_id}/analytics", get(handlers::get_project_analytics_handler))
        .route("/projects/{project_id}/git/credentials", get(handlers::get_git_credentials_handler).post(handlers::save_git_credentials_handler))
        .route("/stories/{story_id}/git/pr", get(handlers::get_story_pr_handler).post(handlers::create_story_pr_handler))
        .route("/refinement/sessions", get(handlers::list_refinement_sessions_handler).post(handlers::create_refinement_session_handler))
        .route("/refinement/sessions/{id}", get(handlers::get_refinement_session_handler).patch(handlers::update_refinement_session_handler))
        .route("/refinement/sessions/{id}/participants", get(handlers::list_refinement_participants_handler).post(handlers::add_refinement_participant_handler))
        .route("/refinement/sessions/{id}/participants/{agent_id}", delete(handlers::remove_refinement_participant_handler))
        .route("/refinement/sessions/{id}/messages", get(handlers::list_refinement_messages_handler).post(handlers::post_refinement_message_handler))
        .route("/refinement/sessions/{id}/turns/run", post(handlers::run_refinement_turn_handler))
        .route("/refinement/sessions/{id}/drafts", get(handlers::list_refinement_drafts_handler).post(handlers::create_refinement_draft_handler))
        .route("/refinement/sessions/{id}/drafts/{draft_id}", get(handlers::get_refinement_draft_handler).patch(handlers::update_refinement_draft_handler))
        .route("/refinement/sessions/{id}/drafts/{draft_id}/approve", post(handlers::approve_refinement_draft_handler))
        .route("/refinement/sessions/{id}/drafts/{draft_id}/reject", post(handlers::reject_refinement_draft_handler))
        .route("/refinement/sessions/{id}/apply", post(handlers::apply_refinement_session_handler))
        .route("/factory/templates", get(handlers::list_factory_templates_handler))
        .route("/factory/sessions", get(handlers::list_factory_sessions_handler).post(handlers::create_factory_session_handler))
        .route("/factory/sessions/{id}", get(handlers::get_factory_session_handler))
        .route("/factory/sessions/{id}/messages", post(handlers::post_factory_message_handler))
        .route("/factory/sessions/{id}/synthesize", post(handlers::synthesize_factory_proposal_handler))
        .route("/factory/sessions/{id}/materialize", post(handlers::materialize_factory_agent_handler))
        .route("/roles", get(handlers::list_project_roles_handler))
        .route("/roles/{role_id}", get(handlers::get_project_role_handler).put(handlers::update_project_role_handler))
        .route("/projects/{project_id}/roles", get(handlers::list_project_roles_handler))
        .route("/daemon/status", get(handlers::get_daemon_status))
        .route("/daemon/toggle", post(handlers::toggle_daemon))
        .route("/daemon/reset_breaker", post(handlers::reset_daemon_breaker))
        .route("/daemon/logs", get(handlers::list_daemon_logs))
        .route("/notifications", get(handlers::list_notifications_handler))
        .route("/notifications/{id}/read", patch(handlers::mark_notification_read_handler))
        .route("/notifications/mark-all-read", post(handlers::mark_all_notifications_read_handler))
        .route("/events", get(handlers::sse_handler))
        .route("/webhooks/github", post(webhooks::github_webhook_handler))
        .route("/mcp", post(handlers::mcp_jsonrpc_handler))
        .route("/projects/{project_id}/invariants", get(containment_handlers::list_project_invariants_handler).post(containment_handlers::create_project_invariant_handler))
        .route("/projects/{project_id}/invariants/{id}", patch(containment_handlers::update_project_invariant_status_handler))
        .route("/stories/{story_id}/evidence", get(containment_handlers::get_story_evidence_handler))
        .route("/projects/{project_id}/po-observation-oracle", post(containment_handlers::create_observation_oracle_handler))
        .layer(axum::middleware::from_fn_with_state(state.clone(), auth::auth_middleware))
        .with_state(state.clone());

    Router::new()
        .nest("/api", api_router)
        .fallback(static_handler)
        .layer(cors)
        .layer(TraceLayer::new_for_http())
}
