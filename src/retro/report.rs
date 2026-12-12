//! Informe de retrospectiva de un sprint, calculado sin LLM a partir de lo que el hub ya registra:
//! historias, rechazos (`rework_events`), turnos de los agentes (`daemon_run_logs` y `agent_sessions`),
//! tokens, bloqueos y cambios en las reglas de los roles.
//!
//! Al cerrar un sprint se guarda una foto del informe (`sprint_retrospectives`), para que no cambie si
//! después se mueven o borran historias. Un sprint activo se calcula en vivo.

use super::{cause_label, CAUSES, UNCLASSIFIED};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tracing::warn;

/// Por debajo de esto, el informe avisa que los datos no alcanzan para ver tendencias.
pub const MIN_STORIES_FOR_TRENDS: i64 = 10;
/// Cuántos sprints anteriores se comparan.
pub const PREVIOUS_SPRINTS: i64 = 5;

/// Eventos del runner que cuentan como un turno de agente, y los que son un turno fallido.
const TURN_EVENTS: &str = "'task_completed','task_failed','qa_audit_passed','qa_audit_failed','qa_no_verdict','tasks_decomposed','tasks_planned'";
const FAILED_TURN_EVENTS: &str = "'task_failed','qa_no_verdict'";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Count {
    pub key: String,
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct RoleStats {
    pub role: String,
    pub turns: i64,
    pub failed_turns: i64,
    /// Rechazos de entregas de este rol (solo aplica al desarrollo).
    pub rework: i64,
    pub models: Vec<String>,
    pub rules_versions: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct StoryLine {
    pub id: String,
    pub title: String,
    pub status: String,
    pub points: i64,
    pub rework: i64,
    pub tokens: i64,
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct RoleChange {
    pub role_id: String,
    pub version: i64,
    pub note: Option<String>,
    pub author_id: Option<String>,
    pub created_at: String,
}

/// Lo esencial de un sprint, para el encabezado y para comparar sprints.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct SprintSummary {
    pub sprint_id: String,
    pub name: String,
    pub status: String,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub duration_hours: Option<f64>,
    pub stories_total: i64,
    pub stories_done: i64,
    pub points_committed: i64,
    pub points_done: i64,
    /// Historias que llegaron a review o done.
    pub delivered: i64,
    /// De las entregadas, las que pasaron por verificación automática o QA (las hechas a mano no cuentan).
    #[serde(default)]
    pub audited: i64,
    /// De las auditadas, las que pasaron verificación y QA sin ningún rechazo.
    pub first_pass: i64,
    pub first_pass_rate: Option<f64>,
    pub rework_total: i64,
    pub tokens_total: i64,
    pub tokens_per_done_story: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct RetroReport {
    pub project_id: String,
    pub goal: Option<String>,
    /// `true`: calculado ahora (sprint activo); `false`: foto guardada al cerrar.
    pub live: bool,
    pub generated_at: String,
    pub summary: SprintSummary,
    pub po_rejections: i64,
    pub rework_by_source: Vec<Count>,
    pub rework_by_cause: Vec<Count>,
    pub unclassified: i64,
    pub roles: Vec<RoleStats>,
    pub resumes: i64,
    pub cost_usd: f64,
    pub blocked_now: i64,
    pub block_events: i64,
    pub role_changes: Vec<RoleChange>,
    pub stories: Vec<StoryLine>,
    pub previous: Vec<SprintSummary>,
    /// Advertencias sobre los datos (pocos, sin clasificar…), para leer el informe con cuidado.
    pub notes: Vec<String>,
}

fn source_label(s: &str) -> &'static str {
    match s {
        "verify" => "Verificación automática",
        "qa" => "QA",
        "po" => "Product Owner",
        _ => "Otro",
    }
}

fn now_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// La historia pasó por verificación automática o QA: del runner, por MCP (compuerta 6) o con un rechazo registrado.
const AUDITED: &str = "(EXISTS (SELECT 1 FROM daemon_run_logs l WHERE l.story_id = s.id
        AND l.event_type IN ('qa_audit_passed', 'qa_audit_failed', 'verify_passed', 'verify_failed'))
    OR EXISTS (SELECT 1 FROM quality_gate_logs q WHERE q.story_id = s.id AND q.gate_level = 6)
    OR EXISTS (SELECT 1 FROM rework_events r WHERE r.story_id = s.id AND r.source IN ('verify', 'qa')))";

/// Ventana del sprint como expresiones SQL comparables con `datetime()`.
const SPRINT_START: &str = "datetime(COALESCE(sp.started_at, sp.created_at))";
const SPRINT_END: &str = "datetime(COALESCE(sp.ended_at, CURRENT_TIMESTAMP))";

pub async fn summary(pool: &SqlitePool, sprint_id: &str) -> Option<SprintSummary> {
    type Head = (String, String, String, Option<String>, Option<String>, Option<f64>);
    let head: Head = sqlx::query_as(
        "SELECT id, name, status, CAST(COALESCE(started_at, created_at) AS TEXT), CAST(ended_at AS TEXT),
                CASE WHEN ended_at IS NOT NULL
                     THEN (julianday(ended_at) - julianday(COALESCE(started_at, created_at))) * 24.0 END
         FROM sprints WHERE id = ?",
    )
    .bind(sprint_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()?;

    let (total, done, pts, pts_done, delivered, tokens): (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*),
                COALESCE(SUM(status = 'done'), 0),
                COALESCE(SUM(story_points), 0),
                COALESCE(SUM(CASE WHEN status = 'done' THEN story_points ELSE 0 END), 0),
                COALESCE(SUM(status IN ('review', 'done')), 0),
                COALESCE(SUM(consumed_tokens), 0)
         FROM stories WHERE sprint_id = ?",
    )
    .bind(sprint_id)
    .fetch_one(pool)
    .await
    .unwrap_or_default();

    let (audited, first_pass): (i64, i64) = sqlx::query_as(&format!(
        "SELECT COUNT(*), COALESCE(SUM(NOT EXISTS (SELECT 1 FROM rework_events r WHERE r.story_id = s.id AND r.source IN ('verify', 'qa'))), 0)
         FROM stories s WHERE s.sprint_id = ? AND s.status IN ('review', 'done') AND {AUDITED}"
    ))
    .bind(sprint_id)
    .fetch_one(pool)
    .await
    .unwrap_or((0, 0));

    let rework_total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM rework_events r JOIN stories s ON s.id = r.story_id WHERE s.sprint_id = ?",
    )
    .bind(sprint_id)
    .fetch_one(pool)
    .await
    .unwrap_or(0);

    Some(SprintSummary {
        sprint_id: head.0,
        name: head.1,
        status: head.2,
        started_at: head.3,
        ended_at: head.4,
        duration_hours: head.5.map(|h| (h * 10.0).round() / 10.0),
        stories_total: total,
        stories_done: done,
        points_committed: pts,
        points_done: pts_done,
        delivered,
        audited,
        first_pass,
        first_pass_rate: (audited > 0).then(|| (first_pass as f64 / audited as f64 * 1000.0).round() / 1000.0),
        rework_total,
        tokens_total: tokens,
        tokens_per_done_story: (done > 0).then(|| tokens / done),
    })
}

/// Calcula el informe en vivo.
pub async fn build(pool: &SqlitePool, sprint_id: &str) -> Option<RetroReport> {
    let summary = summary(pool, sprint_id).await?;
    let (project_id, goal, created_at): (String, Option<String>, String) =
        sqlx::query_as("SELECT project_id, goal, CAST(created_at AS TEXT) FROM sprints WHERE id = ?")
            .bind(sprint_id)
            .fetch_one(pool)
            .await
            .ok()?;

    // Rechazos por origen y por causa (las historias son las que hoy están en el sprint)
    let rework: Vec<(String, String)> = sqlx::query_as(
        "SELECT r.source, r.cause FROM rework_events r JOIN stories s ON s.id = r.story_id WHERE s.sprint_id = ?",
    )
    .bind(sprint_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut by_source: Vec<Count> = ["verify", "qa", "po"]
        .iter()
        .map(|k| Count { key: k.to_string(), label: source_label(k).into(), count: rework.iter().filter(|(s, _)| s == k).count() as i64 })
        .filter(|c| c.count > 0)
        .collect();
    by_source.sort_by(|a, b| b.count.cmp(&a.count));
    let mut by_cause: Vec<Count> = CAUSES
        .iter()
        .map(|(k, l)| (*k, *l))
        .chain(std::iter::once((UNCLASSIFIED, cause_label(UNCLASSIFIED))))
        .map(|(k, l)| Count { key: k.into(), label: l.into(), count: rework.iter().filter(|(_, c)| c == k).count() as i64 })
        .filter(|c| c.count > 0)
        .collect();
    by_cause.sort_by(|a, b| b.count.cmp(&a.count));
    let unclassified = rework.iter().filter(|(_, c)| c == UNCLASSIFIED).count() as i64;
    let po_rejections = rework.iter().filter(|(s, _)| s == "po").count() as i64;

    // Turnos por rol (registro del runner) + modelo y versión de reglas (sesiones)
    let turns: Vec<(String, i64, i64)> = sqlx::query_as(&format!(
        "SELECT l.role, COUNT(*), COALESCE(SUM(l.event_type IN ({FAILED_TURN_EVENTS})), 0)
         FROM daemon_run_logs l JOIN stories s ON s.id = l.story_id
         WHERE s.sprint_id = ? AND l.event_type IN ({TURN_EVENTS}) AND l.role IS NOT NULL
         GROUP BY l.role ORDER BY COUNT(*) DESC"
    ))
    .bind(sprint_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let session_ctx: Vec<(String, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT DISTINCT a.role, a.model, a.role_version FROM agent_sessions a JOIN stories s ON s.id = a.story_id
         WHERE s.sprint_id = ? AND a.role IS NOT NULL",
    )
    .bind(sprint_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let dev_rework = rework.iter().filter(|(s, _)| s == "verify" || s == "qa").count() as i64;
    let mut roles: Vec<RoleStats> = turns
        .into_iter()
        .map(|(role, turns, failed)| RoleStats { role, turns, failed_turns: failed, ..Default::default() })
        .collect();
    for (role, _, _) in &session_ctx {
        if !roles.iter().any(|r| &r.role == role) {
            roles.push(RoleStats { role: role.clone(), ..Default::default() });
        }
    }
    for r in roles.iter_mut() {
        let mut models: Vec<String> = session_ctx.iter().filter(|(ro, _, _)| ro == &r.role).filter_map(|(_, m, _)| m.clone()).collect();
        models.sort();
        models.dedup();
        let mut versions: Vec<i64> = session_ctx.iter().filter(|(ro, _, _)| ro == &r.role).filter_map(|(_, _, v)| *v).collect();
        versions.sort();
        versions.dedup();
        r.models = models;
        r.rules_versions = versions;
        if r.role == "developer" {
            r.rework = dev_rework;
        }
    }

    let resumes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM daemon_run_logs l JOIN stories s ON s.id = l.story_id
         WHERE s.sprint_id = ? AND l.event_type = 'agent_session_resumed'",
    )
    .bind(sprint_id)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    let block_events: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM daemon_run_logs l JOIN stories s ON s.id = l.story_id
         WHERE s.sprint_id = ? AND l.event_type = 'story_blocked'",
    )
    .bind(sprint_id)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    let (blocked_now, cost_usd): (i64, f64) = sqlx::query_as(
        "SELECT COALESCE(SUM(is_blocked = 1 AND status != 'done'), 0), COALESCE(SUM(consumed_cost_usd), 0.0)
         FROM stories WHERE sprint_id = ?",
    )
    .bind(sprint_id)
    .fetch_one(pool)
    .await
    .unwrap_or((0, 0.0));

    // Cambios en las reglas de los roles mientras duró el sprint
    let role_changes: Vec<(String, i64, Option<String>, Option<String>, String)> = sqlx::query_as(&format!(
        "SELECT v.role_id, v.version, v.note, v.author_id, v.created_at
         FROM project_role_versions v, sprints sp
         WHERE sp.id = ? AND v.version > 1
           AND datetime(v.created_at) >= {SPRINT_START} AND datetime(v.created_at) <= {SPRINT_END}
         ORDER BY v.created_at"
    ))
    .bind(sprint_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let role_changes = role_changes
        .into_iter()
        .map(|(role_id, version, note, author_id, created_at)| RoleChange { role_id, version, note, author_id, created_at })
        .collect();

    let stories: Vec<(String, String, String, i64, i64, i64, bool)> = sqlx::query_as(
        "SELECT s.id, s.title, s.status, COALESCE(s.story_points, 0),
                (SELECT COUNT(*) FROM rework_events r WHERE r.story_id = s.id),
                COALESCE(s.consumed_tokens, 0), COALESCE(s.is_blocked, 0) = 1
         FROM stories s WHERE s.sprint_id = ?
         ORDER BY 5 DESC, s.title",
    )
    .bind(sprint_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let stories = stories
        .into_iter()
        .map(|(id, title, status, points, rework, tokens, blocked)| StoryLine { id, title, status, points, rework, tokens, blocked })
        .collect();

    // Sprints anteriores del mismo proyecto, del más antiguo al más reciente
    let prev_ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM sprints WHERE project_id = ? AND id != ? AND status = 'completed' AND created_at <= ?
         ORDER BY created_at DESC LIMIT ?",
    )
    .bind(&project_id)
    .bind(sprint_id)
    .bind(&created_at)
    .bind(PREVIOUS_SPRINTS)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut previous = Vec::new();
    for id in prev_ids.iter().rev() {
        let stored = stored(pool, id).await.map(|r| r.summary);
        if let Some(s) = match stored {
            Some(s) => Some(s),
            None => self::summary(pool, id).await,
        } {
            previous.push(s);
        }
    }

    let has_context: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM agent_sessions a JOIN stories s ON s.id = a.story_id WHERE s.sprint_id = ? AND a.role IS NOT NULL)",
    )
    .bind(sprint_id)
    .fetch_one(pool)
    .await
    .unwrap_or(false);

    let mut notes = Vec::new();
    if summary.delivered < MIN_STORIES_FOR_TRENDS {
        notes.push(format!(
            "Pocos datos: {} historia(s) entregada(s). Úsalo como referencia, no como tendencia (hacen falta al menos {}).",
            summary.delivered, MIN_STORIES_FOR_TRENDS
        ));
    }
    if unclassified > 0 {
        notes.push(format!(
            "{} rechazo(s) sin causa: son anteriores a la clasificación de causas o quien rechazó no indicó la causa.",
            unclassified
        ));
    }
    if !roles.is_empty() && !has_context {
        notes.push("Los turnos de este sprint no tienen modelo ni versión de reglas: ese contexto se registra desde que existe la retrospectiva.".into());
    }

    Some(RetroReport {
        project_id,
        goal,
        live: true,
        generated_at: now_iso(),
        summary,
        po_rejections,
        rework_by_source: by_source,
        rework_by_cause: by_cause,
        unclassified,
        roles,
        resumes,
        cost_usd: (cost_usd * 10000.0).round() / 10000.0,
        blocked_now,
        block_events,
        role_changes,
        stories,
        previous,
        notes,
    })
}

/// Foto guardada al cerrar el sprint, si existe.
pub async fn stored(pool: &SqlitePool, sprint_id: &str) -> Option<RetroReport> {
    let json: String = sqlx::query_scalar("SELECT report_json FROM sprint_retrospectives WHERE sprint_id = ?")
        .bind(sprint_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()?;
    serde_json::from_str(&json).ok()
}

/// Calcula el informe y guarda su foto. Se llama al cerrar el sprint.
pub async fn snapshot(pool: &SqlitePool, sprint_id: &str) -> Option<RetroReport> {
    let mut report = build(pool, sprint_id).await?;
    report.live = false;
    let json = serde_json::to_string(&report).ok()?;
    if let Err(e) = sqlx::query(
        "INSERT INTO sprint_retrospectives (sprint_id, report_json) VALUES (?, ?)
         ON CONFLICT(sprint_id) DO UPDATE SET report_json = excluded.report_json, created_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
    )
    .bind(sprint_id)
    .bind(&json)
    .execute(pool)
    .await
    {
        warn!("[Retro] No se pudo guardar la retrospectiva de {}: {}", sprint_id, e);
    }
    Some(report)
}

/// Informe de un sprint: la foto si ya cerró (y si no la tiene, se toma ahora), o en vivo si sigue activo.
pub async fn get(pool: &SqlitePool, sprint_id: &str) -> Option<RetroReport> {
    if let Some(r) = stored(pool, sprint_id).await {
        return Some(r);
    }
    let status: String = sqlx::query_scalar("SELECT status FROM sprints WHERE id = ?")
        .bind(sprint_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()?;
    if status == "completed" {
        snapshot(pool, sprint_id).await
    } else {
        build(pool, sprint_id).await
    }
}

/// Sprints del proyecto que tienen o pueden tener retrospectiva (activos y cerrados), del más reciente al más antiguo.
pub async fn list_for_project(pool: &SqlitePool, project_id: &str) -> Vec<SprintSummary> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM sprints WHERE project_id = ? AND status IN ('active', 'completed') ORDER BY created_at DESC",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut out = Vec::new();
    for id in ids {
        let s = match stored(pool, &id).await {
            Some(r) => Some(r.summary),
            None => summary(pool, &id).await,
        };
        if let Some(s) = s {
            out.push(s);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn seed() -> SqlitePool {
        let pool = crate::retro::test_db().await;
        for q in [
            "INSERT INTO sprints (id, project_id, name, status, created_at, started_at, ended_at) VALUES ('sp0','p1','Sprint 0','completed','2026-12-01 10:00:00','2026-12-01 10:00:00','2026-12-01 12:00:00')",
            "INSERT INTO sprints (id, project_id, name, status, goal, created_at, started_at) VALUES ('sp1','p1','Sprint 1','active','Meta','2026-12-02 10:00:00','2026-12-02 10:00:00')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, story_points, consumed_tokens) VALUES ('old','p1','sp0','Vieja','done',2,1000)",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, story_points, consumed_tokens, assigned_agent_id) VALUES ('a','p1','sp1','A','done',3,4000,'dev')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, story_points, consumed_tokens, assigned_agent_id) VALUES ('b','p1','sp1','B','review',2,2000,'dev')",
            "INSERT INTO stories (id, project_id, sprint_id, title, status, story_points, is_blocked) VALUES ('c','p1','sp1','C','in_progress',5,1)",
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message) VALUES ('l1','a','dev','developer','task_completed','in_progress','x')",
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message) VALUES ('l2','a','dev','developer','task_failed','in_progress','x')",
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message) VALUES ('l3','a','qa','qa','qa_audit_failed','in_progress','x')",
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message) VALUES ('l4','a','qa','qa','qa_audit_passed','review','x')",
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message) VALUES ('l5','c','qa','qa','story_blocked','blocked','x')",
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message) VALUES ('l7','b','qa','qa','qa_audit_passed','review','x')",
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message) VALUES ('l6','a','dev','dispatcher','agent_session_resumed','in_progress','x')",
            "INSERT INTO agent_sessions (id, story_id, task_id, agent_id, cli, working_dir, owner_pid, role, model, role_version) VALUES ('t1','a','t','dev','claude','/w',1,'developer','opus',2)",
            "INSERT INTO project_role_versions (id, role_id, version, name, description, rules_markdown, allowed_tools_json, system_prompt_template, note, created_at) VALUES ('rv-developer-2','developer',2,'D','d','r','[]','p','más contexto','2026-12-02T11:00:00Z')",
        ] {
            sqlx::query(q).execute(&pool).await.unwrap();
        }
        crate::retro::record_rework(&pool, "a", "qa", "architecture_pattern", "no usa el repositorio", Some("qa")).await;
        crate::retro::record_rework(&pool, "a", "po", "unclassified", "no me gusta", Some("po")).await;
        pool
    }

    #[tokio::test]
    async fn report_measures_the_sprint_from_evidence() {
        let pool = seed().await;
        let r = get(&pool, "sp1").await.unwrap();
        assert!(r.live);
        let s = &r.summary;
        assert_eq!((s.stories_total, s.stories_done, s.points_committed, s.points_done), (3, 1, 10, 3));
        // a y b entregadas y auditadas; solo b pasó QA a la primera (a tuvo un rechazo de QA)
        assert_eq!((s.delivered, s.audited, s.first_pass, s.first_pass_rate), (2, 2, 1, Some(0.5)));
        assert_eq!((s.rework_total, s.tokens_total, s.tokens_per_done_story), (2, 6000, Some(6000)));
        assert_eq!(r.po_rejections, 1);
        assert_eq!(r.unclassified, 1);
        assert_eq!(r.rework_by_cause.iter().map(|c| (c.key.as_str(), c.count)).collect::<Vec<_>>(), vec![("architecture_pattern", 1), ("unclassified", 1)]);
        assert_eq!(r.roles.iter().find(|x| x.role == "qa").map(|x| x.turns), Some(3));
        let dev = r.roles.iter().find(|x| x.role == "developer").unwrap();
        assert_eq!((dev.turns, dev.failed_turns, dev.rework), (2, 1, 1));
        assert_eq!((dev.models.clone(), dev.rules_versions.clone()), (vec!["opus".to_string()], vec![2]));
        assert_eq!((r.resumes, r.block_events, r.blocked_now), (1, 1, 1));
        assert_eq!(r.role_changes.iter().map(|c| (c.role_id.as_str(), c.version)).collect::<Vec<_>>(), vec![("developer", 2)]);
        assert_eq!(r.stories[0].id, "a", "la historia con más retrabajo va primero");
        assert_eq!(r.previous.iter().map(|p| p.sprint_id.as_str()).collect::<Vec<_>>(), vec!["sp0"]);
        assert_eq!(r.previous[0].duration_hours, Some(2.0));
        // la historia vieja se hizo sin QA: no hay con qué medir "a la primera"
        assert_eq!((r.previous[0].audited, r.previous[0].first_pass_rate), (0, None));
        assert!(r.notes.iter().any(|n| n.starts_with("Pocos datos")));
        assert!(r.notes.iter().any(|n| n.contains("sin causa")));
    }

    #[tokio::test]
    async fn closed_sprint_keeps_its_snapshot() {
        let pool = seed().await;
        sqlx::query("UPDATE sprints SET status = 'completed', ended_at = '2026-12-02 15:00:00' WHERE id = 'sp1'").execute(&pool).await.unwrap();
        let first = get(&pool, "sp1").await.unwrap();
        assert!(!first.live);
        assert_eq!(first.summary.duration_hours, Some(5.0));
        // Después de cerrar, mover una historia no cambia la retrospectiva guardada
        sqlx::query("UPDATE stories SET sprint_id = NULL WHERE id = 'a'").execute(&pool).await.unwrap();
        let again = get(&pool, "sp1").await.unwrap();
        assert_eq!(again.summary, first.summary);
        let list = list_for_project(&pool, "p1").await;
        assert_eq!(list.iter().map(|s| s.sprint_id.as_str()).collect::<Vec<_>>(), vec!["sp1", "sp0"]);
    }
}
