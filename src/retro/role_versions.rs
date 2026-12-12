//! Reglas de rol con versiones: cada cambio a un rol crea una versión nueva, y restaurar una versión
//! anterior también crea una versión nueva (el historial nunca se reescribe).

use crate::db::models::ProjectRole;
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, PartialEq)]
pub struct RoleVersion {
    pub id: String,
    pub role_id: String,
    pub version: i64,
    pub name: String,
    pub description: String,
    pub rules_markdown: String,
    pub allowed_tools_json: String,
    pub system_prompt_template: String,
    pub author_id: Option<String>,
    pub note: Option<String>,
    pub created_at: String,
}

/// Versión vigente de un rol (la de número mayor).
pub async fn current_version(pool: &SqlitePool, role_id: &str) -> Option<i64> {
    sqlx::query_scalar::<_, Option<i64>>("SELECT MAX(version) FROM project_role_versions WHERE role_id = ?")
        .bind(role_id)
        .fetch_one(pool)
        .await
        .ok()
        .flatten()
}

pub async fn list(pool: &SqlitePool, role_id: &str) -> Result<Vec<RoleVersion>, sqlx::Error> {
    sqlx::query_as::<_, RoleVersion>("SELECT * FROM project_role_versions WHERE role_id = ? ORDER BY version DESC")
        .bind(role_id)
        .fetch_all(pool)
        .await
}

pub async fn get(pool: &SqlitePool, role_id: &str, version: i64) -> Result<Option<RoleVersion>, sqlx::Error> {
    sqlx::query_as::<_, RoleVersion>("SELECT * FROM project_role_versions WHERE role_id = ? AND version = ?")
        .bind(role_id)
        .bind(version)
        .fetch_optional(pool)
        .await
}

fn same_content(v: &RoleVersion, r: &ProjectRole) -> bool {
    v.name == r.name
        && v.description == r.description
        && v.rules_markdown == r.rules_markdown
        && v.allowed_tools_json == r.allowed_tools_json
        && v.system_prompt_template == r.system_prompt_template
}

/// Guarda el estado actual del rol como versión nueva si cambió respecto a la vigente.
/// Devuelve la versión vigente después de guardar.
pub async fn snapshot(pool: &SqlitePool, role: &ProjectRole, author_id: Option<&str>, note: Option<&str>) -> Result<i64, sqlx::Error> {
    let latest: Option<RoleVersion> =
        sqlx::query_as("SELECT * FROM project_role_versions WHERE role_id = ? ORDER BY version DESC LIMIT 1")
            .bind(&role.id)
            .fetch_optional(pool)
            .await?;
    if let Some(v) = &latest {
        if same_content(v, role) {
            return Ok(v.version);
        }
    }
    let next = latest.map(|v| v.version + 1).unwrap_or(1);
    let note = note.map(str::trim).filter(|n| !n.is_empty());
    sqlx::query(
        "INSERT INTO project_role_versions
            (id, role_id, version, name, description, rules_markdown, allowed_tools_json, system_prompt_template, author_id, note)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(format!("rv-{}-{}", role.id, next))
    .bind(&role.id)
    .bind(next)
    .bind(&role.name)
    .bind(&role.description)
    .bind(&role.rules_markdown)
    .bind(&role.allowed_tools_json)
    .bind(&role.system_prompt_template)
    .bind(author_id)
    .bind(note)
    .execute(pool)
    .await?;
    Ok(next)
}

/// Vuelve el rol al contenido de `version`, registrado como una versión nueva.
pub async fn restore(pool: &SqlitePool, role_id: &str, version: i64, author_id: Option<&str>) -> Result<Option<(ProjectRole, i64)>, sqlx::Error> {
    let Some(v) = get(pool, role_id, version).await? else { return Ok(None) };
    let updated = sqlx::query(
        "UPDATE project_roles SET name = ?, description = ?, rules_markdown = ?, allowed_tools_json = ?, system_prompt_template = ?,
             updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(&v.name)
    .bind(&v.description)
    .bind(&v.rules_markdown)
    .bind(&v.allowed_tools_json)
    .bind(&v.system_prompt_template)
    .bind(role_id)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(None);
    }
    let role: ProjectRole = sqlx::query_as(
        "SELECT id, project_id, name, description, rules_markdown, allowed_tools_json, system_prompt_template, created_at, updated_at
         FROM project_roles WHERE id = ?",
    )
    .bind(role_id)
    .fetch_one(pool)
    .await?;
    let note = format!("Restaurada desde la versión {}", version);
    let current = snapshot(pool, &role, author_id, Some(&note)).await?;
    Ok(Some((role, current)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{models::UpdateProjectRolePayload, repo};

    fn payload(rules: &str) -> UpdateProjectRolePayload {
        UpdateProjectRolePayload {
            name: None,
            description: None,
            rules_markdown: Some(rules.into()),
            allowed_tools_json: None,
            system_prompt_template: None,
            change_note: Some("prueba".into()),
        }
    }

    #[tokio::test]
    async fn every_change_is_a_version_and_restore_appends() {
        let pool = crate::retro::test_db().await;
        // La migración dejó la versión 1 de cada rol
        assert_eq!(current_version(&pool, "developer").await, Some(1));
        let original = repo::get_project_role(&pool, "developer", None).await.unwrap().unwrap();

        let r = repo::update_project_role(&pool, "developer", None, &payload("- Regla nueva")).await.unwrap().unwrap();
        assert_eq!(snapshot(&pool, &r, Some("user-po"), Some("prueba")).await.unwrap(), 2);
        // Guardar sin cambios no crea versión
        assert_eq!(snapshot(&pool, &r, Some("user-po"), None).await.unwrap(), 2);

        let (restored, v) = restore(&pool, "developer", 1, Some("user-po")).await.unwrap().unwrap();
        assert_eq!(v, 3);
        assert_eq!(restored.rules_markdown, original.rules_markdown);
        let versions = list(&pool, "developer").await.unwrap();
        assert_eq!(versions.iter().map(|v| v.version).collect::<Vec<_>>(), vec![3, 2, 1]);
        assert_eq!(versions[0].note.as_deref(), Some("Restaurada desde la versión 1"));
        assert_eq!(versions[1].rules_markdown, "- Regla nueva");
        assert!(restore(&pool, "developer", 99, None).await.unwrap().is_none());
    }
}
