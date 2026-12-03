//! Identidad del dueño humano (Product Owner) de esta instalación.
//!
//! Se configura con `ORQESTRAI_OWNER_ID` y `ORQESTRAI_OWNER_NAME`. El valor se lee una sola
//! vez (después de cargar `.env` en `main`) y se reutiliza en todo el proceso.

use std::sync::OnceLock;

pub const DEFAULT_OWNER_ID: &str = "user-owner";
pub const DEFAULT_OWNER_NAME: &str = "Owner";

/// Proyecto usado cuando no se indica `--project` ni `DEFAULT_PROJECT_ID`. Es el proyecto de
/// ejemplo que se crea en una instalación nueva.
pub const DEFAULT_PROJECT_ID: &str = "proj-demo";

static OWNER_ID: OnceLock<String> = OnceLock::new();
static OWNER_NAME: OnceLock<String> = OnceLock::new();

fn read_env(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Id del dueño (p. ej. `user-owner`). Se usa como autor por defecto, destinatario de
/// notificaciones y asignatario de historias humanas.
pub fn id() -> &'static str {
    OWNER_ID.get_or_init(|| read_env("ORQESTRAI_OWNER_ID", DEFAULT_OWNER_ID))
}

/// Nombre visible del dueño en la interfaz.
pub fn name() -> &'static str {
    OWNER_NAME.get_or_init(|| read_env("ORQESTRAI_OWNER_NAME", DEFAULT_OWNER_NAME))
}

/// Mención con la que se notifica al dueño en chats (`@<id>`).
pub fn mention() -> String {
    format!("@{}", id())
}

static DB_URL: OnceLock<String> = OnceLock::new();

/// Registra la URL de la BD con la que arrancó el proceso (la usa la UI para generar la
/// configuración de clientes MCP).
pub fn set_db_url(url: &str) {
    let _ = DB_URL.set(url.to_string());
}

/// Ruta absoluta del archivo SQLite activo, si se conoce.
pub fn db_path() -> Option<String> {
    let url = DB_URL.get()?;
    let raw = url.strip_prefix("sqlite://").unwrap_or(url);
    let raw = raw.split('?').next().unwrap_or(raw);
    let path = std::path::Path::new(raw);
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    Some(abs.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_env_falls_back_on_empty() {
        assert_eq!(read_env("ORQESTRAI_TEST_UNSET_VAR_XYZ", "x"), "x");
    }
}
