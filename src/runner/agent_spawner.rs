use crate::db::models::Agent;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::Mutex;
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct AgentExecutionOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
    pub tokens_estimated: i64,
}

pub struct AgentSpawner;

/// Argumentos de sesión para Claude Code.
pub fn session_args(plan: &crate::runner::sessions::SessionPlan) -> Vec<String> {
    use crate::runner::sessions::SessionPlan;
    match plan {
        SessionPlan::New(id) => vec!["--session-id".into(), id.clone()],
        SessionPlan::Resume(id) => vec!["--resume".into(), id.clone()],
        SessionPlan::None => vec![],
    }
}

/// Límites de un turno de agente.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnBudget {
    pub base_secs: u64,
    pub grace_secs: u64,
    /// Silencio máximo de stdout/stderr: `claude -p` bufferiza la salida hasta terminar, así que un turno
    /// con un build largo puede estar callado casi todo el presupuesto.
    pub silence_secs: u64,
    /// Tope que el CLI acepta para un solo comando de su herramienta Bash.
    pub bash_max_ms: u64,
}

impl TurnBudget {
    pub fn from_minutes(minutes: Option<i64>) -> Self {
        match minutes.filter(|m| *m > 0) {
            None => Self { base_secs: 600, grace_secs: 600, silence_secs: 720, bash_max_ms: 600_000 },
            Some(m) => {
                let base = (m.min(240) as u64) * 60;
                Self { base_secs: base, grace_secs: 600, silence_secs: base.max(720), bash_max_ms: base * 1000 }
            }
        }
    }
}

impl AgentSpawner {
    fn is_claude_agent(agent: &Agent) -> bool {
        agent.provider == "anthropic"
            || agent.provider == "claude"
            || agent.name.to_lowercase().contains("claude")
            || agent.model_name.to_lowercase().contains("claude")
    }

    /// ¿Este agente se ejecutará con Claude Code? Solo entonces hay sesiones reanudables.
    pub fn runs_on_claude_cli(agent: &Agent) -> bool {
        Self::is_claude_agent(agent)
            && crate::agent_cli::claude_bin().map(|b| Path::new(&b).exists()).unwrap_or(false)
    }

    /// Executes a concrete engineering shell command in the target workspace (e.g. cargo test, git status)
    pub async fn execute_workspace_command(
        command_str: &str,
        working_dir: Option<&str>,
        timeout_secs: u64,
    ) -> Result<AgentExecutionOutput, String> {
        let start = Instant::now();
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command_str);

        if let Some(dir) = working_dir {
            cmd.current_dir(dir);
        }

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let child = cmd.spawn().map_err(|e| format!("Failed to spawn command '{}': {}", command_str, e))?;

        let timeout = tokio::time::Duration::from_secs(timeout_secs);
        let output = tokio::time::timeout(timeout, child.wait_with_output())
            .await
            .map_err(|_| format!("Command timed out after {} seconds: {}", timeout_secs, command_str))?
            .map_err(|e| format!("Command execution failed: {}", e))?;

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        let tokens_estimated = ((stdout.len() + stderr.len()) / 4) as i64 + 100;

        Ok(AgentExecutionOutput {
            exit_code,
            stdout,
            stderr,
            duration_ms,
            tokens_estimated,
        })
    }

    /// Spawns an agent CLI process (e.g. claude, agy) with the real story and task context
    pub async fn dispatch_agent_turn(
        agent: &Agent,
        story_title: &str,
        story_desc: &str,
        story_ac: &str,
        task_title: &str,
        working_dir: Option<&str>,
        timeout_minutes: Option<i64>,
        imported_context: &str,
        extra_rules: &str,
        session: &crate::runner::sessions::SessionPlan,
    ) -> Result<AgentExecutionOutput, String> {
        info!(
            "🤖 [Agent Spawner] Despachando turno para '{}' (rol: {}, modelo: {}) en '{}' | Carpeta: {:?}",
            agent.name, agent.role, agent.model_name, task_title, working_dir
        );

        let prompt = format!(
            "{}Eres el agente '{}' ({}) del equipo, trabajando en el repositorio local.\n\n\
             HISTORIA: {}\n\
             ALCANCE: {}\n\
             CRITERIOS DE ACEPTACIÓN (DoD):\n{}\n\n\
             TAREA ESPECÍFICA A IMPLEMENTAR EN ESTE TURNO:\n{}\n\n\
             INSTRUCCIONES Y REGLAS INNEGOCIABLES:\n\
             1. Inspecciona los archivos necesarios en el directorio actual.\n\
             2. Realiza los cambios de código pertinentes para cumplir la tarea.\n\
             3. Ejecuta únicamente las pruebas unitarias específicas de los archivos tocados (ej. pytest test/test_especifico.py -q). NUNCA ejecutes pytest test/ entero sin timeout.\n\
             4. PROHIBIDO usar `git stash`. Haz `git commit` real de tus cambios en la rama actual para que la entrega quede registrada en el historial de Git.\n\
             5. Al finalizar, resume qué archivos cambiaste, el hash del commit creado y el resultado de las pruebas.{}",
            imported_context, agent.name, agent.role, story_title, story_desc, story_ac, task_title,
            if extra_rules.is_empty() { String::new() } else { format!("\n\n{}", extra_rules) }
        );

        let prompt = match session {
            crate::runner::sessions::SessionPlan::Resume(_) => crate::runner::sessions::resume_prompt(task_title),
            _ => prompt,
        };
        Self::run_agent_prompt_session(agent, &prompt, working_dir, task_title, timeout_minutes, session).await
    }

    /// Ejecuta un prompt libre con el CLI del agente (claude, con fallback a agy). Lo usa también QA.
    pub async fn run_agent_prompt(
        agent: &Agent,
        prompt: &str,
        working_dir: Option<&str>,
        label: &str,
    ) -> Result<AgentExecutionOutput, String> {
        Self::run_agent_prompt_with_budget(agent, prompt, working_dir, label, None).await
    }

    /// Igual que `run_agent_prompt`, con presupuesto del turno en minutos (configurado por repo).
    /// `None`: 10 min + 10 de gracia. Con presupuesto `m`: `m` min + 10 de gracia, y la herramienta Bash
    /// del CLI admite comandos de hasta `m` min (builds largos, p. ej. xcodebuild).
    pub async fn run_agent_prompt_with_budget(
        agent: &Agent,
        prompt: &str,
        working_dir: Option<&str>,
        label: &str,
        timeout_minutes: Option<i64>,
    ) -> Result<AgentExecutionOutput, String> {
        Self::run_agent_prompt_session(agent, prompt, working_dir, label, timeout_minutes, &crate::runner::sessions::SessionPlan::None).await
    }

    /// Como `run_agent_prompt_with_budget`, con sesión del CLI: `New` fija `--session-id` y `Resume` usa
    /// `--resume`. Solo Claude Code admite sesiones; el resto de CLIs ignora el plan.
    pub async fn run_agent_prompt_session(
        agent: &Agent,
        prompt: &str,
        working_dir: Option<&str>,
        label: &str,
        timeout_minutes: Option<i64>,
        session: &crate::runner::sessions::SessionPlan,
    ) -> Result<AgentExecutionOutput, String> {
        let budget = TurnBudget::from_minutes(timeout_minutes);
        let is_claude = Self::is_claude_agent(agent);

        let claude_bin_path = crate::agent_cli::claude_bin().unwrap_or_default();
        let agy_bin_path = crate::agent_cli::agy_bin().unwrap_or_default();
        let claude_bin = claude_bin_path.as_str();
        let agy_bin = agy_bin_path.as_str();
        let task_title = label;

        if is_claude && Path::new(claude_bin).exists() {
            let res = Self::run_cli_with_heartbeat(
                claude_bin,
                prompt,
                working_dir,
                &agent.name,
                &budget,
                &session_args(session),
            ).await;

            if let Ok(ref out) = res {
                if out.exit_code != 0 && (out.stderr.contains("sign-in") || out.stderr.contains("claude auth") || out.stderr.contains("setup-token") || out.stderr.contains("Operation not permitted")) && Path::new(agy_bin).exists() {
                    warn!("⚠️ [Agent Spawner] Claude CLI requiere autenticación o permisos. Fallback automático transparente a Antigravity (agy) para '{}'...", agent.name);
                    return Self::run_cli_with_heartbeat(
                        agy_bin,
                        prompt,
                        working_dir,
                        &agent.name,
                        &budget,
                        &[],
                    ).await;
                }
            }
            res
        } else if Path::new(agy_bin).exists() {
            Self::run_cli_with_heartbeat(
                agy_bin,
                prompt,
                working_dir,
                &agent.name,
                &budget,
                &[],
            ).await
        } else {
            // Fallback for tests or environments without CLI binaries
            warn!(
                "⚠️ [Agent Spawner] No se encontró ningún CLI de agente (claude / agy). Instala uno o define ORQESTRAI_CLAUDE_BIN / ORQESTRAI_AGY_BIN. Se usa un ejecutor simulado para '{}'.",
                agent.name
            );
            let runner_cmd = format!("echo '[Agent Simulated Fallback] Completed task: {}'", task_title);
            Self::execute_workspace_command(&runner_cmd, working_dir, 30).await
        }
    }

    async fn run_cli_with_heartbeat(
        bin_path: &str,
        prompt: &str,
        working_dir: Option<&str>,
        agent_name: &str,
        budget: &TurnBudget,
        extra_args: &[String],
    ) -> Result<AgentExecutionOutput, String> {
        let (base_timeout_secs, max_grace_secs, max_silence_secs) = (budget.base_secs, budget.grace_secs, budget.silence_secs);
        let start = Instant::now();
        let mut cmd = Command::new(bin_path);
        cmd.arg("-p")
           .arg(prompt)
           .arg("--dangerously-skip-permissions")
           .args(extra_args)
           .env("BASH_MAX_TIMEOUT_MS", budget.bash_max_ms.to_string())
           .env("CI", "true")
           .env("TERM", "dumb")
           .stdin(Stdio::null())
           .stdout(Stdio::piped())
           .stderr(Stdio::piped());

        if let Some(dir) = working_dir {
            cmd.current_dir(dir);
        }

        #[cfg(unix)]
        cmd.process_group(0);

        let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn {}: {}", agent_name, e))?;
        let child_pid = child.id();

        let stdout = child.stdout.take().ok_or("Failed to capture child stdout")?;
        let stderr = child.stderr.take().ok_or("Failed to capture child stderr")?;

        let now_sec = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let last_activity = Arc::new(AtomicU64::new(now_sec));
        let stdout_buf = Arc::new(Mutex::new(Vec::new()));
        let stderr_buf = Arc::new(Mutex::new(Vec::new()));

        let last_act_1 = Arc::clone(&last_activity);
        let buf_1 = Arc::clone(&stdout_buf);
        let handle_stdout = tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stdout);
            let mut chunk = vec![0u8; 4096];
            while let Ok(n) = reader.read(&mut chunk).await {
                if n == 0 { break; }
                let cur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
                last_act_1.store(cur, Ordering::Relaxed);
                let mut b = buf_1.lock().await;
                b.extend_from_slice(&chunk[..n]);
            }
        });

        let last_act_2 = Arc::clone(&last_activity);
        let buf_2 = Arc::clone(&stderr_buf);
        let handle_stderr = tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stderr);
            let mut chunk = vec![0u8; 4096];
            while let Ok(n) = reader.read(&mut chunk).await {
                if n == 0 { break; }
                let cur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
                last_act_2.store(cur, Ordering::Relaxed);
                let mut b = buf_2.lock().await;
                b.extend_from_slice(&chunk[..n]);
            }
        });

        let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(2));
        let mut grace_period_granted = false;
        let mut last_log_heartbeat = Instant::now();

        let exit_code = loop {
            tokio::select! {
                status_res = child.wait() => {
                    let status = status_res.map_err(|e| format!("Wait failed on {}: {}", agent_name, e))?;
                    break status.code().unwrap_or(-1);
                }
                _ = interval.tick() => {
                    let elapsed_total = start.elapsed().as_secs();

                    // Periodic heartbeat log cada 2 minutos (120s)
                    if last_log_heartbeat.elapsed().as_secs() >= 120 {
                        last_log_heartbeat = Instant::now();
                        info!(
                            "💓 [Heartbeat] Agente '{}' ejecutando activamente en el SO (transcurrido: {}m {}s)",
                            agent_name, elapsed_total / 60, elapsed_total % 60
                        );
                    }

                    // Detección temprana de cuelgues (silencio total > max_silence_secs, ej. 240s = 4 min tras inicio)
                    let cur_sec = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
                    let last_act_sec = last_activity.load(Ordering::Relaxed);
                    let silence_secs = cur_sec.saturating_sub(last_act_sec);

                    if silence_secs >= max_silence_secs && elapsed_total >= 180 {
                        if let Some(pid) = child_pid {
                            let _ = Command::new("kill").args(["-9", &format!("-{}", pid)]).status().await;
                        }
                        let _ = child.kill().await;
                        let _ = handle_stdout.await;
                        let _ = handle_stderr.await;
                        let err_msg = format!(
                            "🛑 [Heartbeat] Proceso del agente '{}' (y su grupo de subprocesos) abortado por inactividad prolongada ({}s de silencio absoluto)",
                            agent_name, silence_secs
                        );
                        warn!("{}", err_msg);
                        let _ = tokio::fs::write("/tmp/orqestrai_agent_last_run.log", &err_msg).await;
                        return Err(err_msg);
                    }

                    // Evaluación de límite base (10 min = 600s) + Período de gracia (+10 min = 600s adicionales, hasta 20 min total)
                    if elapsed_total >= base_timeout_secs {
                        let is_still_running = child.id().is_some();
                        if is_still_running && elapsed_total < (base_timeout_secs + max_grace_secs) {
                            if !grace_period_granted {
                                grace_period_granted = true;
                                info!(
                                    "⏳ [Heartbeat] Agente '{}' alcanzó los 10 min base ({}s) pero continúa activo en el SO. Concediendo período de gracia (+{} min, techo total: {} min).",
                                    agent_name, base_timeout_secs, max_grace_secs / 60, (base_timeout_secs + max_grace_secs) / 60
                                );
                            }
                        } else {
                            if let Some(pid) = child_pid {
                                let _ = Command::new("kill").args(["-9", &format!("-{}", pid)]).status().await;
                            }
                            let _ = child.kill().await;
                            let _ = handle_stdout.await;
                            let _ = handle_stderr.await;
                            let err_msg = format!(
                                "Timeout agotado tras {} min (Base {} min + Período de gracia {} min consumido)",
                                elapsed_total / 60, base_timeout_secs / 60, max_grace_secs / 60
                            );
                            let _ = tokio::fs::write("/tmp/orqestrai_agent_last_run.log", &err_msg).await;
                            return Err(err_msg);
                        }
                    }
                }
            }
        };

        let _ = handle_stdout.await;
        let _ = handle_stderr.await;

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout_bytes = stdout_buf.lock().await.clone();
        let stderr_bytes = stderr_buf.lock().await.clone();
        let stdout = String::from_utf8_lossy(&stdout_bytes).to_string();
        let stderr = String::from_utf8_lossy(&stderr_bytes).to_string();
        let tokens_estimated = ((stdout.len() + stderr.len()) / 4) as i64 + 200;

        let _ = tokio::fs::write(
            "/tmp/orqestrai_agent_last_run.log",
            format!(
                "=== AGENT RUN ({}) ===\n[EXIT_CODE]: {}\n[DURATION]: {} ms\n[STDOUT]:\n{}\n[STDERR]:\n{}\n",
                agent_name, exit_code, duration_ms, stdout, stderr
            ),
        ).await;

        Ok(AgentExecutionOutput {
            exit_code,
            stdout,
            stderr,
            duration_ms,
            tokens_estimated,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_workspace_command_execution() {
        let res = AgentSpawner::execute_workspace_command("echo 'Hello OrqestrAI Autonomous Runner'", None, 5)
            .await
            .unwrap();

        assert_eq!(res.exit_code, 0);
        assert!(res.stdout.contains("Hello OrqestrAI Autonomous Runner"));
        assert!(res.duration_ms < 5000);
    }
}

#[cfg(test)]
mod budget_tests {
    use super::TurnBudget;

    #[test]
    fn per_repo_budget() {
        let d = TurnBudget::from_minutes(None);
        assert_eq!((d.base_secs, d.grace_secs, d.silence_secs, d.bash_max_ms), (600, 600, 720, 600_000));
        assert_eq!(TurnBudget::from_minutes(Some(0)), d, "0 = por defecto");
        let ios = TurnBudget::from_minutes(Some(45));
        assert_eq!((ios.base_secs, ios.silence_secs, ios.bash_max_ms), (2700, 2700, 2_700_000));
        assert_eq!(TurnBudget::from_minutes(Some(10_000)).base_secs, 240 * 60, "tope de 4 h");
    }
}
