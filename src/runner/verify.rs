//! Gate de verificación determinista: antes de la auditoría QA, el hub ejecuta en el worktree de la
//! historia el comando configurado para el repo (`project_repositories.verify_command`) y lee su
//! código de salida. Si falla, la historia vuelve al desarrollador sin gastar un turno de QA.
//!
//! Es fail-closed: un comando que no arranca o que agota el tiempo no deja avanzar la historia.
//! La salida completa se guarda en `~/.orqestrai/verify-logs/<rama>.log`; al prompt solo va el final.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::process::Command;

/// Cuántos caracteres del final de la salida se devuelven para el informe.
const TAIL_CHARS: usize = 3000;

#[derive(Debug, Clone, PartialEq)]
pub enum VerifyOutcome {
    /// El comando terminó con código 0.
    Passed { secs: u64, tail: String },
    /// El comando terminó con código distinto de 0: la entrega no compila o sus pruebas fallan.
    Failed { exit_code: i32, secs: u64, tail: String },
    /// No se pudo decidir (no arrancó, se agotó el tiempo, lo mató una señal). No se deja avanzar.
    Unavailable { reason: String, tail: String },
}

/// Directorio de logs de verificación (se puede redirigir en tests con `ORQESTRAI_VERIFY_LOG_DIR`).
fn log_dir() -> PathBuf {
    if let Ok(d) = std::env::var("ORQESTRAI_VERIFY_LOG_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    if cfg!(test) {
        return std::env::temp_dir().join("orq-test-verify-logs");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    home.join(".orqestrai").join("verify-logs")
}

pub fn log_path_for(story_branch: &str) -> PathBuf {
    log_dir().join(format!("{}.log", story_branch.replace('/', "-")))
}

/// El hub puede arrancar con un PATH reducido (launchd): se añaden las rutas habituales de toolchains.
fn augmented_path() -> String {
    let current = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let mut parts: Vec<String> = current.split(':').filter(|p| !p.is_empty()).map(String::from).collect();
    for extra in [
        format!("{}/.cargo/bin", home),
        format!("{}/.local/bin", home),
        "/opt/homebrew/bin".to_string(),
        "/usr/local/bin".to_string(),
        "/usr/bin".to_string(),
        "/bin".to_string(),
    ] {
        if !parts.contains(&extra) {
            parts.push(extra);
        }
    }
    parts.join(":")
}

fn tail_of(s: &str, n: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    chars[chars.len().saturating_sub(n)..].iter().collect()
}

async fn read_tail(path: &Path) -> String {
    match tokio::fs::read(path).await {
        Ok(bytes) => tail_of(&String::from_utf8_lossy(&bytes), TAIL_CHARS),
        Err(_) => String::new(),
    }
}

/// Ejecuta `command` con `sh -c` en `worktree`, con techo de `timeout`. Al agotarse el tiempo mata
/// todo el grupo de procesos (un `xcodebuild` o `cargo` lanza muchos hijos).
pub async fn run(command: &str, worktree: &Path, story_branch: &str, timeout: Duration) -> VerifyOutcome {
    let log = log_path_for(story_branch);
    if let Some(dir) = log.parent() {
        let _ = tokio::fs::create_dir_all(dir).await;
    }
    let file = match std::fs::File::create(&log) {
        Ok(f) => f,
        Err(e) => return VerifyOutcome::Unavailable { reason: format!("no se pudo crear el log {}: {}", log.display(), e), tail: String::new() },
    };
    let file_err = match file.try_clone() {
        Ok(f) => f,
        Err(e) => return VerifyOutcome::Unavailable { reason: format!("no se pudo abrir el log: {}", e), tail: String::new() },
    };

    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(command)
        .current_dir(worktree)
        .env("PATH", augmented_path())
        .env("CI", "true")
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(file_err))
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);

    let start = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return VerifyOutcome::Unavailable { reason: format!("no se pudo ejecutar el comando de verificación: {}", e), tail: String::new() },
    };
    let pid = child.id();

    match tokio::time::timeout(timeout, child.wait()).await {
        Err(_) => {
            #[cfg(unix)]
            if let Some(pid) = pid {
                let _ = Command::new("kill").args(["-9", &format!("-{}", pid)]).status().await;
            }
            let _ = child.kill().await;
            VerifyOutcome::Unavailable {
                reason: format!("la verificación superó el tiempo máximo ({} min)", timeout.as_secs() / 60),
                tail: read_tail(&log).await,
            }
        }
        Ok(Err(e)) => VerifyOutcome::Unavailable { reason: format!("error esperando la verificación: {}", e), tail: read_tail(&log).await },
        Ok(Ok(status)) => {
            let secs = start.elapsed().as_secs();
            let tail = read_tail(&log).await;
            match status.code() {
                Some(0) => VerifyOutcome::Passed { secs, tail },
                // 126/127: el shell no encontró o no pudo ejecutar el comando -> configuración, no la entrega
                Some(c) if c == 126 || c == 127 => VerifyOutcome::Unavailable {
                    reason: format!("el comando de verificación no se pudo ejecutar (exit {}); revisa la configuración del repo", c),
                    tail,
                },
                Some(c) => VerifyOutcome::Failed { exit_code: c, secs, tail },
                None => VerifyOutcome::Unavailable { reason: "la verificación terminó por una señal".into(), tail },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("orq-verify-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[tokio::test]
    async fn outcomes() {
        let wt = tmp();
        std::fs::write(wt.join("ok.txt"), "x").unwrap();

        match run("test -f ok.txt && echo listo", &wt, "story/a", Duration::from_secs(10)).await {
            VerifyOutcome::Passed { tail, .. } => assert!(tail.contains("listo")),
            o => panic!("{:?}", o),
        }
        match run("echo 'Test case fallo' >&2; exit 65", &wt, "story/b", Duration::from_secs(10)).await {
            VerifyOutcome::Failed { exit_code, tail, .. } => {
                assert_eq!(exit_code, 65);
                assert!(tail.contains("Test case fallo"), "stderr también se captura");
            }
            o => panic!("{:?}", o),
        }
        assert!(matches!(
            run("comando-que-no-existe-xyz", &wt, "story/c", Duration::from_secs(10)).await,
            VerifyOutcome::Unavailable { .. }
        ));
        let t = Instant::now();
        match run("sleep 30", &wt, "story/d", Duration::from_secs(1)).await {
            VerifyOutcome::Unavailable { reason, .. } => assert!(reason.contains("tiempo")),
            o => panic!("{:?}", o),
        }
        assert!(t.elapsed() < Duration::from_secs(10), "el timeout mata el proceso");
        assert!(log_path_for("story/b").ends_with("story-b.log"));
    }
}
