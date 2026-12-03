//! Gobernanza de invariantes: alta (activa o propuesta), cambio de estado y uso en prompts.
//!
//! - El PO crea invariantes activos desde la UI/API.
//! - El agente Architect solo puede *proponerlos* (`draft`) por MCP; el PO los activa.
//! - Los activos se inyectan en el prompt del desarrollador y en la auditoría de QA, que rechaza
//!   la historia si se incumple uno `critical` o `error`.

use super::invariant::{ConstraintIr, InvariantEnforcement, ProjectInvariant};
use sqlx::SqlitePool;

pub const SEVERITIES: [&str; 4] = ["critical", "error", "warning", "advisory"];
pub const STATUSES: [&str; 4] = ["draft", "active", "deprecated", "superseded"];

pub struct NewInvariant<'a> {
    pub project_id: &'a str,
    pub domain: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub severity: &'a str,
    pub authority: &'a str,
    pub scope: &'a str,
    pub condition: &'a str,
    pub status: &'a str,
}

pub fn validate(inv: &NewInvariant) -> Result<(), String> {
    if inv.title.trim().is_empty() || inv.condition.trim().is_empty() {
        return Err("title y condition son obligatorios".into());
    }
    if !SEVERITIES.contains(&inv.severity) {
        return Err(format!("severity debe ser uno de {:?}", SEVERITIES));
    }
    if !STATUSES.contains(&inv.status) {
        return Err(format!("status debe ser uno de {:?}", STATUSES));
    }
    Ok(())
}

/// Inserta un invariante. Si no se da un Constraint IR, se genera uno mínimo (verificado por QA).
pub async fn insert_invariant(pool: &SqlitePool, inv: &NewInvariant<'_>, ir: Option<ConstraintIr>) -> Result<String, String> {
    validate(inv)?;
    let id = format!("inv-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let ir = ir.unwrap_or_else(|| ConstraintIr {
        id: id.clone(),
        project_id: inv.project_id.to_string(),
        domain: inv.domain.to_string(),
        severity: inv.severity.to_string(),
        authority: inv.authority.to_string(),
        scope: inv.scope.to_string(),
        condition: inv.condition.to_string(),
        enforcement: vec![InvariantEnforcement {
            layer: "l3_verification".into(),
            mechanism: "qa_audit".into(),
            rule: None,
            threshold_ms: None,
        }],
    });
    let ir_json = ir.to_json().map_err(|e| format!("Constraint IR inválido: {}", e))?;
    sqlx::query(
        "INSERT INTO project_invariants (id, project_id, domain, title, description, severity, authority, scope, condition, constraint_ir_yaml, status)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(inv.project_id)
    .bind(inv.domain)
    .bind(inv.title.trim())
    .bind(inv.description.trim())
    .bind(inv.severity)
    .bind(inv.authority)
    .bind(inv.scope)
    .bind(inv.condition.trim())
    .bind(ir_json)
    .bind(inv.status)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(id)
}

pub async fn set_status(pool: &SqlitePool, project_id: &str, id: &str, status: &str) -> Result<bool, String> {
    set_status_by(pool, project_id, id, status, None).await
}

/// Igual que `set_status`, registrando el nombre de quien aprueba (`· aprobado por el PO (Nombre)`).
pub async fn set_status_by(pool: &SqlitePool, project_id: &str, id: &str, status: &str, approver: Option<&str>) -> Result<bool, String> {
    if !STATUSES.contains(&status) {
        return Err(format!("status debe ser uno de {:?}", STATUSES));
    }
    // Al activar una propuesta de un agente, la autoridad pasa a reflejar la aprobación del PO
    let res = sqlx::query(
        "UPDATE project_invariants
         SET status = ?1,
             authority = CASE WHEN ?1 = 'active' AND authority LIKE 'Propuesto por %' AND authority NOT LIKE '%aprobado por el PO%'
                              THEN authority || ' · aprobado por el PO' || COALESCE(' (' || ?4 || ')', '') ELSE authority END,
             updated_at = CURRENT_TIMESTAMP
         WHERE id = ?2 AND project_id = ?3",
    )
    .bind(status)
    .bind(id)
    .bind(project_id)
    .bind(approver)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(res.rows_affected() > 0)
}

pub async fn list(pool: &SqlitePool, project_id: &str, status: Option<&str>) -> Result<Vec<ProjectInvariant>, sqlx::Error> {
    sqlx::query_as::<_, ProjectInvariant>(
        "SELECT * FROM project_invariants WHERE project_id = ?1 AND (?2 IS NULL OR status = ?2)
         ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'error' THEN 1 WHEN 'warning' THEN 2 ELSE 3 END, created_at",
    )
    .bind(project_id)
    .bind(status)
    .fetch_all(pool)
    .await
}

/// Bloque de texto con los invariantes activos para el prompt de un agente. Vacío si no hay.
pub fn prompt_block(invariants: &[ProjectInvariant], for_qa: bool) -> String {
    let active: Vec<&ProjectInvariant> = invariants.iter().filter(|i| i.status == "active").collect();
    if active.is_empty() {
        return String::new();
    }
    let mut out = String::from(if for_qa {
        "INVARIANTES DEL PROYECTO (verifica cada uno contra el diff; si se incumple uno `critical` o `error`, RECHAZA citando su id):\n"
    } else {
        "INVARIANTES DEL PROYECTO (reglas que NUNCA puedes romper; si la tarea te obliga a hacerlo, detente y explícalo en tu respuesta):\n"
    });
    for i in active {
        out.push_str(&format!(
            "- [{}] {} ({}; ámbito: {}): {}\n",
            i.id,
            i.title,
            i.severity,
            i.scope,
            i.condition.replace('\n', " ")
        ));
    }
    out.push('\n');
    out
}

pub async fn active_prompt_block(pool: &SqlitePool, project_id: &str, for_qa: bool) -> String {
    list(pool, project_id, Some("active")).await.map(|l| prompt_block(&l, for_qa)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('p1', 'P1', 'p1')").execute(&pool).await.unwrap();
        pool
    }

    fn inv<'a>(title: &'a str, severity: &'a str, status: &'a str) -> NewInvariant<'a> {
        NewInvariant {
            project_id: "p1",
            domain: "git",
            title,
            description: "",
            severity,
            authority: "PO",
            scope: "*",
            condition: "No usar git push --force",
            status,
        }
    }

    #[tokio::test]
    async fn only_active_invariants_reach_prompts() {
        let pool = pool().await;
        let a = insert_invariant(&pool, &inv("Sin force-push", "critical", "active"), None).await.unwrap();
        let d = insert_invariant(&pool, &inv("Propuesta", "warning", "draft"), None).await.unwrap();

        let dev = active_prompt_block(&pool, "p1", false).await;
        assert!(dev.contains(&a) && dev.contains("NUNCA") && !dev.contains(&d));
        assert!(active_prompt_block(&pool, "p1", true).await.contains("RECHAZA"));

        assert!(set_status(&pool, "p1", &d, "active").await.unwrap());
        let mut agent_inv = inv("De agente", "error", "draft");
        agent_inv.authority = "Propuesto por agent-architect";
        let g = insert_invariant(&pool, &agent_inv, None).await.unwrap();
        set_status(&pool, "p1", &g, "active").await.unwrap();
        set_status(&pool, "p1", &g, "active").await.unwrap();
        let auth = list(&pool, "p1", Some("active")).await.unwrap().into_iter().find(|i| i.id == g).unwrap().authority;
        assert_eq!(auth, "Propuesto por agent-architect · aprobado por el PO", "una sola vez");
        assert!(active_prompt_block(&pool, "p1", false).await.contains(&d));
        assert!(!set_status(&pool, "otro", &d, "deprecated").await.unwrap(), "no cruza proyectos");
        assert_eq!(list(&pool, "p1", None).await.unwrap()[0].id, a, "critical primero");
    }

    #[tokio::test]
    async fn validation() {
        let pool = pool().await;
        assert!(insert_invariant(&pool, &inv("x", "fatal", "active"), None).await.is_err());
        assert!(insert_invariant(&pool, &inv("x", "error", "approved"), None).await.is_err());
        assert!(set_status(&pool, "p1", "inv-x", "approved").await.is_err());
        assert_eq!(active_prompt_block(&pool, "p1", false).await, "", "sin invariantes no hay bloque");
    }
}
