//! Métricas de ingeniería por sprint, calculadas solo a partir de datos registrados:
//! - `story_state_transitions` (triggers de la migración 24): lead/cycle time, burndown, CFD.
//! - `daemon_run_logs` (eventos del runner): funnel de calidad, retrabajo, intervenciones.
//! - `token_metrics`: tokens y coste.
//! - `agent_time_logs`: tiempo trabajando / inactivo por agente (si existe).
//!
//! Cuando no hay datos suficientes, el campo correspondiente es `null`: nunca se inventan valores.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use chrono::NaiveDateTime;
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use crate::api::handlers::AppState;

const TS_FMT: &str = "%Y-%m-%d %H:%M:%S";
const STATUSES: [&str; 6] = ["backlog", "ready", "in_progress", "qa", "review", "done"];
const CFD_POINTS: usize = 24;

// ------------------------------------------------------------------ respuesta

#[derive(Serialize, Debug, PartialEq)]
pub struct QualityGateFunnelStep {
    pub gate_level: i64,
    pub gate_name: String,
    pub total_evaluated: i64,
    pub passed: i64,
    pub failed: i64,
    pub pass_rate_percent: Option<f64>,
}

#[derive(Serialize, Debug)]
pub struct AgentTimeMetric {
    pub agent_id: String,
    pub agent_name: String,
    pub role: String,
    pub working_seconds: i64,
    pub idle_seconds: i64,
    pub total_seconds: i64,
    pub utilization_percent: Option<f64>,
}

#[derive(Serialize, Debug)]
pub struct AgentActivity {
    pub agent_id: String,
    pub agent_name: String,
    pub role: String,
    pub runs: i64,
    pub failed_runs: i64,
    pub total_tokens: i64,
    pub cost_usd: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct BurndownPoint {
    pub timestamp: String,
    pub remaining_sp: i64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CfdPoint {
    pub timestamp: String,
    pub counts: HashMap<String, i64>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CycleTimePoint {
    pub story_id: String,
    pub title: String,
    pub done_at: String,
    pub cycle_minutes: f64,
}

#[derive(Serialize, Debug)]
pub struct SprintMetricsResponse {
    pub sprint_id: String,
    pub sprint_name: String,
    pub status: String,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub duration_seconds: Option<i64>,
    pub duration_formatted: Option<String>,

    // Alcance y entrega
    pub capacity_sp: i64,
    pub committed_sp: i64,
    pub completed_sp: i64,
    pub commitment_reliability_percent: Option<f64>,
    pub completed_stories_count: i64,
    pub total_stories_count: i64,
    pub stories_by_status: HashMap<String, i64>,

    // Flujo
    pub avg_lead_time_minutes: Option<f64>,
    pub avg_cycle_time_minutes: Option<f64>,
    pub avg_review_time_minutes: Option<f64>,
    pub flow_efficiency_percent: Option<f64>,
    pub throughput_stories_per_day: Option<f64>,
    pub burndown: Vec<BurndownPoint>,
    pub cfd: Vec<CfdPoint>,
    pub cycle_times: Vec<CycleTimePoint>,

    // Calidad
    pub quality_funnel: Vec<QualityGateFunnelStep>,
    pub first_pass_yield_percent: Option<f64>,
    pub rework_rate_percent: Option<f64>,
    pub defect_escape_count: i64,

    // Agentes y coste
    pub agent_times: Vec<AgentTimeMetric>,
    pub agent_activity: Vec<AgentActivity>,
    pub total_tokens_consumed: i64,
    pub total_cost_usd: f64,
    pub tokens_per_story: Option<i64>,
    pub cost_per_story_usd: Option<f64>,
    pub autonomous_completion_rate: Option<f64>,
    pub human_intervention_count: i64,

    /// false si la base no tiene transiciones registradas para el sprint (datos anteriores a la migración 24)
    pub has_flow_history: bool,
}

// ------------------------------------------------------------------ datos de entrada

#[derive(Debug, Clone)]
pub struct StoryRow {
    pub id: String,
    pub title: String,
    pub status: String,
    pub story_points: i64,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone)]
pub struct Transition {
    pub story_id: String,
    pub from_status: Option<String>,
    pub to_status: String,
    pub at: NaiveDateTime,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub story_id: Option<String>,
    pub event_type: String,
}

fn parse_ts(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s.get(..19)?, TS_FMT).ok()
}

fn fmt_ts(t: NaiveDateTime) -> String {
    t.format(TS_FMT).to_string()
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn avg(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| round1(v.iter().sum::<f64>() / v.len() as f64))
}

fn pct(num: i64, den: i64) -> Option<f64> {
    (den > 0).then(|| round1(num as f64 * 100.0 / den as f64))
}

fn minutes(a: NaiveDateTime, b: NaiveDateTime) -> f64 {
    (b - a).num_seconds().max(0) as f64 / 60.0
}

// ------------------------------------------------------------------ cálculos puros

fn transitions_by_story(transitions: &[Transition]) -> HashMap<&str, Vec<&Transition>> {
    let mut m: HashMap<&str, Vec<&Transition>> = HashMap::new();
    for t in transitions {
        m.entry(t.story_id.as_str()).or_default().push(t);
    }
    for v in m.values_mut() {
        v.sort_by_key(|t| t.at);
    }
    m
}

pub struct FlowMetrics {
    pub lead: Option<f64>,
    pub cycle: Option<f64>,
    pub review: Option<f64>,
    pub cycle_times: Vec<CycleTimePoint>,
    pub defect_escapes: i64,
    pub reworked: HashSet<String>,
}

pub fn flow_metrics(stories: &[StoryRow], transitions: &[Transition]) -> FlowMetrics {
    let by_story = transitions_by_story(transitions);
    let (mut leads, mut cycles, mut reviews) = (vec![], vec![], vec![]);
    let mut cycle_times = vec![];
    let mut defect_escapes = 0;
    let mut reworked = HashSet::new();

    for s in stories {
        let Some(ts) = by_story.get(s.id.as_str()) else { continue };
        let backwards = |t: &&&Transition| {
            matches!(t.from_status.as_deref(), Some("qa" | "review" | "done"))
                && matches!(t.to_status.as_str(), "in_progress" | "ready" | "backlog")
        };
        if ts.iter().filter(backwards).count() > 0 {
            reworked.insert(s.id.clone());
        }
        defect_escapes += ts
            .iter()
            .filter(|t| t.from_status.as_deref() == Some("done") && t.to_status != "done")
            .count() as i64;

        if s.status != "done" {
            continue;
        }
        let Some(done) = ts.iter().rev().find(|t| t.to_status == "done") else { continue };
        if let Some(created) = s.created_at {
            leads.push(minutes(created, done.at));
        }
        if let Some(start) = ts.iter().find(|t| t.to_status == "in_progress") {
            let m = minutes(start.at, done.at);
            cycles.push(m);
            cycle_times.push(CycleTimePoint {
                story_id: s.id.clone(),
                title: s.title.clone(),
                done_at: fmt_ts(done.at),
                cycle_minutes: round1(m),
            });
        }
        if let Some(rev) = ts.iter().find(|t| t.to_status == "review") {
            reviews.push(minutes(rev.at, done.at));
        }
    }
    cycle_times.sort_by(|a, b| a.done_at.cmp(&b.done_at));
    FlowMetrics { lead: avg(&leads), cycle: avg(&cycles), review: avg(&reviews), cycle_times, defect_escapes, reworked }
}

/// SP restantes: arranca en el compromiso y baja con cada historia que llega a 'done'
/// (sube de nuevo si una historia sale de 'done').
pub fn burndown(stories: &[StoryRow], transitions: &[Transition], start: NaiveDateTime, end: NaiveDateTime) -> Vec<BurndownPoint> {
    let sp: HashMap<&str, i64> = stories.iter().map(|s| (s.id.as_str(), s.story_points)).collect();
    let committed: i64 = sp.values().sum();
    let mut remaining = committed;
    let mut points = vec![BurndownPoint { timestamp: fmt_ts(start), remaining_sp: committed }];
    let mut ts: Vec<&Transition> = transitions.iter().filter(|t| t.at >= start && t.at <= end).collect();
    ts.sort_by_key(|t| t.at);
    for t in ts {
        let pts = *sp.get(t.story_id.as_str()).unwrap_or(&0);
        let delta = match (t.from_status.as_deref() == Some("done"), t.to_status == "done") {
            (false, true) => -pts,
            (true, false) => pts,
            _ => 0,
        };
        if delta != 0 {
            remaining += delta;
            points.push(BurndownPoint { timestamp: fmt_ts(t.at), remaining_sp: remaining });
        }
    }
    points
}

/// Estado de cada historia en `CFD_POINTS` instantes entre inicio y fin.
pub fn cfd(stories: &[StoryRow], transitions: &[Transition], start: NaiveDateTime, end: NaiveDateTime) -> Vec<CfdPoint> {
    if end <= start {
        return vec![];
    }
    let by_story = transitions_by_story(transitions);
    let step = (end - start) / (CFD_POINTS as i32 - 1);
    (0..CFD_POINTS)
        .map(|i| {
            // El último punto es exactamente el fin (la división de la duración redondea hacia abajo)
            let t = if i == CFD_POINTS - 1 { end } else { start + step * i as i32 };
            let mut counts: HashMap<String, i64> = STATUSES.iter().map(|s| (s.to_string(), 0)).collect();
            for s in stories {
                if s.created_at.map_or(false, |c| c > t) {
                    continue;
                }
                let status = match by_story.get(s.id.as_str()) {
                    None => s.status.clone(),
                    Some(ts) => match ts.iter().rev().find(|x| x.at <= t) {
                        Some(last) => last.to_status.clone(),
                        None => ts[0].from_status.clone().unwrap_or_else(|| ts[0].to_status.clone()),
                    },
                };
                *counts.entry(status).or_insert(0) += 1;
            }
            CfdPoint { timestamp: fmt_ts(t), counts }
        })
        .collect()
}

pub fn quality_funnel(events: &[Event], done_count: i64) -> Vec<QualityGateFunnelStep> {
    let count = |ty: &str| events.iter().filter(|e| e.event_type == ty).count() as i64;
    let po_rejections = count("review_rejected");
    let steps = [
        (1, "Implementación", count("task_completed"), count("task_failed")),
        (2, "Auditoría QA a ciegas", count("qa_audit_passed"), count("qa_audit_failed")),
        (3, "Gate de integración (Scrum Master)", count("scrum_review_gate_passed"), 0),
        (4, "Revisión del Product Owner", done_count, po_rejections),
    ];
    steps
        .into_iter()
        .map(|(lvl, name, passed, failed)| QualityGateFunnelStep {
            gate_level: lvl,
            gate_name: name.to_string(),
            total_evaluated: passed + failed,
            passed,
            failed,
            pass_rate_percent: pct(passed, passed + failed),
        })
        .collect()
}

/// Historias que pasaron QA sin ningún rechazo previo / historias auditadas por QA.
pub fn first_pass_yield(events: &[Event]) -> Option<f64> {
    let mut audited = HashSet::new();
    let mut failed = HashSet::new();
    for e in events {
        let Some(id) = e.story_id.as_deref() else { continue };
        match e.event_type.as_str() {
            "qa_audit_passed" => {
                audited.insert(id);
            }
            "qa_audit_failed" => {
                audited.insert(id);
                failed.insert(id);
            }
            _ => {}
        }
    }
    pct((audited.len() - audited.intersection(&failed).count()) as i64, audited.len() as i64)
}

fn format_duration(secs: i64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    if d > 0 { format!("{}d {}h", d, h) } else { format!("{}h {}m", h, m) }
}

// ------------------------------------------------------------------ handler

async fn load_inputs(pool: &SqlitePool, sprint_id: &str) -> Result<(Vec<StoryRow>, Vec<Transition>, Vec<Event>), sqlx::Error> {
    let stories: Vec<(String, String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT id, title, status, story_points, strftime('%Y-%m-%d %H:%M:%S', created_at) FROM stories WHERE sprint_id = ?",
    )
    .bind(sprint_id)
    .fetch_all(pool)
    .await?;
    let stories: Vec<StoryRow> = stories
        .into_iter()
        .map(|(id, title, status, sp, created)| StoryRow {
            id,
            title,
            status,
            story_points: sp,
            created_at: created.as_deref().and_then(parse_ts),
        })
        .collect();

    let transitions: Vec<(String, Option<String>, String, String)> = sqlx::query_as(
        "SELECT t.story_id, t.from_status, t.to_status, strftime('%Y-%m-%d %H:%M:%S', t.timestamp)
         FROM story_state_transitions t JOIN stories s ON s.id = t.story_id
         WHERE s.sprint_id = ?",
    )
    .bind(sprint_id)
    .fetch_all(pool)
    .await?;
    let transitions = transitions
        .into_iter()
        .filter_map(|(story_id, from_status, to_status, at)| {
            Some(Transition { story_id, from_status, to_status, at: parse_ts(&at)? })
        })
        .collect();

    let events: Vec<(Option<String>, String)> = sqlx::query_as(
        "SELECT l.story_id, l.event_type FROM daemon_run_logs l JOIN stories s ON s.id = l.story_id WHERE s.sprint_id = ?",
    )
    .bind(sprint_id)
    .fetch_all(pool)
    .await?;
    let events = events.into_iter().map(|(story_id, event_type)| Event { story_id, event_type }).collect();

    Ok((stories, transitions, events))
}

/// GET /api/projects/:project_id/sprints/:sprint_id/analytics
pub async fn get_sprint_analytics(
    State(state): State<Arc<AppState>>,
    Path((_project_id, sprint_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, StatusCode> {
    let pool = &state.db;
    let err = |_| StatusCode::INTERNAL_SERVER_ERROR;

    let sprint: Option<(String, String, String, i64, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT id, name, status, capacity_sp,
                strftime('%Y-%m-%d %H:%M:%S', started_at), strftime('%Y-%m-%d %H:%M:%S', ended_at)
         FROM sprints WHERE id = ?",
    )
    .bind(&sprint_id)
    .fetch_optional(pool)
    .await
    .map_err(err)?;
    let Some((sid, sprint_name, status, capacity, started_at, ended_at)) = sprint else {
        return Err(StatusCode::NOT_FOUND);
    };

    let (stories, transitions, events) = load_inputs(pool, &sid).await.map_err(err)?;

    let committed_sp: i64 = stories.iter().map(|s| s.story_points).sum();
    let completed_sp: i64 = stories.iter().filter(|s| s.status == "done").map(|s| s.story_points).sum();
    let done_count = stories.iter().filter(|s| s.status == "done").count() as i64;
    let mut stories_by_status: HashMap<String, i64> = STATUSES.iter().map(|s| (s.to_string(), 0)).collect();
    for s in &stories {
        *stories_by_status.entry(s.status.clone()).or_insert(0) += 1;
    }

    // Ventana temporal del sprint: inicio registrado (o primera transición) hasta fin o ahora
    let now = chrono::Utc::now().naive_utc();
    let start = started_at
        .as_deref()
        .and_then(parse_ts)
        .or_else(|| transitions.iter().map(|t| t.at).min());
    let end = ended_at
        .as_deref()
        .and_then(parse_ts)
        .filter(|_| status == "completed")
        .unwrap_or(now);
    let duration_seconds = start.map(|s| (end - s).num_seconds().max(0));

    let flow = flow_metrics(&stories, &transitions);
    let (burn, cfd_series) = match start {
        Some(s) if !transitions.is_empty() => (burndown(&stories, &transitions, s, end), cfd(&stories, &transitions, s, end)),
        _ => (vec![], vec![]),
    };
    let throughput = duration_seconds
        .filter(|d| *d >= 3600 && done_count > 0)
        .map(|d| round1(done_count as f64 / (d as f64 / 86400.0)));
    let flow_efficiency = match (flow.cycle, flow.lead) {
        (Some(c), Some(l)) if l > 0.0 => Some(round1((c / l * 100.0).min(100.0))),
        _ => None,
    };

    // Tokens y coste (filas con sprint_id o de historias del sprint)
    let (total_tokens, total_cost): (i64, f64) = sqlx::query_as(
        "SELECT COALESCE(SUM(total_tokens), 0), COALESCE(SUM(cost_usd), 0.0) FROM token_metrics
         WHERE sprint_id = ?1 OR story_id IN (SELECT id FROM stories WHERE sprint_id = ?1)",
    )
    .bind(&sid)
    .fetch_one(pool)
    .await
    .map_err(err)?;

    // Actividad real por agente: ejecuciones (eventos del runner) + tokens/coste
    let activity_rows: Vec<(String, Option<String>, Option<String>, i64, i64, i64, f64)> = sqlx::query_as(
        "WITH ev AS (
             SELECT l.agent_id,
                    SUM(CASE WHEN l.event_type IN ('task_completed','task_failed','qa_audit_passed','qa_audit_failed') THEN 1 ELSE 0 END) AS runs,
                    SUM(CASE WHEN l.event_type IN ('task_failed','qa_audit_failed') THEN 1 ELSE 0 END) AS failed
             FROM daemon_run_logs l JOIN stories s ON s.id = l.story_id
             WHERE s.sprint_id = ?1 AND l.agent_id IS NOT NULL GROUP BY l.agent_id),
         tk AS (
             SELECT agent_id, SUM(total_tokens) AS tokens, SUM(cost_usd) AS cost FROM token_metrics
             WHERE (sprint_id = ?1 OR story_id IN (SELECT id FROM stories WHERE sprint_id = ?1)) AND agent_id IS NOT NULL
             GROUP BY agent_id),
         ids AS (SELECT agent_id FROM ev UNION SELECT agent_id FROM tk)
         SELECT ids.agent_id, a.name, a.role, COALESCE(ev.runs, 0), COALESCE(ev.failed, 0),
                COALESCE(tk.tokens, 0), COALESCE(tk.cost, 0.0)
         FROM ids LEFT JOIN ev ON ev.agent_id = ids.agent_id LEFT JOIN tk ON tk.agent_id = ids.agent_id
         LEFT JOIN agents a ON a.id = ids.agent_id
         ORDER BY COALESCE(tk.tokens, 0) DESC, COALESCE(ev.runs, 0) DESC",
    )
    .bind(&sid)
    .fetch_all(pool)
    .await
    .map_err(err)?;
    let agent_activity = activity_rows
        .into_iter()
        .map(|(id, name, role, runs, failed, tokens, cost)| AgentActivity {
            agent_name: name.unwrap_or_else(|| id.clone()),
            agent_id: id,
            role: role.unwrap_or_default(),
            runs,
            failed_runs: failed,
            total_tokens: tokens,
            cost_usd: (cost * 100.0).round() / 100.0,
        })
        .collect();

    // Tiempo trabajando / inactivo, solo si hay registros
    let time_rows: Vec<(String, Option<String>, Option<String>, i64, i64)> = sqlx::query_as(
        "SELECT t.agent_id, a.name, a.role,
                COALESCE(SUM(CASE WHEN t.state = 'working' THEN t.duration_seconds END), 0),
                COALESCE(SUM(CASE WHEN t.state = 'idle' THEN t.duration_seconds END), 0)
         FROM agent_time_logs t LEFT JOIN agents a ON a.id = t.agent_id
         WHERE t.sprint_id = ? GROUP BY t.agent_id",
    )
    .bind(&sid)
    .fetch_all(pool)
    .await
    .map_err(err)?;
    let agent_times = time_rows
        .into_iter()
        .map(|(id, name, role, working, idle)| AgentTimeMetric {
            agent_name: name.unwrap_or_else(|| id.clone()),
            agent_id: id,
            role: role.unwrap_or_default(),
            working_seconds: working,
            idle_seconds: idle,
            total_seconds: working + idle,
            utilization_percent: pct(working, working + idle),
        })
        .collect();

    // Intervenciones humanas: rechazos del PO en revisión + observaciones registradas como decisiones
    let po_feedback: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM decisions WHERE category = 'po_feedback' AND story_id IN (SELECT id FROM stories WHERE sprint_id = ?)",
    )
    .bind(&sid)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    let rejected: HashSet<&str> = events
        .iter()
        .filter(|e| e.event_type == "review_rejected")
        .filter_map(|e| e.story_id.as_deref())
        .collect();
    let human_intervention_count = rejected.len() as i64 + po_feedback;
    let autonomous_done = stories.iter().filter(|s| s.status == "done" && !rejected.contains(s.id.as_str())).count() as i64;

    let response = SprintMetricsResponse {
        sprint_id: sid,
        sprint_name,
        status,
        started_at: start.map(fmt_ts),
        ended_at: ended_at.clone(),
        duration_seconds,
        duration_formatted: duration_seconds.map(format_duration),
        capacity_sp: capacity,
        committed_sp,
        completed_sp,
        commitment_reliability_percent: pct(completed_sp, committed_sp),
        completed_stories_count: done_count,
        total_stories_count: stories.len() as i64,
        stories_by_status,
        avg_lead_time_minutes: flow.lead,
        avg_cycle_time_minutes: flow.cycle,
        avg_review_time_minutes: flow.review,
        flow_efficiency_percent: flow_efficiency,
        throughput_stories_per_day: throughput,
        burndown: burn,
        cfd: cfd_series,
        cycle_times: flow.cycle_times,
        quality_funnel: quality_funnel(&events, done_count),
        first_pass_yield_percent: first_pass_yield(&events),
        rework_rate_percent: pct(flow.reworked.len() as i64, stories.len() as i64),
        defect_escape_count: flow.defect_escapes,
        agent_times,
        agent_activity,
        total_tokens_consumed: total_tokens,
        total_cost_usd: (total_cost * 100.0).round() / 100.0,
        tokens_per_story: (done_count > 0).then(|| total_tokens / done_count),
        cost_per_story_usd: (done_count > 0).then(|| ((total_cost / done_count as f64) * 100.0).round() / 100.0),
        autonomous_completion_rate: pct(autonomous_done, done_count),
        human_intervention_count,
        has_flow_history: !transitions.is_empty(),
    };

    Ok(Json(response))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> NaiveDateTime {
        parse_ts(s).unwrap()
    }
    fn story(id: &str, status: &str, sp: i64, created: &str) -> StoryRow {
        StoryRow { id: id.into(), title: id.to_uppercase(), status: status.into(), story_points: sp, created_at: Some(t(created)) }
    }
    fn tr(id: &str, from: Option<&str>, to: &str, at: &str) -> Transition {
        Transition { story_id: id.into(), from_status: from.map(String::from), to_status: to.into(), at: t(at) }
    }
    fn ev(id: &str, ty: &str) -> Event {
        Event { story_id: Some(id.into()), event_type: ty.into() }
    }

    fn sample() -> (Vec<StoryRow>, Vec<Transition>) {
        let stories = vec![
            story("a", "done", 3, "2026-01-01 08:00:00"),
            story("b", "in_progress", 5, "2026-01-01 08:00:00"),
        ];
        let trs = vec![
            tr("a", Some("ready"), "in_progress", "2026-01-01 09:00:00"),
            tr("a", Some("in_progress"), "qa", "2026-01-01 10:00:00"),
            tr("a", Some("qa"), "in_progress", "2026-01-01 10:30:00"), // retrabajo
            tr("a", Some("in_progress"), "review", "2026-01-01 11:00:00"),
            tr("a", Some("review"), "done", "2026-01-01 12:00:00"),
            tr("b", Some("ready"), "in_progress", "2026-01-01 11:00:00"),
        ];
        (stories, trs)
    }

    #[test]
    fn flow_times_come_from_transitions() {
        let (stories, trs) = sample();
        let f = flow_metrics(&stories, &trs);
        assert_eq!(f.lead, Some(240.0)); // 08:00 -> 12:00
        assert_eq!(f.cycle, Some(180.0)); // 09:00 -> 12:00
        assert_eq!(f.review, Some(60.0)); // 11:00 -> 12:00
        assert_eq!(f.cycle_times.len(), 1);
        assert!(f.reworked.contains("a"));
        assert_eq!(f.defect_escapes, 0);
    }

    #[test]
    fn no_transitions_means_no_flow_numbers() {
        let (stories, _) = sample();
        let f = flow_metrics(&stories, &[]);
        assert_eq!((f.lead, f.cycle, f.review), (None, None, None));
    }

    #[test]
    fn burndown_drops_when_done_and_recovers_when_reopened() {
        let (stories, mut trs) = sample();
        trs.push(tr("a", Some("done"), "in_progress", "2026-01-01 13:00:00"));
        let b = burndown(&stories, &trs, t("2026-01-01 08:00:00"), t("2026-01-01 14:00:00"));
        let rem: Vec<i64> = b.iter().map(|p| p.remaining_sp).collect();
        assert_eq!(rem, vec![8, 5, 8]);
        assert_eq!(flow_metrics(&stories, &trs).defect_escapes, 1);
    }

    #[test]
    fn cfd_counts_every_story_once_per_point() {
        let (stories, trs) = sample();
        let c = cfd(&stories, &trs, t("2026-01-01 08:00:00"), t("2026-01-01 12:00:00"));
        assert_eq!(c.len(), CFD_POINTS);
        for p in &c {
            assert_eq!(p.counts.values().sum::<i64>(), 2);
        }
        assert_eq!(c.last().unwrap().counts["done"], 1);
        assert_eq!(c[0].counts["ready"], 2, "antes de la primera transición, ambas estaban en ready");
    }

    #[test]
    fn funnel_and_first_pass_yield_from_events() {
        let events = vec![ev("a", "qa_audit_failed"), ev("a", "qa_audit_passed"), ev("b", "qa_audit_passed"), ev("b", "review_rejected")];
        let f = quality_funnel(&events, 2);
        assert_eq!(f[1].passed, 2);
        assert_eq!(f[1].failed, 1);
        assert_eq!(f[3].failed, 1);
        assert_eq!(f[0].pass_rate_percent, None, "sin datos de implementación no hay porcentaje");
        assert_eq!(first_pass_yield(&events), Some(50.0));
        assert_eq!(first_pass_yield(&[]), None);
    }
}
