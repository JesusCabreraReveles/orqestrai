//! A quién llegan las notificaciones.
//!
//! - Lo que pide una decisión del producto (invariantes propuestos, PRs, comentarios de GitHub) va a
//!   cada Product Owner y administrador activo. Sin usuarios todavía, al dueño de la instalación.
//! - Una mención `@usuario` (o `@id`) en un mensaje va a esa persona.

use crate::db::models::Notification;
use crate::db::repo;
use sqlx::SqlitePool;

/// Ids de quienes deciden sobre el producto: POs y admins activos, o el dueño si no hay usuarios.
pub async fn product_owner_ids(pool: &SqlitePool) -> Vec<String> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM users WHERE is_active = 1 AND role IN ('product_owner', 'admin') ORDER BY created_at",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    if ids.is_empty() {
        vec![crate::owner::id().to_string()]
    } else {
        ids
    }
}

pub struct Note<'a> {
    pub project_id: &'a str,
    pub sender_id: Option<&'a str>,
    pub sender_name: Option<&'a str>,
    pub kind: &'a str,
    pub title: &'a str,
    pub content: &'a str,
    pub link: Option<&'a str>,
}

async fn send(pool: &SqlitePool, recipients: &[String], n: &Note<'_>) -> Vec<Notification> {
    let mut out = Vec::new();
    for r in recipients {
        // nadie se notifica a sí mismo
        if n.sender_id == Some(r.as_str()) {
            continue;
        }
        if let Ok(x) = repo::create_notification(pool, n.project_id, r, n.sender_id, n.sender_name, n.kind, n.title, n.content, n.link).await {
            out.push(x);
        }
    }
    out
}

/// Notifica a todos los POs/admins activos.
pub async fn to_product_owners(pool: &SqlitePool, n: Note<'_>) -> Vec<Notification> {
    let r = product_owner_ids(pool).await;
    send(pool, &r, &n).await
}

/// Personas mencionadas en `text` con `@usuario` o `@id` (usuarios activos). Sin usuarios, solo se
/// reconoce la mención del dueño (`@<ORQESTRAI_OWNER_ID>`), como antes.
pub async fn mentioned_user_ids(pool: &SqlitePool, text: &str) -> Vec<String> {
    let handles: Vec<String> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '(' | ')' | '¡' | '!' | '¿' | '?'))
        .filter_map(|w| w.strip_prefix('@'))
        .map(|w| w.trim_end_matches(|c: char| matches!(c, '.' | '\'' | '"')).to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    if handles.is_empty() {
        return vec![];
    }
    let users: Vec<(String, String)> = sqlx::query_as("SELECT id, username FROM users WHERE is_active = 1")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    if users.is_empty() {
        let owner = crate::owner::id().to_lowercase();
        if handles.iter().any(|h| *h == owner) {
            out.push(crate::owner::id().to_string());
        }
        return out;
    }
    for (id, username) in users {
        if handles.iter().any(|h| *h == username.to_lowercase() || *h == id.to_lowercase()) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Notifica a las personas mencionadas en `n.content`.
pub async fn to_mentioned(pool: &SqlitePool, n: Note<'_>) -> Vec<Notification> {
    let r = mentioned_user_ids(pool, n.content).await;
    send(pool, &r, &n).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::{create_user, NewUser, Role};

    #[tokio::test]
    async fn recipients() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('p1','P','p')").execute(&pool).await.unwrap();
        // sin usuarios: el dueño
        assert_eq!(product_owner_ids(&pool).await, vec![crate::owner::id().to_string()]);
        let owner_mention = format!("hola @{}", crate::owner::id());
        assert_eq!(mentioned_user_ids(&pool, &owner_mention).await, vec![crate::owner::id().to_string()]);

        let mk = |u: &'static str, r: Role| NewUser { username: u, display_name: u, email: None, password: "Clave-123!", role: r, link_agent_id: None, must_change_password: false };
        let po = create_user(&pool, mk("pau", Role::ProductOwner)).await.unwrap();
        let admin = create_user(&pool, mk("ada", Role::Admin)).await.unwrap();
        let dev = create_user(&pool, mk("dani", Role::Member)).await.unwrap();
        let ids = product_owner_ids(&pool).await;
        assert!(ids.contains(&po.id) && ids.contains(&admin.id) && !ids.contains(&dev.id));

        let mut got = mentioned_user_ids(&pool, "@Dani, ¿lo revisas? (cc @pau.)").await;
        got.sort();
        let mut want = vec![po.id.clone(), dev.id.clone()];
        want.sort();
        assert_eq!(got, want, "mayúsculas y puntuación alrededor no importan");
        assert!(mentioned_user_ids(&pool, "correo a x@pau.com").await.is_empty(), "un email no es una mención");

        let n = to_product_owners(&pool, Note { project_id: "p1", sender_id: Some(&admin.id), sender_name: None, kind: "x", title: "t", content: "c", link: None }).await;
        assert_eq!(n.len(), 1, "quien envía no se notifica a sí mismo");
        assert_eq!(n[0].recipient_id, po.id);
    }
}
