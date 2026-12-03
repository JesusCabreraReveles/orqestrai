//! Retrabajo: historias rechazadas por el PO y en qué punto está su corrección.
//!
//! GET /api/projects/{project_id}/rework
//!
//! Señales de rechazo:
//! - Observación en Sprint Review: `block_reason` empieza con "[Observación PO". Se limpia cuando el PO
//!   aprueba el entregable (o al cerrar el sprint).
//! - Rechazo en la revisión del tablero: evento `review_rejected` del runner (feedback en `story_git`).
//!
//! Estados:
//! - `in_correction`: la historia volvió al flujo y aún no pasa QA / integración.
//! - `attended`: un agente terminó la corrección; la historia espera que el PO la re-valide.

use crate::api::handlers::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Serialize;
use sqlx::SqlitePool;
use std::sync::Arc;

pub const PO_OBSERVATION_MARK: &str = "[Observación PO";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Remediation {
    pub summary: String,
    pub at: String,
    pub agent_id: Option<String>,
    pub commit: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ReworkInfo {
    pub story_id: String,
    /// 'sprint_review' | 'board_review'
    pub source: String,
    /// 'in_correction' | 'attended'
    pub state: String,
    pub observation: String,
    pub rejected_at: Option<String>,
    pub remediation: Option<Remediation>,
}

/// Datos de una historia necesarios para decidir su estado de retrabajo.
#[derive(Debug, Clone)]
pub struct StoryRework {
    pub story_id: String,
    pub status: String,
    pub sprint_completed: bool,
    pub block_reason: Option<String>,
    pub last_rejection_at: Option<String>,
    pub last_rejection_message: Option<String>,
    pub review_feedback: Option<String>,
}

fn observation_text(block_reason: &str) -> String {
    // "[Observación PO]: texto" o "[Observación PO (fecha)]: texto"
    match block_reason.find("]:") {
        Some(i) => block_reason[i + 2..].trim().to_string(),
        None => block_reason.trim().to_string(),
    }
}

fn last_feedback_section(feedback: &str) -> String {
    feedback.split("\n\n").filter(|p| !p.trim().is_empty()).last().unwrap_or("").trim().to_string()
}

/// Decide fuente y estado. `None` si la historia no tiene retrabajo pendiente.
pub fn classify(s: &StoryRework) -> Option<(String, String, String)> {
    let in_flow = matches!(s.status.as_str(), "backlog" | "ready" | "in_progress" | "qa");
    let po_obs = s.block_reason.as_deref().filter(|b| b.contains(PO_OBSERVATION_MARK));

    if let Some(b) = po_obs {
        // Un sprint cerrado cuenta como aprobación del PO
        if s.sprint_completed {
            return None;
        }
        let state = if in_flow { "in_correction" } else { "attended" };
        return Some(("sprint_review".into(), state.into(), observation_text(b)));
    }

    if s.last_rejection_at.is_some() {
        // En el tablero, 'done' tras el rechazo significa que el PO ya la aceptó
        let state = match s.status.as_str() {
            "done" => return None,
            "review" => "attended",
            _ if in_flow => "in_correction",
            _ => return None,
        };
        let obs = s
            .review_feedback
            .as_deref()
            .map(last_feedback_section)
            .filter(|f| !f.is_empty())
            .or_else(|| s.last_rejection_message.clone())
            .unwrap_or_default();
        return Some(("board_review".into(), state.into(), obs));
    }
    None
}

pub async fn list_rework(pool: &SqlitePool, project_id: &str) -> Result<Vec<ReworkInfo>, sqlx::Error> {
    type Row = (String, String, bool, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT s.id, s.status, COALESCE(sp.status = 'completed', 0), s.block_reason,
                (SELECT strftime('%Y-%m-%d %H:%M:%S', MAX(l.created_at)) FROM daemon_run_logs l
                  WHERE l.story_id = s.id AND l.event_type = 'review_rejected'),
                (SELECT l.message FROM daemon_run_logs l
                  WHERE l.story_id = s.id AND l.event_type = 'review_rejected' ORDER BY l.created_at DESC LIMIT 1),
                (SELECT strftime('%Y-%m-%d %H:%M:%S', MAX(d.created_at)) FROM decisions d
                  WHERE d.story_id = s.id AND d.category = 'po_feedback'),
                g.review_feedback, g.merged_commit
         FROM stories s
         LEFT JOIN sprints sp ON sp.id = s.sprint_id
         LEFT JOIN story_git g ON g.story_id = s.id
         WHERE s.project_id = ?
           AND (s.block_reason LIKE '%[Observación PO%'
                OR EXISTS (SELECT 1 FROM daemon_run_logs l WHERE l.story_id = s.id AND l.event_type = 'review_rejected'))",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::new();
    for (id, status, sprint_completed, block_reason, rejected_board, rejected_msg, po_feedback_at, feedback, commit) in rows {
        let s = StoryRework {
            story_id: id.clone(),
            status,
            sprint_completed,
            block_reason,
            last_rejection_at: rejected_board.clone(),
            last_rejection_message: rejected_msg,
            review_feedback: feedback,
        };
        let Some((source, state, observation)) = classify(&s) else { continue };
        let rejected_at = if source == "sprint_review" { po_feedback_at.or(rejected_board) } else { rejected_board };

        // Último trabajo de un agente sobre la historia después del rechazo
        let remediation: Option<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT message, strftime('%Y-%m-%d %H:%M:%S', created_at), agent_id FROM daemon_run_logs
             WHERE story_id = ?1
               AND event_type IN ('qa_audit_passed', 'ready_for_review', 'ready_for_qa', 'task_completed')
               AND (?2 IS NULL OR created_at >= ?2)
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(&id)
        .bind(&rejected_at)
        .fetch_optional(pool)
        .await?;

        out.push(ReworkInfo {
            story_id: id,
            source,
            state,
            observation,
            rejected_at,
            remediation: remediation.map(|(summary, at, agent_id)| Remediation {
                summary: summary.chars().take(600).collect(),
                at,
                agent_id,
                commit: commit.clone(),
            }),
        });
    }
    Ok(out)
}

pub async fn list_rework_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<ReworkInfo>>, (StatusCode, String)> {
    list_rework(&state.db, &project_id)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(status: &str, block: Option<&str>, rejected: bool, sprint_completed: bool) -> StoryRework {
        StoryRework {
            story_id: "s1".into(),
            status: status.into(),
            sprint_completed,
            block_reason: block.map(String::from),
            last_rejection_at: rejected.then(|| "2026-01-01 10:00:00".to_string()),
            last_rejection_message: rejected.then(|| "rechazada".to_string()),
            review_feedback: rejected.then(|| "Revisión #1: el botón no guarda\n\nRevisión #2: falla en iPad".to_string()),
        }
    }

    #[test]
    fn sprint_review_observation_lifecycle() {
        let obs = Some("[Observación PO]: el botón no guarda");
        for st in ["ready", "in_progress", "qa"] {
            assert_eq!(classify(&s(st, obs, false, false)).unwrap().1, "in_correction", "{st}");
        }
        for st in ["review", "done"] {
            assert_eq!(classify(&s(st, obs, false, false)).unwrap().1, "attended", "{st}");
        }
        assert_eq!(classify(&s("ready", obs, false, false)).unwrap().2, "el botón no guarda");
        assert!(classify(&s("done", obs, false, true)).is_none(), "sprint cerrado = aprobado");
        assert!(classify(&s("done", Some(""), false, false)).is_none(), "observación limpiada al aprobar");
    }

    #[test]
    fn board_review_rejection_lifecycle() {
        assert_eq!(classify(&s("ready", None, true, false)).unwrap().1, "in_correction");
        let attended = classify(&s("review", None, true, false)).unwrap();
        assert_eq!((attended.0.as_str(), attended.1.as_str()), ("board_review", "attended"));
        assert_eq!(attended.2, "Revisión #2: falla en iPad", "último hallazgo");
        assert!(classify(&s("done", None, true, false)).is_none());
    }

    #[test]
    fn untouched_story_has_no_rework() {
        assert!(classify(&s("in_progress", Some("Esperando credenciales"), false, false)).is_none());
    }
}
