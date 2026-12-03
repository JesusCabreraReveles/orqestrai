//! Localiza los CLIs de agentes (`claude`, `agy`) sin depender de rutas absolutas.
//!
//! Orden de búsqueda para cada binario:
//! 1. Variable de entorno (`ORQESTRAI_CLAUDE_BIN` / `ORQESTRAI_AGY_BIN`).
//! 2. El `PATH` del proceso.
//! 3. `~/.local/bin/<nombre>` (ubicación habitual del instalador; el hub puede arrancar con un
//!    `PATH` reducido, por ejemplo desde launchd).

use std::path::{Path, PathBuf};

fn is_executable(p: &Path) -> bool {
    p.is_file()
}

fn resolve(env_key: &str, name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(env_key) {
        let v = v.trim();
        if !v.is_empty() {
            return is_executable(Path::new(v)).then(|| v.to_string());
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(name);
            if is_executable(&candidate) {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    let home = std::env::var_os("HOME")?;
    let candidate: PathBuf = PathBuf::from(home).join(".local").join("bin").join(name);
    is_executable(&candidate).then(|| candidate.to_string_lossy().into_owned())
}

/// Ruta del CLI de Claude Code, si está disponible.
/// En los tests nunca se lanza un agente real (costaría dinero y haría las pruebas no deterministas).
pub fn claude_bin() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    resolve("ORQESTRAI_CLAUDE_BIN", "claude")
}

/// Ruta del CLI de Antigravity (`agy`), si está disponible.
pub fn agy_bin() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    resolve("ORQESTRAI_AGY_BIN", "agy")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_binary_resolves_to_none() {
        assert!(resolve("ORQESTRAI_TEST_UNSET_BIN_XYZ", "definitely-not-a-real-cli-xyz").is_none());
    }
}
