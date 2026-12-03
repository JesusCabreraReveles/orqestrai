use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::api::AppState;
use crate::containment::{ConstraintIr, ProjectInvariant, EvidenceAttestation};

#[derive(Debug, Deserialize)]
pub struct CreateInvariantRequest {
    pub domain: String,
    pub title: String,
    pub description: String,
    pub severity: Option<String>,
    pub authority: Option<String>,
    pub scope: Option<String>,
    pub condition: String,
    /// Opcional: si falta se genera uno mínimo verificado por QA
    pub constraint_ir: Option<ConstraintIr>,
}

#[derive(Debug, Deserialize)]
pub struct CreateObservationOracleRequest {
    pub story_id: String,
    pub deliverable_title: String,
    pub observation_text: String,
}

#[derive(Debug, Serialize)]
pub struct ObservationOracleResponse {
    pub oracle_file_created: String,
    pub test_name: String,
    pub story_id: String,
    pub status: String,
}

/// GET /api/projects/:project_id/invariants
pub async fn list_project_invariants_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> impl IntoResponse {
    let res = sqlx::query_as::<_, ProjectInvariant>(
        "SELECT * FROM project_invariants WHERE project_id = ? ORDER BY created_at DESC"
    )
    .bind(&project_id)
    .fetch_all(&state.db)
    .await;

    match res {
        Ok(list) => (StatusCode::OK, Json(serde_json::json!(list))),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ),
    }
}

/// POST /api/projects/:project_id/invariants  (PO: crea invariantes activos)
pub async fn create_project_invariant_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateInvariantRequest>,
) -> impl IntoResponse {
    let severity = payload.severity.clone().unwrap_or_else(|| "error".to_string());
    let authority = payload.authority.clone().unwrap_or_else(|| "Product Owner".to_string());
    let scope = payload.scope.clone().unwrap_or_else(|| "*".to_string());
    let new = crate::containment::governance::NewInvariant {
        project_id: &project_id,
        domain: &payload.domain,
        title: &payload.title,
        description: &payload.description,
        severity: &severity,
        authority: &authority,
        scope: &scope,
        condition: &payload.condition,
        status: "active",
    };
    match crate::containment::governance::insert_invariant(&state.db, &new, payload.constraint_ir).await {
        Ok(id) => {
            state.broadcaster.broadcast(crate::api::events::AppEvent {
                event_type: "invariant_changed".to_string(),
                payload: serde_json::json!({ "id": id, "project_id": project_id }),
            });
            (StatusCode::CREATED, Json(serde_json::json!({ "id": id, "status": "created" })))
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateInvariantStatusRequest {
    pub status: String,
}

/// PATCH /api/projects/:project_id/invariants/:id  (PO: activar / retirar propuestas)
pub async fn update_project_invariant_status_handler(
    State(state): State<Arc<AppState>>,
    Path((project_id, id)): Path<(String, String)>,
    Json(payload): Json<UpdateInvariantStatusRequest>,
) -> impl IntoResponse {
    match crate::containment::governance::set_status_by(
        &state.db,
        &project_id,
        &id,
        &payload.status,
        crate::api::auth::current().filter(|i| i.is_person()).map(|i| i.name).as_deref(),
    )
    .await {
        Ok(true) => {
            state.broadcaster.broadcast(crate::api::events::AppEvent {
                event_type: "invariant_changed".to_string(),
                payload: serde_json::json!({ "id": id, "project_id": project_id, "status": payload.status }),
            });
            (StatusCode::OK, Json(serde_json::json!({ "id": id, "status": payload.status })))
        }
        Ok(false) => (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Invariante no encontrado" }))),
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

/// GET /api/stories/:story_id/evidence
pub async fn get_story_evidence_handler(
    State(state): State<Arc<AppState>>,
    Path(story_id): Path<String>,
) -> impl IntoResponse {
    let res = sqlx::query_as::<_, EvidenceAttestation>(
        "SELECT * FROM evidence_attestations WHERE story_id = ? ORDER BY created_at DESC"
    )
    .bind(&story_id)
    .fetch_all(&state.db)
    .await;

    match res {
        Ok(list) => (StatusCode::OK, Json(serde_json::json!(list))),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ),
    }
}

/// POST /api/projects/:project_id/po-observation-oracle
/// Transforms a PO Review feedback into a permanent, failing test oracle physically on disk (Lauren Tan Thesis)
pub async fn create_observation_oracle_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
    Json(payload): Json<CreateObservationOracleRequest>,
) -> impl IntoResponse {
    // 1. Discover project repositories
    let repos = match crate::db::repo::list_project_repositories(&state.db, &project_id).await {
        Ok(r) => r,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Failed to list repositories: {}", e) })),
            )
        }
    };

    let target_repo = repos.into_iter().find(|r| r.is_active);
    let mut oracle_file_created = "simulated_oracle".to_string();
    let test_name = format!("test_remediation_po_{}", &payload.story_id.replace('-', "_"));

    if let Some(repo) = target_repo {
        let repo_path = std::path::Path::new(&repo.local_path);
        if repo_path.exists() {
            let caps = crate::containment::ProjectCapabilityDiscovery::discover(repo_path);
            if caps.has_cargo {
                let tests_dir = repo_path.join("tests");
                let _ = tokio::fs::create_dir_all(&tests_dir).await;
                let test_file = tests_dir.join(format!("{}.rs", test_name));
                let test_content = format!(
                    "// FAILING ORACLE GENERATED BY ORQESTRAI (Lauren Tan Feedback Loop)\n\
                     // Deliverable: {}\n\
                     // PO Observation: {}\n\n\
                     #[test]\n\
                     fn {}() {{\n\
                         // TODO: Implement regression test assertions to make this pass.\n\
                         panic!(\"PO Observation Remediation Required: {}\");\n\
                     }}\n",
                    payload.deliverable_title, payload.observation_text, test_name, payload.observation_text
                );
                let _ = tokio::fs::write(&test_file, test_content).await;
                oracle_file_created = test_file.to_string_lossy().to_string();
            } else if caps.has_swift {
                let tests_dir = repo_path.join("Tests");
                let _ = tokio::fs::create_dir_all(&tests_dir).await;
                let test_file = tests_dir.join(format!("{}.swift", test_name));
                let test_content = format!(
                    "// FAILING ORACLE GENERATED BY ORQESTRAI (Lauren Tan Feedback Loop)\n\
                     // Deliverable: {}\n\
                     // PO Observation: {}\n\n\
                     import XCTest\n\n\
                     final class {}Tests: XCTestCase {{\n\
                         func testPoObservationRemediation() {{\n\
                             XCTFail(\"PO Observation Remediation Required: {}\")\n\
                         }}\n\
                     }}\n",
                    payload.deliverable_title, payload.observation_text, test_name, payload.observation_text
                );
                let _ = tokio::fs::write(&test_file, test_content).await;
                oracle_file_created = test_file.to_string_lossy().to_string();
            }
        }
    }

    // 2. Register Feature Map Oracle linking
    let map_id = format!("featmap-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let linked_stories_json = serde_json::to_string(&vec![payload.story_id.clone()]).unwrap_or_else(|_| "[]".to_string());
    let _ = sqlx::query(
        "INSERT INTO feature_maps (id, project_id, feature_id, name, acceptance_contract, protected_oracle_file, linked_story_ids)
         VALUES (?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&map_id)
    .bind(&project_id)
    .bind(&payload.story_id)
    .bind(&payload.deliverable_title)
    .bind(&payload.observation_text)
    .bind(&oracle_file_created)
    .bind(&linked_stories_json)
    .execute(&state.db)
    .await;

    (
        StatusCode::OK,
        Json(serde_json::json!(ObservationOracleResponse {
            oracle_file_created,
            test_name,
            story_id: payload.story_id,
            status: "failing_oracle_registered".to_string(),
        })),
    )
}
