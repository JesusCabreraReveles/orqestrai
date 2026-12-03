//! Sprint Planning por el agente Tech Lead.
//!
//! El Tech Lead (con su prompt y su contexto importado) lee la historia, los criterios, los invariantes y el
//! código del repo (solo lectura) y devuelve el desglose en JSON:
//!
//! ```json
//! {"tasks": ["..."], "non_dev": [{"owner": "architect", "item": "..."}], "notes": "..."}
//! ```
//!
//! - `tasks`: trabajo del desarrollador; se crean como tareas de la historia.
//! - `non_dev`: lo que no es trabajo del desarrollador (aprobaciones del arquitecto, validaciones del PO…);
//!   se registra como decisión para que nadie lo marque como tarea hecha.
//!
//! Si el agente no está disponible o no devuelve un plan válido, el llamador usa el desglose mecánico.

use crate::db::models::{Agent, Story};
use crate::db::repo;
use crate::runner::agent_spawner::AgentSpawner;
use crate::runner::git_flow;
use serde::Deserialize;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

pub const MAX_TASKS: usize = 15;
/// Con este tag la historia espera, tras el desglose, a que el arquitecto ponga `plan-aprobado`.
pub const REVIEW_PLAN_TAG: &str = "revisar-plan";
pub const PLAN_APPROVED_TAG: &str = "plan-aprobado";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NonDevItem {
    pub owner: String,
    pub item: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub tasks: Vec<String>,
    pub non_dev: Vec<NonDevItem>,
    pub notes: String,
}

#[derive(Deserialize)]
struct RawPlan {
    #[serde(default)]
    tasks: Vec<serde_json::Value>,
    #[serde(default)]
    non_dev: Vec<NonDevItem>,
    #[serde(default)]
    notes: Option<String>,
}

pub fn has_tag(tags: Option<&str>, tag: &str) -> bool {
    tags.unwrap_or("").split(',').any(|t| t.trim().eq_ignore_ascii_case(tag))
}

/// La historia pide revisión del plan y todavía no está aprobado.
pub fn plan_review_pending(story: &Story) -> bool {
    plan_review_pending_tags(story.tags.as_deref())
}

pub fn plan_review_pending_tags(tags: Option<&str>) -> bool {
    has_tag(tags, REVIEW_PLAN_TAG) && !has_tag(tags, PLAN_APPROVED_TAG)
}

pub fn plan_prompt(story: &Story, invariants_block: &str, repo_name: Option<&str>, test_instructions: Option<&str>) -> String {
    format!(
        "Eres el Tech Lead del equipo. Tarea: SPRINT PLANNING de UNA historia. Desglósala en tareas técnicas para el \
         desarrollador. NO implementes nada: no modifiques archivos, no hagas commits ni cambies de rama (cualquier \
         cambio se descarta). Puedes leer el código del repositorio{repo} para planificar sobre lo que existe.\n\n\
         HISTORIA: {title}\n\
         DESCRIPCIÓN:\n{desc}\n\n\
         CRITERIOS DE ACEPTACIÓN:\n{ac}\n\n\
         {inv}\
         {tests}\
         REGLAS DEL DESGLOSE:\n\
         1. Cada tarea es un paso concreto y verificable del DESARROLLADOR (qué archivos o módulos, qué cambia). Entre 2 y {max}.\n\
         2. Cubre todos los criterios. Incluye las pruebas como parte de las tareas o como tarea propia.\n\
         3. Lo que NO es trabajo del desarrollador (que el arquitecto apruebe un diseño, que el PO valide algo, \
            esperar a otra historia) va en `non_dev` con su responsable (`architect`, `po`, `tech_lead` u `otro`), \
            nunca como tarea.\n\
         4. Respeta los invariantes; si la historia obliga a romper uno, dilo en `notes`.\n\
         5. Termina tu respuesta con UN bloque ```json exactamente con esta forma:\n\
         ```json\n\
         {{\"tasks\": [\"T1. ...\", \"T2. ...\"], \"non_dev\": [{{\"owner\": \"architect\", \"item\": \"...\"}}], \"notes\": \"...\"}}\n\
         ```",
        repo = repo_name.map(|r| format!(" `{}`", r)).unwrap_or_default(),
        title = story.title,
        desc = story.description.as_deref().unwrap_or("(sin descripción)"),
        ac = story.acceptance_criteria.as_deref().unwrap_or("(sin criterios)"),
        inv = invariants_block,
        tests = test_instructions
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| format!("ENTORNO DE PRUEBA DEL REPO:\n{}\n\n", t))
            .unwrap_or_default(),
        max = MAX_TASKS,
    )
}

/// Extrae el plan del último bloque JSON de la respuesta del agente.
pub fn parse_plan(output: &str) -> Option<Plan> {
    let mut candidates: Vec<&str> = Vec::new();
    let mut rest = output;
    while let Some(start) = rest.find("```json") {
        let after = &rest[start + 7..];
        let Some(end) = after.find("```") else { break };
        candidates.push(&after[..end]);
        rest = &after[end + 3..];
    }
    if candidates.is_empty() {
        // Sin bloque: probar con el último objeto {...} de la salida
        let (s, e) = (output.rfind("{\"tasks\"")?, output.rfind('}')?);
        if e > s {
            candidates.push(&output[s..=e]);
        }
    }
    for raw in candidates.into_iter().rev() {
        let Ok(p) = serde_json::from_str::<RawPlan>(raw.trim()) else { continue };
        let tasks: Vec<String> = p
            .tasks
            .iter()
            .filter_map(|t| match t {
                serde_json::Value::String(s) => Some(s.clone()),
                serde_json::Value::Object(o) => o.get("title").and_then(|v| v.as_str()).map(String::from),
                _ => None,
            })
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .take(MAX_TASKS)
            .collect();
        if tasks.is_empty() {
            continue;
        }
        let non_dev = p
            .non_dev
            .into_iter()
            .filter(|n| !n.item.trim().is_empty())
            .collect();
        return Some(Plan { tasks, non_dev, notes: p.notes.unwrap_or_default().trim().to_string() });
    }
    None
}

/// Ejecuta al Tech Lead en `working_dir` y descarta cualquier cambio que haga allí.
/// Devuelve el plan (si lo hubo) y los tokens consumidos.
pub async fn run_planner(
    pool: &SqlitePool,
    tech_lead: &Agent,
    story: &Story,
    working_dir: Option<&Path>,
    repo_name: Option<&str>,
) -> (Option<Plan>, i64, String) {
    let test_instructions: Option<String> = match repo_name {
        Some(name) => sqlx::query_scalar::<_, Option<String>>(
            "SELECT test_instructions FROM project_repositories WHERE project_id = ? AND name = ? LIMIT 1",
        )
        .bind(&story.project_id)
        .bind(name)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten(),
        None => None,
    };
    let prompt = format!(
        "{}{}",
        repo::build_agent_imported_context(pool, &tech_lead.id).await,
        plan_prompt(
            story,
            &crate::containment::governance::active_prompt_block(pool, &story.project_id, false).await,
            repo_name,
            test_instructions.as_deref(),
        )
    );

    let before = match working_dir {
        Some(d) => git_flow::head_commit(d).await.ok(),
        None => None,
    };
    let wd = working_dir.map(|d| d.to_string_lossy().into_owned());
    let exec = AgentSpawner::run_agent_prompt(tech_lead, &prompt, wd.as_deref(), "Sprint Planning").await;

    // El planificador no puede modificar el repositorio
    if let (Some(d), Some(b)) = (working_dir, before.as_deref()) {
        let after = git_flow::head_commit(d).await.unwrap_or_default();
        if after != b || git_flow::is_dirty(d).await.unwrap_or(false) {
            let _ = git_flow::restore_to(d, b).await;
        }
    }

    match exec {
        Ok(out) => {
            let plan = if out.exit_code == 0 { parse_plan(&out.stdout) } else { None };
            let why = if plan.is_some() {
                String::new()
            } else {
                format!("el Tech Lead no devolvió un plan válido (exit {})", out.exit_code)
            };
            (plan, out.tokens_estimated, why)
        }
        Err(e) => (None, 0, format!("no se pudo ejecutar al Tech Lead: {}", e)),
    }
}

/// Crea las tareas del plan y registra lo que no es trabajo del desarrollador como decisión.
pub async fn apply_plan(pool: &SqlitePool, story: &Story, plan: &Plan, dev_id: Option<&str>, tech_lead: &Agent) -> Result<usize, String> {
    for title in &plan.tasks {
        let task_id = format!("task-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        repo::create_task(pool, &task_id, &story.id, title, dev_id)
            .await
            .map_err(|e| e.to_string())?;
    }
    if !plan.non_dev.is_empty() || !plan.notes.is_empty() {
        let items: Vec<String> = plan.non_dev.iter().map(|n| format!("- [{}] {}", n.owner, n.item)).collect();
        let context = format!(
            "Desglose del Tech Lead para '{}'. Puntos que NO son tareas del desarrollador:\n{}{}",
            story.title,
            if items.is_empty() { "(ninguno)".to_string() } else { items.join("\n") },
            if plan.notes.is_empty() { String::new() } else { format!("\n\nNotas: {}", plan.notes) }
        );
        let _ = repo::record_decision(
            pool,
            &format!("dec-{}", &uuid::Uuid::new_v4().to_string()[..8]),
            &story.project_id,
            Some(&story.id),
            &format!("Plan del Tech Lead: {}", story.title),
            "local_trace",
            &context,
            &format!("{} tareas para el desarrollador; {} puntos fuera del desarrollo.", plan.tasks.len(), plan.non_dev.len()),
            None,
            "agent",
            &tech_lead.id,
        )
        .await;
    }
    Ok(plan.tasks.len())
}

/// Worktree temporal y desacoplado del repo en `git_ref` (la rama del sprint) para que el planificador
/// lea el código integrado sin tocar la carpeta de trabajo de la persona ni la rama que tenga abierta.
/// Se elimina con `remove_temp_worktree`.
pub async fn temp_worktree(repo_path: &Path, git_ref: &str) -> Option<PathBuf> {
    if !repo_path.join(".git").exists() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("orq-plan-{}", &uuid::Uuid::new_v4().to_string()[..8]));
    let d = dir.to_string_lossy().into_owned();
    git_flow::git(repo_path, &["worktree", "add", "--detach", &d, git_ref]).await.ok()?;
    Some(dir)
}

pub async fn remove_temp_worktree(repo_path: &Path, dir: &Path) {
    let d = dir.to_string_lossy().into_owned();
    let _ = git_flow::git(repo_path, &["worktree", "remove", "--force", &d]).await;
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_last_json_block() {
        let out = "Análisis...\n```json\n{\"tasks\": [\"viejo\"]}\n```\nRevisé de nuevo.\n```json\n{\"tasks\": [\"T1. Modelo\", {\"title\": \"T2. Endpoint\"}, \"  \"], \"non_dev\": [{\"owner\": \"architect\", \"item\": \"Aprobar diseño\"}], \"notes\": \"ojo con 049\"}\n```";
        let p = parse_plan(out).unwrap();
        assert_eq!(p.tasks, vec!["T1. Modelo", "T2. Endpoint"]);
        assert_eq!(p.non_dev[0].owner, "architect");
        assert_eq!(p.notes, "ojo con 049");
    }

    #[test]
    fn parses_bare_object_and_rejects_empty() {
        assert_eq!(parse_plan("bla {\"tasks\": [\"T1. x\"]} fin").unwrap().tasks, vec!["T1. x"]);
        assert!(parse_plan("```json\n{\"tasks\": []}\n```").is_none());
        assert!(parse_plan("sin plan").is_none());
        assert!(parse_plan("```json\n{no es json}\n```").is_none());
    }

    #[test]
    fn caps_number_of_tasks() {
        let many: Vec<String> = (0..40).map(|i| format!("\"T{}\"", i)).collect();
        let out = format!("```json\n{{\"tasks\": [{}]}}\n```", many.join(","));
        assert_eq!(parse_plan(&out).unwrap().tasks.len(), MAX_TASKS);
    }

    #[test]
    fn review_gate_tags() {
        assert!(!plan_review_pending_tags(None));
        assert!(plan_review_pending_tags(Some("refinement, revisar-plan")));
        assert!(!plan_review_pending_tags(Some("revisar-plan,plan-aprobado")));
        assert!(!plan_review_pending_tags(Some("revisar-planes")), "tag exacto");
    }
}
