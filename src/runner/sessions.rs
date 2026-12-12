//! Sesiones de CLI de agente reanudables.
//!
//! Cada turno de desarrollo con Claude Code se lanza con un id de sesión propio (`--session-id`) que se
//! guarda en `agent_sessions`. Si el proceso de OrqestrAI muere a mitad del turno (reinicio, caída del
//! equipo), al arrancar de nuevo esa sesión pasa a `interrupted`, y el siguiente turno de la misma tarea
//! la retoma con `--resume` en lugar de repetir el trabajo desde cero.

use sqlx::SqlitePool;
use tracing::{info, warn};

/// Cuántas veces se puede reanudar una misma tarea antes de empezar de cero.
pub const MAX_RESUMES: i64 = 2;
/// Una sesión interrumpida hace más de esto ya no se reanuda (el contexto del CLI puede no existir).
pub const RESUME_WINDOW_HOURS: i64 = 48;

/// `task_id` con que se registran los turnos de auditoría de QA (no se reanudan).
pub const QA_AUDIT_TASK: &str = "qa-audit";

/// Cómo arrancar el CLI del agente en este turno.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionPlan {
    /// Sesión nueva con este id.
    New(String),
    /// Retomar esta sesión interrumpida.
    Resume(String),
    /// Sin seguimiento de sesión (CLI sin soporte, p. ej. agy).
    None,
}

impl SessionPlan {
    pub fn id(&self) -> Option<&str> {
        match self {
            SessionPlan::New(id) | SessionPlan::Resume(id) => Some(id),
            SessionPlan::None => None,
        }
    }
}

fn pid_alive(pid: i64) -> bool {
    if pid <= 0 {
        return false;
    }
    #[cfg(unix)]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Al arrancar el runner: las sesiones `running` cuyo proceso dueño ya no existe se marcan `interrupted`.
/// Las de otro proceso de OrqestrAI vivo (p. ej. `serve` y `daemon` a la vez) no se tocan.
pub async fn mark_orphans_interrupted(pool: &SqlitePool) -> u64 {
    let me = std::process::id() as i64;
    let rows: Vec<(String, i64)> = sqlx::query_as("SELECT id, owner_pid FROM agent_sessions WHERE status = 'running'")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let mut n = 0;
    for (id, pid) in rows {
        if pid == me || pid_alive(pid) {
            continue;
        }
        let r = sqlx::query(
            "UPDATE agent_sessions SET status = 'interrupted', ended_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
             WHERE id = ? AND status = 'running'",
        )
        .bind(&id)
        .execute(pool)
        .await;
        if matches!(r, Ok(ref x) if x.rows_affected() > 0) {
            n += 1;
        }
    }
    if n > 0 {
        info!("♻️ [Sesiones] {} turno(s) de agente quedaron a medias en el arranque anterior; se reanudarán", n);
    }
    n
}

/// Decide si el turno de esta tarea retoma una sesión interrumpida o abre una nueva.
pub async fn plan_for_task(pool: &SqlitePool, story_id: &str, task_id: &str, agent_id: &str, working_dir: &str) -> SessionPlan {
    let prev: Option<(String, i64)> = sqlx::query_as(
        "SELECT id, resume_count FROM agent_sessions
         WHERE story_id = ? AND task_id = ? AND agent_id = ? AND working_dir = ? AND cli = 'claude'
           AND status = 'interrupted'
           AND ended_at >= strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?)
         ORDER BY started_at DESC LIMIT 1",
    )
    .bind(story_id)
    .bind(task_id)
    .bind(agent_id)
    .bind(working_dir)
    .bind(format!("-{} hours", RESUME_WINDOW_HOURS))
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();
    match prev {
        Some((id, count)) if count < MAX_RESUMES => SessionPlan::Resume(id),
        _ => SessionPlan::New(uuid::Uuid::new_v4().to_string()),
    }
}

/// Con qué trabajó el agente en este turno: queda en la sesión para la retrospectiva.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TurnContext {
    pub role: String,
    pub model: Option<String>,
    /// Versión vigente de las reglas del rol (`project_role_versions`).
    pub role_version: Option<i64>,
    pub agent_revision_id: Option<String>,
    /// CLI que ejecuta el turno: `claude` o `agy`.
    pub cli: String,
}

impl TurnContext {
    pub async fn for_agent(pool: &SqlitePool, agent: &crate::db::models::Agent, cli: &str) -> Self {
        TurnContext {
            role: agent.role.clone(),
            model: Some(agent.model_name.clone()).filter(|m| !m.trim().is_empty()),
            role_version: crate::retro::role_versions::current_version(pool, &agent.role).await,
            agent_revision_id: agent.current_revision_id.clone(),
            cli: cli.to_string(),
        }
    }
}

/// Registra el inicio del turno y devuelve el id con que se cierra. En una reanudación, la misma fila
/// vuelve a `running`. Un CLI sin sesiones (`SessionPlan::None`) también queda registrado, con un id
/// propio que no se reanuda nunca.
pub async fn start(
    pool: &SqlitePool,
    plan: &SessionPlan,
    story_id: &str,
    task_id: &str,
    agent_id: &str,
    working_dir: &str,
    ctx: &TurnContext,
) -> String {
    let pid = std::process::id() as i64;
    let app_version = env!("CARGO_PKG_VERSION");
    let (id, res) = match plan {
        SessionPlan::Resume(id) => (
            id.clone(),
            sqlx::query(
                "UPDATE agent_sessions SET status = 'running', owner_pid = ?, resume_count = resume_count + 1, ended_at = NULL,
                     role = ?, model = ?, role_version = ?, agent_revision_id = ?, app_version = ?
                 WHERE id = ?",
            )
            .bind(pid)
            .bind(&ctx.role)
            .bind(&ctx.model)
            .bind(ctx.role_version)
            .bind(&ctx.agent_revision_id)
            .bind(app_version)
            .bind(id)
            .execute(pool)
            .await,
        ),
        SessionPlan::New(_) | SessionPlan::None => {
            let (id, cli) = match plan {
                SessionPlan::New(id) => (id.clone(), "claude".to_string()),
                _ => (format!("turn-{}", uuid::Uuid::new_v4()), if ctx.cli.is_empty() { "other".into() } else { ctx.cli.clone() }),
            };
            let r = sqlx::query(
                "INSERT INTO agent_sessions (id, story_id, task_id, agent_id, cli, working_dir, owner_pid,
                     role, model, role_version, agent_revision_id, app_version)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&id)
            .bind(story_id)
            .bind(task_id)
            .bind(agent_id)
            .bind(&cli)
            .bind(working_dir)
            .bind(pid)
            .bind(&ctx.role)
            .bind(&ctx.model)
            .bind(ctx.role_version)
            .bind(&ctx.agent_revision_id)
            .bind(app_version)
            .execute(pool)
            .await;
            (id, r)
        }
    };
    if let Err(e) = res {
        warn!("[Sesiones] No se pudo registrar la sesión del agente: {}", e);
    }
    id
}

/// Cierra el turno: `completed` si el CLI salió con 0, `failed` en otro caso.
pub async fn finish(pool: &SqlitePool, session_id: &str, exit_code: i32) {
    let status = if exit_code == 0 { "completed" } else { "failed" };
    let _ = sqlx::query(
        "UPDATE agent_sessions SET status = ?, exit_code = ?, ended_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?",
    )
    .bind(status)
    .bind(exit_code)
    .bind(session_id)
    .execute(pool)
    .await;
}

/// La sesión no se pudo reanudar (el CLI ya no la tiene): no se vuelve a intentar.
pub async fn abandon(pool: &SqlitePool, session_id: &str) {
    let _ = sqlx::query(
        "UPDATE agent_sessions SET status = 'abandoned', ended_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?",
    )
    .bind(session_id)
    .execute(pool)
    .await;
}

/// Prompt del turno reanudado: el CLI ya tiene el contexto completo de la conversación.
pub fn resume_prompt(task_title: &str) -> String {
    format!(
        "El orquestador se reinició y tu turno anterior se interrumpió antes de terminar. Continúa la tarea \
         «{}» desde donde la dejaste: revisa con `git status` y `git log` qué quedó hecho, termina lo que falte, \
         ejecuta las pruebas de los archivos tocados y haz `git commit`. Sigue las mismas reglas de antes. \
         Al terminar, resume qué archivos cambiaste, el hash del commit y el resultado de las pruebas.",
        task_title
    )
}

/// ¿El CLI rechazó la reanudación porque la sesión ya no existe?
pub fn resume_not_found(stdout: &str, stderr: &str) -> bool {
    let s = format!("{}\n{}", stdout, stderr).to_lowercase();
    s.contains("no conversation found") || s.contains("session not found") || s.contains("no session found")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn db() -> SqlitePool {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("INSERT INTO projects (id, name, slug, description, methodology) VALUES ('p', 'P', 'p', '', 'scrum')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO stories (id, project_id, title, status) VALUES ('s1', 'p', 'S', 'in_progress')")
            .execute(&pool)
            .await
            .unwrap();
        pool
    }

    fn ctx() -> TurnContext {
        TurnContext { role: "developer".into(), model: Some("opus".into()), role_version: Some(1), agent_revision_id: None, cli: "claude".into() }
    }

    async fn status(pool: &SqlitePool, id: &str) -> String {
        sqlx::query_scalar("SELECT status FROM agent_sessions WHERE id = ?").bind(id).fetch_one(pool).await.unwrap()
    }

    #[tokio::test]
    async fn interrupted_turn_is_resumed_then_capped() {
        let pool = db().await;
        // Turno nuevo
        let plan = plan_for_task(&pool, "s1", "t1", "a1", "/wt").await;
        let SessionPlan::New(id) = plan.clone() else { panic!("esperaba sesión nueva") };
        start(&pool, &plan, "s1", "t1", "a1", "/wt", &ctx()).await;

        // El proceso dueño "muere": simulamos un pid que no existe
        sqlx::query("UPDATE agent_sessions SET owner_pid = 999999 WHERE id = ?").bind(&id).execute(&pool).await.unwrap();
        assert_eq!(mark_orphans_interrupted(&pool).await, 1);
        assert_eq!(status(&pool, &id).await, "interrupted");

        // Otra tarea u otro worktree no la reanudan
        assert!(matches!(plan_for_task(&pool, "s1", "t2", "a1", "/wt").await, SessionPlan::New(_)));
        assert!(matches!(plan_for_task(&pool, "s1", "t1", "a1", "/otro").await, SessionPlan::New(_)));

        // Misma tarea: se reanuda hasta MAX_RESUMES veces
        for _ in 0..MAX_RESUMES {
            let plan = plan_for_task(&pool, "s1", "t1", "a1", "/wt").await;
            assert_eq!(plan, SessionPlan::Resume(id.clone()));
            start(&pool, &plan, "s1", "t1", "a1", "/wt", &ctx()).await;
            assert_eq!(status(&pool, &id).await, "running");
            sqlx::query("UPDATE agent_sessions SET owner_pid = 999999 WHERE id = ?").bind(&id).execute(&pool).await.unwrap();
            mark_orphans_interrupted(&pool).await;
        }
        assert!(matches!(plan_for_task(&pool, "s1", "t1", "a1", "/wt").await, SessionPlan::New(_)));
    }

    #[tokio::test]
    async fn finished_or_live_sessions_are_not_resumed() {
        let pool = db().await;
        let plan = plan_for_task(&pool, "s1", "t1", "a1", "/wt").await;
        start(&pool, &plan, "s1", "t1", "a1", "/wt", &ctx()).await;
        let id = plan.id().unwrap().to_string();

        // Proceso vivo (este mismo): no es huérfana
        assert_eq!(mark_orphans_interrupted(&pool).await, 0);
        assert_eq!(status(&pool, &id).await, "running");

        finish(&pool, &id, 1).await;
        assert_eq!(status(&pool, &id).await, "failed");
        assert!(matches!(plan_for_task(&pool, "s1", "t1", "a1", "/wt").await, SessionPlan::New(_)));
    }

    #[tokio::test]
    async fn every_turn_records_its_context() {
        let pool = db().await;
        let agent = crate::db::models::Agent {
            id: "a1".into(), project_id: None, name: "Dev".into(), role: "developer".into(), provider: "anthropic".into(),
            model_name: "claude-opus".into(), status: "active".into(), current_task_id: None, system_prompt: None,
            owner_id: None, slug: None, current_revision_id: Some("rev-1".into()), created_at: None,
        };
        let ctx = TurnContext::for_agent(&pool, &agent, "agy").await;
        assert_eq!(ctx.role_version, Some(1));
        // CLI sin sesiones: se registra igual, con un id propio
        let id = start(&pool, &SessionPlan::None, "s1", "t1", "a1", "/wt", &ctx).await;
        assert!(id.starts_with("turn-"));
        let row: (String, String, Option<String>, Option<i64>, Option<String>, Option<String>) = sqlx::query_as(
            "SELECT cli, role, model, role_version, agent_revision_id, app_version FROM agent_sessions WHERE id = ?",
        )
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(row, ("agy".into(), "developer".into(), Some("claude-opus".into()), Some(1), Some("rev-1".into()), Some(env!("CARGO_PKG_VERSION").into())));
        // y nunca se reanuda (no es de claude)
        sqlx::query("UPDATE agent_sessions SET owner_pid = 999999 WHERE id = ?").bind(&id).execute(&pool).await.unwrap();
        mark_orphans_interrupted(&pool).await;
        assert!(matches!(plan_for_task(&pool, "s1", "t1", "a1", "/wt").await, SessionPlan::New(_)));
    }

    #[test]
    fn detects_missing_session() {
        assert!(resume_not_found("", "Error: No conversation found with session ID: abc"));
        assert!(!resume_not_found("ok", ""));
    }
}
