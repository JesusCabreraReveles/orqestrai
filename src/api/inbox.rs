//! Bandeja "Esperando por ti": todo lo que hoy espera una acción del Product Owner, en un solo lugar.
//!
//! GET /api/projects/{project_id}/inbox
//!
//! Cada elemento dice qué espera, por qué y a qué vista ir para resolverlo. Las fuentes ya existían
//! repartidas por la UI; aquí solo se reúnen:
//! - `circuit_breaker`: el runner está detenido por el circuit breaker.
//! - `review`: historias terminadas que esperan tu aceptación.
//! - `blocked`: historias bloqueadas.
//! - `approval`: historias con `requiere-aprobacion` sin `aprobada`.
//! - `plan_review`: planes del Tech Lead con `revisar-plan` sin `plan-aprobado`.
//! - `assigned_to_you`: historias asignadas a una persona.
//! - `refinement_draft`: borradores de historia del Refinement Studio.
//! - `invariant_draft`: invariantes propuestas por el Architect.
//! - `decision`: decisiones o ideas en estado `proposed`.

use crate::api::handlers::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Serialize;
use sqlx::SqlitePool;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InboxItem {
    pub kind: String,
    /// Qué hay que hacer, en una frase.
    pub action: String,
    pub title: String,
    pub detail: Option<String>,
    pub story_id: Option<String>,
    pub ref_id: Option<String>,
    /// Vista de la UI donde se resuelve.
    pub view: String,
    pub since: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Inbox {
    pub total: usize,
    pub items: Vec<InboxItem>,
}

/// Condición SQL: la etiqueta `tag` está en `s.tags` (lista separada por comas).
fn has_tag(tag: &str) -> String {
    format!("(',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') LIKE '%,{},%'", tag)
}

type Row = (String, Option<String>, Option<String>, Option<String>);

async fn rows(pool: &SqlitePool, sql: &str, project_id: &str) -> Vec<Row> {
    sqlx::query_as::<_, Row>(sql).bind(project_id).fetch_all(pool).await.unwrap_or_default()
}

fn push(items: &mut Vec<InboxItem>, kind: &str, action: &str, view: &str, rows: Vec<Row>, id_is_story: bool) {
    for (title, detail, id, since) in rows {
        items.push(InboxItem {
            kind: kind.into(),
            action: action.into(),
            title,
            detail: detail.filter(|d| !d.trim().is_empty()),
            story_id: if id_is_story { id.clone() } else { None },
            ref_id: id,
            view: view.into(),
            since,
        });
    }
}

pub async fn build_inbox(pool: &SqlitePool, project_id: &str) -> Inbox {
    let mut items = Vec::new();

    // Runner detenido por el circuit breaker (global, o con este proyecto como objetivo)
    let breaker: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT trip_reason, CAST(updated_at AS TEXT) FROM daemon_state
         WHERE id = 'global' AND circuit_breaker_tripped = 1 AND (target_project_id IS NULL OR target_project_id = ?)",
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();
    if let Some((reason, since)) = breaker {
        items.push(InboxItem {
            kind: "circuit_breaker".into(),
            action: "Revisa y rearma el runner".into(),
            title: "El circuit breaker detuvo el runner".into(),
            detail: reason,
            story_id: None,
            ref_id: None,
            view: "board".into(),
            since,
        });
    }

    let active_sprint = "s.sprint_id IN (SELECT id FROM sprints WHERE project_id = s.project_id AND status = 'active')";

    let review = rows(pool,
        "SELECT s.title, NULL, s.id, CAST(s.updated_at AS TEXT) FROM stories s
         WHERE s.project_id = ? AND s.status = 'review' ORDER BY s.updated_at", project_id).await;
    push(&mut items, "review", "Acepta o devuelve la historia", "reviews", review, true);

    let blocked = rows(pool,
        "SELECT s.title, s.block_reason, s.id, CAST(s.updated_at AS TEXT) FROM stories s
         WHERE s.project_id = ? AND s.is_blocked = 1 AND s.status != 'done' ORDER BY s.updated_at", project_id).await;
    push(&mut items, "blocked", "Desbloquea la historia", "board", blocked, true);

    let approval = rows(pool, &format!(
        "SELECT s.title, NULL, s.id, CAST(s.updated_at AS TEXT) FROM stories s
         WHERE s.project_id = ? AND {active_sprint} AND s.status IN ('backlog', 'ready') AND s.is_blocked = 0
           AND {} AND NOT {} ORDER BY s.title", has_tag("requiere-aprobacion"), has_tag("aprobada")), project_id).await;
    push(&mut items, "approval", "Aprueba la historia para que los agentes empiecen", "planning", approval, true);

    let plan = rows(pool, &format!(
        "SELECT s.title, NULL, s.id, CAST(s.updated_at AS TEXT) FROM stories s
         WHERE s.project_id = ? AND {active_sprint} AND s.status IN ('backlog', 'ready') AND s.is_blocked = 0
           AND EXISTS (SELECT 1 FROM tasks t WHERE t.story_id = s.id)
           AND {} AND NOT {} ORDER BY s.title", has_tag("revisar-plan"), has_tag("plan-aprobado")), project_id).await;
    push(&mut items, "plan_review", "Revisa el plan del Tech Lead", "planning", plan, true);

    let assigned = rows(pool, &format!(
        "SELECT s.title, u.display_name, s.id, CAST(s.updated_at AS TEXT) FROM stories s
         LEFT JOIN users u ON u.id = s.assigned_agent_id
         WHERE s.project_id = ? AND {active_sprint} AND s.status IN ('ready', 'in_progress')
           AND s.assigned_agent_id LIKE 'user-%' ORDER BY s.title"), project_id).await;
    push(&mut items, "assigned_to_you", "Historia asignada a una persona del equipo", "board", assigned, true);

    let drafts = rows(pool,
        "SELECT d.title, r.title, d.id, CAST(d.created_at AS TEXT) FROM refinement_story_drafts d
         JOIN refinement_sessions r ON r.id = d.session_id
         WHERE r.project_id = ? AND d.status = 'draft' ORDER BY d.created_at", project_id).await;
    push(&mut items, "refinement_draft", "Aprueba o descarta el borrador de historia", "refinement", drafts, false);

    let invariants = rows(pool,
        "SELECT i.title, i.severity, i.id, CAST(i.created_at AS TEXT) FROM project_invariants i
         WHERE i.project_id = ? AND i.status = 'draft' ORDER BY i.created_at", project_id).await;
    push(&mut items, "invariant_draft", "Activa o descarta la invariante propuesta", "decisions", invariants, false);

    let decisions = rows(pool,
        "SELECT d.title, d.decision, d.id, CAST(d.created_at AS TEXT) FROM decisions d
         WHERE d.project_id = ? AND d.status = 'proposed' ORDER BY d.created_at", project_id).await;
    push(&mut items, "decision", "Decide sobre la propuesta", "decisions", decisions, false);

    Inbox { total: items.len(), items }
}

pub async fn inbox_handler(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Inbox>, StatusCode> {
    Ok(Json(build_inbox(&state.db, &project_id).await))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn db() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for q in [
            "INSERT INTO projects (id, name, slug, description, methodology) VALUES ('p1','N','n','','scrum')",
            "INSERT INTO projects (id, name, slug, description, methodology) VALUES ('p2','O','o','','scrum')",
            "INSERT INTO sprints (id, project_id, name, status) VALUES ('sp1','p1','Sprint 1','active')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status) VALUES ('r1','p1','sp1','En review','review')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status) VALUES ('d1','p1','sp1','Hecha','done')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, is_blocked, block_reason) VALUES ('b1','p1','sp1','Bloqueada','in_progress',1,'falta la API')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, tags) VALUES ('a1','p1','sp1','Aprobar','ready','requiere-aprobacion')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, tags) VALUES ('a2','p1','sp1','Ya aprobada','ready','requiere-aprobacion,aprobada')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, tags) VALUES ('pl1','p1','sp1','Plan','ready','revisar-plan')",
            "INSERT INTO tasks (id, story_id, title, status) VALUES ('t1','pl1','tarea','todo')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status) VALUES ('o1','p2',NULL,'Otro proyecto','review')",
            "INSERT INTO decisions (id, project_id, title, category, status, context, decision, author_type, author_id) VALUES ('dec1','p1','Idea','product_idea','proposed','c','d','human_po','u')",
            "INSERT INTO decisions (id, project_id, title, category, status, context, decision, author_type, author_id) VALUES ('dec2','p1','ADR','adr','accepted','c','d','agent','a')",
            "UPDATE daemon_state SET circuit_breaker_tripped = 1, trip_reason = 'presupuesto agotado' WHERE id = 'global'",
        ] {
            sqlx::query(q).execute(&pool).await.unwrap();
        }
        pool
    }

    #[tokio::test]
    async fn gathers_everything_waiting_for_the_po() {
        let pool = db().await;
        let _ = sqlx::query("INSERT OR IGNORE INTO daemon_state (id, circuit_breaker_tripped, trip_reason) VALUES ('global', 1, 'presupuesto agotado')")
            .execute(&pool)
            .await;
        let inbox = build_inbox(&pool, "p1").await;
        let kinds: Vec<(&str, Option<&str>)> =
            inbox.items.iter().map(|i| (i.kind.as_str(), i.ref_id.as_deref())).collect();
        assert_eq!(
            kinds,
            vec![
                ("circuit_breaker", None),
                ("review", Some("r1")),
                ("blocked", Some("b1")),
                ("approval", Some("a1")),
                ("plan_review", Some("pl1")),
                ("decision", Some("dec1")),
            ]
        );
        assert_eq!(inbox.total, 6);
        assert_eq!(inbox.items[2].detail.as_deref(), Some("falta la API"));
        // El otro proyecto solo ve su review (y el circuit breaker global)
        let other = build_inbox(&pool, "p2").await;
        assert_eq!(other.items.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(), vec!["circuit_breaker", "review"]);
    }
}
