//! Permisos por rol (A7). Una sola tabla decide qué rol mínimo exige cada ruta de la API.
//!
//! | Rol            | Puede |
//! |----------------|-------|
//! | `viewer`       | Leer todo (salvo credenciales y usuarios). Gestionar su contraseña y sus tokens. |
//! | `member`       | Lo anterior + trabajar el backlog: historias, tareas, comentarios, refinamiento, decisiones, dependencias, planificación. |
//! | `product_owner`| Lo anterior + gobernar: invariantes, sprints (crear, activar, cerrar), Sprint Review y entregables, aceptar historias (review → done), aprobar borradores de refinamiento. |
//! | `admin`        | Todo: proyectos, repositorios, agentes y roles, credenciales git, runner, usuarios. |
//!
//! Las rutas se comparan por segmentos; `*` casa con un segmento cualquiera. Una mutación que no
//! aparece en la tabla exige `member`; una lectura, `viewer`.

use crate::users::Role;
use axum::http::Method;

/// (método o "*", patrón, rol mínimo). Gana la primera regla que casa.
const RULES: &[(&str, &str, Role)] = &[
    // ── cuenta propia: cualquier usuario autenticado
    ("*", "/auth/password", Role::Viewer),
    ("*", "/auth/logout", Role::Viewer),
    ("*", "/auth/tokens", Role::Viewer),
    ("*", "/auth/recovery-codes", Role::Viewer),
    ("*", "/auth/tokens/*", Role::Viewer),
    // ── administración
    ("*", "/users", Role::Admin),
    ("*", "/users/*", Role::Admin),
    ("*", "/users/*/*", Role::Admin),
    ("*", "/projects/*/git/credentials", Role::Admin),
    ("POST", "/projects", Role::Admin),
    ("POST", "/projects/*/repositories", Role::Admin),
    ("PUT", "/projects/*/repositories/*", Role::Admin),
    ("DELETE", "/projects/*/repositories/*", Role::Admin),
    ("POST", "/projects/*/agents", Role::Admin),
    ("POST", "/projects/*/agent-assignments", Role::Admin),
    ("DELETE", "/projects/*/agent-assignments/*", Role::Admin),
    ("POST", "/agents/*/drafts", Role::Admin),
    ("PATCH", "/agents/*/drafts/*", Role::Admin),
    ("POST", "/agents/*/drafts/*/validate", Role::Admin),
    ("POST", "/agents/*/drafts/*/publish", Role::Admin),
    ("POST", "/agents/*/revisions/*/restore", Role::Admin),
    ("POST", "/agents/*/evaluations/run", Role::Admin),
    ("POST", "/agents/import", Role::Admin),
    ("POST", "/agents/*/context-imports", Role::Admin),
    ("PATCH", "/agents/*/context-imports/*", Role::Admin),
    ("DELETE", "/agents/*/context-imports/*", Role::Admin),
    ("PUT", "/roles/*", Role::Admin),
    ("POST", "/roles/*/versions/*/restore", Role::Admin),
    ("POST", "/factory/sessions/*/materialize", Role::Admin),
    ("POST", "/daemon/toggle", Role::Admin),
    ("POST", "/daemon/reset_breaker", Role::Admin),
    // ── gobierno del producto (PO)
    ("POST", "/projects/*/invariants", Role::ProductOwner),
    ("PATCH", "/projects/*/invariants/*", Role::ProductOwner),
    ("POST", "/projects/*/sprints", Role::ProductOwner),
    ("POST", "/projects/*/sprints/*/activate", Role::ProductOwner),
    ("PUT", "/sprints/*", Role::ProductOwner),
    ("POST", "/sprints/*/close", Role::ProductOwner),
    ("POST", "/sprints/*/deliverables", Role::ProductOwner),
    ("PUT", "/deliverables/*", Role::ProductOwner),
    ("DELETE", "/deliverables/*", Role::ProductOwner),
    ("POST", "/stories/*/review/reject", Role::ProductOwner),
    ("POST", "/stories/*/architect-signoff", Role::ProductOwner),
    ("POST", "/projects/*/po-observation-oracle", Role::ProductOwner),
    ("POST", "/refinement/sessions/*/drafts/*/approve", Role::ProductOwner),
    ("POST", "/refinement/sessions/*/drafts/*/reject", Role::ProductOwner),
    ("POST", "/refinement/sessions/*/apply", Role::ProductOwner),
    ("DELETE", "/stories/*", Role::ProductOwner),
    ("POST", "/stories/*/rework", Role::ProductOwner),
];

fn matches(pattern: &str, path: &str) -> bool {
    let p: Vec<&str> = pattern.trim_matches('/').split('/').collect();
    let s: Vec<&str> = path.trim_matches('/').split('/').collect();
    p.len() == s.len() && p.iter().zip(&s).all(|(a, b)| *a == "*" || a == b)
}

/// Rol mínimo para `method path` (path relativo a `/api`, con o sin el prefijo).
pub fn required_role(method: &Method, path: &str) -> Role {
    let path = path.strip_prefix("/api").unwrap_or(path);
    for (m, pattern, role) in RULES {
        if (*m == "*" || *m == method.as_str()) && matches(pattern, path) {
            return *role;
        }
    }
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        Role::Viewer
    } else {
        Role::Member
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy() {
        let get = Method::GET;
        let post = Method::POST;
        assert_eq!(required_role(&get, "/api/projects/p1/stories"), Role::Viewer);
        assert_eq!(required_role(&post, "/stories"), Role::Member);
        assert_eq!(required_role(&Method::PATCH, "/stories/s1/status"), Role::Member);
        assert_eq!(required_role(&Method::PATCH, "/projects/p1/invariants/i1"), Role::ProductOwner);
        assert_eq!(required_role(&post, "/sprints/sp1/close"), Role::ProductOwner);
        assert_eq!(required_role(&post, "/stories/s1/review/reject"), Role::ProductOwner);
        assert_eq!(required_role(&Method::PUT, "/projects/p1/repositories/r1"), Role::Admin);
        assert_eq!(required_role(&get, "/projects/p1/git/credentials"), Role::Admin, "leer credenciales también es admin");
        assert_eq!(required_role(&get, "/users"), Role::Admin);
        assert_eq!(required_role(&post, "/daemon/toggle"), Role::Admin);
        assert_eq!(required_role(&get, "/daemon/status"), Role::Viewer);
        assert_eq!(required_role(&post, "/auth/tokens"), Role::Viewer, "cada uno gestiona sus tokens");
        assert_eq!(required_role(&post, "/projects"), Role::Admin);
        assert_eq!(required_role(&get, "/projects"), Role::Viewer);
        assert!(Role::Admin > Role::ProductOwner && Role::ProductOwner > Role::Member && Role::Member > Role::Viewer);
    }
}
