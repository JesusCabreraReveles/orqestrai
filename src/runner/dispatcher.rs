use crate::api::events::{AppEvent, EventBroadcaster};
use crate::db::models::{Agent, Story, Task};
use crate::db::repo;
use crate::runner::agent_spawner::AgentSpawner;
use crate::runner::circuit_breaker::CircuitBreaker;
use crate::runner::planner;
use crate::runner::git_flow;
use crate::runner::verify;
use crate::runner::sessions;
use crate::runner::scrum_guard::{ScrumGovernanceVerdict, ScrumMasterGuard};
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct DispatchResult {
    pub story_id: String,
    pub agent_id: Option<String>,
    pub role: Option<String>,
    pub action: String,
    pub status: String,
    pub message: String,
    pub tokens_used: i64,
    pub cost_usd: f64,
    pub made_progress: bool,
}

pub struct RunnerDispatcher {
    pool: SqlitePool,
    broadcaster: Option<EventBroadcaster>,
    circuit_breaker: Arc<RwLock<CircuitBreaker>>,
}

impl RunnerDispatcher {
    pub fn new(
        pool: SqlitePool,
        broadcaster: Option<EventBroadcaster>,
        circuit_breaker: Arc<RwLock<CircuitBreaker>>,
    ) -> Self {
        Self {
            pool,
            broadcaster,
            circuit_breaker,
        }
    }

    /// Primary reactive evaluation of a single actionable story
    pub async fn process_story(&self, story: &Story) -> Result<DispatchResult, String> {
        // 1. FinOps Gate
        {
            let cb = self.circuit_breaker.read().await;
            if let Err(trip) = cb.check_permission(&story.id) {
                return Err(format!("Circuit Breaker bloqueó ejecución: {}", trip));
            }
        }

        match story.status.as_str() {
            "backlog" => self.handle_backlog_story(story).await,
            "ready" => self.handle_ready_story(story).await,
            "in_progress" => self.handle_in_progress_story(story).await,
            "qa" => self.handle_qa_story(story).await,
            "review" => self.handle_review_story(story).await,
            _ => Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: None,
                role: None,
                action: "noop".to_string(),
                status: "idle".to_string(),
                message: format!("Historia {} en estado '{}' no requiere acción", story.id, story.status),
                tokens_used: 0,
                cost_usd: 0.0,
                made_progress: false,
            }),
        }
    }

    /// Backlog: Requires estimation, Scrum Master capacity gate, and refinement
    async fn handle_backlog_story(&self, story: &Story) -> Result<DispatchResult, String> {
        // 1. Scrum Master Capacity Gate
        if let Some(sprint_id) = &story.sprint_id {
            if let Ok(Some(sprint)) = repo::get_sprint(&self.pool, sprint_id).await {
                if sprint.status == "active" {
                    match ScrumMasterGuard::check_admission(&self.pool, &sprint, story).await {
                        Ok(ScrumGovernanceVerdict::CapacityExceeded { excess_sp, capacity_sp, committed_sp, .. }) => {
                            let block_msg = format!(
                                "Bloqueo Scrum Master: Capacidad excedida ({}/{} SP). Faltan {} SP de margen",
                                committed_sp + story.story_points, capacity_sp, excess_sp
                            );
                            self.emit_log(
                                Some(&story.id),
                                None,
                                None,
                                Some("scrum_master"),
                                "governance_capacity_blocked",
                                "blocked",
                                &block_msg,
                                50,
                                0.0001,
                            ).await;

                            return Ok(DispatchResult {
                                story_id: story.id.clone(),
                                agent_id: None,
                                role: Some("scrum_master".to_string()),
                                action: "block_capacity_exceeded".to_string(),
                                status: "backlog".to_string(),
                                message: block_msg,
                                tokens_used: 50,
                                cost_usd: 0.0001,
                                made_progress: false,
                            });
                        }
                        _ => {}
                    }
                }
            }
        }

        let architect = self.find_agent_by_role("architect", &story.project_id).await?;

        // If story points are 0 or unestimated, assign a default baseline or estimate
        let progress;
        if story.story_points <= 0 {
            let estimated_sp = 3;
            let _ = repo::update_story_details(
                &self.pool,
                &story.id,
                &story.title,
                story.description.as_deref(),
                estimated_sp,
                story.estimated_tokens,
                story.tags.as_deref(),
                Some(&architect.id),
                None,
                Some(story.is_blocked),
                story.block_reason.as_deref(),
            )
            .await;
            let _ = repo::update_story_status(&self.pool, &story.id, "ready").await;
            progress = true;
        } else {
            let _ = repo::update_story_status(&self.pool, &story.id, "ready").await;
            progress = true;
        }

        let message = format!(
            "Arquitecto ({}) refinó historia '{}': estipuló SP y movió a 'ready'",
            architect.name, story.title
        );

        self.emit_log(
            Some(&story.id),
            None,
            Some(&architect.id),
            Some("architect"),
            "story_refined",
            "success",
            &message,
            120,
            0.001,
        )
        .await;

        Ok(DispatchResult {
            story_id: story.id.clone(),
            agent_id: Some(architect.id),
            role: Some("architect".to_string()),
            action: "refine_and_ready".to_string(),
            status: "ready".to_string(),
            message,
            tokens_used: 120,
            cost_usd: 0.001,
            made_progress: progress,
        })
    }

    /// Ready: Checks subtasks. If no subtasks exist, Tech Lead decomposes it dynamically by Acceptance Criteria (DoD). If subtasks exist, moves to in_progress.
    async fn handle_ready_story(&self, story: &Story) -> Result<DispatchResult, String> {
        let tasks = repo::list_tasks_for_story(&self.pool, &story.id).await.map_err(|e| e.to_string())?;

        if tasks.is_empty() {
            // Tech Lead decomposes into granular DoD tasks based on Acceptance Criteria (OAI-E045A / OAI-S1511)
            let tech_lead = self.find_agent_by_role("tech_lead", &story.project_id).await?;
            let dev = self.find_developer_for_story(story).await?;

            // Terminal MCP check: si el Lead o el Dev es un agente MCP de terminal,
            // no auto-desglosar tareas en background ni auto-generar worktree; esperar a que el MCP lo gestione
            if tech_lead.provider == "mcp"
                || tech_lead.name.to_lowercase().contains("mcp")
                || tech_lead.id.to_lowercase().contains("mcp")
                || dev.provider == "mcp"
                || dev.name.to_lowercase().contains("mcp")
                || dev.id.to_lowercase().contains("mcp")
            {
                return Ok(DispatchResult {
                    story_id: story.id.clone(),
                    agent_id: Some(tech_lead.id.clone()),
                    role: Some("tech_lead".to_string()),
                    action: "awaiting_mcp_lead".to_string(),
                    status: "ready".to_string(),
                    message: format!(
                        "Historia '{}' asignada a Lead/Dev MCP ({}). En espera de gestión interactiva en terminal (desglose o stories_next).",
                        story.title, tech_lead.name
                    ),
                    tokens_used: 0,
                    cost_usd: 0.0,
                    made_progress: false,
                });
            }

            // Governance warning: recommend story splitting if SP > 5
            if story.story_points > 5 {
                let warn_msg = format!(
                    "⚠️ [Scrum Governance] Historia '{}' tiene {} SP (> 5 SP). Se recomienda considerar Story Splitting en próximas sesiones de refinamiento para reducir riesgo y variabilidad.",
                    story.title, story.story_points
                );
                self.emit_log(
                    Some(&story.id),
                    None,
                    Some(&tech_lead.id),
                    Some("tech_lead"),
                    "story_splitting_recommended",
                    "warning",
                    &warn_msg,
                    50,
                    0.0001,
                )
                .await;
            }

            let decomposed_tasks = self.decompose_story_criteria(story);

            // Tech Lead prepara el espacio git: rama de sprint (desde el tronco) + rama y worktree de la historia
            let ws = match self.prepare_story_workspace(story).await {
                Ok(ws) => ws,
                Err(e) => return Ok(self.block_story(story, Some(&tech_lead.id), "tech_lead", &e).await),
            };
            self.emit_log(
                Some(&story.id),
                None,
                Some(&tech_lead.id),
                Some("tech_lead"),
                "git_workspace_ready",
                "ready",
                &format!(
                    "🌿 Tech Lead ({}) preparó '{}' en {} (desde '{}'). Worktree: {}",
                    tech_lead.name, ws.story_branch, ws.repo_name, ws.sprint_branch, ws.worktree_path
                ),
                0,
                0.0,
            )
            .await;

            // Sprint Planning: el agente Tech Lead desglosa leyendo el código (solo lectura) con su contexto.
            // Si no está disponible o no devuelve un plan válido, se usa el desglose mecánico por criterios.
            let (plan, plan_tokens, plan_why) = planner::run_planner(
                &self.pool,
                &tech_lead,
                story,
                Some(std::path::Path::new(&ws.worktree_path)),
                Some(&ws.repo_name),
            )
            .await;
            let plan_source = match &plan {
                Some(p) => match planner::apply_plan(&self.pool, story, p, Some(&dev.id), &tech_lead).await {
                    Ok(n) => format!("plan del agente ({} tareas, {} puntos fuera del desarrollo)", n, p.non_dev.len()),
                    Err(e) => return Err(format!("No se pudieron crear las tareas del plan: {}", e)),
                },
                None => {
                    let n = decomposed_tasks.len();
                    for t_title in decomposed_tasks {
                        let task_id = format!("task-{}", &uuid::Uuid::new_v4().to_string()[..8]);
                        let _ = repo::create_task(&self.pool, &task_id, &story.id, &t_title, Some(&dev.id)).await;
                    }
                    format!("desglose mecánico por criterios ({} tareas; {})", n, plan_why)
                }
            };
            if plan_tokens > 0 {
                let cost = (plan_tokens as f64 / 1_000_000.0) * 3.0;
                let _ = sqlx::query("UPDATE stories SET consumed_tokens = consumed_tokens + ?, consumed_cost_usd = consumed_cost_usd + ? WHERE id = ?")
                    .bind(plan_tokens)
                    .bind(cost)
                    .bind(&story.id)
                    .execute(&self.pool)
                    .await;
            }

            // Persist assignment on the story so the board reflects the owner immediately
            let _ = sqlx::query("UPDATE stories SET assigned_agent_id = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(&dev.id)
                .bind(&story.id)
                .execute(&self.pool)
                .await;

            let msg = format!(
                "Tech Lead ({}) planificó '{}': {}. Asignada a {}.{}",
                tech_lead.name,
                story.title,
                plan_source,
                dev.name,
                if planner::plan_review_pending(story) {
                    " Tiene el tag 'revisar-plan': no arranca hasta que el arquitecto agregue 'plan-aprobado'."
                } else {
                    ""
                }
            );

            self.emit_log(
                Some(&story.id),
                None,
                Some(&tech_lead.id),
                Some("tech_lead"),
                "tasks_decomposed",
                "success",
                &msg,
                350,
                0.003,
            )
            .await;

            return Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: Some(tech_lead.id),
                role: Some("tech_lead".to_string()),
                action: "decompose_tasks".to_string(),
                status: "ready".to_string(),
                message: msg,
                tokens_used: 350,
                cost_usd: 0.003,
                made_progress: true,
            });
        }

        // Compuerta de revisión del plan: con 'revisar-plan' y sin 'plan-aprobado' no arranca
        if planner::plan_review_pending(story) {
            return Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: None,
                role: Some("tech_lead".to_string()),
                action: "awaiting_plan_approval".to_string(),
                status: "ready".to_string(),
                message: format!("'{}' espera el tag 'plan-aprobado' del arquitecto antes de arrancar.", story.title),
                tokens_used: 0,
                cost_usd: 0.0,
                made_progress: false,
            });
        }

        // Has tasks: dispatch to Developer and move story to in_progress
        let dev = match &story.assigned_agent_id {
            Some(aid) => repo::get_agent_by_id(&self.pool, aid)
                .await
                .ok()
                .flatten()
                .unwrap_or(self.find_developer_for_story(story).await?),
            None => self.find_developer_for_story(story).await?,
        };

        // OAI-B421C / OAI-S1508: Límite WIP Estricto (máx 1 historia activa 'in_progress' por desarrollador)
        let active_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM stories WHERE assigned_agent_id = ? AND status = 'in_progress' AND id != ?"
        )
        .bind(&dev.id)
        .bind(&story.id)
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);

        if active_count >= 1 {
            let msg = format!(
                "🛑 [Límite WIP Estricto] Desarrollador '{}' ya tiene 1 historia en 'in_progress'. Historia '{}' permanece en espera ('ready').",
                dev.name, story.title
            );

            self.emit_log(
                Some(&story.id),
                None,
                Some(&dev.id),
                Some("scrum_master"),
                "wip_limit_held",
                "ready",
                &msg,
                25,
                0.0001,
            )
            .await;

            return Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: Some(dev.id),
                role: Some("scrum_master".to_string()),
                action: "wip_limit_held".to_string(),
                status: "ready".to_string(),
                message: msg,
                tokens_used: 25,
                cost_usd: 0.0001,
                made_progress: false,
            });
        }

        // Terminal MCP check: si el desarrollador asignado es un cliente MCP de terminal,
        // esperar a que lo jale interactivamente con stories_next (no auto-iniciar en background)
        if dev.provider == "mcp"
            || dev.name.to_lowercase().contains("mcp")
            || dev.id.to_lowercase().contains("mcp")
        {
            return Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: Some(dev.id.clone()),
                role: Some("developer".to_string()),
                action: "awaiting_mcp_pull".to_string(),
                status: "ready".to_string(),
                message: format!("Historia lista para que el desarrollador MCP ({}) la tome en terminal (stories_next).", dev.name),
                tokens_used: 0,
                cost_usd: 0.0,
                made_progress: false,
            });
        }

        let _ = repo::update_story_status(&self.pool, &story.id, "in_progress").await;

        // Ensure at least first task is in_progress
        if let Some(first_task) = tasks.iter().find(|t| t.status == "todo") {
            let _ = repo::update_task(&self.pool, &first_task.id, Some("in_progress"), None).await;
        }

        let msg = format!(
            "Developer ({}) inició trabajo en '{}'. Historia transicionada a 'in_progress'",
            dev.name, story.title
        );

        self.emit_log(
            Some(&story.id),
            None,
            Some(&dev.id),
            Some("developer"),
            "development_started",
            "in_progress",
            &msg,
            150,
            0.001,
        )
        .await;

        Ok(DispatchResult {
            story_id: story.id.clone(),
            agent_id: Some(dev.id),
            role: Some("developer".to_string()),
            action: "start_development".to_string(),
            status: "in_progress".to_string(),
            message: msg,
            tokens_used: 150,
            cost_usd: 0.001,
            made_progress: true,
        })
    }

    /// In Progress: Developer completes remaining tasks. When all tasks are done -> moves to 'review'.
    async fn handle_in_progress_story(&self, story: &Story) -> Result<DispatchResult, String> {
        let tasks = repo::list_tasks_for_story(&self.pool, &story.id).await.map_err(|e| e.to_string())?;

        let pending_tasks: Vec<&Task> = tasks.iter().filter(|t| t.status != "done").collect();

        if pending_tasks.is_empty() {
            // All tasks finished -> move to qa for QA Auditor validation
            let _ = repo::update_story_status(&self.pool, &story.id, "qa").await;

            let msg = format!(
                "Todas las tareas de desarrollo de '{}' concluidas. Movida a 'qa' para validación y pruebas funcionales",
                story.title
            );

            self.emit_log(
                Some(&story.id),
                None,
                story.assigned_agent_id.as_deref(),
                Some("developer"),
                "ready_for_qa",
                "qa",
                &msg,
                80,
                0.0005,
            )
            .await;

            return Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: story.assigned_agent_id.clone(),
                role: Some("developer".to_string()),
                action: "complete_development".to_string(),
                status: "qa".to_string(),
                message: msg,
                tokens_used: 80,
                cost_usd: 0.0005,
                made_progress: true,
            });
        }

        // Advance active task using AgentSpawner
        if let Some(active_task) = pending_tasks.first() {
            let dev = match &story.assigned_agent_id {
                Some(aid) => repo::get_agent_by_id(&self.pool, aid)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(self.find_developer_for_story(story).await?),
                None => self.find_developer_for_story(story).await?,
            };

            // Human Product Owner check: Never dispatch automated AI turns for human PO tasks
            if dev.role == "product_owner" || dev.id.starts_with("user-") {
                return Ok(DispatchResult {
                    story_id: story.id.clone(),
                    agent_id: Some(dev.id),
                    role: Some("product_owner".to_string()),
                    action: "awaiting_po_action".to_string(),
                    status: "in_progress".to_string(),
                    message: format!("Historia asignada al Product Owner humano ({}). En espera de acción manual del PO.", dev.name),
                    tokens_used: 0,
                    cost_usd: 0.0,
                    made_progress: false,
                });
            }

            // MCP Client check: Never dispatch automated background CLI runs for terminal MCP agents
            if dev.provider == "mcp"
                || dev.name.to_lowercase().contains("mcp")
                || dev.id.to_lowercase().contains("mcp")
            {
                return Ok(DispatchResult {
                    story_id: story.id.clone(),
                    agent_id: Some(dev.id.clone()),
                    role: Some("developer".to_string()),
                    action: "awaiting_mcp_client".to_string(),
                    status: "in_progress".to_string(),
                    message: format!("Historia asignada a cliente MCP externo ({}). En espera de ejecución interactiva en terminal.", dev.name),
                    tokens_used: 0,
                    cost_usd: 0.0,
                    made_progress: false,
                });
            }

            // Worktree aislado de la historia (se crea si la historia es anterior a este flujo o si se borró)
            let ws = match self.prepare_story_workspace(story).await {
                Ok(ws) => ws,
                Err(e) => return Ok(self.block_story(story, Some(&dev.id), "dispatcher", &e).await),
            };
            let wt_path = std::path::PathBuf::from(&ws.worktree_path);
            match git_flow::current_branch(&wt_path).await {
                Ok(b) if b == ws.story_branch => {}
                Ok(b) => {
                    let reason = format!("El worktree {} está en '{}' y no en '{}'. Revísalo a mano antes de continuar.", ws.worktree_path, b, ws.story_branch);
                    return Ok(self.block_story(story, Some(&dev.id), "dispatcher", &reason).await);
                }
                Err(e) => return Ok(self.block_story(story, Some(&dev.id), "dispatcher", &e).await),
            }
            let working_dir = Some(ws.worktree_path.clone());

            // OAI-51004: Diálogo de Resolución / Validación de Repositorio en Disco
            if let Some(ref dir) = working_dir {
                if !std::path::Path::new(dir).exists() {
                    let err_msg = format!("🛑 [Mapeador Multi-Repo] La ruta local '{}' no existe en disco para la historia '{}'. Configure o corrija la ruta en el Catálogo de Repositorios.", dir, story.title);
                    self.emit_log(
                        Some(&story.id),
                        Some(&active_task.id),
                        Some(&dev.id),
                        Some("dispatcher"),
                        "unresolved_workspace",
                        "blocked",
                        &err_msg,
                        0,
                        0.0,
                    ).await;
                    let _ = repo::update_story_details(
                        &self.pool,
                        &story.id,
                        &story.title,
                        story.description.as_deref(),
                        story.story_points,
                        story.estimated_tokens,
                        story.tags.as_deref(),
                        story.assigned_agent_id.as_deref(),
                        story.epic_id.as_deref(),
                        Some(true),
                        Some(&format!("Ruta inexistente: {}", dir)),
                    ).await;
                    return Ok(DispatchResult {
                        story_id: story.id.clone(),
                        agent_id: Some(dev.id.clone()),
                        role: Some("product_owner".to_string()),
                        action: "unresolved_workspace".to_string(),
                        status: "blocked".to_string(),
                        message: err_msg,
                        tokens_used: 0,
                        cost_usd: 0.0,
                        made_progress: false,
                    });
                }
            } else {
                let err_msg = format!("🛑 [Mapeador Multi-Repo] No se encontró ningún repositorio vinculado para el módulo de la historia '{}'. Configure el repositorio en el Gestor de Proyectos.", story.title);
                self.emit_log(
                    Some(&story.id),
                    Some(&active_task.id),
                    Some(&dev.id),
                    Some("dispatcher"),
                    "unresolved_workspace",
                    "blocked",
                    &err_msg,
                    0,
                    0.0,
                ).await;
                let _ = repo::update_story_details(
                    &self.pool,
                    &story.id,
                    &story.title,
                    story.description.as_deref(),
                    story.story_points,
                    story.estimated_tokens,
                    story.tags.as_deref(),
                    story.assigned_agent_id.as_deref(),
                    story.epic_id.as_deref(),
                    Some(true),
                    Some("Sin repositorio vinculado en catálogo multi-repo"),
                ).await;
                return Ok(DispatchResult {
                    story_id: story.id.clone(),
                    agent_id: Some(dev.id.clone()),
                    role: Some("product_owner".to_string()),
                    action: "unresolved_workspace".to_string(),
                    status: "blocked".to_string(),
                    message: err_msg,
                    tokens_used: 0,
                    cost_usd: 0.0,
                    made_progress: false,
                });
            }

            // Mark active subtask as in_progress in DB so Kanban board reflects live work (OAI-S1528)
            if let Ok(Some(in_prog_task)) = repo::update_task(&self.pool, &active_task.id, Some("in_progress"), None).await {
                if let Some(bc) = &self.broadcaster {
                    bc.broadcast(AppEvent {
                        event_type: "task_updated".to_string(),
                        payload: serde_json::to_value(&in_prog_task).unwrap_or_default(),
                    });
                }
            }

            // Set active execution in daemon_state and broadcast SSE (OAI-A821E / OAI-S1507)
            let _ = repo::set_daemon_active_task(
                &self.pool,
                Some(&dev.name),
                Some(&story.title),
                Some(&active_task.title),
                working_dir.as_deref(),
            )
            .await;

            if let Some(bc) = &self.broadcaster {
                bc.broadcast(AppEvent {
                    event_type: "daemon_state_changed".to_string(),
                    payload: serde_json::json!({
                        "is_enabled": true,
                        "active_runs": 1,
                        "active_agent_name": &dev.name,
                        "active_story_title": &story.title,
                        "active_task_title": &active_task.title,
                        "active_working_dir": working_dir.as_deref(),
                        "active_started_at": chrono::Utc::now().to_rfc3339(),
                    }),
                });
            }

            // Execute technical step with AgentSpawner (Claude Code or AGY based on provider)
            let imported_context = repo::build_agent_imported_context(&self.pool, &dev.id).await;
            let rt = repo_runtime(&self.pool, &story.project_id, &ws.repo_name).await;
            // Sesión del CLI: si el turno anterior de esta tarea quedó a medias por un reinicio, se reanuda
            let session = if AgentSpawner::runs_on_claude_cli(&dev) {
                sessions::plan_for_task(&self.pool, &story.id, &active_task.id, &dev.id, &ws.worktree_path).await
            } else {
                sessions::SessionPlan::None
            };
            if let sessions::SessionPlan::Resume(ref sid) = session {
                self.emit_log(
                    Some(&story.id), Some(&active_task.id), Some(&dev.id), Some("dispatcher"),
                    "agent_session_resumed", "in_progress",
                    &format!("{} retoma la tarea '{}' donde quedó al reiniciarse el orquestador (sesión {}).", dev.name, active_task.title, sid),
                    0, 0.0,
                ).await;
            }
            let turn_ctx = sessions::TurnContext::for_agent(
                &self.pool,
                &dev,
                if AgentSpawner::runs_on_claude_cli(&dev) { "claude" } else { "agy" },
            )
            .await;
            let turn_id = sessions::start(&self.pool, &session, &story.id, &active_task.id, &dev.id, &ws.worktree_path, &turn_ctx).await;
            let dev_rules = format!(
                "{}{}",
                crate::containment::governance::active_prompt_block(&self.pool, &story.project_id, false).await,
                developer_git_rules(&ws, story.tags.as_deref().unwrap_or(""), &rt)
            );
            let mut execution_res = AgentSpawner::dispatch_agent_turn(
                &dev,
                &story.title,
                story.description.as_deref().unwrap_or(""),
                story.acceptance_criteria.as_deref().unwrap_or(""),
                &active_task.title,
                working_dir.as_deref(),
                rt.agent_timeout_minutes,
                &imported_context,
                &dev_rules,
                &session,
            )
            .await;
            // El CLI ya no tiene la sesión (borrada o de otra máquina): se repite el turno desde cero
            if let sessions::SessionPlan::Resume(ref sid) = session {
                if matches!(execution_res, Ok(ref out) if out.exit_code != 0 && sessions::resume_not_found(&out.stdout, &out.stderr)) {
                    sessions::abandon(&self.pool, sid).await;
                    let fresh = sessions::SessionPlan::New(uuid::Uuid::new_v4().to_string());
                    let fresh_id = sessions::start(&self.pool, &fresh, &story.id, &active_task.id, &dev.id, &ws.worktree_path, &turn_ctx).await;
                    execution_res = AgentSpawner::dispatch_agent_turn(
                        &dev,
                        &story.title,
                        story.description.as_deref().unwrap_or(""),
                        story.acceptance_criteria.as_deref().unwrap_or(""),
                        &active_task.title,
                        working_dir.as_deref(),
                        rt.agent_timeout_minutes,
                        &imported_context,
                        &dev_rules,
                        &fresh,
                    )
                    .await;
                    let code = execution_res.as_ref().map(|o| o.exit_code).unwrap_or(1);
                    sessions::finish(&self.pool, &fresh_id, code).await;
                } else {
                    let code = execution_res.as_ref().map(|o| o.exit_code).unwrap_or(1);
                    sessions::finish(&self.pool, sid, code).await;
                }
            } else {
                let code = execution_res.as_ref().map(|o| o.exit_code).unwrap_or(1);
                sessions::finish(&self.pool, &turn_id, code).await;
            }

            // Clear active execution state from daemon_state and broadcast SSE
            let _ = repo::set_daemon_active_task(&self.pool, None, None, None, None).await;
            if let Some(bc) = &self.broadcaster {
                bc.broadcast(AppEvent {
                    event_type: "daemon_state_changed".to_string(),
                    payload: serde_json::json!({
                        "is_enabled": true,
                        "active_runs": 0,
                        "active_agent_name": null,
                        "active_story_title": null,
                        "active_task_title": null,
                        "active_working_dir": null,
                        "active_started_at": null,
                    }),
                });
            }

            let execution = execution_res.unwrap_or_else(|e| crate::runner::agent_spawner::AgentExecutionOutput {
                exit_code: 1,
                stdout: e,
                stderr: String::new(),
                duration_ms: 100,
                tokens_estimated: 120,
            });

            if execution.exit_code == 0 {
                // Post-turno: el agente no debe haber cambiado de rama; lo no commiteado se commitea para no perderlo
                match git_flow::current_branch(&wt_path).await {
                    Ok(b) if b == ws.story_branch => {}
                    other => {
                        let reason = format!(
                            "Tras el turno de {}, el worktree {} ya no está en '{}' ({:?}). Revísalo a mano.",
                            dev.name, ws.worktree_path, ws.story_branch, other
                        );
                        return Ok(self.block_story(story, Some(&dev.id), "dispatcher", &reason).await);
                    }
                }
                let code = git_flow::story_code(&story.title).unwrap_or_else(|| story.id.clone());
                if let Ok(true) = git_flow::autocommit(
                    &wt_path,
                    &format!("chore({}): cambios sin commitear del turno «{}»", code, truncate_chars(&active_task.title, 60)),
                )
                .await
                {
                    self.emit_log(
                        Some(&story.id), Some(&active_task.id), Some(&dev.id), Some("dispatcher"),
                        "git_autocommit", "in_progress",
                        &format!("El agente {} dejó cambios sin commitear; se commitearon en '{}'.", dev.name, ws.story_branch),
                        0, 0.0,
                    ).await;
                }
                if let Some(steps) = git_flow::extract_how_to_test(&execution.stdout) {
                    let entry = format!("### {}\n{}\n", active_task.title, steps);
                    let _ = sqlx::query(
                        "UPDATE story_git SET how_to_test = COALESCE(how_to_test || char(10), '') || ?, updated_at = CURRENT_TIMESTAMP WHERE story_id = ?",
                    )
                    .bind(&entry)
                    .bind(&story.id)
                    .execute(&self.pool)
                    .await;
                }

                if let Ok(Some(done_task)) = repo::update_task(&self.pool, &active_task.id, Some("done"), None).await {
                    if let Some(bc) = &self.broadcaster {
                        bc.broadcast(AppEvent {
                            event_type: "task_updated".to_string(),
                            payload: serde_json::to_value(&done_task).unwrap_or_default(),
                        });
                    }
                }

                // Immediately mark the next pending task as 'in_progress' so the UI transitions seamlessly without a gray gap
                if let Some(next_task) = pending_tasks.get(1) {
                    if let Ok(Some(next_in_prog)) = repo::update_task(&self.pool, &next_task.id, Some("in_progress"), None).await {
                        if let Some(bc) = &self.broadcaster {
                            bc.broadcast(AppEvent {
                                event_type: "task_updated".to_string(),
                                payload: serde_json::to_value(&next_in_prog).unwrap_or_default(),
                            });
                        }
                    }
                }

                let msg = format!(
                    "Tarea completada por {} ({} ms, {} tok): '{}' en historia '{}'",
                    dev.name, execution.duration_ms, execution.tokens_estimated, active_task.title, story.title
                );

                let tokens_used = execution.tokens_estimated;
                let cost_usd = (tokens_used as f64 / 1_000_000.0) * 3.0; // standard $3/1M baseline

                // FinOps: update story consumed tokens and cost (OAI-S1512)
                let _ = sqlx::query(
                    "UPDATE stories SET consumed_tokens = consumed_tokens + ?, consumed_cost_usd = consumed_cost_usd + ? WHERE id = ?"
                )
                .bind(tokens_used)
                .bind(cost_usd)
                .bind(&story.id)
                .execute(&self.pool)
                .await;

                self.emit_log(
                    Some(&story.id),
                    Some(&active_task.id),
                    Some(&dev.id),
                    Some("developer"),
                    "task_completed",
                    "in_progress",
                    &msg,
                    tokens_used,
                    cost_usd,
                )
                .await;

                return Ok(DispatchResult {
                    story_id: story.id.clone(),
                    agent_id: Some(dev.id),
                    role: Some("developer".to_string()),
                    action: "advance_task".to_string(),
                    status: "in_progress".to_string(),
                    message: msg,
                    tokens_used,
                    cost_usd,
                    made_progress: true,
                });
            } else {
                let error_detail = if !execution.stderr.trim().is_empty() {
                    execution.stderr.trim()
                } else if !execution.stdout.trim().is_empty() {
                    execution.stdout.trim()
                } else {
                    "Sin detalle de error (proceso abortado o sin salida)"
                };

                let display_detail = truncate_chars(error_detail, 300);

                let err_msg = format!(
                    "Fallo en tarea por {} (exit code {}): '{}' | {}",
                    dev.name, execution.exit_code, active_task.title, display_detail
                );

                self.emit_log(
                    Some(&story.id),
                    Some(&active_task.id),
                    Some(&dev.id),
                    Some("developer"),
                    "task_failed",
                    "in_progress",
                    &err_msg,
                    execution.tokens_estimated,
                    0.001,
                )
                .await;

                return Err(err_msg);
            }
        }

        Ok(DispatchResult {
            story_id: story.id.clone(),
            agent_id: story.assigned_agent_id.clone(),
            role: Some("developer".to_string()),
            action: "waiting".to_string(),
            status: "in_progress".to_string(),
            message: "Esperando avance de tareas".to_string(),
            tokens_used: 0,
            cost_usd: 0.0,
            made_progress: false,
        })
    }

    /// QA: QA Auditor audits story DoD and criteria. When approved, moves to 'review' for Product Owner approval (OAI-S1515).
    async fn handle_qa_story(&self, story: &Story) -> Result<DispatchResult, String> {
        let qa = self.find_agent_by_role("qa", &story.project_id).await?;

        // Validate DoD: tasks completed, criteria verified
        let tasks = repo::list_tasks_for_story(&self.pool, &story.id).await.map_err(|e| e.to_string())?;
        let all_tasks_done = tasks.iter().all(|t| t.status == "done");

        if all_tasks_done {
            self.run_qa_audit(story, &qa).await
        } else {
            // QA rejects -> send back to in_progress
            let _ = repo::update_story_status(&self.pool, &story.id, "in_progress").await;

            let msg = format!(
                "⚠️ QA Auditor ({}) rechazó '{}': hay tareas pendientes de ejecución. Devuelta a 'in_progress'",
                qa.name, story.title
            );

            self.emit_log(
                Some(&story.id),
                None,
                Some(&qa.id),
                Some("qa"),
                "qa_audit_failed",
                "in_progress",
                &msg,
                300,
                0.003,
            )
            .await;

            Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: Some(qa.id),
                role: Some("qa".to_string()),
                action: "qa_rejected".to_string(),
                status: "in_progress".to_string(),
                message: msg,
                tokens_used: 300,
                cost_usd: 0.003,
                made_progress: false,
            })
        }
    }

    /// Review: Story was verified by QA & TCB. Under Scrum Master Governance Gate,
    /// the story can only transition to 'done' if all associated tasks are completed
    /// and any post-sprint-review observations or git branches are verified.
    async fn handle_review_story(&self, story: &Story) -> Result<DispatchResult, String> {
        let sm = match self.find_agent_by_role("scrum_master", &story.project_id).await {
            Ok(a) => a,
            Err(_) => crate::db::models::Agent {
                id: "scrum-master-guard".to_string(),
                project_id: Some(story.project_id.clone()),
                name: "Scrum Master Guard".to_string(),
                role: "scrum_master".to_string(),
                provider: "system".to_string(),
                model_name: "governance-engine".to_string(),
                status: "active".to_string(),
                current_task_id: None,
                system_prompt: None,
                owner_id: Some(crate::owner::id().to_string()),
                slug: None,
                current_revision_id: None,
                created_at: None,
            },
        };

        // 1. Check if there are incomplete tasks for this story
        let pending_tasks = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM tasks WHERE story_id = ? AND status != 'done'"
        )
        .bind(&story.id)
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);

        if pending_tasks > 0 {
            let msg = format!(
                "Scrum Master ({}) retiene '{}' en 'review': tiene {} subtarea(s) técnica(s) pendientes de integración o verificación.",
                sm.name, story.title, pending_tasks
            );
            self.emit_log(
                Some(&story.id),
                None,
                Some(&sm.id),
                Some("scrum_master"),
                "review_gate_pending_tasks",
                "review",
                &msg,
                50,
                0.0001,
            )
            .await;

            return Ok(DispatchResult {
                story_id: story.id.clone(),
                agent_id: Some(sm.id),
                role: Some("scrum_master".to_string()),
                action: "retained_in_review".to_string(),
                status: "review".to_string(),
                message: msg,
                tokens_used: 50,
                cost_usd: 0.0001,
                made_progress: false,
            });
        }

        // 2. All technical requirements & tasks satisfied: Scrum Master certifies and moves to done
        let _ = repo::update_story_status(&self.pool, &story.id, "done").await;

        let message = format!(
            "Scrum Master ({}) certificó gobernanza de integración para '{}': ramas integradas y 0 subtareas pendientes. Transicionada a 'done'.",
            sm.name, story.title
        );

        self.emit_log(
            Some(&story.id),
            None,
            Some(&sm.id),
            Some("scrum_master"),
            "scrum_review_gate_passed",
            "done",
            &message,
            50,
            0.0001,
        )
        .await;

        Ok(DispatchResult {
            story_id: story.id.clone(),
            agent_id: Some(sm.id),
            role: Some("scrum_master".to_string()),
            action: "scrum_review_gate_passed".to_string(),
            status: "done".to_string(),
            message,
            tokens_used: 50,
            cost_usd: 0.0001,
            made_progress: true,
        })
    }

    // ───────────────────────── Flujo git (rama de sprint + worktree por historia) ─────────────────────────

    async fn load_story_git(&self, story_id: &str) -> Option<StoryGit> {
        sqlx::query_as::<_, StoryGit>("SELECT * FROM story_git WHERE story_id = ?")
            .bind(story_id)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
    }

    /// Paso del Tech Lead: asegura `sprint-N` (desde el tronco) y la rama + worktree de la historia.
    /// Idempotente; si la historia ya se mergeó y vuelve a trabajo, se recrea desde la punta de sprint.
    async fn prepare_story_workspace(&self, story: &Story) -> Result<StoryGit, String> {
        let _guard = git_flow::GIT_LOCK.lock().await;
        let repo = self
            .resolve_repo(story)
            .await
            .ok_or_else(|| format!("No hay repositorio vinculado para '{}'. Configúralo en el catálogo multi-repo.", story.title))?;
        let repo_path = std::path::PathBuf::from(&repo.local_path);
        if !repo_path.join(".git").exists() {
            return Err(format!("La ruta '{}' no es un repositorio git. Corrígela en el catálogo de repositorios.", repo.local_path));
        }

        let existing = self.load_story_git(&story.id).await;
        let (sprint_branch, story_branch) = match &existing {
            Some(g) if g.repo_path == repo.local_path => (g.sprint_branch.clone(), g.story_branch.clone()),
            _ => {
                let sprint_id = story.sprint_id.as_deref().ok_or_else(|| format!("La historia '{}' no pertenece a ningún sprint.", story.title))?;
                let sprint_name: String = sqlx::query_scalar("SELECT name FROM sprints WHERE id = ?")
                    .bind(sprint_id)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(|e| e.to_string())?
                    .unwrap_or_default();
                (
                    git_flow::sprint_branch_name(&sprint_name, sprint_id),
                    git_flow::story_branch_name(&story.title, &story.id),
                )
            }
        };
        let wt = git_flow::worktree_path_for(&repo.name, &story_branch);

        let base_refs: Vec<String> = repo
            .sprint_base_refs
            .as_deref()
            .unwrap_or("")
            .split(',')
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .collect();
        let sprint_desc = git_flow::ensure_sprint_branch_with_base(&repo_path, &repo.default_branch, &sprint_branch, &base_refs).await?;
        if !sprint_desc.contains("ya existía") {
            println!("🌿 [Git Flow] {}: {}", repo.name, sprint_desc);
        }
        git_flow::ensure_story_worktree(&repo_path, &sprint_branch, &story_branch, &wt).await?;
        let rt = repo_runtime(&self.pool, &story.project_id, &repo.name).await;
        git_flow::copy_extra_local_files(&repo_path, &wt, &rt.local_files).await;

        sqlx::query(
            "INSERT INTO story_git (story_id, repo_name, repo_path, sprint_branch, story_branch, worktree_path, state)
             VALUES (?, ?, ?, ?, ?, ?, 'active')
             ON CONFLICT(story_id) DO UPDATE SET
                repo_name = excluded.repo_name, repo_path = excluded.repo_path,
                sprint_branch = excluded.sprint_branch, story_branch = excluded.story_branch,
                worktree_path = excluded.worktree_path, state = 'active', updated_at = CURRENT_TIMESTAMP",
        )
        .bind(&story.id)
        .bind(&repo.name)
        .bind(&repo.local_path)
        .bind(&sprint_branch)
        .bind(&story_branch)
        .bind(wt.to_string_lossy().to_string())
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        self.load_story_git(&story.id).await.ok_or_else(|| "No se pudo leer story_git".to_string())
    }

    /// Bloquea la historia para revisión humana (el supervisor ignora historias bloqueadas).
    /// Rechazo de una entrega (por QA o por el gate de verificación): suma un intento, crea la tarea de
    /// corrección y devuelve la historia a 'ready'; al llegar a `max` intentos la bloquea.
    #[allow(clippy::too_many_arguments)]
    async fn register_rejection(
        &self,
        story: &Story,
        ws: &StoryGit,
        actor_id: &str,
        who: &str,
        reason: &str,
        report: &str,
        event: &str,
        max: i64,
        tokens_used: i64,
        cost_usd: f64,
    ) -> DispatchResult {
        // Evidencia para la retrospectiva: origen y causa del rechazo
        let (source, cause, reason) = if event == "verify_failed" {
            ("verify", "failing_tests".to_string(), reason.to_string())
        } else {
            let (cause, rest) = crate::retro::split_cause(reason);
            ("qa", cause, rest)
        };
        crate::retro::record_rework(&self.pool, &story.id, source, &cause, &reason, Some(actor_id)).await;
        let reason = reason.as_str();
        let _ = sqlx::query("UPDATE story_git SET qa_rejections = qa_rejections + 1, last_qa_report = ?, updated_at = CURRENT_TIMESTAMP WHERE story_id = ?")
            .bind(report)
            .bind(&story.id)
            .execute(&self.pool)
            .await;
        let n = ws.qa_rejections + 1;
        if n >= max {
            let why = format!("{} rechazó la historia (intento {} de {}). Último motivo: {}", who, n, max, reason);
            return self.block_story(story, Some(actor_id), "qa", &why).await;
        }
        let task_id = format!("task-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let task_title = format!("Corregir hallazgos de {} (#{}): {}", who, n, truncate_chars(reason, 300));
        let _ = repo::create_task(&self.pool, &task_id, &story.id, &task_title, story.assigned_agent_id.as_deref()).await;
        // vuelve por 'ready' para que respete el límite WIP del desarrollador
        let _ = repo::update_story_status(&self.pool, &story.id, "ready").await;
        let msg = format!("⚠️ {} rechazó '{}' (intento {}/{}): {}", who, story.title, n, max, truncate_chars(reason, 600));
        self.emit_log(Some(&story.id), None, Some(actor_id), Some("qa"), event, "in_progress", &msg, tokens_used, cost_usd).await;
        DispatchResult {
            story_id: story.id.clone(),
            agent_id: Some(actor_id.to_string()),
            role: Some("qa".to_string()),
            action: "qa_rejected".to_string(),
            status: "ready".to_string(),
            message: msg,
            tokens_used,
            cost_usd,
            made_progress: true,
        }
    }

    /// Gate de verificación determinista (antes de QA). `Ok(None)`: puede seguir a QA.
    /// `Ok(Some(..))`: la historia volvió al desarrollador o quedó bloqueada.
    async fn verify_gate(
        &self,
        story: &Story,
        ws: &StoryGit,
        rt: &RepoRuntime,
        qa_id: &str,
        max: i64,
    ) -> Result<Option<DispatchResult>, String> {
        let Some(raw) = rt.verify_command.as_deref() else {
            self.emit_log(Some(&story.id), None, None, Some("qa"), "verify_skipped", "qa",
                &format!("ℹ️ '{}': el repo {} no tiene comando de verificación; QA audita sin verificación automática.", story.title, ws.repo_name),
                0, 0.0).await;
            return Ok(None);
        };
        let wt = std::path::PathBuf::from(&ws.worktree_path);
        let head = git_flow::head_commit(&wt).await?;
        if ws.verified_commit.as_deref() == Some(head.as_str()) {
            return Ok(None); // esta misma entrega ya pasó la verificación
        }
        let command = render_test_instructions(raw, &ws.story_branch);
        let budget = crate::runner::agent_spawner::TurnBudget::from_minutes(rt.agent_timeout_minutes);
        let log = verify::log_path_for(&ws.story_branch);
        self.emit_log(Some(&story.id), None, None, Some("qa"), "verify_started", "qa",
            &format!("🧪 Verificación automática de '{}' en {}: {}", story.title, ws.repo_name, truncate_chars(&command, 300)),
            0, 0.0).await;
        let _ = repo::set_daemon_active_task(&self.pool, Some("Verificación automática"), Some(&story.title), Some("Gate de verificación"), Some(&ws.worktree_path)).await;
        let outcome = verify::run(&command, &wt, &ws.story_branch, std::time::Duration::from_secs(budget.base_secs)).await;
        let _ = repo::set_daemon_active_task(&self.pool, None, None, None, None).await;

        match outcome {
            verify::VerifyOutcome::Passed { secs, .. } => {
                let _ = sqlx::query("UPDATE story_git SET verified_commit = ?, updated_at = CURRENT_TIMESTAMP WHERE story_id = ?")
                    .bind(&head)
                    .bind(&story.id)
                    .execute(&self.pool)
                    .await;
                self.emit_log(Some(&story.id), None, None, Some("qa"), "verify_passed", "qa",
                    &format!("✅ Verificación automática de '{}' superada en {} s; pasa a QA.", story.title, secs), 0, 0.0).await;
                Ok(None)
            }
            verify::VerifyOutcome::Failed { exit_code, secs, tail } => {
                let reason = format!(
                    "la verificación automática falló (exit {}, {} s). Ejecuta `{}` en tu worktree y corrige. Final de la salida:\n{}",
                    exit_code, secs, truncate_chars(&command, 300), tail
                );
                let report = format!("VERIFICACIÓN AUTOMÁTICA FALLIDA (exit {})\nLog completo: {}\n\n{}", exit_code, log.display(), tail);
                Ok(Some(
                    self.register_rejection(story, ws, qa_id, "La verificación automática", &reason, &report, "verify_failed", max, 0, 0.0)
                        .await,
                ))
            }
            verify::VerifyOutcome::Unavailable { reason, tail } => {
                let why = format!(
                    "Verificación automática sin resultado: {}. La historia no avanza hasta que se pueda verificar. Log: {}{}",
                    reason,
                    log.display(),
                    if tail.trim().is_empty() { String::new() } else { format!("\n{}", truncate_chars(&tail, 400)) }
                );
                Ok(Some(self.block_story(story, None, "qa", &why).await))
            }
        }
    }

    async fn block_story(&self, story: &Story, agent_id: Option<&str>, role: &str, reason: &str) -> DispatchResult {
        let _ = sqlx::query("UPDATE stories SET is_blocked = 1, block_reason = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(truncate_chars(reason, 500))
            .bind(&story.id)
            .execute(&self.pool)
            .await;
        let msg = format!("🛑 Historia '{}' bloqueada: {}", story.title, reason);
        self.emit_log(Some(&story.id), None, agent_id, Some(role), "story_blocked", "blocked", &msg, 0, 0.0).await;
        DispatchResult {
            story_id: story.id.clone(),
            agent_id: agent_id.map(String::from),
            role: Some(role.to_string()),
            action: "story_blocked".to_string(),
            status: "blocked".to_string(),
            message: msg,
            tokens_used: 0,
            cost_usd: 0.0,
            made_progress: false,
        }
    }

    /// QA real: un turno del agente QA audita el diff contra el DoD y emite un veredicto.
    /// Aprobada -> squash a la rama de sprint y 'review'. Rechazada -> tarea de corrección y 'in_progress'.
    async fn run_qa_audit(&self, story: &Story, qa: &Agent) -> Result<DispatchResult, String> {
        const MAX_QA_REJECTIONS: i64 = 3;

        let ws = match self.prepare_story_workspace(story).await {
            Ok(ws) => ws,
            Err(e) => return Ok(self.block_story(story, Some(&qa.id), "qa", &e).await),
        };
        let wt = std::path::PathBuf::from(&ws.worktree_path);
        let mut diffstat = git_flow::diff_stat(&wt, &ws.sprint_branch).await.unwrap_or_default();
        if diffstat.trim().is_empty() {
            // Fallback para flujos MCP donde el agente de terminal commiteó directo en trunk/master:
            // buscar commits en el repositorio que contengan el código de la historia
            if let Some(code) = git_flow::story_code(&story.title) {
                if let Ok(stat) = git_flow::git(&wt, &["log", "-n", "1", "--stat", "--grep", &code]).await {
                    if !stat.trim().is_empty() {
                        diffstat = stat;
                    }
                }
            }
        }
        if diffstat.trim().is_empty() {
            // Segundo fallback: mostrar últimos commits del repositorio
            if let Ok(stat) = git_flow::git(&wt, &["log", "-n", "3", "--stat"]).await {
                if !stat.trim().is_empty() {
                    diffstat = stat;
                }
            }
        }
        if diffstat.trim().is_empty() {
            let reason = format!("La rama '{}' no tiene cambios respecto a '{}': QA no tiene nada que auditar.", ws.story_branch, ws.sprint_branch);
            return Ok(self.block_story(story, Some(&qa.id), "qa", &reason).await);
        }
        let rt = repo_runtime(&self.pool, &story.project_id, &ws.repo_name).await;
        if let Some(blocked_or_rejected) = self.verify_gate(story, &ws, &rt, &qa.id, MAX_QA_REJECTIONS).await? {
            return Ok(blocked_or_rejected);
        }

        let before = git_flow::head_commit(&wt).await?;
        let prompt = format!(
            "{}{}{}",
            repo::build_agent_imported_context(&self.pool, &qa.id).await,
            crate::containment::governance::active_prompt_block(&self.pool, &story.project_id, true).await,
            qa_prompt(qa, story, &ws, &diffstat, &rt)
        );

        let _ = repo::set_daemon_active_task(&self.pool, Some(&qa.name), Some(&story.title), Some("Auditoría QA"), Some(&ws.worktree_path)).await;
        if let Some(bc) = &self.broadcaster {
            bc.broadcast(AppEvent {
                event_type: "daemon_state_changed".to_string(),
                payload: serde_json::json!({
                    "is_enabled": true,
                    "active_runs": 1,
                    "active_agent_name": &qa.name,
                    "active_story_title": &story.title,
                    "active_task_title": "Auditoría QA",
                    "active_working_dir": Some(&ws.worktree_path),
                    "active_started_at": chrono::Utc::now().to_rfc3339(),
                }),
            });
        }
        self.emit_log(
            Some(&story.id),
            None,
            Some(&qa.id),
            Some("qa"),
            "qa_audit_started",
            "qa",
            &format!("🔍 QA Auditor ({}) inició auditoría de DoD y diffstat en '{}'", qa.name, story.title),
            0,
            0.0,
        ).await;

        // El turno de QA también queda registrado, con su contexto, para la retrospectiva
        let on_claude = AgentSpawner::runs_on_claude_cli(qa);
        let qa_plan = if on_claude { sessions::SessionPlan::New(uuid::Uuid::new_v4().to_string()) } else { sessions::SessionPlan::None };
        let qa_ctx = sessions::TurnContext::for_agent(&self.pool, qa, if on_claude { "claude" } else { "agy" }).await;
        let qa_turn = sessions::start(&self.pool, &qa_plan, &story.id, sessions::QA_AUDIT_TASK, &qa.id, &ws.worktree_path, &qa_ctx).await;
        let exec = AgentSpawner::run_agent_prompt_session(qa, &prompt, Some(&ws.worktree_path), "Auditoría QA", rt.agent_timeout_minutes, &qa_plan).await;
        sessions::finish(&self.pool, &qa_turn, exec.as_ref().map(|o| o.exit_code).unwrap_or(1)).await;
        let _ = repo::set_daemon_active_task(&self.pool, None, None, None, None).await;
        if let Some(bc) = &self.broadcaster {
            bc.broadcast(AppEvent {
                event_type: "daemon_state_changed".to_string(),
                payload: serde_json::json!({
                    "is_enabled": true,
                    "active_runs": 0,
                    "active_agent_name": null,
                    "active_story_title": null,
                    "active_task_title": null,
                    "active_working_dir": null,
                    "active_started_at": null,
                }),
            });
        }

        // QA no puede modificar la entrega: cualquier cambio o commit suyo se descarta
        let after = git_flow::head_commit(&wt).await.unwrap_or_default();
        if after != before || git_flow::is_dirty(&wt).await.unwrap_or(false) {
            let _ = git_flow::restore_to(&wt, &before).await;
            self.emit_log(Some(&story.id), None, Some(&qa.id), Some("qa"), "qa_changes_discarded", "qa",
                "QA modificó el worktree; sus cambios se descartaron (QA solo audita).", 0, 0.0).await;
        }

        let exec = exec?;
        let tokens_used = exec.tokens_estimated;
        let cost_usd = (tokens_used as f64 / 1_000_000.0) * 3.0;
        let _ = sqlx::query("UPDATE stories SET consumed_tokens = consumed_tokens + ?, consumed_cost_usd = consumed_cost_usd + ? WHERE id = ?")
            .bind(tokens_used)
            .bind(cost_usd)
            .bind(&story.id)
            .execute(&self.pool)
            .await;
        let report: String = {
            let chars: Vec<char> = exec.stdout.chars().collect();
            chars[chars.len().saturating_sub(4000)..].iter().collect()
        };

        match git_flow::parse_qa_verdict(&exec.stdout) {
            None => {
                let msg = format!(
                    "QA ({}) no emitió veredicto para '{}' (exit {}). Se reintentará en el próximo ciclo.",
                    qa.name, story.title, exec.exit_code
                );
                self.emit_log(Some(&story.id), None, Some(&qa.id), Some("qa"), "qa_no_verdict", "qa", &msg, tokens_used, cost_usd).await;
                Err(msg)
            }
            Some(git_flow::QaVerdict::Rejected(reason)) => {
                let who = format!("QA ({})", qa.name);
                Ok(self
                    .register_rejection(story, &ws, &qa.id, &who, &reason, &report, "qa_audit_failed", MAX_QA_REJECTIONS, tokens_used, cost_usd)
                    .await)
            }
            Some(git_flow::QaVerdict::Approved) => {
                let code = git_flow::story_code(&story.title).unwrap_or_else(|| story.id.clone());
                let subject = story.title.splitn(2, ':').nth(1).unwrap_or(&story.title).trim();
                let commits = git_flow::log_since(&wt, &ws.sprint_branch).await.unwrap_or_default();
                let how = ws.how_to_test.as_deref().unwrap_or("(el desarrollador no dejó pasos)");
                // Si ya se había integrado antes y volvió de review, entra como corrección encima
                let (kind, subject) = if ws.merged_commit.is_some() {
                    ("fix", format!("correcciones de revisión: {}", subject))
                } else {
                    ("feat", subject.to_string())
                };
                let message = format!(
                    "{}({}): {}\n\nHistoria: {}\nQA: {}\n\nCómo probarlo:\n{}\n\nCommits de la historia:\n{}\n",
                    kind, code, subject, story.id, qa.name, how, commits
                );

                let outcome = {
                    let _guard = git_flow::GIT_LOCK.lock().await;
                    let preserve = story
                        .tags
                        .as_deref()
                        .unwrap_or("")
                        .split(',')
                        .any(|t| t.trim() == "conservar-commits");
                    git_flow::integrate_into_sprint(std::path::Path::new(&ws.repo_path), &wt, &ws.sprint_branch, &message, preserve).await
                };
                match outcome {
                    Ok(git_flow::MergeOutcome::Merged(commit)) => {
                        let _ = sqlx::query("UPDATE story_git SET state = 'merged', merged_commit = ?, last_qa_report = ?, updated_at = CURRENT_TIMESTAMP WHERE story_id = ?")
                            .bind(&commit)
                            .bind(&report)
                            .bind(&story.id)
                            .execute(&self.pool)
                            .await;
                        {
                            let _guard = git_flow::GIT_LOCK.lock().await;
                            if let Err(e) = git_flow::remove_story_worktree(std::path::Path::new(&ws.repo_path), &wt, &ws.story_branch).await {
                                println!("⚠️ [Git Flow] No se pudo limpiar el worktree de '{}': {}", story.title, e);
                            }
                        }
                        let _ = repo::update_story_status(&self.pool, &story.id, "review").await;
                        let msg = format!(
                            "✅ QA ({}) aprobó '{}'. Squash {} en '{}' de {}. En 'review' para gobernanza de integración del Scrum Master.",
                            qa.name, story.title, &commit[..commit.len().min(8)], ws.sprint_branch, ws.repo_name
                        );
                        self.emit_log(Some(&story.id), None, Some(&qa.id), Some("qa"), "qa_audit_passed", "review", &msg, tokens_used, cost_usd).await;
                        Ok(DispatchResult {
                            story_id: story.id.clone(),
                            agent_id: Some(qa.id.clone()),
                            role: Some("qa".to_string()),
                            action: "qa_passed_to_review".to_string(),
                            status: "review".to_string(),
                            message: msg,
                            tokens_used,
                            cost_usd,
                            made_progress: true,
                        })
                    }
                    Ok(git_flow::MergeOutcome::NothingToMerge) => {
                        let _ = sqlx::query("UPDATE story_git SET state = 'merged', last_qa_report = ?, updated_at = CURRENT_TIMESTAMP WHERE story_id = ?")
                            .bind(&report)
                            .bind(&story.id)
                            .execute(&self.pool)
                            .await;
                        {
                            let _guard = git_flow::GIT_LOCK.lock().await;
                            let _ = git_flow::remove_story_worktree(std::path::Path::new(&ws.repo_path), &wt, &ws.story_branch).await;
                        }
                        let _ = repo::update_story_status(&self.pool, &story.id, "review").await;
                        let msg = format!("✅ QA ({}) aprobó '{}'. Cambios ya presentes en '{}'. En 'review' para gobernanza de integración del Scrum Master.", qa.name, story.title, ws.sprint_branch);
                        self.emit_log(Some(&story.id), None, Some(&qa.id), Some("qa"), "qa_audit_passed", "review", &msg, tokens_used, cost_usd).await;
                        Ok(DispatchResult {
                            story_id: story.id.clone(),
                            agent_id: Some(qa.id.clone()),
                            role: Some("qa".to_string()),
                            action: "qa_passed_to_review".to_string(),
                            status: "review".to_string(),
                            message: msg,
                            tokens_used,
                            cost_usd,
                            made_progress: true,
                        })
                    }
                    Err(e) => Ok(self.block_story(story, Some(&qa.id), "qa", &format!("QA aprobó, pero no se pudo integrar: {}", e)).await),
                }
            }
        }
    }

    async fn find_agent_by_role(&self, role: &str, project_id: &str) -> Result<Agent, String> {
        // Las personas (agentes con provider 'human') nunca se eligen para un turno automático
        let agents: Vec<Agent> = repo::list_agents(&self.pool, project_id)
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|a| a.provider != "human")
            .collect();

        // Exact role match
        if let Some(a) = agents.iter().find(|a| a.role == role) {
            return Ok(a.clone());
        }

        // Substring / fuzzy match
        if let Some(a) = agents.iter().find(|a| a.role.to_lowercase().contains(&role.to_lowercase())) {
            return Ok(a.clone());
        }

        // Fallback inteligente para equipos compactos (Lean teams sin Architect o sin QA dedicado)
        if role == "architect" || role == "qa" {
            if let Some(a) = agents.iter().find(|a| a.role == "tech_lead") {
                return Ok(a.clone());
            }
            if let Some(a) = agents.iter().find(|a| a.role == "developer") {
                return Ok(a.clone());
            }
        } else if role == "tech_lead" {
            if let Some(a) = agents.iter().find(|a| a.role == "architect") {
                return Ok(a.clone());
            }
            if let Some(a) = agents.iter().find(|a| a.role == "developer") {
                return Ok(a.clone());
            }
        }

        // Fallback: pick any active agent
        if let Some(a) = agents.first() {
            return Ok(a.clone());
        }

        // Virtual fallback agent
        Ok(Agent {
            id: format!("agent-virtual-{}", role),
            project_id: Some(project_id.to_string()),
            name: format!("Autonomous {}", role),
            role: role.to_string(),
            provider: "internal".to_string(),
            model_name: "orqestrai-runner".to_string(),
            status: "active".to_string(),
            current_task_id: None,
            system_prompt: None,
            created_at: None,
            owner_id: Some("system".to_string()),
            slug: Some(format!("runner-{}", role)),
            current_revision_id: None,
        })
    }

    async fn emit_log(
        &self,
        story_id: Option<&str>,
        task_id: Option<&str>,
        agent_id: Option<&str>,
        role: Option<&str>,
        event_type: &str,
        status: &str,
        message: &str,
        tokens_used: i64,
        cost_usd: f64,
    ) {
        let _ = repo::add_daemon_log(
            &self.pool,
            story_id,
            task_id,
            agent_id,
            role,
            event_type,
            status,
            message,
            tokens_used,
            cost_usd,
        )
        .await;

        let _ = repo::record_daemon_run_completion(&self.pool, tokens_used, cost_usd).await;

        if let Some(bc) = &self.broadcaster {
            bc.broadcast(AppEvent {
                event_type: "daemon_activity".to_string(),
                payload: serde_json::json!({
                    "story_id": story_id,
                    "task_id": task_id,
                    "agent_id": agent_id,
                    "role": role,
                    "event_type": event_type,
                    "status": status,
                    "message": message,
                    "tokens_used": tokens_used,
                    "cost_usd": cost_usd,
                }),
            });
        }
    }

    /// Carga los repos activos del proyecto y elige uno para la historia (ver `pick_repo`).
    async fn resolve_repo(&self, story: &Story) -> Option<RepoRef> {
        let repos = load_repos(&self.pool, &story.project_id).await;

        if repos.is_empty() {
            return None;
        }

        let (idx, reason) = match pick_repo(
            &story.title,
            story.tags.as_deref().unwrap_or(""),
            story.description.as_deref().unwrap_or(""),
            &repos,
        ) {
            Some(hit) => hit,
            None => (fallback_repo(story.assigned_agent_id.as_deref(), &repos), "fallback (sin señales)".to_string()),
        };

        let chosen = repos[idx].clone();
        println!(
            "🗂️ [Mapeador Multi-Repo] '{}' -> {} ({})",
            truncate_chars(&story.title, 70), chosen.name, reason
        );
        Some(chosen)
    }

    pub async fn find_developer_for_story(&self, story: &Story) -> Result<Agent, String> {
        let agents = repo::list_agents(&self.pool, &story.project_id).await.map_err(|e| e.to_string())?;

        // 0. Respetar la asignación explícita del PO/Architect si ya es un agente autónomo válido
        if let Some(aid) = story.assigned_agent_id.as_deref() {
            if !aid.is_empty() && aid != "NULL" && !aid.starts_with("user-") {
                if let Some(a) = agents.iter().find(|a| a.id == aid && a.role == "developer") {
                    return Ok(a.clone());
                }
            }
        }

        let find = |key: &str| {
            agents.iter()
                .find(|a| a.id.contains(key) || a.name.to_lowercase().contains(key))
                .cloned()
        };

        // 1. El desarrollador se deriva del MISMO repo que usará el turno, para que
        //    agente y carpeta de trabajo nunca discrepen.
        if let Some(r) = self.resolve_repo(story).await {
            let m = r.module_type.to_lowercase();
            let key = if m.contains("mobile") || m.contains("ios") || m.contains("android") {
                "mobile"
            } else if m.contains("frontend") {
                "frontend"
            } else {
                "backend"
            };
            if let Some(a) = find(key) {
                return Ok(a);
            }
        }

        // 2. Sin repos configurados: palabras completas en título y tags
        let combined = format!("{} {}", story.title, story.tags.as_deref().unwrap_or(""));
        if has_word(&combined, &["mobile", "ios", "android"]) {
            if let Some(a) = find("mobile") {
                return Ok(a);
            }
        }
        if has_word(&combined, &["frontend", "svelte", "web", "ui"]) {
            if let Some(a) = find("frontend") {
                return Ok(a);
            }
        }
        if let Some(a) = find("backend") {
            return Ok(a);
        }

        // Fallback to general developer role
        self.find_agent_by_role("developer", &story.project_id).await
    }

    /// Decomposes a story into focused Definition-of-Done (DoD) tasks by parsing Acceptance Criteria (OAI-E045A / OAI-S1511).
    pub fn decompose_story_criteria(&self, story: &Story) -> Vec<String> {
        let criteria_text = story.acceptance_criteria.as_deref().unwrap_or("").trim();
        let mut numbered: Vec<String> = Vec::new();
        let mut bulleted: Vec<String> = Vec::new();
        let mut criteria: Vec<String> = Vec::new();
        let mut sub_next: Option<usize> = None;

        if !criteria_text.is_empty() {
            for raw_line in criteria_text.lines() {
                let trimmed = raw_line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                // Numbered criteria ("1. ", "2. ") son los criterios de nivel superior.
                // Las sub-listas numeradas llegan sin sangría (así se guardan), así que se detectan por
                // secuencia: un "1." justo tras un criterio que termina en ":" abre una sub-lista; sus
                // ítems siguen la secuencia propia y la lista principal se retoma con el número que tocaba.
                if let Some(pos) = trimmed.find(". ") {
                    let prefix = &trimmed[..pos];
                    if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
                        let n: usize = prefix.parse().unwrap_or(0);
                        let rest = trimmed[pos + 2..].trim();
                        let opens_sub = n == 1
                            && sub_next.is_none()
                            && numbered.last().map_or(false, |p: &String| p.trim_end().ends_with(':'));
                        let continues_sub = sub_next == Some(n);
                        if opens_sub || continues_sub {
                            if let Some(parent) = numbered.last_mut() {
                                parent.push_str(&format!(" {}) {}", n, rest));
                            }
                            sub_next = Some(n + 1);
                        } else if !rest.is_empty() {
                            numbered.push(rest.to_string());
                            sub_next = None;
                        }
                        continue;
                    }
                }

                // Viñetas ("- ", "* ", "• "): si existen criterios numerados, son sub-detalles y se ignoran.
                if let Some(rest) = trimmed
                    .strip_prefix("- ")
                    .or_else(|| trimmed.strip_prefix("* "))
                    .or_else(|| trimmed.strip_prefix("• "))
                {
                    let item = rest.trim();
                    if !item.is_empty() {
                        // Viñetas bajo un criterio numerado que termina en ":" son su detalle: se le agregan
                        // para que la tarea no quede como "Tests:" o "Se verifica que:" a secas.
                        if let Some(parent) = numbered.last_mut() {
                            if parent.trim_end().ends_with(':') || parent.contains(" · ") {
                                parent.push_str(&format!(" · {}", item));
                            }
                        }
                        bulleted.push(item.to_string());
                    }
                }
            }

            criteria = if !numbered.is_empty() { numbered } else { bulleted };

            // If line-by-line parsing did not find structured items, check double newline blocks
            if criteria.is_empty() {
                for part in criteria_text.split("\n\n") {
                    let p = part.trim();
                    if !p.is_empty() {
                        criteria.push(p.to_string());
                    }
                }
            }

            // Tope de tareas por criterios: el resto se agrupa en la última para no explotar en decenas de turnos
            const MAX_CRITERIA_TASKS: usize = 8;
            if criteria.len() > MAX_CRITERIA_TASKS {
                let tail: Vec<String> = criteria.split_off(MAX_CRITERIA_TASKS - 1);
                criteria.push(tail.join(" | "));
            }
        }

        let mut tasks = Vec::new();
        if criteria.is_empty() {
            tasks.push(format!("T1. Implementación técnica y lógica base para '{}'", story.title));
            tasks.push(format!("T2. Pruebas unitarias locales y validación de regresión para '{}'", story.title));
            tasks.push("T3. Documentación de cambios y pasos de CÓMO PROBARLO (sin push ni PR: la integración la hace el orquestador)".to_string());
        } else {
            for (idx, c) in criteria.iter().enumerate() {
                let short_c = truncate_chars(c, 140);
                tasks.push(format!("T{}. {}", idx + 1, short_c));
            }
            let n = tasks.len();
            tasks.push(format!("T{}. Pruebas unitarias locales y validación de regresión para '{}'", n + 1, story.title));
            tasks.push(format!("T{}. Documentación de cambios y pasos de CÓMO PROBARLO (sin push ni PR: la integración la hace el orquestador)", n + 2));
        }

        tasks
    }
}

/// Trunca por caracteres (no por bytes) para no hacer panic con tildes, «» o emojis.
fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{}...", cut)
    }
}

/// Coincidencia por palabra completa (evita que "ui" coincida con "suite" o "web" con "websocket").
fn has_word(text: &str, words: &[&str]) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|tok| !tok.is_empty() && words.iter().any(|w| tok.eq_ignore_ascii_case(w)))
}

// ───────────────────────── Rechazo en Review (revisión humana) ─────────────────────────

#[derive(Debug)]
pub enum ReviewRejectError {
    BadRequest(String),
    NotFound(String),
    Conflict(String),
    Internal(String),
}

/// La persona probó la historia en la app y la rechaza:
/// - crea una tarea de corrección con sus hallazgos (que también ven el dev y QA),
/// - la devuelve a 'ready' (respeta WIP) y quita el sign-off de arquitectura,
/// - con `discard`, además revierte en la rama de sprint el commit squash ya integrado.
pub async fn reject_review(
    pool: &SqlitePool,
    broadcaster: Option<&EventBroadcaster>,
    story_id: &str,
    feedback: &str,
    discard: bool,
    cause: Option<&str>,
) -> Result<String, ReviewRejectError> {
    use ReviewRejectError::*;
    let feedback = feedback.trim();
    if feedback.chars().count() < 5 {
        return Err(BadRequest("Escribe qué viste mal (al menos unas palabras) para que el agente sepa qué corregir.".into()));
    }
    let story = repo::get_story(pool, story_id)
        .await
        .map_err(|e| Internal(e.to_string()))?
        .ok_or_else(|| NotFound(format!("No existe la historia {}", story_id)))?;
    if story.status != "review" {
        return Err(Conflict(format!("La historia está en '{}', solo se puede rechazar desde 'review'.", story.status)));
    }
    let ws: Option<StoryGit> = sqlx::query_as("SELECT * FROM story_git WHERE story_id = ?")
        .bind(story_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| Internal(e.to_string()))?;

    let mut reverted: Option<String> = None;
    if discard {
        let ws = ws.as_ref().ok_or_else(|| Conflict("Esta historia no pasó por el flujo git; no hay nada integrado que descartar.".into()))?;
        let commit = ws.merged_commit.as_deref().filter(|_| ws.state == "merged")
            .ok_or_else(|| Conflict("No hay un commit integrado que revertir.".into()))?;
        let code = git_flow::story_code(&story.title).unwrap_or_else(|| story.id.clone());
        let msg = format!(
            "revert({}): descartado en revisión humana\n\nRevierte {}.\nMotivo:\n{}\n",
            code, commit, feedback
        );
        let _guard = git_flow::GIT_LOCK.lock().await;
        let rv = git_flow::revert_on_branch(std::path::Path::new(&ws.repo_path), &ws.sprint_branch, commit, &msg)
            .await
            .map_err(Conflict)?;
        reverted = Some(rv);
    }

    let round: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE story_id = ? AND title LIKE 'Corregir hallazgos de revisión humana%'")
        .bind(story_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
        + 1;
    if ws.is_some() {
        let entry = format!("Revisión #{}{}:\n{}", round, if discard { " (se descartó lo integrado)" } else { "" }, feedback);
        sqlx::query(
            "UPDATE story_git SET
                review_feedback = COALESCE(review_feedback || char(10) || char(10), '') || ?,
                qa_rejections = 0,
                merged_commit = CASE WHEN ? THEN NULL ELSE merged_commit END,
                state = CASE WHEN ? THEN 'reverted' ELSE state END,
                updated_at = CURRENT_TIMESTAMP
             WHERE story_id = ?",
        )
        .bind(&entry)
        .bind(discard)
        .bind(discard)
        .bind(story_id)
        .execute(pool)
        .await
        .map_err(|e| Internal(e.to_string()))?;
    }

    let cause = cause.map(crate::retro::normalize_cause).unwrap_or_else(|| crate::retro::UNCLASSIFIED.to_string());
    crate::retro::record_rework(pool, story_id, "po", &cause, feedback, Some(&crate::api::auth::actor_id())).await;

    let task_id = format!("task-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let task_title = format!("Corregir hallazgos de revisión humana (#{}): {}", round, truncate_chars(feedback, 300));
    repo::create_task(pool, &task_id, story_id, &task_title, story.assigned_agent_id.as_deref())
        .await
        .map_err(|e| Internal(e.to_string()))?;

    let tags: Vec<&str> = story.tags.as_deref().unwrap_or("").split(',').filter(|t| !t.is_empty() && t.trim() != "architect-approved").collect();
    sqlx::query("UPDATE stories SET status = 'ready', tags = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(tags.join(","))
        .bind(story_id)
        .execute(pool)
        .await
        .map_err(|e| Internal(e.to_string()))?;

    let message = match &reverted {
        Some(rv) => format!(
            "↩️ Revisión humana rechazó '{}' y descartó lo integrado (revert {}). Vuelve a 'ready' con la tarea de corrección #{}.",
            story.title, &rv[..rv.len().min(8)], round
        ),
        None => format!(
            "↩️ Revisión humana rechazó '{}'. Vuelve a 'ready' con la tarea de corrección #{}; la corrección entrará encima de lo integrado.",
            story.title, round
        ),
    };
    let _ = repo::add_daemon_log(pool, Some(story_id), Some(&task_id), Some(crate::owner::id()), Some("product_owner"), "review_rejected", "ready", &message, 0, 0.0).await;
    if let Some(bc) = broadcaster {
        if let Ok(Some(updated)) = repo::get_story(pool, story_id).await {
            bc.broadcast(AppEvent { event_type: "story_updated".to_string(), payload: serde_json::json!(updated) });
        }
        bc.broadcast(AppEvent {
            event_type: "daemon_activity".to_string(),
            payload: serde_json::json!({ "story_id": story_id, "role": "product_owner", "event_type": "review_rejected", "status": "ready", "message": &message }),
        });
    }
    Ok(message)
}

// ───────────────────────── Flujo git: estado y prompts ─────────────────────────

#[derive(Debug, Clone, sqlx::FromRow)]
#[allow(dead_code)] // columnas leídas por el script de revisión y la UI
pub(crate) struct StoryGit {
    pub story_id: String,
    pub repo_name: String,
    pub repo_path: String,
    pub sprint_branch: String,
    pub story_branch: String,
    pub worktree_path: String,
    pub state: String,
    pub merged_commit: Option<String>,
    pub how_to_test: Option<String>,
    pub qa_rejections: i64,
    pub last_qa_report: Option<String>,
    pub review_feedback: Option<String>,
    #[sqlx(default)]
    pub verified_commit: Option<String>,
}

/// Ramas de referencia declaradas en tags: `ref:respaldo/admin-api-s3-2026-11-17`
fn reference_branches(tags: &str) -> Vec<String> {
    tags.split(',')
        .filter_map(|t| t.trim().strip_prefix("ref:").map(|r| r.trim().to_string()))
        .filter(|r| !r.is_empty())
        .collect()
}

/// Ajustes por repo que necesita un turno de dev/QA (`project_repositories`).
#[derive(Debug, Default, Clone)]
pub(crate) struct RepoRuntime {
    pub test_instructions: Option<String>,
    pub local_files: Vec<String>,
    pub agent_timeout_minutes: Option<i64>,
    /// Comando del gate de verificación (sin `{story_branch}` sustituido). None = sin gate.
    pub verify_command: Option<String>,
}

pub(crate) async fn repo_runtime(pool: &SqlitePool, project_id: &str, repo_name: &str) -> RepoRuntime {
    sqlx::query_as::<_, (Option<String>, String, Option<i64>, String)>(
        "SELECT test_instructions, local_files, agent_timeout_minutes, verify_command
         FROM project_repositories WHERE project_id = ? AND name = ? LIMIT 1",
    )
    .bind(project_id)
    .bind(repo_name)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .map(|(t, f, m, v)| RepoRuntime {
        test_instructions: t,
        local_files: git_flow::parse_local_files(&f),
        agent_timeout_minutes: m.filter(|m| *m > 0),
        verify_command: Some(v.trim().to_string()).filter(|v| !v.is_empty()),
    })
    .unwrap_or_default()
}

/// Sustituye `{story_branch}` en las instrucciones de prueba por un nombre apto para rutas
/// (`story/x-y` -> `story-x-y`): sirve para aislar cachés de build por historia (DerivedData, etc.).
pub(crate) fn render_test_instructions(ti: &str, story_branch: &str) -> String {
    ti.replace("{story_branch}", &story_branch.replace('/', "-"))
}

/// Bloque común para dev y QA: entorno de prueba del repo y presupuesto de tiempo.
pub(crate) fn repo_test_block(rt: &RepoRuntime, story_branch: &str) -> String {
    let mut out = String::new();
    if let Some(ti) = rt.test_instructions.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        out.push_str(&format!(
            "\nEntorno de prueba de este repositorio:\n{}",
            truncate_chars(&render_test_instructions(ti, story_branch), 2000)
        ));
    }
    if let Some(v) = rt.verify_command.as_deref() {
        out.push_str(&format!(
            "\nAntes de la auditoría QA el orquestador ejecutará en tu worktree este comando de verificación y \
             exigirá que termine con código 0; si falla, la historia vuelve a ti con el final de la salida:\n`{}`",
            truncate_chars(&render_test_instructions(v, story_branch), 600)
        ));
    }
    if let Some(m) = rt.agent_timeout_minutes {
        out.push_str(&format!(
            "\nEn este repositorio los build/test pueden tardar varios minutos: tu turno tiene hasta {m} min. \
             Al ejecutar un comando largo con la herramienta Bash pasa un `timeout` explícito (en ms) que lo cubra; \
             el valor por defecto (2 min) lo cortaría. No lances el mismo build dos veces en paralelo.",
            m = m
        ));
    }
    out
}

pub(crate) fn developer_git_rules(ws: &StoryGit, tags: &str, rt: &RepoRuntime) -> String {
    let mut out = format!(
        "CONTEXTO GIT (OBLIGATORIO):\n\
         - Trabajas en un git worktree aislado, en la rama `{story}` (creada desde `{sprint}`). Haz commit en ESTA rama.\n\
         - PROHIBIDO: cambiar de rama (checkout/switch), git push, merge, rebase, reset de commits ajenos, crear o borrar ramas, y `git worktree`.\n\
         - La integración a `{sprint}` la hace el orquestador cuando QA aprueba (un commit squash por historia).",
        story = ws.story_branch,
        sprint = ws.sprint_branch
    );
    for r in reference_branches(tags) {
        out.push_str(&format!(
            "\n- Rama de referencia de SOLO LECTURA: `{r}` contiene trabajo previo a medias. Consúltala con \
             `git diff {sprint}...{r}` o `git show {r}:<ruta>` y trae a tu rama solo lo que la tarea necesite \
             (`git cherry-pick -n <commit>` y luego commit propio, o reescribiéndolo). No la modifiques.",
            r = r,
            sprint = ws.sprint_branch
        ));
    }
    if let Some(fb) = ws.review_feedback.as_deref().filter(|f| !f.trim().is_empty()) {
        out.push_str(&format!(
            "\n\nHALLAZGOS DE LA REVISIÓN HUMANA (la persona lo probó en la app y lo rechazó; resuélvelos):\n{}",
            truncate_chars(fb, 3000)
        ));
    }
    out.push_str(
        "\n\nAL FINAL de tu respuesta incluye una sección con el encabezado exacto `CÓMO PROBARLO:` y 2 a 4 pasos \
         concretos para que una persona verifique el cambio en la app o en la API. Si el cambio no se puede ver en la \
         app, di qué comando o prueba lo demuestra.",
    );
    out.push_str(&repo_test_block(rt, &ws.story_branch));
    out
}

pub(crate) fn qa_prompt(qa: &Agent, story: &Story, ws: &StoryGit, diffstat: &str, rt: &RepoRuntime) -> String {
    format!(
        "Eres el agente QA '{qa}' del equipo. AUDITAS la historia; NO la implementas.\n\n\
         HISTORIA: {title}\n\
         ALCANCE: {desc}\n\
         CRITERIOS DE ACEPTACIÓN (DoD):\n{ac}\n\n\
         ENTREGA A AUDITAR: rama `{story_b}` (este directorio) comparada con `{sprint_b}`.\n\
         Resumen de cambios:\n{diffstat}\n\n\
         CÓMO PROBARLO (según el desarrollador):\n{how}\n\n\
         {env}\
         {prev}\
         {review}\
         REGLAS:\n\
         1. Revisa el diff completo con `git diff {sprint_b}...HEAD` y verifica criterio por criterio.\n\
         2. Ejecuta solo las pruebas relevantes a los archivos tocados, siempre con techo de tiempo. En macOS no existe `timeout`: usa `perl -e 'alarm shift; exec @ARGV' 300 pytest tests/test_x.py -q` (sale con 142 si se agota). Nunca la suite entera sin techo.\n\
         3. Rechaza si falta algún criterio, si las pruebas fallan, si se incumple un invariante `critical` o `error` del proyecto (si los hay, están listados arriba), si hay cambios fuera del alcance o archivos ajenos (secretos, basura, lockfiles modificados sin que la historia cambie dependencias).\n\
         4. PROHIBIDO modificar archivos, hacer commit, cambiar de rama, push o merge. Cualquier cambio tuyo se descarta.\n\
         5. Responde con un informe breve por criterio y termina con UNA línea exactamente así:\n\
            `VEREDICTO: APROBADA`\n\
            o bien\n\
            `VEREDICTO: RECHAZADA [causa] — <motivo concreto y accionable para el desarrollador>`\n\
            donde `causa` es la principal de esta lista: {causes}.\n\
            (ambiguous_criteria: el criterio admite varias lecturas; missing_context: al desarrollador le faltó información del proyecto; \
            architecture_pattern: no siguió un patrón o convención de la arquitectura; failing_tests: pruebas que fallan o faltan; \
            invariant_violation: incumple un invariante; regression: rompe algo que funcionaba; incomplete: falta un criterio o una parte; other: ninguna de las anteriores.)",
        causes = crate::retro::causes_for_prompt(),
        qa = qa.name,
        title = story.title,
        desc = story.description.as_deref().unwrap_or(""),
        ac = story.acceptance_criteria.as_deref().unwrap_or(""),
        story_b = ws.story_branch,
        sprint_b = ws.sprint_branch,
        diffstat = truncate_chars(diffstat, 3000),
        how = ws.how_to_test.as_deref().unwrap_or("(no se dejaron pasos)"),
        env = match repo_test_block(rt, &ws.story_branch) {
            b if b.is_empty() => String::new(),
            b => format!("{}\n(Si las pruebas del repo tardan más que el techo de la regla 2, usa estos comandos con el techo que indique tu presupuesto.)\n\n", b.trim_start()),
        },
        review = match ws.review_feedback.as_deref().filter(|f| !f.trim().is_empty()) {
            Some(fb) => format!(
                "HALLAZGOS DE LA REVISIÓN HUMANA (deben quedar resueltos; si no, RECHAZA):\n{}\n\n",
                truncate_chars(fb, 3000)
            ),
            None => String::new(),
        },
        prev = if ws.qa_rejections > 0 {
            format!("Esta es la auditoría #{}: verifica que se corrigieron los hallazgos anteriores.\n\n", ws.qa_rejections + 1)
        } else {
            String::new()
        },
    )
}

// ───────────────────────── Mapeo historia -> repositorio ─────────────────────────

#[derive(Debug, Clone)]
pub struct RepoRef {
    pub name: String,
    pub module_type: String,
    pub local_path: String,
    pub default_branch: String,
    pub sprint_base_refs: Option<String>,
    /// Palabras clave (minúsculas) configuradas en `project_repositories.routing_keywords`
    pub keywords: Vec<String>,
    /// Repo de reserva cuando ninguna regla da señal (`is_default_route`)
    pub is_default: bool,
}

pub(crate) fn parse_keywords(raw: &str) -> Vec<String> {
    raw.split(',').map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RepoKind {
    Ios,
    Android,
    Frontend,
}

const IOS_TERMS: &[&str] = &["ios", "swift", "swiftui", "mapkit", "info.plist", "plist", "xcode"];
const ANDROID_TERMS: &[&str] = &["android", "kotlin", "jetpack compose", "gradle", "networksecurityconfig"];
const FRONTEND_TERMS: &[&str] = &["frontend", "svelte", "sveltekit", "web-page", "html", "css"];

fn kind_matches(kind: RepoKind, r: &RepoRef) -> bool {
    let m = r.module_type.to_lowercase();
    match kind {
        RepoKind::Ios => m.contains("ios"),
        RepoKind::Android => m.contains("android"),
        RepoKind::Frontend => m.contains("frontend"),
    }
}

/// Repos activos de un proyecto con su configuración de enrutado.
pub async fn load_repos(pool: &SqlitePool, project_id: &str) -> Vec<RepoRef> {
    sqlx::query_as::<_, (String, String, String, String, Option<String>, String, bool)>(
        "SELECT name, module_type, local_path, default_branch, sprint_base_refs, routing_keywords, is_default_route
         FROM project_repositories WHERE project_id = ? AND is_active = 1 ORDER BY created_at, name",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|(name, module_type, local_path, default_branch, sprint_base_refs, kw, is_default)| RepoRef {
        name,
        module_type,
        local_path,
        default_branch,
        sprint_base_refs,
        keywords: parse_keywords(&kw),
        is_default,
    })
    .collect()
}

/// Sin señales: agente móvil asignado -> repo móvil; si no, el repo marcado por defecto; si no, el primero.
pub fn fallback_repo(assigned_agent_id: Option<&str>, repos: &[RepoRef]) -> usize {
    let mobile = assigned_agent_id.map_or(false, |a| a.contains("mobile"));
    mobile
        .then(|| repos.iter().position(|r| r.module_type.to_lowercase().contains("mobile")))
        .flatten()
        .or_else(|| repos.iter().position(|r| r.is_default))
        .unwrap_or(0)
}

fn find_kind(repos: &[RepoRef], kind: RepoKind) -> Option<usize> {
    repos.iter().position(|r| kind_matches(kind, r))
}

/// Coincidencia de término completo (admite guiones, puntos y espacios dentro del término):
/// el carácter anterior y el posterior no pueden ser alfanuméricos.
fn has_term(text: &str, term: &str) -> bool {
    let text = text.to_lowercase();
    let term = term.to_lowercase();
    if term.is_empty() {
        return false;
    }
    text.match_indices(&term).any(|(i, m)| {
        let before = text[..i].chars().next_back();
        let after = text[i + m.len()..].chars().next();
        !before.map_or(false, |c| c.is_alphanumeric()) && !after.map_or(false, |c| c.is_alphanumeric())
    })
}

/// Clasifica un texto. Orden: nombre exacto de repo > plataforma (iOS/Android/web) >
/// dominio backend (comunicaciones vs. administración, gana el que tenga más términos).
fn classify_text(text: &str, repos: &[RepoRef]) -> Option<(usize, String)> {
    // 1. Nombre exacto de un repo ("billing-api", "app-ios"...).
    //    Los nombres largos primero para que "admin-api" no ceda ante un "api" más corto.
    let mut by_len: Vec<usize> = (0..repos.len()).collect();
    by_len.sort_by_key(|&i| std::cmp::Reverse(repos[i].name.len()));
    for i in by_len {
        if has_term(text, &repos[i].name) {
            return Some((i, format!("nombre del repo '{}'", repos[i].name)));
        }
    }
    // 2. Plataforma
    for (kind, terms, label) in [
        (RepoKind::Ios, IOS_TERMS, "iOS"),
        (RepoKind::Android, ANDROID_TERMS, "Android"),
        (RepoKind::Frontend, FRONTEND_TERMS, "web"),
    ] {
        if let Some(t) = terms.iter().find(|t| has_term(text, t)) {
            if let Some(i) = find_kind(repos, kind) {
                return Some((i, format!("plataforma {} ('{}')", label, t)));
            }
        }
    }

    // 3. Palabras clave configuradas por repo: gana el que más coincide (empate -> sin decisión)
    let scores: Vec<usize> = repos.iter().map(|r| r.keywords.iter().filter(|k| has_term(text, k)).count()).collect();
    let best = *scores.iter().max()?;
    if best == 0 || scores.iter().filter(|&&c| c == best).count() > 1 {
        return None; // sin señal o empate: que decida la siguiente fuente
    }
    let i = scores.iter().position(|&c| c == best)?;
    let hits: Vec<&str> = repos[i].keywords.iter().filter(|k| has_term(text, k)).map(String::as_str).take(3).collect();
    Some((i, format!("palabras clave de '{}' ({})", repos[i].name, hits.join(", "))))
}

/// Elige el repo de una historia. Prioridad:
/// 1. Tag explícito `repo:<nombre>` (lo pone el PO/Tech Lead cuando hay ambigüedad).
/// 2. Título + tags.
/// 3. Descripción (solo si título y tags no dan señal; las descripciones citan otros repos
///    de pasada, p. ej. "compose.yaml" o "el contrato que fija iOS").
pub fn pick_repo(title: &str, tags: &str, description: &str, repos: &[RepoRef]) -> Option<(usize, String)> {
    for tag in tags.split(',').map(str::trim) {
        if let Some(name) = tag.strip_prefix("repo:") {
            if let Some(i) = repos.iter().position(|r| r.name.eq_ignore_ascii_case(name.trim())) {
                return Some((i, format!("tag explícito '{}'", tag)));
            }
        }
    }
    let head = format!("{} {}", title, tags);
    if let Some((i, why)) = classify_text(&head, repos) {
        return Some((i, format!("título/tags: {}", why)));
    }
    classify_text(description, repos).map(|(i, why)| (i, format!("descripción: {}", why)))
}

#[cfg(test)]
mod repo_routing_tests {
    use super::*;

    fn demo_repos() -> Vec<RepoRef> {
        [
            ("accounts-api", "backend", "cuentas, membresías, invitaciones, permisos, migración, admin-api", true),
            ("realtime-api", "backend", "websocket, ws, gateway, en vivo, tiempo real, telemetría, alertas", false),
            ("app-ios", "mobile_ios", "", false),
            ("app-android", "mobile_android", "", false),
            ("web-page", "frontend", "", false),
            ("events-processor", "events", "", false),
        ]
        .iter()
        .map(|(n, m, kw, default)| RepoRef {
            name: n.to_string(),
            module_type: m.to_string(),
            local_path: format!("/x/{}", n),
            default_branch: "develop".into(),
            sprint_base_refs: None,
            keywords: parse_keywords(kw),
            is_default: *default,
        })
        .collect()
    }

    fn route(title: &str, tags: &str, desc: &str) -> String {
        let repos = demo_repos();
        pick_repo(title, tags, desc, &repos).map(|(i, _)| repos[i].name.clone()).unwrap_or_default()
    }

    #[test]
    fn description_does_not_override_title() {
        // "compose.yaml" en la descripción no debe mandar el backend a Android
        assert_eq!(
            route("PROJ-01: Entregar el backend de admin-api ya validado (migración 048)",
                  "refinement", "incluye `SCOPE_REVALIDATE_SECS=5` en `local-stack/compose.yaml`."),
            "accounts-api"
        );
        // "el contrato que fija iOS" no debe mandar una historia Android al repo iOS
        assert_eq!(
            route("PROJ-08c: Android: lado receptor y suspensión con confirmación",
                  "refinement", "lo mismo que PROJ-07c, con el contrato que fija iOS."),
            "app-android"
        );
    }

    #[test]
    fn configured_keywords_decide_between_backends() {
        assert_eq!(route("PROJ-06a: Lo compartido se ve solo en vivo", "", ""), "realtime-api");
        assert_eq!(route("PROJ-05b: Las membresías se terminan, no se borran", "", ""), "accounts-api");
        assert_eq!(route("PROJ-03: La suite de realtime-api termina sin colgarse", "", ""), "realtime-api");
        // Empate: sin decisión (lo resuelve la descripción o el fallback)
        assert_eq!(route("PROJ-09: Alertas de permisos", "", ""), "");
    }

    #[test]
    fn no_keywords_means_no_domain_guess() {
        let mut repos = demo_repos();
        for r in &mut repos {
            r.keywords.clear();
        }
        assert!(pick_repo("PROJ-06a: Lo compartido se ve solo en vivo", "", "", &repos).is_none());
        assert_eq!(fallback_repo(None, &repos), 0, "el marcado por defecto es el primero");
        repos[0].is_default = false;
        repos[1].is_default = true;
        assert_eq!(fallback_repo(None, &repos), 1);
        assert_eq!(fallback_repo(Some("agent-mobile-dev"), &repos), 2, "agente móvil -> repo móvil");
    }

    #[test]
    fn explicit_tag_wins() {
        assert_eq!(
            route("PROJ-05d: Revalidación del WebSocket cada 5 s (solo configuración)",
                  "refinement,repo:accounts-api", ""),
            "accounts-api"
        );
    }

    #[test]
    fn term_boundaries() {
        assert!(has_term("ver el web-page hoy", "web-page"));
        assert!(!has_term("usuarios y servicios", "ios"));
        assert!(!has_term("billing-admin-api", "billing-api"));
        assert!(has_term("HTTP 401 y WS 1008", "ws"));
    }

    /// Simulación del enrutado sobre una BD local:
    /// `PROJECT_ID=<proyecto> [SPRINT_ID=<sprint>] cargo test sprint_routing -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn sprint_routing_dry_run() {
        let project = std::env::var("PROJECT_ID").expect("define PROJECT_ID");
        let sprint = std::env::var("SPRINT_ID").ok();
        let pool = sqlx::SqlitePool::connect("sqlite://orqestrai.db?mode=ro").await.unwrap();
        let repos = load_repos(&pool, &project).await;
        let stories = sqlx::query_as::<_, (String, Option<String>, Option<String>, Option<String>)>(
            "SELECT title, tags, description, assigned_agent_id FROM stories
             WHERE project_id = ?1 AND (?2 IS NULL OR sprint_id = ?2) ORDER BY title, id",
        )
        .bind(&project).bind(&sprint).fetch_all(&pool).await.unwrap();
        for (title, tags, desc, aid) in stories {
            if aid.as_deref().map_or(false, |a| a.starts_with("user-")) {
                println!("{:<18} {:<9} | {}", "(humano)", "", truncate_chars(&title, 70));
                continue;
            }
            let (repo, why) = match pick_repo(&title, tags.as_deref().unwrap_or(""), desc.as_deref().unwrap_or(""), &repos) {
                Some((i, why)) => (repos[i].clone(), why),
                None => (repos[fallback_repo(aid.as_deref(), &repos)].clone(), "fallback".into()),
            };
            let m = repo.module_type.to_lowercase();
            let dev = if m.contains("mobile") { "mobile" } else if m.contains("frontend") { "frontend" } else { "backend" };
            println!("{:<18} {:<9} | {} | {}", repo.name, dev, truncate_chars(&title, 70), why);
        }
    }
}

#[cfg(test)]
mod git_flow_dispatch_tests {
    use super::*;
    use crate::runner::circuit_breaker::CircuitBreakerConfig;

    async fn git(dir: &std::path::Path, args: &[&str]) -> String {
        git_flow::git(dir, args).await.unwrap()
    }

    /// Todos los tests de este módulo usan la misma raíz (la variable es global al proceso y
    /// corren en paralelo); cada test usa títulos distintos, así que sus worktrees no chocan.
    fn set_test_worktrees_root() {
        // SAFETY: todos los escritores ponen el mismo valor; ningún otro código la modifica
        unsafe { std::env::set_var("ORQESTRAI_WORKTREES_DIR", std::env::temp_dir().join("orq-test-worktrees")) };
    }

    async fn setup(story_title: &str) -> (std::path::PathBuf, std::path::PathBuf, SqlitePool, RunnerDispatcher) {
        set_test_worktrees_root();
        let root = std::env::temp_dir().join(format!("orq-disp-{}", uuid::Uuid::new_v4()));
        let repo_dir = root.join(format!("admin-{}", &uuid::Uuid::new_v4().to_string()[..6]));
        tokio::fs::create_dir_all(&repo_dir).await.unwrap();
        git(&repo_dir, &["init", "-q", "-b", "develop"]).await;
        git(&repo_dir, &["config", "user.email", "t@t"]).await;
        git(&repo_dir, &["config", "user.name", "t"]).await;
        tokio::fs::write(repo_dir.join("app.py"), "x = 1\n").await.unwrap();
        git(&repo_dir, &["add", "-A"]).await;
        git(&repo_dir, &["commit", "-q", "-m", "init"]).await;
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for q in [
            "INSERT INTO projects (id, name, slug, description, methodology) VALUES ('p1','Demo','demo','','scrum')".to_string(),
            "INSERT INTO sprints (id, project_id, name, status) VALUES ('sp1','p1','Sprint 4: Teams','active')".to_string(),
            format!("INSERT INTO project_repositories (id, project_id, name, module_type, local_path, default_branch, stack) VALUES ('r1','p1','accounts-api','backend','{}','develop','py')", repo_dir.display()),
            "INSERT INTO agents (id, project_id, name, role, provider, model_name, status) VALUES ('agent-tl','p1','Tech Lead','tech_lead','test','t','active')".to_string(),
            "INSERT INTO agents (id, project_id, name, role, provider, model_name, status) VALUES ('agent-backend','p1','Backend Developer','developer','test','t','active')".to_string(),
            format!("INSERT INTO stories (id, project_id, sprint_id, title, acceptance_criteria, status, story_points, assigned_agent_id, tags) VALUES ('s1','p1','sp1','{}','1. Algo','ready',3,'agent-backend','refinement,architect-approved')", story_title),
        ] {
            sqlx::query(&q).execute(&pool).await.unwrap();
        }
        let disp = RunnerDispatcher::new(pool.clone(), None, Arc::new(RwLock::new(CircuitBreaker::new(CircuitBreakerConfig::default()))));
        (root, repo_dir, pool, disp)
    }

    /// Simula lo que haría QA al aprobar: commit en el worktree + squash + story_git 'merged' + 'review'.
    async fn integrate(disp: &RunnerDispatcher, pool: &SqlitePool, file: &str, content: &str) -> StoryGit {
        let story: Story = sqlx::query_as("SELECT * FROM stories WHERE id='s1'").fetch_one(pool).await.unwrap();
        let ws = disp.prepare_story_workspace(&story).await.unwrap();
        let wt = std::path::PathBuf::from(&ws.worktree_path);
        tokio::fs::write(wt.join(file), content).await.unwrap();
        git_flow::autocommit(&wt, "trabajo").await.unwrap();
        let git_flow::MergeOutcome::Merged(c) = git_flow::squash_into_sprint(std::path::Path::new(&ws.repo_path), &wt, &ws.sprint_branch, "feat(S): x").await.unwrap() else { panic!() };
        git_flow::remove_story_worktree(std::path::Path::new(&ws.repo_path), &wt, &ws.story_branch).await.unwrap();
        sqlx::query("UPDATE story_git SET state='merged', merged_commit=? WHERE story_id='s1'").bind(&c).execute(pool).await.unwrap();
        sqlx::query("UPDATE stories SET status='review' WHERE id='s1'").execute(pool).await.unwrap();
        disp.load_story_git("s1").await.unwrap()
    }

    #[tokio::test]
    async fn verify_gate_rejects_passes_caches_and_fails_closed() {
        let (root, _repo_dir, pool, disp) = setup("PROJ-T-88: Gate de verificacion").await;
        let story: Story = sqlx::query_as("SELECT * FROM stories WHERE id='s1'").fetch_one(&pool).await.unwrap();
        let ws = disp.prepare_story_workspace(&story).await.unwrap();
        let wt = std::path::PathBuf::from(&ws.worktree_path);
        tokio::fs::write(wt.join("feature.py"), "v1\n").await.unwrap();
        git_flow::autocommit(&wt, "trabajo").await.unwrap();
        sqlx::query("UPDATE project_repositories SET verify_command = 'test -f ok.flag || { echo \"falta ok.flag en {story_branch}\"; exit 3; }' WHERE id='r1'")
            .execute(&pool).await.unwrap();
        let rt = repo_runtime(&pool, "p1", &ws.repo_name).await;

        // 1. falla -> vuelve al dev con la salida y cuenta como rechazo
        let ws = disp.load_story_git("s1").await.unwrap();
        let r = disp.verify_gate(&story, &ws, &rt, "agent-qa", 3).await.unwrap().expect("debe rechazar");
        assert_eq!(r.action, "qa_rejected");
        assert!(r.message.contains("falta ok.flag en story-proj-t-88"), "{}", r.message);
        let ws = disp.load_story_git("s1").await.unwrap();
        assert_eq!(ws.qa_rejections, 1);
        assert!(ws.last_qa_report.unwrap_or_default().contains("VERIFICACIÓN AUTOMÁTICA FALLIDA"));
        let status: String = sqlx::query_scalar("SELECT status FROM stories WHERE id='s1'").fetch_one(&pool).await.unwrap();
        assert_eq!(status, "ready");
        let tasks = repo::list_tasks_for_story(&pool, "s1").await.unwrap();
        assert!(tasks.iter().any(|t| t.title.contains("verificación automática")));
        let rw: (String, String, Option<String>) =
            sqlx::query_as("SELECT source, cause, agent_id FROM rework_events WHERE story_id='s1'").fetch_one(&pool).await.unwrap();
        assert_eq!(rw, ("verify".into(), "failing_tests".into(), Some("agent-backend".into())));

        // 2. corregido -> pasa y recuerda el commit verificado
        tokio::fs::write(wt.join("ok.flag"), "1").await.unwrap();
        git_flow::autocommit(&wt, "arreglo").await.unwrap();
        let ws = disp.load_story_git("s1").await.unwrap();
        assert!(disp.verify_gate(&story, &ws, &rt, "agent-qa", 3).await.unwrap().is_none());
        let ws = disp.load_story_git("s1").await.unwrap();
        assert_eq!(ws.verified_commit.as_deref(), Some(git_flow::head_commit(&wt).await.unwrap().as_str()));

        // 3. misma entrega: no repite el build aunque el comando cambie
        let rt_fail = RepoRuntime { verify_command: Some("exit 1".into()), ..rt.clone() };
        assert!(disp.verify_gate(&story, &ws, &rt_fail, "agent-qa", 3).await.unwrap().is_none());

        // 4. comando inejecutable con una entrega nueva -> bloquea (fail-closed), no rechaza
        tokio::fs::write(wt.join("feature.py"), "v2\n").await.unwrap();
        git_flow::autocommit(&wt, "otro").await.unwrap();
        let ws = disp.load_story_git("s1").await.unwrap();
        let rt_bad = RepoRuntime { verify_command: Some("comando-inexistente-xyz".into()), ..rt.clone() };
        assert!(disp.verify_gate(&story, &ws, &rt_bad, "agent-qa", 3).await.unwrap().is_some());
        let (blocked, why): (bool, String) = sqlx::query_as("SELECT is_blocked, block_reason FROM stories WHERE id='s1'").fetch_one(&pool).await.unwrap();
        assert!(blocked && why.contains("sin resultado"), "{}", why);
        assert_eq!(disp.load_story_git("s1").await.unwrap().qa_rejections, 1, "un fallo de configuración no cuenta como rechazo");

        // 5. sin comando: sigue a QA
        assert!(disp.verify_gate(&story, &ws, &RepoRuntime::default(), "agent-qa", 3).await.unwrap().is_none());

        let _ = git_flow::remove_story_worktree(std::path::Path::new(&ws.repo_path), &wt, &ws.story_branch).await;
        let _ = tokio::fs::remove_dir_all(root).await;
    }

    #[tokio::test]
    async fn human_review_reject_fix_forward_and_discard() {
        let (root, repo_dir, pool, disp) = setup("PROJ-T-77: Rechazo en revision humana").await;
        let ws = integrate(&disp, &pool, "feature.py", "v1\n").await;

        // validaciones
        assert!(matches!(reject_review(&pool, None, "s1", "  ", false, None).await, Err(ReviewRejectError::BadRequest(_))));
        assert!(matches!(reject_review(&pool, None, "nope", "no funciona", false, None).await, Err(ReviewRejectError::NotFound(_))));

        // 1. rechazo corrigiendo encima: no toca git
        let msg = reject_review(&pool, None, "s1", "El botón de aceptar no hace nada en iOS", false, Some("regresion")).await.unwrap();
        assert!(msg.contains("encima"), "{}", msg);
        let rw: (String, String, String) = sqlx::query_as("SELECT source, cause, reason FROM rework_events WHERE story_id='s1'").fetch_one(&pool).await.unwrap();
        assert_eq!(rw, ("po".into(), "regression".into(), "El botón de aceptar no hace nada en iOS".into()));
        let st: (String, String) = sqlx::query_as("SELECT status, tags FROM stories WHERE id='s1'").fetch_one(&pool).await.unwrap();
        assert_eq!(st.0, "ready", "vuelve por ready para respetar WIP");
        assert!(!st.1.contains("architect-approved"), "el sign-off ya no aplica: {}", st.1);
        let g = disp.load_story_git("s1").await.unwrap();
        assert!(g.review_feedback.as_deref().unwrap().contains("Revisión #1"));
        assert_eq!(g.merged_commit, ws.merged_commit, "sin descartar, lo integrado se queda");
        assert_eq!(git(&repo_dir, &["show", "sprint-4:feature.py"]).await, "v1");
        let tasks = repo::list_tasks_for_story(&pool, "s1").await.unwrap();
        assert!(tasks.iter().any(|t| t.title.starts_with("Corregir hallazgos de revisión humana (#1)") && t.assigned_agent_id.as_deref() == Some("agent-backend")));
        // solo desde review
        assert!(matches!(reject_review(&pool, None, "s1", "otra vez", false, None).await, Err(ReviewRejectError::Conflict(_))));
        // el dev ve los hallazgos en sus reglas
        assert!(developer_git_rules(&g, "", &RepoRuntime::default()).contains("El botón de aceptar no hace nada"));
        let rt = RepoRuntime {
            test_instructions: Some("xcodebuild test -derivedDataPath ~/.orqestrai/derived-data/{story_branch}".into()),
            local_files: vec![],
            agent_timeout_minutes: Some(45),
            verify_command: Some("cargo test --target-dir /tmp/{story_branch}".into()),
        };
        let rules = developer_git_rules(&g, "", &rt);
        assert!(rules.contains(&format!("derived-data/{}", g.story_branch.replace('/', "-"))), "{}", rules);
        assert!(!rules.contains("{story_branch}"));
        assert!(rules.contains("hasta 45 min"));
        assert!(rules.contains(&format!("cargo test --target-dir /tmp/{}", g.story_branch.replace('/', "-"))));

        // 2. vuelve a integrarse (corrección) y se rechaza descartando: revert en sprint-4
        let ws2 = integrate(&disp, &pool, "feature.py", "v2\n").await;
        assert_eq!(git(&repo_dir, &["show", "sprint-4:feature.py"]).await, "v2");
        let msg = reject_review(&pool, None, "s1", "El enfoque está mal, hay que rehacerlo", true, None).await.unwrap();
        assert!(msg.contains("descartó"), "{}", msg);
        let g = disp.load_story_git("s1").await.unwrap();
        assert_eq!(g.state, "reverted");
        assert_eq!(g.merged_commit, None);
        assert!(g.review_feedback.as_deref().unwrap().contains("Revisión #2 (se descartó lo integrado)"));
        assert_eq!(git(&repo_dir, &["show", "sprint-4:feature.py"]).await, "v1", "solo se revierte el último squash");
        let last = git(&repo_dir, &["log", "-1", "--format=%s", "sprint-4"]).await;
        assert!(last.starts_with("revert(PROJ-T-77)"), "{}", last);
        assert_ne!(ws2.merged_commit, None);

        // 3. descartar sin nada integrado -> conflicto
        sqlx::query("UPDATE stories SET status='review' WHERE id='s1'").execute(&pool).await.unwrap();
        assert!(matches!(reject_review(&pool, None, "s1", "nada que revertir", true, None).await, Err(ReviewRejectError::Conflict(_))));

        let _ = tokio::fs::remove_dir_all(&root).await;
    }

    /// Paso del Tech Lead de punta a punta sobre una BD en memoria y un repo git temporal:
    /// desglosa, crea sprint-4 desde develop, rama + worktree de la historia, y no toca la carpeta principal.
    #[tokio::test]
    async fn tech_lead_prepares_branch_and_worktree() {
        let root = std::env::temp_dir().join(format!("orq-disp-{}", uuid::Uuid::new_v4()));
        let repo_dir = root.join("accounts-api");
        tokio::fs::create_dir_all(&repo_dir).await.unwrap();
        git(&repo_dir, &["init", "-q", "-b", "develop"]).await;
        git(&repo_dir, &["config", "user.email", "t@t"]).await;
        git(&repo_dir, &["config", "user.name", "t"]).await;
        tokio::fs::write(repo_dir.join("app.py"), "x = 1\n").await.unwrap();
        git(&repo_dir, &["add", "-A"]).await;
        git(&repo_dir, &["commit", "-q", "-m", "init"]).await;
        git(&repo_dir, &["checkout", "-q", "-b", "respaldo/wip"]).await; // la carpeta del usuario queda en otra rama
        set_test_worktrees_root();

        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        for q in [
            "INSERT INTO projects (id, name, slug, description, methodology) VALUES ('p1','Demo','demo','','scrum')".to_string(),
            "INSERT INTO sprints (id, project_id, name, status) VALUES ('sp1','p1','Sprint 4: Teams','active')".to_string(),
            format!("INSERT INTO project_repositories (id, project_id, name, module_type, local_path, default_branch, stack) VALUES ('r1','p1','accounts-api','backend','{}','develop','py')", repo_dir.display()),
            "INSERT INTO agents (id, project_id, name, role, provider, model_name, status) VALUES ('agent-tl','p1','Tech Lead','tech_lead','test','t','active')".to_string(),
            "INSERT INTO agents (id, project_id, name, role, provider, model_name, status) VALUES ('agent-backend','p1','Backend Developer','developer','test','t','active')".to_string(),
            "INSERT INTO stories (id, project_id, sprint_id, title, acceptance_criteria, status, story_points) VALUES ('s1','p1','sp1','PROJ-S3-05f: Outbox transaccional de revocaciones (migración 050)','1. Tabla outbox\n2. Worker','ready',3)".to_string(),
        ] {
            sqlx::query(&q).execute(&pool).await.unwrap();
        }

        let disp = RunnerDispatcher::new(pool.clone(), None, Arc::new(RwLock::new(CircuitBreaker::new(CircuitBreakerConfig::default()))));
        let story: Story = sqlx::query_as("SELECT * FROM stories WHERE id='s1'").fetch_one(&pool).await.unwrap();
        let res = disp.process_story(&story).await.unwrap();
        assert_eq!(res.action, "decompose_tasks", "{}", res.message);

        let ws = disp.load_story_git("s1").await.expect("story_git creado");
        assert_eq!(ws.sprint_branch, "sprint-4");
        assert_eq!(ws.story_branch, "story/proj-s3-05f-outbox-transaccional-de");
        let wt = std::path::PathBuf::from(&ws.worktree_path);
        assert_eq!(git_flow::current_branch(&wt).await.unwrap(), ws.story_branch);
        assert_eq!(git(&repo_dir, &["rev-parse", "sprint-4"]).await, git(&repo_dir, &["rev-parse", "develop"]).await, "sprint-4 nace del tronco, no del respaldo");
        assert_eq!(git_flow::current_branch(&repo_dir).await.unwrap(), "respaldo/wip", "la carpeta del usuario no se mueve");

        let tasks = repo::list_tasks_for_story(&pool, "s1").await.unwrap();
        assert_eq!(tasks.len(), 4, "2 criterios + pruebas + documentación");
        assert!(!tasks.iter().any(|t| t.title.contains("PR y")), "no debe pedir PRs por historia");
        assert!(tasks.iter().all(|t| t.assigned_agent_id.as_deref() == Some("agent-backend")));

        // idempotente
        let again = disp.prepare_story_workspace(&story).await.unwrap();
        assert_eq!(again.worktree_path, ws.worktree_path);

        // las reglas del dev incluyen la rama y la de referencia declarada en tags
        let rules = developer_git_rules(&ws, "refinement,ref:respaldo/wip", &RepoRuntime::default());
        assert!(rules.contains("story/proj-s3-05f") && rules.contains("respaldo/wip") && rules.contains("CÓMO PROBARLO:"));

        let _ = tokio::fs::remove_dir_all(&ws.worktree_path).await;
        let _ = tokio::fs::remove_dir_all(&root).await;
    }
}

#[cfg(test)]
mod decompose_tests {
    use super::*;
    use crate::runner::circuit_breaker::CircuitBreakerConfig;

    fn decompose(ac: &str) -> Vec<String> {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().connect_lazy("sqlite::memory:").unwrap();
        let d = RunnerDispatcher::new(pool, None, Arc::new(RwLock::new(CircuitBreaker::new(CircuitBreakerConfig::default()))));
        let story: Story = serde_json::from_value(serde_json::json!({
            "id": "s", "project_id": "p", "title": "T", "status": "ready", "story_points": 1,
            "estimated_tokens": 0, "consumed_tokens": 0, "estimated_cost_usd": 0.0, "consumed_cost_usd": 0.0,
            "is_blocked": false, "acceptance_criteria": ac
        })).unwrap();
        d.decompose_story_criteria(&story)
    }

    #[tokio::test]
    async fn nested_numbered_lists_stay_in_their_parent() {
        // Criterios con sub-listas numeradas tal como se guardan (sin sangría)
        let ac = "1. El guion registra la marca de tiempo de cada paso:\n1. A comparte.\n2. B obtiene 200 en `/messages/latest`.\n3. B abre el WS.\n4. A pausa.\n5. En ≤10 s, B recibe 401 y el cierre 1008.\n2. Caso de extensión: si A extiende, B sigue recibiendo 200.\n3. Caso con Redis caído:\n1. `docker stop local-redis`;\n2. A pausa;\n3. `docker start local-redis`;\n4. la siguiente emisión de B escribe `:revoked`.\nNo se toca ningún otro contenedor.\n4. El guion queda como `stack.sh e2e-pause`.\n5. Evidencia pegada.";
        let t = decompose(ac);
        let criteria: Vec<&String> = t.iter().filter(|x| !x.contains("Pruebas unitarias") && !x.contains("CÓMO PROBARLO")).collect();
        assert_eq!(criteria.len(), 5, "{:#?}", t);
        assert!(criteria[0].starts_with("T1. El guion registra") && criteria[0].contains("1) A comparte."), "{}", criteria[0]);
        assert!(criteria[1].starts_with("T2. Caso de extensión"));
        assert!(criteria[2].starts_with("T3. Caso con Redis caído") && criteria[2].contains("docker stop"));
        assert!(criteria[3].starts_with("T4. El guion queda"));
        assert!(!t.iter().any(|x| x.starts_with("T") && x.contains(". A comparte.")), "no debe salir como tarea suelta");
    }

    #[tokio::test]
    async fn plain_lists_unchanged() {
        let t = decompose("1. Tabla outbox\n2. Worker\n3. Métricas");
        assert_eq!(&t[..3], &["T1. Tabla outbox", "T2. Worker", "T3. Métricas"]);
        // un criterio que termina en ':' seguido del criterio 2 no abre sub-lista
        let t = decompose("1. Reglas:\n- a\n- b\n2. Worker\n- detalle suelto");
        assert_eq!(&t[..2], &["T1. Reglas: · a · b", "T2. Worker"], "viñetas se agregan solo bajo un criterio con ':'");
        // sin numerados, las viñetas siguen siendo los criterios
        assert_eq!(&decompose("- uno\n- dos")[..2], &["T1. uno", "T2. dos"]);
    }
}

#[cfg(test)]
mod decompose_dry_run {
    use super::*;
    use crate::runner::circuit_breaker::CircuitBreakerConfig;

    /// `SPRINT_ID=<sprint> cargo test --release --bin orqestrai decompose_dry_run -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn sprint_decomposition() {
        let sprint = std::env::var("SPRINT_ID").expect("define SPRINT_ID");
        let pool = sqlx::SqlitePool::connect("sqlite://orqestrai.db?mode=ro").await.unwrap();
        let d = RunnerDispatcher::new(pool.clone(), None, Arc::new(RwLock::new(CircuitBreaker::new(CircuitBreakerConfig::default()))));
        let stories: Vec<Story> = sqlx::query_as("SELECT * FROM stories WHERE sprint_id = ? AND (assigned_agent_id IS NULL OR assigned_agent_id NOT LIKE 'user-%') ORDER BY title")
            .bind(&sprint)
            .fetch_all(&pool).await.unwrap();
        for s in stories {
            let t = d.decompose_story_criteria(&s);
            println!("\n## {} ({} tareas)", truncate_chars(&s.title, 70), t.len());
            for x in t { println!("   {}", truncate_chars(&x, 110)); }
        }
    }
}
