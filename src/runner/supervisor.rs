use crate::api::events::{AppEvent, EventBroadcaster};
use crate::db::models::{DaemonRunLog, DaemonState, Story};
use crate::db::repo;
use crate::runner::circuit_breaker::{CircuitBreaker, CircuitBreakerConfig, TripReason};
use crate::runner::dispatcher::RunnerDispatcher;
use sqlx::SqlitePool;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use std::collections::HashSet;
use tokio::sync::RwLock;
use tracing::{error, info, warn};

#[derive(Clone)]
pub struct RunnerSupervisor {
    pool: SqlitePool,
    broadcaster: Option<EventBroadcaster>,
    is_running: Arc<AtomicBool>,
    circuit_breaker: Arc<RwLock<CircuitBreaker>>,
    active_agent_runs: Arc<RwLock<HashSet<String>>>,
    notify: Arc<tokio::sync::Notify>,
}

impl RunnerSupervisor {
    pub fn new(pool: SqlitePool, broadcaster: Option<EventBroadcaster>) -> Self {
        let cb_config = CircuitBreakerConfig::default();
        Self {
            pool,
            broadcaster,
            is_running: Arc::new(AtomicBool::new(false)),
            circuit_breaker: Arc::new(RwLock::new(CircuitBreaker::new(cb_config))),
            active_agent_runs: Arc::new(RwLock::new(HashSet::new())),
            notify: Arc::new(tokio::sync::Notify::new()),
        }
    }

    /// Reactively wakes the supervisor loop immediately (e.g. on incoming webhook or new story)
    pub fn wake(&self) {
        self.notify.notify_one();
    }

    /// Spawns the supervisor loop in the Tokio runtime
    pub fn spawn(self: Arc<Self>) {
        tokio::spawn(async move {
            info!("🚀 [OrqestrAI Daemon] Supervisor loop iniciado");
            crate::runner::sessions::mark_orphans_interrupted(&self.pool).await;
            self.run_loop().await;
        });
    }

    async fn run_loop(&self) {
        loop {
            // Check state in DB
            let daemon_state = match repo::get_daemon_state(&self.pool).await {
                Ok(st) => st,
                Err(e) => {
                    warn!("Error reading daemon state: {}", e);
                    tokio::time::sleep(Duration::from_millis(3000)).await;
                    continue;
                }
            };

            let enabled = daemon_state.is_enabled && !daemon_state.circuit_breaker_tripped;
            self.is_running.store(enabled, Ordering::SeqCst);

            if enabled {
                let current_active_runs = self.active_agent_runs.read().await.len() as i64;
                let _ = repo::update_daemon_heartbeat(&self.pool, current_active_runs).await;
                self.process_active_cycle(&daemon_state).await;
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(1500)) => {}
                    _ = self.notify.notified() => {
                        info!("⚡ [OrqestrAI Daemon] Wake reactivo recibido; ejecutando ciclo inmediato");
                    }
                }
            } else {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(3500)) => {}
                    _ = self.notify.notified() => {}
                }
            }
        }
    }

    async fn process_active_cycle(&self, state: &DaemonState) {
        let current_active_count = self.active_agent_runs.read().await.len();
        if current_active_count >= state.max_parallel_agents as usize {
            return;
        }

        let target_project = if state.autonomy_scope.as_deref() == Some("project") {
            state.target_project_id.as_deref()
        } else {
            None
        };

        // Visibilidad: registrar qué historias esperan por dependencias o aprobación (solo cuando cambia)
        {
            static LAST_GATED: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
            let gated = list_gated_stories(&self.pool, target_project).await;
            let summary = gated.iter().map(|(id, _, why)| format!("{} ({})", id, why)).collect::<Vec<_>>().join("; ");
            let changed = LAST_GATED.lock().map(|mut last| {
                let c = *last != summary;
                *last = summary.clone();
                c
            }).unwrap_or(false);
            if changed && !summary.is_empty() {
                info!("⏸️ [Daemon] {} historia(s) en espera: {}", gated.len(), summary);
                let _ = repo::add_daemon_log(
                    &self.pool, None, None, None, Some("scrum_master"), "stories_gated", "waiting",
                    &format!("{} historia(s) esperan dependencias o aprobación: {}", gated.len(), summary), 0, 0.0,
                ).await;
            }
        }

        // Find candidate stories across active sprints
        let candidate_stories = match self.find_actionable_stories(20, target_project).await {
            Ok(stories) => stories,
            Err(e) => {
                warn!("Error querying actionable stories: {}", e);
                return;
            }
        };

        if candidate_stories.is_empty() {
            return;
        }

        let dispatcher = RunnerDispatcher::new(
            self.pool.clone(),
            self.broadcaster.clone(),
            self.circuit_breaker.clone(),
        );

        let available_slots = (state.max_parallel_agents as usize).saturating_sub(current_active_count);
        let mut slots_claimed = 0;

        for story in candidate_stories {
            if slots_claimed >= available_slots {
                break;
            }

            // Determine developer target
            let dev = match &story.assigned_agent_id {
                Some(aid) => repo::get_agent_by_id(&self.pool, aid).await.ok().flatten(),
                None => match dispatcher.find_developer_for_story(&story).await {
                    Ok(d) => Some(d),
                    Err(_) => None,
                },
            };

            let dev = match dev {
                Some(d) => d,
                None => continue,
            };

            // If story is ready or in_progress, and developer/lead is an MCP terminal agent,
            // skip spawning background worker: MCP client handles it interactively via terminal
            if (story.status == "ready" || story.status == "in_progress")
                && (dev.provider == "mcp"
                    || dev.name.to_lowercase().contains("mcp")
                    || dev.id.to_lowercase().contains("mcp"))
            {
                continue;
            }

            let dev_id = dev.id;

            // Skip if this developer is already actively running a turn in background
            if self.active_agent_runs.read().await.contains(&dev_id) {
                continue;
            }

            // Claim developer slot
            self.active_agent_runs.write().await.insert(dev_id.clone());
            slots_claimed += 1;

            let pool = self.pool.clone();
            let broadcaster = self.broadcaster.clone();
            let cb = self.circuit_breaker.clone();
            let active_agents = self.active_agent_runs.clone();
            let is_running = self.is_running.clone();
            let agent_id = dev_id.clone();
            let story_to_process = story.clone();

            tokio::spawn(async move {
                let disp = RunnerDispatcher::new(pool.clone(), broadcaster.clone(), cb.clone());
                let res = disp.process_story(&story_to_process).await;

                match res {
                    Ok(result) => {
                        info!(
                            "⚡ [Daemon Parallel] Acción ejecutada: {} | Historia: {} ({}) por {}",
                            result.action, story_to_process.id, result.status, agent_id
                        );

                        if result.action.starts_with("awaiting_")
                            || result.action == "wip_limit_held"
                            || result.action == "noop"
                        {
                            // En espera de interacción externa (MCP / PO / límite WIP). No registrar como fallo.
                        } else {
                            let mut circuit = cb.write().await;
                            if let Err(trip) = circuit.record_turn_progress(
                                &story_to_process.id,
                                result.made_progress,
                                result.tokens_used,
                                result.cost_usd,
                                None,
                            ) {
                                Self::trigger_trip(&pool, broadcaster.as_ref(), &is_running, trip).await;
                            }
                        }
                    }
                    Err(err) => {
                        warn!("⚠️ [Daemon Parallel] Error procesando historia {}: {}", story_to_process.id, err);
                        let mut circuit = cb.write().await;
                        if let Err(trip) = circuit.record_turn_progress(
                            &story_to_process.id,
                            false,
                            50,
                            0.0005,
                            Some(&err),
                        ) {
                            Self::trigger_trip(&pool, broadcaster.as_ref(), &is_running, trip).await;
                        }
                    }
                }

                // Release developer slot
                active_agents.write().await.remove(&agent_id);
            });
        }
    }

    pub async fn trigger_trip(
        pool: &SqlitePool,
        broadcaster: Option<&EventBroadcaster>,
        is_running: &AtomicBool,
        reason: TripReason,
    ) {
        error!("🛑 [Daemon Circuit Breaker TRIPPED] {}", reason);
        let reason_str = reason.to_string();

        let _ = repo::trip_circuit_breaker(pool, &reason_str).await;
        let _ = repo::set_daemon_active_task(pool, None, None, None, None).await;
        is_running.store(false, Ordering::SeqCst);

        let _ = repo::add_daemon_log(
            pool,
            None,
            None,
            Some("circuit_breaker"),
            Some("finops_guard"),
            "circuit_breaker_tripped",
            "tripped",
            &reason_str,
            0,
            0.0,
        )
        .await;

        if let Some(bc) = broadcaster {
            bc.broadcast(AppEvent {
                event_type: "daemon_state_changed".to_string(),
                payload: serde_json::json!({
                    "is_enabled": false,
                    "circuit_breaker_tripped": true,
                    "trip_reason": reason_str,
                }),
            });
        }
    }

    async fn find_actionable_stories(&self, limit: i64, target_project_id: Option<&str>) -> Result<Vec<Story>, sqlx::Error> {
        find_actionable_stories(&self.pool, limit, target_project_id).await
    }

    pub async fn handle_trip(&self, reason: TripReason) {
        Self::trigger_trip(&self.pool, self.broadcaster.as_ref(), &self.is_running, reason).await;
    }

    pub async fn toggle_autonomy(
        &self,
        enabled: bool,
        scope: Option<&str>,
        project_id: Option<&str>,
    ) -> Result<DaemonState, sqlx::Error> {
        let state = repo::set_daemon_enabled_with_scope(&self.pool, enabled, scope, project_id).await?;
        self.is_running.store(enabled, Ordering::SeqCst);

        let (event_type, status, msg) = if enabled {
            let scope_desc = match state.autonomy_scope.as_deref() {
                Some("project") => format!(" (Proyecto: {})", state.target_project_id.as_deref().unwrap_or("desconocido")),
                _ => " (Global - Todos los proyectos)".to_string(),
            };
            (
                "autonomy_resumed",
                "resumed",
                format!("▶️ Autonomía iniciada / reanudada por el usuario{}. Supervisor activo.", scope_desc),
            )
        } else {
            (
                "autonomy_paused",
                "paused",
                "⏸️ Autonomía pausada manualmente por el usuario.".to_string(),
            )
        };

        if let Ok(log_entry) = repo::add_daemon_log(
            &self.pool,
            None,
            None,
            Some("user"),
            Some("po"),
            event_type,
            status,
            &msg,
            0,
            0.0,
        )
        .await
        {
            if let Some(bc) = &self.broadcaster {
                bc.broadcast(AppEvent {
                    event_type: "daemon_activity".to_string(),
                    payload: serde_json::json!(log_entry),
                });
            }
        }

        if let Some(bc) = &self.broadcaster {
            bc.broadcast(AppEvent {
                event_type: "daemon_state_changed".to_string(),
                payload: serde_json::json!({
                    "is_enabled": state.is_enabled,
                    "autonomy_scope": state.autonomy_scope,
                    "target_project_id": state.target_project_id,
                    "circuit_breaker_tripped": state.circuit_breaker_tripped,
                    "trip_reason": state.trip_reason,
                }),
            });
        }

        if enabled {
            self.wake();
        }

        Ok(state)
    }

    pub async fn reset_breaker(&self) -> Result<DaemonState, sqlx::Error> {
        {
            let mut cb = self.circuit_breaker.write().await;
            cb.reset();
        }

        let state = repo::reset_circuit_breaker(&self.pool).await?;

        if let Ok(log_entry) = repo::add_daemon_log(
            &self.pool,
            None,
            None,
            Some("circuit_breaker"),
            Some("finops_guard"),
            "circuit_breaker_reset",
            "resumed",
            "🔄 Circuit Breaker restablecido y autonomía reanudada por el usuario.",
            0,
            0.0,
        )
        .await
        {
            if let Some(bc) = &self.broadcaster {
                bc.broadcast(AppEvent {
                    event_type: "daemon_activity".to_string(),
                    payload: serde_json::json!(log_entry),
                });
            }
        }

        if let Some(bc) = &self.broadcaster {
            bc.broadcast(AppEvent {
                event_type: "daemon_state_changed".to_string(),
                payload: serde_json::json!({
                    "is_enabled": state.is_enabled,
                    "circuit_breaker_tripped": false,
                    "trip_reason": null,
                }),
            });
        }

        self.wake();

        Ok(state)
    }

    pub async fn get_status(&self) -> Result<(DaemonState, Vec<DaemonRunLog>), sqlx::Error> {
        let state = repo::get_daemon_state(&self.pool).await?;
        let logs = repo::list_daemon_logs(&self.pool, 50).await?;
        Ok((state, logs))
    }
}

/// Una dependencia (`task_dependencies`) se cumple cuando el prerrequisito ya pasó QA y está integrado
/// en la rama de sprint (`review`) o fue aceptado (`done`). Mismo criterio que `execute_story_with_agent`.
const DEPENDENCY_SATISFIED_STATUSES: &str = "('review', 'done')";

/// Historias que el daemon puede tocar en este ciclo:
/// - de un sprint activo, no bloqueadas y no asignadas a humanos (`user-*`);
/// - **compuerta de dependencias:** una historia que aún no empieza (`backlog`/`ready`) espera a que
///   todos sus prerrequisitos estén en review/done. Las que ya están en curso o en QA siguen;
/// - **compuerta de aprobación:** con el tag `requiere-aprobacion` no empieza hasta que alguien
///   (la persona o el architect vía MCP) agregue el tag `aprobada`;
/// - orden: QA > en curso > ready > backlog; dentro de cada estado, por profundidad en el grafo de
///   dependencias (primero lo que desbloquea a otras) y luego por título.
pub(crate) async fn find_actionable_stories(
    pool: &SqlitePool,
    limit: i64,
    target_project_id: Option<&str>,
) -> Result<Vec<Story>, sqlx::Error> {
    let sql = format!(
        "WITH RECURSIVE chain(sid, depth) AS (
             SELECT dependent_story_id, 1 FROM task_dependencies
             UNION ALL
             SELECT d.dependent_story_id, c.depth + 1
             FROM task_dependencies d JOIN chain c ON d.prerequisite_story_id = c.sid
             WHERE c.depth < 50
         ),
         depth AS (SELECT sid, MAX(depth) AS depth FROM chain GROUP BY sid)
         SELECT s.*
         FROM stories s
         JOIN sprints sp ON s.sprint_id = sp.id
         LEFT JOIN depth dp ON dp.sid = s.id
         WHERE sp.status = 'active'
           AND (? IS NULL OR s.project_id = ?)
           AND s.status IN ('backlog', 'ready', 'in_progress', 'qa', 'review')
           AND s.is_blocked = 0
           AND (s.assigned_agent_id IS NULL OR NOT s.assigned_agent_id LIKE 'user-%')
           AND NOT (s.status IN ('backlog', 'ready') AND EXISTS (
                 SELECT 1 FROM task_dependencies d
                 JOIN stories p ON p.id = d.prerequisite_story_id
                 WHERE d.dependent_story_id = s.id AND p.status NOT IN {sat}))
           AND NOT (s.status IN ('backlog', 'ready')
                 AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') LIKE '%,requiere-aprobacion,%'
                 AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') NOT LIKE '%,aprobada,%')
           AND NOT (s.status IN ('backlog', 'ready')
                 AND EXISTS (SELECT 1 FROM tasks t WHERE t.story_id = s.id)
                 AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') LIKE '%,revisar-plan,%'
                 AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') NOT LIKE '%,plan-aprobado,%')
         ORDER BY CASE s.status
             WHEN 'review' THEN 1
             WHEN 'qa' THEN 2
             WHEN 'in_progress' THEN 3
             WHEN 'ready' THEN 4
             WHEN 'backlog' THEN 5
             ELSE 6 END ASC,
             IFNULL(dp.depth, 0) ASC,
             s.title ASC
         LIMIT ?",
        sat = DEPENDENCY_SATISFIED_STATUSES
    );
    sqlx::query_as::<_, Story>(&sql)
        .bind(target_project_id)
        .bind(target_project_id)
        .bind(limit)
        .fetch_all(pool)
        .await
}

/// Historias del sprint activo que hoy esperan por una compuerta (para logs y diagnóstico).
pub(crate) async fn list_gated_stories(
    pool: &SqlitePool,
    target_project_id: Option<&str>,
) -> Vec<(String, String, String)> {
    let sql = format!(
        "SELECT s.id, s.title,
                CASE WHEN EXISTS (SELECT 1 FROM task_dependencies d JOIN stories p ON p.id = d.prerequisite_story_id
                                  WHERE d.dependent_story_id = s.id AND p.status NOT IN {sat})
                     THEN 'dependencias: ' || (SELECT GROUP_CONCAT(p.id) FROM task_dependencies d JOIN stories p ON p.id = d.prerequisite_story_id
                                               WHERE d.dependent_story_id = s.id AND p.status NOT IN {sat})
                     WHEN (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') LIKE '%,requiere-aprobacion,%'
                          AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') NOT LIKE '%,aprobada,%'
                     THEN 'esperando tag aprobada'
                     ELSE 'esperando tag plan-aprobado' END
         FROM stories s JOIN sprints sp ON sp.id = s.sprint_id
         WHERE sp.status = 'active'
           AND (? IS NULL OR s.project_id = ?)
           AND s.status IN ('backlog', 'ready') AND s.is_blocked = 0
           AND (s.assigned_agent_id IS NULL OR NOT s.assigned_agent_id LIKE 'user-%')
           AND (EXISTS (SELECT 1 FROM task_dependencies d JOIN stories p ON p.id = d.prerequisite_story_id
                        WHERE d.dependent_story_id = s.id AND p.status NOT IN {sat})
                OR ((',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') LIKE '%,requiere-aprobacion,%'
                    AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') NOT LIKE '%,aprobada,%')
                OR (EXISTS (SELECT 1 FROM tasks t WHERE t.story_id = s.id)
                    AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') LIKE '%,revisar-plan,%'
                    AND (',' || REPLACE(IFNULL(s.tags, ''), ' ', '') || ',') NOT LIKE '%,plan-aprobado,%'))
         ORDER BY s.title",
        sat = DEPENDENCY_SATISFIED_STATUSES
    );
    sqlx::query_as::<_, (String, String, String)>(&sql)
        .bind(target_project_id)
        .bind(target_project_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
}

#[cfg(test)]
mod gating_tests {
    use super::*;

    async fn db() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for q in [
            "INSERT INTO projects (id, name, slug, description, methodology) VALUES ('p1','N','n','','scrum')",
            "INSERT INTO sprints (id, project_id, name, status) VALUES ('sp1','p1','Sprint 4','active')",
        ] {
            sqlx::query(q).execute(&pool).await.unwrap();
        }
        pool
    }

    async fn story(pool: &SqlitePool, id: &str, title: &str, status: &str, tags: &str) {
        sqlx::query("INSERT INTO stories (id, project_id, sprint_id, title, status, tags) VALUES (?, 'p1', 'sp1', ?, ?, ?)")
            .bind(id).bind(title).bind(status).bind(tags).execute(pool).await.unwrap();
    }

    async fn dep(pool: &SqlitePool, pre: &str, dependent: &str) {
        sqlx::query("INSERT INTO task_dependencies (id, project_id, prerequisite_story_id, dependent_story_id, condition_kind) VALUES (?, 'p1', ?, ?, 'qa_passed')")
            .bind(format!("dep-{}-{}", pre, dependent)).bind(pre).bind(dependent).execute(pool).await.unwrap();
    }

    async fn ids(pool: &SqlitePool) -> Vec<String> {
        find_actionable_stories(pool, 50, None).await.unwrap().into_iter().map(|s| s.id).collect()
    }

    async fn set(pool: &SqlitePool, id: &str, status: &str) {
        sqlx::query("UPDATE stories SET status = ? WHERE id = ?").bind(status).bind(id).execute(pool).await.unwrap();
    }

    #[tokio::test]
    async fn dependencies_gate_and_order() {
        let pool = db().await;
        // Títulos al revés del orden deseado: el alfabético pondría primero 05c
        story(&pool, "ent", "S3-ENT", "ready", "").await;
        story(&pool, "e", "S3-05e", "ready", "").await;
        story(&pool, "a", "S3-05a", "ready", "").await;
        story(&pool, "c", "S3-05c", "ready", "").await;
        story(&pool, "x", "S3-00 sin dependencias", "ready", "").await;
        dep(&pool, "ent", "e").await;
        dep(&pool, "e", "a").await;
        dep(&pool, "a", "c").await;
        dep(&pool, "e", "c").await;

        assert_eq!(ids(&pool).await, vec!["x", "ent"], "solo lo que no espera a nadie");
        set(&pool, "ent", "in_progress").await;
        assert_eq!(ids(&pool).await, vec!["ent", "x"], "en curso primero; 05e sigue esperando");
        set(&pool, "ent", "qa").await;
        assert_eq!(ids(&pool).await, vec!["ent", "x"], "QA no basta: debe estar integrada (review)");
        set(&pool, "ent", "review").await;
        // 'review' sigue siendo procesable (gate del Scrum Master) y va primero; ya desbloquea a 05e
        assert_eq!(ids(&pool).await, vec!["ent", "x", "e"], "review procesable y primero; 05e desbloqueada");
        set(&pool, "ent", "done").await;
        assert_eq!(ids(&pool).await, vec!["x", "e"]);
        set(&pool, "e", "done").await;
        assert_eq!(ids(&pool).await, vec!["x", "a"], "05c necesita 05a y 05e");
        set(&pool, "a", "review").await;
        assert_eq!(ids(&pool).await, vec!["a", "x", "c"], "05a en review ya satisface a 05c");

        // si un prerrequisito vuelve de review (rechazo humano), lo dependiente que no empezó espera de nuevo
        set(&pool, "a", "ready").await;
        assert_eq!(ids(&pool).await, vec!["x", "a"]);
        // pero lo que ya estaba en curso no se interrumpe
        set(&pool, "c", "in_progress").await;
        assert_eq!(ids(&pool).await, vec!["c", "x", "a"]);

        let gated = list_gated_stories(&pool, None).await;
        assert!(gated.is_empty(), "{:?}", gated);
        set(&pool, "c", "ready").await;
        let gated = list_gated_stories(&pool, None).await;
        assert_eq!(gated.len(), 1);
        assert!(gated[0].2.contains("dependencias: a"), "{:?}", gated);
    }

    #[tokio::test]
    async fn plan_review_gate() {
        let pool = db().await;
        story(&pool, "p", "S4-01 con revisión de plan", "ready", "revisar-plan").await;
        story(&pool, "q", "S4-02 normal", "ready", "").await;
        assert_eq!(ids(&pool).await, vec!["p", "q"], "sin tareas, se despacha para que el Tech Lead planifique");
        sqlx::query("INSERT INTO tasks (id, story_id, title, status) VALUES ('t1', 'p', 'T1. algo', 'todo')").execute(&pool).await.unwrap();
        assert_eq!(ids(&pool).await, vec!["q"], "planificada y sin aprobar: espera");
        assert_eq!(list_gated_stories(&pool, None).await[0].2, "esperando tag plan-aprobado");
        sqlx::query("UPDATE stories SET tags = 'revisar-plan, plan-aprobado' WHERE id = 'p'").execute(&pool).await.unwrap();
        assert_eq!(ids(&pool).await, vec!["p", "q"], "aprobada por el arquitecto: arranca");
    }

    #[tokio::test]
    async fn approval_gate_by_tag() {
        let pool = db().await;
        story(&pool, "b2", "S3-05b2", "ready", "refinement, requiere-aprobacion").await;
        story(&pool, "ok", "S3-05b3", "ready", "refinement").await;
        story(&pool, "pre", "S3-05x requiere-aprobacionxx", "ready", "requiere-aprobacionxx").await; // no es el tag exacto
        assert_eq!(ids(&pool).await, vec!["ok", "pre"]);
        assert_eq!(list_gated_stories(&pool, None).await[0].2, "esperando tag aprobada");
        sqlx::query("UPDATE stories SET tags = 'refinement, requiere-aprobacion, aprobada' WHERE id = 'b2'").execute(&pool).await.unwrap();
        assert_eq!(ids(&pool).await, vec!["b2", "ok", "pre"], "liberada por el tag aprobada");
        // ya en curso, la compuerta no aplica aunque se quite 'aprobada'
        sqlx::query("UPDATE stories SET status = 'in_progress', tags = 'requiere-aprobacion' WHERE id = 'b2'").execute(&pool).await.unwrap();
        assert!(ids(&pool).await.contains(&"b2".to_string()));
    }
}

#[cfg(test)]
mod gating_dry_run {
    use super::*;
    /// `cargo test --release --bin orqestrai gating_dry_run -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn sprint_start_order() {
        let pool = SqlitePool::connect("sqlite://orqestrai.db?mode=ro").await.unwrap();
        println!("ARRANCAN:");
        for s in find_actionable_stories(&pool, 50, None).await.unwrap() { println!("  {:<12} {}", s.status, s.title.chars().take(70).collect::<String>()); }
        println!("ESPERAN:");
        for (_, t, why) in list_gated_stories(&pool, None).await { println!("  {} ← {}", t.chars().take(55).collect::<String>(), why); }
    }
}
