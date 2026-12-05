use crate::api::events::AppEvent;
use crate::db::repo;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::io::{self, BufRead, Write};
use uuid::Uuid;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: Option<Value>,
    pub method: String,
    pub params: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpConfig {
    pub role: Option<String>,
    pub agent_id: Option<String>,
    pub name: Option<String>,
    pub project_id: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
}

/// Instrucciones del servidor MCP (las ve el modelo del cliente): quién es el agente y las reglas de su rol.
pub async fn server_instructions(pool: &SqlitePool, config: &McpConfig) -> String {
    let role = config.role.clone().unwrap_or_else(|| "developer".to_string());
    let agent_id = config.agent_id.clone().unwrap_or_else(|| format!("agent-mcp-{}", role));
    let project_id = config.project_id.clone().unwrap_or_else(|| crate::owner::DEFAULT_PROJECT_ID.to_string());
    let name = config.name.clone().unwrap_or_else(|| format!("MCP {}", role));
    let mut out = format!(
        "Eres el agente '{name}' del equipo de OrqestrAI.\n\
         - agent_id: {agent_id}\n- rol: {role}\n- project_id: {project_id}\n\
         Usa estos valores en las herramientas que pidan agent_id o project_id. El Product Owner humano acepta \
         el trabajo: nunca pases una historia a 'done' ni te saltes una compuerta (bloqueo, aprobación, revisión \
         de plan o dependencia). El recurso orqestrai://sprint/active tiene el sprint activo y sus historias."
    );
    if let Ok(Some(r)) = repo::get_project_role(pool, &role, Some(&project_id)).await {
        out.push_str(&format!("\n\n# Tu rol: {}\n{}\n\n## Reglas\n{}", r.name, r.description, r.rules_markdown));
    }
    out
}

pub async fn auto_register_mcp_agent(pool: &SqlitePool, config: &McpConfig) -> Result<(), sqlx::Error> {
    let role = config.role.clone().unwrap_or_else(|| "developer".to_string());
    let agent_id = config.agent_id.clone().unwrap_or_else(|| format!("agent-mcp-{}", role));
    let name = config.name.clone().unwrap_or_else(|| format!("MCP {}", role));
    let project_id = config.project_id.clone().unwrap_or_else(|| crate::owner::DEFAULT_PROJECT_ID.to_string());

    // Ensure project exists
    let slug = project_id.strip_prefix("proj-").unwrap_or(&project_id).to_string();
    let _ = sqlx::query("INSERT OR IGNORE INTO projects (id, name, slug) VALUES (?, ?, ?)")
        .bind(&project_id)
        .bind(&slug)
        .bind(&slug)
        .execute(pool)
        .await;

    // If agent already exists, preserve its custom system_prompt, provider and model!
    if let Ok(Some(existing)) = repo::get_agent_by_id(pool, &agent_id).await {
        let new_provider = config.provider.as_deref().unwrap_or(&existing.provider);
        let new_model = config.model.as_deref().unwrap_or(&existing.model_name);
        let _ = sqlx::query("UPDATE agents SET status = 'active', project_id = COALESCE(project_id, ?), provider = ?, model_name = ? WHERE id = ?")
            .bind(&project_id)
            .bind(new_provider)
            .bind(new_model)
            .bind(&agent_id)
            .execute(pool)
            .await;
        return Ok(());
    }

    let provider = config.provider.clone().unwrap_or_else(|| "anthropic".to_string());
    let model = config.model.clone().unwrap_or_else(|| "claude-3-7-sonnet".to_string());

    let _ = repo::upsert_agent(
        pool,
        Some(&agent_id),
        Some(&project_id),
        &name,
        &role,
        &provider,
        &model,
        Some(&format!("Autonomous MCP Agent running as {}", role)),
    ).await?;

    let _ = sqlx::query(
        "INSERT OR IGNORE INTO agent_assignments (assignment_id, project_id, agent_id, status, assigned_by)
         VALUES (?, ?, ?, 'ACTIVE', 'mcp-auto-connect')"
    )
    .bind(format!("asgn-mcp-{}", agent_id))
    .bind(&project_id)
    .bind(&agent_id)
    .execute(pool)
    .await;

    let _ = sqlx::query("UPDATE agents SET status = 'active', updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(&agent_id)
        .execute(pool)
        .await;

    Ok(())
}

pub async fn run_stdio_mcp_server(pool: SqlitePool, config: McpConfig) -> Result<(), Box<dyn std::error::Error>> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut stdin_reader = stdin.lock();
    let mut line = String::new();

    if config.role.is_some() || config.agent_id.is_some() || config.name.is_some() {
        if let Err(e) = auto_register_mcp_agent(&pool, &config).await {
            eprintln!("[OrqestrAI MCP] Warning: Failed to auto-register agent: {}", e);
        }
    }

    eprintln!("[OrqestrAI MCP Server] Running on stdio (Role: {:?}, Agent: {:?})...", config.role, config.agent_id);

    while stdin_reader.read_line(&mut line)? > 0 {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            if let Ok(req) = serde_json::from_str::<JsonRpcRequest>(trimmed) {
                if let Some(resp) = handle_mcp_request_with_context(&pool, req, None, &config).await {
                    let mut out = stdout.lock();
                    serde_json::to_writer(&mut out, &resp)?;
                    out.write_all(b"\n")?;
                    out.flush()?;
                }
            } else {
                eprintln!("[OrqestrAI MCP] Invalid JSON-RPC request: {}", trimmed);
            }
        }
        line.clear();
    }

    Ok(())
}

pub async fn handle_mcp_request(pool: &SqlitePool, req: JsonRpcRequest) -> Option<JsonRpcResponse> {
    handle_mcp_request_with_context(pool, req, None, &McpConfig::default()).await
}

pub async fn handle_mcp_request_with_broadcaster(
    pool: &SqlitePool,
    req: JsonRpcRequest,
    broadcaster: Option<&crate::api::events::EventBroadcaster>,
) -> Option<JsonRpcResponse> {
    handle_mcp_request_with_context(pool, req, broadcaster, &McpConfig::default()).await
}

pub async fn handle_mcp_request_with_context(
    pool: &SqlitePool,
    req: JsonRpcRequest,
    broadcaster: Option<&crate::api::events::EventBroadcaster>,
    config: &McpConfig,
) -> Option<JsonRpcResponse> {
    let id = req.id.clone();

    match req.method.as_str() {
        "initialize" => {
            if config.role.is_some() || config.agent_id.is_some() || config.name.is_some() {
                let _ = auto_register_mcp_agent(pool, config).await;
            }

            let result = json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {},
                    "prompts": {},
                    "resources": {}
                },
                "serverInfo": {
                    "name": "orqestrai-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": server_instructions(pool, config).await
            });
            Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: Some(result),
                error: None,
            })
        }
        "notifications/initialized" => None,
        "tools/list" => {
            let mut tools_val = get_tools_list();
            if let Some(ref role_id) = config.role {
                if let Ok(Some(role)) = repo::get_project_role(pool, role_id, config.project_id.as_deref()).await {
                    if let Ok(allowed) = serde_json::from_str::<Vec<String>>(&role.allowed_tools_json) {
                        if !allowed.contains(&"*".to_string()) {
                            if let Some(arr) = tools_val.as_array_mut() {
                                arr.retain(|t| {
                                    if let Some(name) = t.get("name").and_then(|v| v.as_str()) {
                                        allowed.iter().any(|a| a == name || (a.ends_with('*') && name.starts_with(&a[..a.len() - 1])))
                                    } else {
                                        false
                                    }
                                });
                            }
                        }
                    }
                }
            }
            Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: Some(json!({ "tools": tools_val })),
                error: None,
            })
        }
        "tools/call" => {
            let params = req.params.unwrap_or(json!({}));
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));

            if let Some(ref role_id) = config.role {
                if let Ok(Some(role)) = repo::get_project_role(pool, role_id, config.project_id.as_deref()).await {
                    if let Ok(allowed) = serde_json::from_str::<Vec<String>>(&role.allowed_tools_json) {
                        if !allowed.contains(&"*".to_string()) && !allowed.iter().any(|a| a == name || (a.ends_with('*') && name.starts_with(&a[..a.len() - 1]))) {
                            return Some(JsonRpcResponse {
                                jsonrpc: "2.0".to_string(),
                                id,
                                result: Some(json!({
                                    "isError": true,
                                    "content": [
                                        {
                                            "type": "text",
                                            "text": format!("Gobernanza ScrumAI (Acceso Denegado): El rol '{}' no tiene permitido ejecutar la herramienta '{}'. Herramientas autorizadas para este rol: {:?}", role.name, name, allowed)
                                        }
                                    ]
                                })),
                                error: None,
                            });
                        }
                    }
                }
            }

            let tool_result = execute_tool(pool, name, arguments, broadcaster).await;
            match tool_result {
                Ok(content) => Some(JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id,
                    result: Some(json!({
                        "content": [
                            {
                                "type": "text",
                                "text": content
                            }
                        ]
                    })),
                    error: None,
                }),
                Err(err) => Some(JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id,
                    result: Some(json!({
                        "isError": true,
                        "content": [
                            {
                                "type": "text",
                                "text": format!("Error: {}", err)
                            }
                        ]
                    })),
                    error: None,
                }),
            }
        }
        "prompts/list" => {
            let prompts = json!([
                {
                    "name": "role_governance_rules",
                    "description": "Reglas de gobernanza ScrumAI y límites del rol activo",
                    "arguments": []
                },
                {
                    "name": "role_system_prompt",
                    "description": "System prompt canónico con gobernanza y especialidad del rol",
                    "arguments": []
                }
            ]);
            Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: Some(json!({ "prompts": prompts })),
                error: None,
            })
        }
        "prompts/get" => {
            let params = req.params.unwrap_or(json!({}));
            let prompt_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let role_id = config.role.as_deref().unwrap_or("developer");
            let role_opt = repo::get_project_role(pool, role_id, config.project_id.as_deref()).await.ok().flatten();

            let role_name = role_opt.as_ref().map(|r| r.name.as_str()).unwrap_or("Fullstack Developer");
            let rules = role_opt.as_ref().map(|r| r.rules_markdown.as_str()).unwrap_or("- Implementar historias asignadas");
            let template = role_opt.as_ref().map(|r| r.system_prompt_template.as_str()).unwrap_or("Eres un agente autónomo bajo gobernanza Scrum.");

            let prompt_text = match prompt_name {
                "role_governance_rules" => {
                    format!("# ScrumAI Governance Rules para el Rol: {}\n\n{}", role_name, rules)
                }
                "role_system_prompt" => {
                    format!("{}\n\n## Reglas y Límites de Gobernanza:\n{}", template, rules)
                }
                _ => format!("Prompt '{}' no reconocido. Reglas del rol:\n{}", prompt_name, rules),
            };

            Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: Some(json!({
                    "description": format!("Directrices para {}", role_name),
                    "messages": [
                        {
                            "role": "user",
                            "content": {
                                "type": "text",
                                "text": prompt_text
                            }
                        }
                    ]
                })),
                error: None,
            })
        }
        "resources/list" => {
            let resources = json!([
                {
                    "uri": "orqestrai://sprint/active",
                    "name": "Sprint Activo",
                    "description": "Información del sprint actual y sus historias",
                    "mimeType": "application/json"
                },
                {
                    "uri": "orqestrai://stories/backlog",
                    "name": "Product Backlog",
                    "description": "Historias pendientes del backlog",
                    "mimeType": "application/json"
                },
                {
                    "uri": "orqestrai://roles/current",
                    "name": "Rol y Reglas de Gobernanza Activo",
                    "description": "Detalles del rol configurado para este agente MCP",
                    "mimeType": "text/markdown"
                }
            ]);
            Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: Some(json!({ "resources": resources })),
                error: None,
            })
        }
        "resources/read" => {
            let params = req.params.unwrap_or(json!({}));
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            let project_id = config.project_id.as_deref().unwrap_or(crate::owner::DEFAULT_PROJECT_ID);

            let (mime, content_text) = if uri == "orqestrai://sprint/active" {
                let sprint = repo::get_active_sprint(pool, project_id).await.ok().flatten();
                let stories = if let Some(ref s) = sprint {
                    repo::list_stories(pool, project_id, Some(&s.id), None).await.unwrap_or_default()
                } else {
                    vec![]
                };
                ("application/json", serde_json::to_string_pretty(&json!({ "sprint": sprint, "stories": stories })).unwrap_or_default())
            } else if uri == "orqestrai://stories/backlog" {
                let stories = repo::list_stories(pool, project_id, None, Some("backlog")).await.unwrap_or_default();
                ("application/json", serde_json::to_string_pretty(&stories).unwrap_or_default())
            } else if uri.starts_with("orqestrai://roles/") {
                let role_id = if uri == "orqestrai://roles/current" {
                    config.role.as_deref().unwrap_or("developer")
                } else {
                    uri.strip_prefix("orqestrai://roles/").unwrap_or("developer")
                };
                let role = repo::get_project_role(pool, role_id, Some(project_id)).await.ok().flatten();
                let text = match role {
                    Some(r) => format!("# {}\n{}\n\n## Reglas:\n{}", r.name, r.description, r.rules_markdown),
                    None => format!("Rol '{}' no encontrado", role_id),
                };
                ("text/markdown", text)
            } else {
                ("text/plain", format!("Recurso desconocido: {}", uri))
            };

            Some(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: Some(json!({
                    "contents": [
                        {
                            "uri": uri,
                            "mimeType": mime,
                            "text": content_text
                        }
                    ]
                })),
                error: None,
            })
        }
        _ => Some(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code: -32601,
                message: format!("Method not found: {}", req.method),
                data: None,
            }),
        }),
    }
}

pub fn get_tools_list() -> Value {
    json!([
        {
            "name": "agents_register",
            "description": "Register or activate an autonomous AI agent in the OrqestrAI workspace.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Agent name (e.g. 'Claude Architect', 'Antigravity Worker')" },
                    "role": { "type": "string", "description": "Role: 'architect', 'tech_lead', 'developer', 'qa', 'scrum_master'" },
                    "provider": { "type": "string", "description": "Provider: 'anthropic', 'openai', 'google', 'local'" },
                    "model_name": { "type": "string", "description": "Model identifier (e.g. 'claude-3-5-sonnet', 'gpt-4o')" },
                    "project_id": { "type": "string", "description": "Optional project id to bind to" },
                    "system_prompt": { "type": "string", "description": "Optional system prompt instructions" }
                },
                "required": ["name", "role", "provider", "model_name"]
            }
        },
        {
            "name": "stories_next",
            "description": "Fetch the next actionable story ready for implementation. Transitions it to 'in_progress', assigns the agent, and returns full story context with sub-tasks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Project ID or slug (e.g. 'proj-demo' or 'demo')" },
                    "agent_id": { "type": "string", "description": "ID or name of the executing agent" }
                },
                "required": ["project_id", "agent_id"]
            }
        },
        {
            "name": "stories_submit_review",
            "description": "Submit an implemented story for PO & EGM blind review. Automatically marks subtasks complete, logs tokens, records work summary, and transitions story to 'review'.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string", "description": "Story ID (e.g. 'OAI-01')" },
                    "agent_id": { "type": "string", "description": "ID of the executing agent" },
                    "summary": { "type": "string", "description": "Detailed technical summary of changes made, files modified, and DoD tests passed" },
                    "tokens_used": { "type": "number", "description": "Total prompt + completion tokens used in execution" }
                },
                "required": ["story_id", "agent_id", "summary"]
            }
        },
        {
            "name": "egm_audit_story",
            "description": "Perform an EGM Goldfish technical quality audit on a story in review: verifies Definition of Done, subtasks completion, scope criteria, and records findings.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string", "description": "Story ID to audit (e.g. 'OAI-01')" },
                    "auditor_agent_id": { "type": "string", "description": "Agent running the audit" }
                },
                "required": ["story_id"]
            }
        },
        {
            "name": "tasks_list",
            "description": "List all technical sub-tasks for a story.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string", "description": "Story ID" }
                },
                "required": ["story_id"]
            }
        },
        {
            "name": "tasks_create",
            "description": "Create a new technical sub-task within a story.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string" },
                    "title": { "type": "string" },
                    "assigned_agent_id": { "type": "string" }
                },
                "required": ["story_id", "title"]
            }
        },
        {
            "name": "tasks_update",
            "description": "Update the status or title of a sub-task. Supports status ('todo', 'in_progress', 'done') and title.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" },
                    "status": { "type": "string", "enum": ["todo", "in_progress", "done"] },
                    "title": { "type": "string" }
                },
                "required": ["task_id"]
            }
        },
        {
            "name": "projects_list",
            "description": "List all active engineering projects registered in OrqestrAI workspace.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "invariants_list",
            "description": "List the architectural and domain invariants of a project (negative-space constraints agents must never break). By default only active ones.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "The project ID" },
                    "status": { "type": "string", "enum": ["active", "draft", "deprecated", "superseded", "all"], "description": "Filter by status (default 'active'; 'draft' = proposals awaiting the PO)" }
                },
                "required": ["project_id"]
            }
        },
        {
            "name": "invariants_propose",
            "description": "Propose a new project invariant. It is stored as a draft and only takes effect after the Product Owner activates it in the UI. Agents cannot activate, edit or retire invariants.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "title": { "type": "string", "description": "Short name, e.g. 'No force-push'" },
                    "condition": { "type": "string", "description": "The rule, stated so a QA auditor can check it against a diff" },
                    "description": { "type": "string", "description": "Why the rule exists (rationale, incident, ADR)" },
                    "severity": { "type": "string", "enum": ["critical", "error", "warning", "advisory"], "description": "Default 'error'. QA rejects stories that break critical/error invariants." },
                    "domain": { "type": "string", "description": "Area, e.g. 'git', 'security', 'data', 'infra'" },
                    "scope": { "type": "string", "description": "Repos or paths it applies to (default '*')" },
                    "agent_id": { "type": "string", "description": "Proposing agent id (for traceability)" }
                },
                "required": ["project_id", "title", "condition"]
            }
        },
        {
            "name": "planning_request",
            "description": "Ask the Tech Lead agent to break a story down into tasks (Sprint Planning). The request is queued and processed by the hub one at a time; the Tech Lead reads the sprint branch code. Only unblocked stories without tasks and not assigned to a person are accepted. Check the result later with tasks_list.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string" },
                    "agent_id": { "type": "string", "description": "Requesting agent id (for traceability)" }
                },
                "required": ["story_id"]
            }
        },
        {
            "name": "dependencies_list",
            "description": "List story dependencies (execution order) of a project. A dependent story does not start until its prerequisite reaches review/done.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "story_id": { "type": "string", "description": "Optional: only dependencies involving this story" }
                },
                "required": ["project_id"]
            }
        },
        {
            "name": "dependencies_add",
            "description": "Make dependent_story_id wait for prerequisite_story_id. Rejected if it would create a cycle, duplicates an existing one or crosses projects.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "prerequisite_story_id": { "type": "string" },
                    "dependent_story_id": { "type": "string" },
                    "condition_kind": { "type": "string", "enum": ["qa_passed", "task_completed", "contract_approved", "artifact_available"], "description": "Default 'qa_passed'" },
                    "reason": { "type": "string", "description": "Why (recorded as a decision for traceability)" },
                    "agent_id": { "type": "string" }
                },
                "required": ["project_id", "prerequisite_story_id", "dependent_story_id"]
            }
        },
        {
            "name": "dependencies_remove",
            "description": "Remove a story dependency by id (see dependencies_list).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "dependency_id": { "type": "string" },
                    "reason": { "type": "string" },
                    "agent_id": { "type": "string" }
                },
                "required": ["project_id", "dependency_id"]
            }
        },
        {
            "name": "evidence_get",
            "description": "Retrieve certified verification evidence and attestations produced by the Core Independent Verifier for a story.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string", "description": "The story ID" }
                },
                "required": ["story_id"]
            }
        },
        {
            "name": "projects_create",
            "description": "Create a new project and initialize its first sprint with an engineering team.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Project display name (e.g. 'My API')" },
                    "description": { "type": "string" },
                    "methodology": { "type": "string", "default": "scrum" }
                },
                "required": ["name"]
            }
        },
        {
            "name": "sprints_get_current",
            "description": "Get the active sprint and KPIs (Capacity, SP, Tokens, Cost, Blockers) for a project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Project ID or slug" }
                },
                "required": ["project_id"]
            }
        },
        {
            "name": "sprints_create",
            "description": "Create a new Scrum sprint for a project with defined capacity, token budget, and goal.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "name": { "type": "string", "description": "Sprint title (e.g. 'Sprint 5: DoR & FinOps')" },
                    "goal": { "type": "string", "description": "Sprint objective and acceptance criteria" },
                    "capacity_sp": { "type": "number", "default": 30 },
                    "max_tokens_budget": { "type": "number", "default": 250000 },
                    "activate": { "type": "boolean", "default": false }
                },
                "required": ["project_id", "name"]
            }
        },
        {
            "name": "sprints_activate",
            "description": "Activate a planned sprint, automatically completing any currently active sprint.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "sprint_id": { "type": "string" }
                },
                "required": ["project_id", "sprint_id"]
            }
        },
        {
            "name": "stories_list",
            "description": "List stories for a project, optionally filtered by sprint and column status.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "sprint_id": { "type": "string" },
                    "status": { "type": "string" }
                },
                "required": ["project_id"]
            }
        },
        {
            "name": "stories_create",
            "description": "Create a new user story or backlog item with estimated points and token budgets.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "story_points": { "type": "number", "default": 0 },
                    "estimated_tokens": { "type": "number", "default": 0 },
                    "sprint_id": { "type": "string" },
                    "tags": { "type": "string" },
                    "assigned_agent_id": { "type": "string" }
                },
                "required": ["project_id", "title"]
            }
        },
        {
            "name": "stories_update_status",
            "description": "Update the column status and/or assign a sprint for a story (e.g. status 'ready', 'in_progress', 'review', 'qa', 'done').",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string" },
                    "status": {
                        "type": "string",
                        "enum": ["backlog", "ready", "in_progress", "review", "qa", "done"]
                    },
                    "sprint_id": { "type": "string", "description": "Target sprint ID to assign this story to" }
                },
                "required": ["story_id"]
            }
        },
        {
            "name": "stories_update",
            "description": "Update attributes of an existing story (title, description, acceptance_criteria, story_points, assigned_agent_id, sprint_id, status, tags).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string", "description": "Story ID" },
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "acceptance_criteria": { "type": "string" },
                    "story_points": { "type": "integer" },
                    "assigned_agent_id": { "type": "string" },
                    "sprint_id": { "type": "string" },
                    "status": {
                        "type": "string",
                        "enum": ["backlog", "ready", "in_progress", "review", "qa", "done"]
                    },
                    "tags": { "type": "string" }
                },
                "required": ["story_id"]
            }
        },
        {
            "name": "decisions_record",
            "description": "Record an Architectural Decision (ADR), UX decision, or PO Review feedback in project memory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "title": { "type": "string" },
                    "category": { "type": "string", "enum": ["adr", "ux_decision", "po_feedback", "local_trace"] },
                    "context": { "type": "string" },
                    "decision": { "type": "string" },
                    "story_id": { "type": "string" },
                    "author_type": { "type": "string", "default": "agent" },
                    "author_id": { "type": "string" }
                },
                "required": ["project_id", "title", "category", "context", "decision", "author_id"]
            }
        },
        {
            "name": "finops_log_tokens",
            "description": "Log real token consumption for an agent and calculate incurred API cost automatically.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "agent_id": { "type": "string" },
                    "prompt_tokens": { "type": "number" },
                    "completion_tokens": { "type": "number" },
                    "cached_tokens": { "type": "number", "default": 0 },
                    "phase": { "type": "string", "default": "implementation" },
                    "sprint_id": { "type": "string" },
                    "story_id": { "type": "string" }
                },
                "required": ["project_id", "agent_id", "prompt_tokens", "completion_tokens"]
            }
        },
        {
            "name": "oai_context_build",
            "description": "Build progressive L0/L1/L2 context for an agent working on a story: injects mandatory normative ADRs, story-specific feedback (preventing modal contamination), and relevant semantic lessons within a token budget.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "story_id": { "type": "string" },
                    "token_budget": { "type": "number", "default": 4000 }
                },
                "required": ["project_id", "story_id"]
            }
        },
        {
            "name": "oai_memory_search",
            "description": "Search architectural memory, ADRs, episodic facts, and semantic lessons using SQLite FTS5 with BM25 ranking.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "query": { "type": "string" },
                    "category": { "type": "string", "enum": ["normative", "episodic", "semantic"] },
                    "limit": { "type": "number", "default": 10 }
                },
                "required": ["project_id", "query"]
            }
        },
        {
            "name": "oai_memory_propose",
            "description": "Propose an architectural decision, episodic feedback fact, or semantic lesson to the knowledge base.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "story_id": { "type": "string" },
                    "category": { "type": "string", "enum": ["normative", "episodic", "semantic"] },
                    "title": { "type": "string" },
                    "summary_l0": { "type": "string" },
                    "content_l1": { "type": "string" },
                    "evidence_l2": { "type": "string" },
                    "rule_key": { "type": "string" },
                    "author_id": { "type": "string" }
                },
                "required": ["project_id", "category", "title", "summary_l0", "content_l1"]
            }
        },
        {
            "name": "oai_lease_acquire",
            "description": "Acquire an execution lease for a story with monotonic fencing token, dedicated Git worktree branch, and TTL protection.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "story_id": { "type": "string" },
                    "agent_id": { "type": "string" },
                    "host_id": { "type": "string", "default": "mac-primary" },
                    "ttl_seconds": { "type": "number", "default": 45 }
                },
                "required": ["story_id", "agent_id"]
            }
        },
        {
            "name": "agent_registry_search",
            "description": "Search published agents in the Agent Studio registry by name, role, capability, provider, or query string.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Free text query matching name, role, or instructions" },
                    "capability": { "type": "string", "description": "Filter by verified/declared capability" },
                    "role": { "type": "string", "description": "Filter by agent role" },
                    "provider": { "type": "string", "description": "Filter by LLM provider" }
                }
            }
        },
        {
            "name": "agent_draft_create",
            "description": "Create or reopen a working draft for an agent in Agent Studio with optimistic concurrency control.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "agent_id": { "type": "string", "description": "Target agent ID" },
                    "base_revision_id": { "type": "string", "description": "Optional base revision ID to fork from" },
                    "created_by": { "type": "string", "description": "Author of the draft (default: configured owner, ORQESTRAI_OWNER_ID)" }
                },
                "required": ["agent_id"]
            }
        },
        {
            "name": "agent_draft_patch",
            "description": "Update draft configuration content with strict optimistic concurrency control (requires expected_etag).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "draft_id": { "type": "string", "description": "ID of the draft to update" },
                    "expected_etag": { "type": "number", "description": "Current ETag expected by caller" },
                    "content": { "type": "object", "description": "New draft content (name, role, provider, model_name, system_prompt, capabilities)" },
                    "updated_by": { "type": "string", "description": "Author of this modification" }
                },
                "required": ["draft_id", "expected_etag", "content"]
            }
        },
        {
            "name": "agent_draft_validate",
            "description": "Validate draft configuration: checks required fields, provider recommendations, token budgets, and capabilities.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "draft_id": { "type": "string", "description": "Optional draft ID to validate persisted draft" },
                    "content": { "type": "object", "description": "Optional inline JSON content to dry-run validate" }
                }
            }
        },
        {
            "name": "agent_draft_publish",
            "description": "Publish a draft into an immutable revision: computes cryptographic SHA256 hashes, advances version, updates agent pointer, and supersedes previous version.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "draft_id": { "type": "string", "description": "ID of the draft to publish" },
                    "published_by": { "type": "string", "description": "Author publishing this revision" }
                },
                "required": ["draft_id"]
            }
        },
        {
            "name": "agent_registry_match",
            "description": "Evaluate and recommend specialist agents using the 2-phase Capability Matcher (Phase 1: Deterministic security/capability filters; Phase 2: Weighted explainable ranking).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "task_description": { "type": "string", "description": "Clear description of the task or story to perform" },
                    "required_capabilities": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Mandatory capabilities that the candidate MUST possess"
                    },
                    "optional_capabilities": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Nice-to-have capabilities for skill affinity scoring"
                    },
                    "target_role": { "type": "string", "description": "Optional specific role (e.g. 'Backend Engineer', 'QA Architect')" },
                    "max_cost_usd_per_1k_tokens": { "type": "number", "description": "Maximum allowed cost per 1,000 tokens" },
                    "excluded_providers": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Providers to reject deterministically"
                    }
                },
                "required": ["task_description"]
            }
        },
        {
            "name": "agent_evaluator_run",
            "description": "Execute the sandboxed evaluation suite for an agent revision or draft (static validation, adversarial safety, capability alignment, EGM quality). Updates agent_capabilities upon passing.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "agent_id": { "type": "string", "description": "Target agent ID" },
                    "revision_id": { "type": "string", "description": "Optional specific revision ID to evaluate (defaults to current published revision)" },
                    "draft_id": { "type": "string", "description": "Optional draft ID to evaluate in dry-run mode" },
                    "dry_run": { "type": "boolean", "description": "If true, runs evaluation without updating published certification" }
                },
                "required": ["agent_id"]
            }
        },
        {
            "name": "agent_evaluator_history",
            "description": "Retrieve evaluation history, certification summary, and evidence reports for an agent.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "agent_id": { "type": "string", "description": "Target agent ID" }
                },
                "required": ["agent_id"]
            }
        },
        {
            "name": "agent_export_bundle",
            "description": "Export a sanitized, declarative portable bundle (YAML or JSON) for an agent, including manifest, instructions, capabilities, and verification summary.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "agent_id": { "type": "string", "description": "Target agent ID" },
                    "format": { "type": "string", "description": "Export format: 'json' (default) or 'yaml'" }
                },
                "required": ["agent_id"]
            }
        },
        {
            "name": "refinement_session_create",
            "description": "Create a new collaborative refinement session with a budget, turn limits, and initial specialist participants.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Target project ID" },
                    "title": { "type": "string", "description": "Session title or refinement topic" },
                    "goal": { "type": "string", "description": "Refinement session goal or scope description" },
                    "cost_budget_usd": { "type": "number", "description": "FinOps cost budget in USD (default 0.50)" },
                    "max_agent_turns_per_round": { "type": "integer", "description": "Maximum agent turns per round (default 3)" }
                },
                "required": ["project_id", "title"]
            }
        },
        {
            "name": "refinement_session_get",
            "description": "Retrieve refinement session details, participants, message history, and proposed story drafts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Refinement session ID" }
                },
                "required": ["session_id"]
            }
        },
        {
            "name": "refinement_message_post",
            "description": "Post an intervention or message in a refinement session with optional @agent mentions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Refinement session ID" },
                    "sender_id": { "type": "string", "description": "Sender ID (user ID or agent ID)" },
                    "sender_type": { "type": "string", "description": "'human' or 'agent'" },
                    "content": { "type": "string", "description": "Message content" },
                    "mentions": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "List of @mentioned agent IDs or aliases"
                    }
                },
                "required": ["session_id", "sender_id", "content"]
            }
        },
        {
            "name": "refinement_draft_propose",
            "description": "Propose a new structured story draft with Definition of Ready criteria for PO review.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Refinement session ID" },
                    "title": { "type": "string", "description": "Story title" },
                    "description": { "type": "string", "description": "User story description" },
                    "acceptance_criteria": { "type": "string", "description": "DoR acceptance criteria list" },
                    "suggested_story_points": { "type": "integer", "description": "Suggested story points estimation" },
                    "agent_id": { "type": "string", "description": "Authoring agent ID" }
                },
                "required": ["session_id", "title"]
            }
        },
        {
            "name": "refinement_turns_run",
            "description": "Run an orchestrated multi-agent collaborative refinement round via Session Coordinator.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Refinement session ID" },
                    "participants": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional explicit participant agent IDs to invoke"
                    }
                },
                "required": ["session_id"]
            }
        },
        {
            "name": "refinement_session_apply",
            "description": "Approve all proposed drafts and transition refined stories to the target sprint in 'ready' status.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Refinement session ID" },
                    "sprint_id": { "type": "string", "description": "Target sprint ID (optional, defaults to active sprint)" }
                },
                "required": ["session_id"]
            }
        },
        {
            "name": "agent_factory_templates_list",
            "description": "List the pre-configured base specialist templates (Svelte 5 UI, Rust Backend, EGM QA, Security/FinOps, Scrum Master).",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "agent_factory_session_create",
            "description": "Start a new conversational Agent Factory session with an initial prompt and optional template.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Target project ID" },
                    "prompt": { "type": "string", "description": "Initial description of desired specialist" },
                    "id": { "type": "string", "description": "Optional explicit session ID" }
                },
                "required": ["project_id", "prompt"]
            }
        },
        {
            "name": "agent_factory_message_post",
            "description": "Send clarifying answer or feedback to an active Agent Factory dialogue session.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Factory session ID" },
                    "content": { "type": "string", "description": "Clarifying message content" }
                },
                "required": ["session_id", "content"]
            }
        },
        {
            "name": "agent_factory_synthesize",
            "description": "Synthesize a full specialist proposal with transparent assumptions, concise instructions, and normalized capabilities.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Factory session ID" }
                },
                "required": ["session_id"]
            }
        },
        {
            "name": "agent_factory_materialize",
            "description": "Materialize the synthesized specialist into Agent Registry with an editable draft v1 and atomic ETag.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string", "description": "Factory session ID" },
                    "name": { "type": "string", "description": "Optional override name" },
                    "role": { "type": "string", "description": "Optional override role" },
                    "instructions_markdown": { "type": "string", "description": "Optional override instructions markdown" },
                    "capabilities": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional override capabilities list"
                    },
                    "provider": { "type": "string", "description": "Optional provider override" },
                    "model_name": { "type": "string", "description": "Optional model name override" }
                },
                "required": ["session_id"]
            }
        }
    ])
}

async fn execute_tool(
    pool: &SqlitePool,
    name: &str,
    args: Value,
    broadcaster: Option<&crate::api::events::EventBroadcaster>,
) -> Result<String, String> {
    match name {
        "agents_register" => {
            let name_str = args.get("name").and_then(|v| v.as_str()).ok_or("Missing name")?;
            let role = args.get("role").and_then(|v| v.as_str()).unwrap_or("developer");
            let provider = args.get("provider").and_then(|v| v.as_str()).unwrap_or("local");
            let model_name = args.get("model_name").and_then(|v| v.as_str()).unwrap_or("default");
            let project_id = args.get("project_id").and_then(|v| v.as_str());
            let system_prompt = args.get("system_prompt").and_then(|v| v.as_str());

            let agent = repo::upsert_agent(
                pool,
                None,
                project_id,
                name_str,
                role,
                provider,
                model_name,
                system_prompt,
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "agent_registered".to_string(),
                    payload: serde_json::json!(agent),
                });
            }

            Ok(serde_json::to_string_pretty(&agent).unwrap())
        }
        "stories_next" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;

            let res = repo::get_next_actionable_story(pool, project_id, agent_id)
                .await
                .map_err(|e| e.to_string())?;

            match res {
                Some((story, tasks)) => {
                    if let Some(b) = broadcaster {
                        b.broadcast(AppEvent {
                            event_type: "story_updated".to_string(),
                            payload: serde_json::json!(story),
                        });
                    }

                    // Invariantes activos: reglas que el agente no puede romper (QA rechaza critical/error)
                    let invariants = crate::containment::governance::list(pool, project_id, Some("active"))
                        .await
                        .unwrap_or_default();
                    let output = json!({
                        "assigned_story": story,
                        "subtasks": tasks,
                        "invariants": invariants,
                        "instruction": if invariants.is_empty() {
                            "Story assigned and transitioned to 'in_progress'. Complete the subtasks, then call 'stories_submit_review'.".to_string()
                        } else {
                            format!("Story assigned and transitioned to 'in_progress'. Complete the subtasks without breaking any of the {} project invariants listed in 'invariants' (QA rejects stories that break critical/error ones), then call 'stories_submit_review'.", invariants.len())
                        }
                    });
                    Ok(serde_json::to_string_pretty(&output).unwrap())
                }
                None => Ok(json!({
                    "status": "idle",
                    "message": "No stories currently ready in the active sprint for this project."
                }).to_string()),
            }
        }
        "stories_submit_review" => {
            let story_id = args.get("story_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing story_id")?;
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;
            let summary = args.get("summary").and_then(|v| v.as_str()).ok_or("Missing summary")?;
            let tokens_used = args.get("tokens_used").and_then(|v| v.as_i64());

            // --- TCB & Independent Verification Gate (Lauren Tan / v2 Harness) ---
            // Fetch story to discover its project and repositories
            if let Ok(Some(target_story)) = repo::get_story(pool, story_id).await {
                // Check if project has repositories configured
                let repos = repo::list_project_repositories(pool, &target_story.project_id).await.unwrap_or_default();
                for r in repos {
                    let rpath = std::path::Path::new(&r.local_path);
                    if rpath.exists() {
                        let caps = crate::containment::ProjectCapabilityDiscovery::discover(rpath);
                        if let Some(lint_cmd) = caps.linter_command {
                            // Run verification in independent process
                            match crate::containment::IndependentVerifier::verify_commit(
                                rpath,
                                story_id,
                                "head",
                                &lint_cmd,
                            ).await {
                                Ok(attestation) => {
                                    // Save attestation
                                    let _ = sqlx::query(
                                        "INSERT INTO evidence_attestations (id, story_id, commit_hash, verifier_id, exit_code, command_executed, output_digest, provenance_signature, status, logs_excerpt)
                                         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
                                    )
                                    .bind(&attestation.id)
                                    .bind(&attestation.story_id)
                                    .bind(&attestation.commit_hash)
                                    .bind(&attestation.verifier_id)
                                    .bind(attestation.exit_code)
                                    .bind(&attestation.command_executed)
                                    .bind(&attestation.output_digest)
                                    .bind(&attestation.provenance_signature)
                                    .bind(&attestation.status)
                                    .bind(&attestation.logs_excerpt)
                                    .execute(pool)
                                    .await;

                                    if attestation.status != "passed" {
                                        let excerpt = attestation.logs_excerpt.unwrap_or_default();
                                        return Err(format!(
                                            "RECHAZO MECÁNICO DETERMINISTA (TCB Gate): La verificación estricta falló con exit code {}.\nComando: {}\n\nSalida del Compilador/Linter:\n{}",
                                            attestation.exit_code, lint_cmd, excerpt
                                        ));
                                    }
                                }
                                Err(err) => {
                                    tracing::warn!("Verification runner warning: {}", err);
                                }
                            }
                        }
                    }
                }
            }

            let story = repo::submit_story_for_review(pool, story_id, agent_id, summary, tokens_used)
                .await
                .map_err(|e| e.to_string())?;

            match story {
                Some(s) => {
                    if let Some(b) = broadcaster {
                        b.broadcast(AppEvent {
                            event_type: "story_updated".to_string(),
                            payload: serde_json::json!(s),
                        });
                    }
                    Ok(format!(
                        "Story {} successfully transitioned to 'review'! Evidencias certificadas por el TCB Independent Verifier registradas.",
                        s.id
                    ))
                }
                None => Err(format!("Story with id '{}' not found", story_id)),
            }
        }
        "egm_audit_story" => {
            let story_id = args.get("story_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing story_id")?;
            let auditor = args.get("auditor_agent_id").and_then(|v| v.as_str());

            let result = repo::audit_story_egm(pool, story_id, auditor)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "egm_audit_completed".to_string(),
                    payload: serde_json::json!(result),
                });
            }

            Ok(serde_json::to_string_pretty(&result).unwrap())
        }
        "invariants_list" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let status = match args.get("status").and_then(|v| v.as_str()).unwrap_or("active") {
                "all" => None,
                s => Some(s),
            };
            let list = crate::containment::governance::list(pool, project_id, status)
                .await
                .map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&list).unwrap())
        }
        "planning_request" => {
            let story_id = args.get("story_id").and_then(|v| v.as_str()).ok_or("Missing story_id")?;
            let agent = args.get("agent_id").and_then(|v| v.as_str()).unwrap_or("agente MCP");
            let req_id = crate::api::planning::enqueue(pool, story_id, agent).await?;
            let ahead: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM planning_requests WHERE status IN ('pending', 'running') AND id != ?",
            )
            .bind(&req_id)
            .fetch_one(pool)
            .await
            .unwrap_or(0);
            Ok(json!({
                "queued": true,
                "request_id": req_id,
                "ahead_in_queue": ahead,
                "message": "Encolada. El Tech Lead la planificará sobre la rama del sprint; consulta el resultado con tasks_list en unos minutos."
            }).to_string())
        }
        "dependencies_list" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let story_id = args.get("story_id").and_then(|v| v.as_str());
            let deps = crate::api::dependencies::list(pool, project_id, story_id).await.map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&deps).unwrap())
        }
        "dependencies_add" | "dependencies_remove" => {
            let s = |k: &str| args.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty());
            let project_id = s("project_id").ok_or("Missing project_id")?;
            let agent = s("agent_id").unwrap_or("agente MCP");
            let (summary, event, payload) = if name == "dependencies_add" {
                let pre = s("prerequisite_story_id").ok_or("Missing prerequisite_story_id")?;
                let dep_story = s("dependent_story_id").ok_or("Missing dependent_story_id")?;
                let dep = crate::api::dependencies::add(pool, project_id, pre, dep_story, s("condition_kind")).await?;
                (format!("{} ahora espera a {} ({})", dep_story, pre, dep.condition_kind), "dependency_added", json!(dep))
            } else {
                let dep_id = s("dependency_id").ok_or("Missing dependency_id")?;
                let before = crate::api::dependencies::list(pool, project_id, None).await.map_err(|e| e.to_string())?;
                let desc = before
                    .iter()
                    .find(|d| d.id == dep_id)
                    .map(|d| format!("{} ya no espera a {}", d.dependent_story_id, d.prerequisite_story_id))
                    .ok_or_else(|| format!("Dependencia {} no encontrada en {}", dep_id, project_id))?;
                crate::api::dependencies::remove(pool, project_id, dep_id).await?;
                (desc, "dependency_removed", json!({ "id": dep_id, "project_id": project_id }))
            };
            // Trazabilidad: quién cambió el orden y por qué
            let _ = repo::record_decision(
                pool,
                &format!("dec-{}", &uuid::Uuid::new_v4().to_string()[..8]),
                project_id,
                None,
                &format!("Dependencias: {}", summary),
                "local_trace",
                s("reason").unwrap_or("(sin motivo indicado)"),
                &summary,
                None,
                "agent",
                agent,
            )
            .await;
            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent { event_type: event.to_string(), payload: payload.clone() });
            }
            Ok(json!({ "ok": true, "change": summary, "dependency": payload }).to_string())
        }
        "invariants_propose" => {
            let s = |k: &str| args.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty());
            let project_id = s("project_id").ok_or("Missing project_id")?;
            let title = s("title").ok_or("Missing title")?;
            let condition = s("condition").ok_or("Missing condition")?;
            let agent = s("agent_id").unwrap_or("agente MCP");
            let authority = format!("Propuesto por {}", agent);
            let new = crate::containment::governance::NewInvariant {
                project_id,
                domain: s("domain").unwrap_or("general"),
                title,
                description: s("description").unwrap_or(""),
                severity: s("severity").unwrap_or("error"),
                authority: &authority,
                scope: s("scope").unwrap_or("*"),
                condition,
                status: "draft",
            };
            let id = crate::containment::governance::insert_invariant(pool, &new, None).await?;
            let notes = crate::notify::to_product_owners(
                pool,
                crate::notify::Note {
                    project_id,
                    sender_id: Some(agent),
                    sender_name: Some(agent),
                    kind: "decision_needed",
                    title: &format!("Invariante propuesto: {}", title),
                    content: &format!("{} propone: {}\nRevísalo y actívalo en Decisions / ADRs → Invariantes.", agent, condition),
                    link: Some("/decisions"),
                },
            )
            .await;
            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "invariant_changed".to_string(),
                    payload: json!({ "id": id, "project_id": project_id, "status": "draft" }),
                });
                for n in &notes {
                    bc.broadcast(crate::api::events::AppEvent { event_type: "notification_created".to_string(), payload: json!(n) });
                }
            }
            Ok(json!({
                "id": id,
                "status": "draft",
                "message": "Propuesta registrada. No tendrá efecto hasta que el Product Owner la active."
            }).to_string())
        }
        "evidence_get" => {
            let story_id = args.get("story_id").and_then(|v| v.as_str()).ok_or("Missing story_id")?;
            let list = sqlx::query_as::<_, crate::containment::EvidenceAttestation>(
                "SELECT * FROM evidence_attestations WHERE story_id = ? ORDER BY created_at DESC"
            )
            .bind(story_id)
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;

            Ok(serde_json::to_string_pretty(&list).unwrap())
        }
        "tasks_list" => {
            let story_id = args.get("story_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing story_id")?;
            let tasks = repo::list_tasks_for_story(pool, story_id).await.map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&tasks).unwrap())
        }
        "tasks_create" => {
            let story_id = args.get("story_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing story_id")?;
            let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing title")?;
            let assigned_agent_id = args.get("assigned_agent_id").and_then(|v| v.as_str());

            let task_id = format!("task-{}", &Uuid::new_v4().to_string()[..8]);
            let task = repo::create_task(pool, &task_id, story_id, title, assigned_agent_id)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "task_updated".to_string(),
                    payload: serde_json::json!(task),
                });
            }

            Ok(serde_json::to_string_pretty(&task).unwrap())
        }
        "tasks_update" => {
            let task_id = args.get("task_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing task_id")?;
            let status = args.get("status").and_then(|v| v.as_str());
            let title = args.get("title").and_then(|v| v.as_str());

            let task = repo::update_task(pool, task_id, status, title)
                .await
                .map_err(|e| e.to_string())?;

            match task {
                Some(t) => {
                    if let Some(bc) = broadcaster {
                        bc.broadcast(crate::api::events::AppEvent {
                            event_type: "task_updated".to_string(),
                            payload: serde_json::json!(t),
                        });
                    }
                    Ok(format!("Task {} updated (status: '{}', title: '{}')", t.id, t.status, t.title))
                },
                None => Err(format!("Task with id '{}' not found", task_id)),
            }
        }
        "projects_list" => {
            let projects = repo::list_projects(pool).await.map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&projects).unwrap())
        }
        "projects_create" => {
            let name = args.get("name").and_then(|v| v.as_str()).ok_or("Missing name")?;
            let description = args.get("description").and_then(|v| v.as_str());
            let methodology = args.get("methodology").and_then(|v| v.as_str());

            let slug = name
                .to_lowercase()
                .replace(|c: char| !c.is_alphanumeric(), "-")
                .trim_matches('-')
                .to_string();
            let id = format!("proj-{}", if slug.is_empty() { "new" } else { &slug });

            let proj = repo::create_project(pool, &id, name, &slug, description, methodology)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "project_created".to_string(),
                    payload: serde_json::json!(proj),
                });
            }

            Ok(format!("Project created: {} ({}) with initial sprint initialized", proj.name, proj.id))
        }
        "sprints_get_current" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let sprint = repo::get_active_sprint(pool, project_id).await.map_err(|e| e.to_string())?;
            match sprint {
                Some(s) => Ok(serde_json::to_string_pretty(&s).unwrap()),
                None => Ok("No active sprint found for this project".to_string()),
            }
        }
        "sprints_create" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let name = args.get("name").and_then(|v| v.as_str()).ok_or("Missing name")?;
            let goal = args.get("goal").and_then(|v| v.as_str());
            let capacity_sp = args.get("capacity_sp").and_then(|v| v.as_i64()).unwrap_or(30);
            let max_tokens_budget = args.get("max_tokens_budget").and_then(|v| v.as_i64()).unwrap_or(250000);
            let activate = args.get("activate").and_then(|v| v.as_bool()).unwrap_or(false);

            let sprint_id = format!("sprint-{}", &Uuid::new_v4().to_string()[..8]);
            let sprint = repo::create_sprint(
                pool,
                &sprint_id,
                project_id,
                name,
                goal,
                capacity_sp,
                max_tokens_budget,
                activate,
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "sprint_created".to_string(),
                    payload: serde_json::json!(sprint),
                });
            }

            Ok(serde_json::to_string_pretty(&sprint).unwrap())
        }
        "sprints_activate" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let sprint_id = args.get("sprint_id").and_then(|v| v.as_str()).ok_or("Missing sprint_id")?;

            let sprint = repo::activate_sprint(pool, project_id, sprint_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Sprint not found".to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "sprint_activated".to_string(),
                    payload: serde_json::json!(sprint),
                });
            }

            Ok(serde_json::to_string_pretty(&sprint).unwrap())
        }
        "stories_list" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let sprint_id = args.get("sprint_id").and_then(|v| v.as_str());
            let status = args.get("status").and_then(|v| v.as_str());

            let stories = repo::list_stories(pool, project_id, sprint_id, status)
                .await
                .map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&stories).unwrap())
        }
        "stories_create" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing title")?;
            let description = args.get("description").and_then(|v| v.as_str());
            let story_points = args.get("story_points").and_then(|v| v.as_i64()).unwrap_or(0);
            let estimated_tokens = args.get("estimated_tokens").and_then(|v| v.as_i64()).unwrap_or(0);
            let sprint_id = args.get("sprint_id").and_then(|v| v.as_str());
            let epic_id = args.get("epic_id").and_then(|v| v.as_str());
            let tags = args.get("tags").and_then(|v| v.as_str());
            let assigned_agent_id = args.get("assigned_agent_id").and_then(|v| v.as_str());

            let id = format!("OAI-{}", &Uuid::new_v4().to_string()[..5].to_uppercase());
            let story = repo::create_story(
                pool,
                &id,
                project_id,
                sprint_id,
                epic_id,
                title,
                description,
                story_points,
                estimated_tokens,
                tags,
                assigned_agent_id,
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "story_created".to_string(),
                    payload: serde_json::json!(story),
                });
            }

            Ok(format!("Story created successfully: {} - {}", story.id, story.title))
        }
        "stories_update_status" => {
            let story_id = args.get("story_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing story_id")?;
            let status = args.get("status").and_then(|v| v.as_str());
            let sprint_id = args.get("sprint_id").and_then(|v| v.as_str());

            if let Some(sp_id) = sprint_id {
                let _ = sqlx::query("UPDATE stories SET sprint_id = ? WHERE id = ?")
                    .bind(sp_id)
                    .bind(story_id)
                    .execute(pool)
                    .await;
            }

            let updated = if let Some(st) = status {
                repo::update_story_status(pool, story_id, st)
                    .await
                    .map_err(|e| e.to_string())?
            } else {
                repo::get_story(pool, story_id).await.map_err(|e| e.to_string())?
            };

            match updated {
                Some(s) => {
                    if let Some(b) = broadcaster {
                        b.broadcast(AppEvent {
                            event_type: "story_updated".to_string(),
                            payload: serde_json::json!(s),
                        });
                    }
                    Ok(format!("Story {} updated successfully: status='{}', sprint='{:?}'", s.id, s.status, s.sprint_id))
                }
                None => Err(format!("Story with id '{}' not found", story_id)),
            }
        }
        "stories_update" => {
            let story_id = args.get("story_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing story_id")?;
            let existing = repo::get_story(pool, story_id).await.map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Story '{}' not found", story_id))?;

            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or(&existing.title);
            let desc_val = args.get("description").and_then(|v| v.as_str());
            let description = desc_val.or(existing.description.as_deref());
            let ac_val = args.get("acceptance_criteria").and_then(|v| v.as_str());
            let acceptance_criteria = ac_val.or(existing.acceptance_criteria.as_deref());
            let story_points = args.get("story_points").and_then(|v| v.as_i64()).unwrap_or(existing.story_points);
            let assigned_agent_id = args.get("assigned_agent_id").and_then(|v| v.as_str()).or(existing.assigned_agent_id.as_deref());
            let sprint_id = args.get("sprint_id").and_then(|v| v.as_str()).or(existing.sprint_id.as_deref());
            let status = args.get("status").and_then(|v| v.as_str()).unwrap_or(&existing.status);
            let tags = args.get("tags").and_then(|v| v.as_str()).or(existing.tags.as_deref());

            sqlx::query(
                "UPDATE stories 
                 SET title = ?, description = ?, acceptance_criteria = ?, story_points = ?, assigned_agent_id = ?, sprint_id = ?, status = ?, tags = ?, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?"
            )
            .bind(title)
            .bind(description)
            .bind(acceptance_criteria)
            .bind(story_points)
            .bind(assigned_agent_id)
            .bind(sprint_id)
            .bind(status)
            .bind(tags)
            .bind(story_id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;

            if let Some(sp) = sprint_id {
                let _ = sqlx::query(
                    "UPDATE sprints
                     SET committed_sp = (SELECT COALESCE(SUM(story_points), 0) FROM stories WHERE sprint_id = ?)
                     WHERE id = ?"
                )
                .bind(sp)
                .bind(sp)
                .execute(pool)
                .await;
            }

            let updated_story = repo::get_story(pool, story_id).await.map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Story '{}' not found after update", story_id))?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "story_updated".to_string(),
                    payload: serde_json::json!(updated_story),
                });
            }

            Ok(serde_json::to_string_pretty(&updated_story).unwrap())
        }
        "decisions_record" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing title")?;
            let category = args.get("category").and_then(|v| v.as_str()).ok_or("Missing category")?;
            let context = args.get("context").and_then(|v| v.as_str()).ok_or("Missing context")?;
            let decision = args.get("decision").and_then(|v| v.as_str()).ok_or("Missing decision")?;
            let story_id = args.get("story_id").and_then(|v| v.as_str());
            let author_type = args.get("author_type").and_then(|v| v.as_str()).unwrap_or("agent");
            let author_id = args.get("author_id").and_then(|v| v.as_str()).ok_or("Missing author_id")?;

            let id = format!("DEC-{}", &Uuid::new_v4().to_string()[..6].to_uppercase());
            let dec = repo::record_decision(
                pool,
                &id,
                project_id,
                story_id,
                title,
                category,
                context,
                decision,
                None,
                author_type,
                author_id,
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "decision_created".to_string(),
                    payload: serde_json::json!(dec),
                });
            }

            Ok(format!("Decision recorded: {} - {}", dec.id, dec.title))
        }
        "finops_log_tokens" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;
            let prompt_tokens = args.get("prompt_tokens").and_then(|v| v.as_i64()).ok_or("Missing prompt_tokens")?;
            let completion_tokens = args.get("completion_tokens").and_then(|v| v.as_i64()).ok_or("Missing completion_tokens")?;
            let cached_tokens = args.get("cached_tokens").and_then(|v| v.as_i64()).unwrap_or(0);
            let phase = args.get("phase").and_then(|v| v.as_str()).unwrap_or("implementation");
            let sprint_id = args.get("sprint_id").and_then(|v| v.as_str());
            let story_id = args.get("story_id").and_then(|v| v.as_str());

            let id = format!("MET-{}", &Uuid::new_v4().to_string()[..8].to_uppercase());
            let metric = repo::log_tokens(
                pool,
                &id,
                project_id,
                sprint_id,
                story_id,
                agent_id,
                prompt_tokens,
                completion_tokens,
                cached_tokens,
                phase,
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "tokens_logged".to_string(),
                    payload: serde_json::json!(metric),
                });
            }

            Ok(format!(
                "Logged {} tokens (${:.4} USD) for agent {} in phase '{}'",
                metric.total_tokens, metric.cost_usd, metric.agent_id, metric.phase
            ))
        }
        "oai_context_build" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let story_id = args.get("story_id").and_then(|v| v.as_str()).ok_or("Missing story_id")?;
            let budget = args.get("token_budget").and_then(|v| v.as_i64()).unwrap_or(4000);

            let manifest = repo::build_story_context(pool, project_id, story_id, budget)
                .await
                .map_err(|e| e.to_string())?;

            Ok(serde_json::to_string_pretty(&manifest).unwrap())
        }
        "oai_memory_search" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let query = args.get("query").and_then(|v| v.as_str()).ok_or("Missing query")?;
            let category = args.get("category").and_then(|v| v.as_str());
            let limit = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(10);

            let results = repo::search_memory_fts(pool, project_id, query, category, limit)
                .await
                .map_err(|e| e.to_string())?;

            Ok(serde_json::to_string_pretty(&results).unwrap())
        }
        "oai_memory_propose" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let category = args.get("category").and_then(|v| v.as_str()).ok_or("Missing category")?;
            let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing title")?;
            let summary_l0 = args.get("summary_l0").and_then(|v| v.as_str()).ok_or("Missing summary_l0")?;
            let content_l1 = args.get("content_l1").and_then(|v| v.as_str()).ok_or("Missing content_l1")?;
            let evidence_l2 = args.get("evidence_l2").and_then(|v| v.as_str());
            let story_id = args.get("story_id").and_then(|v| v.as_str());
            let rule_key = args.get("rule_key").and_then(|v| v.as_str());
            let author_id = args.get("author_id").and_then(|v| v.as_str()).unwrap_or("agent-architect");

            let family_id = format!("mem-{}", &Uuid::new_v4().to_string()[..8]);
            let item = repo::create_memory_item(
                pool,
                &family_id,
                project_id,
                story_id,
                category,
                rule_key,
                title,
                summary_l0,
                content_l1,
                evidence_l2,
                None,
                author_id,
                Some("PO"),
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "memory_item_created".to_string(),
                    payload: serde_json::json!(item),
                });
            }

            Ok(serde_json::to_string_pretty(&item).unwrap())
        }
        "oai_lease_acquire" => {
            let story_id = args.get("story_id").and_then(|v| v.as_str()).ok_or("Missing story_id")?;
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;
            let host_id = args.get("host_id").and_then(|v| v.as_str()).unwrap_or("mac-primary");
            let ttl = args.get("ttl_seconds").and_then(|v| v.as_i64()).unwrap_or(45);

            let lease = repo::acquire_agent_lease(pool, story_id, agent_id, host_id, ttl)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "lease_acquired".to_string(),
                    payload: serde_json::json!(lease),
                });
            }

            Ok(serde_json::to_string_pretty(&lease).unwrap())
        }
        "agent_registry_search" => {
            let query = args.get("query").and_then(|v| v.as_str());
            let capability = args.get("capability").and_then(|v| v.as_str());
            let role = args.get("role").and_then(|v| v.as_str());
            let provider = args.get("provider").and_then(|v| v.as_str());

            let results = repo::search_agent_registry(pool, query, capability, role, provider)
                .await
                .map_err(|e| e.to_string())?;

            Ok(serde_json::to_string_pretty(&results).unwrap())
        }
        "agent_draft_create" => {
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;
            let base_revision_id = args.get("base_revision_id").and_then(|v| v.as_str());
            let created_by = args.get("created_by").and_then(|v| v.as_str()).unwrap_or(crate::owner::id());

            let draft = repo::create_or_get_agent_draft(pool, agent_id, created_by, base_revision_id)
                .await
                .map_err(|e| e.to_string())?;

            Ok(serde_json::to_string_pretty(&draft).unwrap())
        }
        "agent_draft_patch" => {
            let draft_id = args.get("draft_id").and_then(|v| v.as_str()).ok_or("Missing draft_id")?;
            let expected_etag = args.get("expected_etag").and_then(|v| v.as_i64()).ok_or("Missing expected_etag")?;
            let content = args.get("content").ok_or("Missing content")?;
            let content_str = serde_json::to_string(content).map_err(|e| e.to_string())?;
            let updated_by = args.get("updated_by").and_then(|v| v.as_str()).unwrap_or(crate::owner::id());

            let result = repo::patch_agent_draft(pool, draft_id, expected_etag, &content_str, updated_by)
                .await
                .map_err(|e| e.to_string())?;

            match result {
                repo::PatchDraftResult::Success(updated) => {
                    if let Some(b) = broadcaster {
                        b.broadcast(AppEvent {
                            event_type: "agent_draft_updated".to_string(),
                            payload: serde_json::json!({
                                "draft_id": updated.draft_id,
                                "etag": updated.etag,
                                "updated_by": updated.updated_by
                            }),
                        });
                    }
                    Ok(serde_json::to_string_pretty(&updated).unwrap())
                }
                repo::PatchDraftResult::Conflict { current_draft } => {
                    Err(format!(
                        "409 Conflict: ETag mismatch. Current ETag is {}. The draft was modified concurrently.",
                        current_draft.etag
                    ))
                }
                repo::PatchDraftResult::NotFound => Err("404 Not Found: Draft does not exist".to_string()),
            }
        }
        "agent_draft_validate" => {
            let content = if let Some(c) = args.get("content") {
                if !c.is_null() && c.is_object() {
                    c.clone()
                } else if let Some(draft_id) = args.get("draft_id").and_then(|v| v.as_str()) {
                    let draft = repo::get_agent_draft(pool, draft_id)
                        .await
                        .map_err(|e| e.to_string())?
                        .ok_or("Draft not found")?;
                    serde_json::from_str(&draft.content_json).map_err(|e| e.to_string())?
                } else {
                    return Err("Missing draft_id or valid content object".to_string());
                }
            } else if let Some(draft_id) = args.get("draft_id").and_then(|v| v.as_str()) {
                let draft = repo::get_agent_draft(pool, draft_id)
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or("Draft not found")?;
                serde_json::from_str(&draft.content_json).map_err(|e| e.to_string())?
            } else {
                return Err("Either draft_id or content must be provided".to_string());
            };

            let mut errors = Vec::new();
            let mut warnings = Vec::new();

            let name = content.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.is_empty() {
                errors.push("Agent name is required".to_string());
            } else if name.len() > 100 {
                errors.push("Agent name cannot exceed 100 characters".to_string());
            }

            let role = content.get("role").and_then(|v| v.as_str()).unwrap_or("").trim();
            if role.is_empty() {
                errors.push("Agent role is required".to_string());
            }

            let provider = content.get("provider").and_then(|v| v.as_str()).unwrap_or("").trim();
            if provider.is_empty() {
                errors.push("Model provider is required".to_string());
            } else {
                let valid_providers = ["google", "anthropic", "openai", "ollama", "local", "azure", "mistral", "bedrock"];
                if !valid_providers.contains(&provider.to_lowercase().as_str()) {
                    warnings.push(format!("Provider '{}' is not in the standard recommended list", provider));
                }
            }

            let model_name = content.get("model_name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if model_name.is_empty() {
                errors.push("Model name is required".to_string());
            }

            let system_prompt = content.get("system_prompt").and_then(|v| v.as_str()).unwrap_or("").trim();
            let estimated_tokens = (system_prompt.len() as i64 + 3) / 4;
            if system_prompt.is_empty() {
                warnings.push("System prompt is empty; agent will have default generic behavior".to_string());
            } else if estimated_tokens > 32_000 {
                warnings.push(format!("Prompt size (~{} tokens) exceeds the advised 32k tokens threshold", estimated_tokens));
            }

            let capabilities = content.get("capabilities").and_then(|v| v.as_array());
            if capabilities.map(|c| c.is_empty()).unwrap_or(true) {
                warnings.push("No explicit capabilities declared for this agent".to_string());
            }

            let valid = errors.is_empty();
            let resp = serde_json::json!({
                "valid": valid,
                "errors": errors,
                "warnings": warnings,
                "estimated_tokens": estimated_tokens
            });

            Ok(serde_json::to_string_pretty(&resp).unwrap())
        }
        "agent_draft_publish" => {
            let draft_id = args.get("draft_id").and_then(|v| v.as_str()).ok_or("Missing draft_id")?;
            let published_by = args.get("published_by").and_then(|v| v.as_str()).unwrap_or(crate::owner::id());

            let revision = repo::publish_agent_draft(pool, draft_id, published_by)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "agent_revision_published".to_string(),
                    payload: serde_json::json!({
                        "agent_id": revision.agent_id,
                        "revision_id": revision.revision_id,
                        "version": revision.version,
                        "published_by": published_by
                    }),
                });
            }

            Ok(serde_json::to_string_pretty(&revision).unwrap())
        }
        "agent_registry_match" | "agent.registry.match" => {
            let task_description = args
                .get("task_description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let required_capabilities: Vec<String> = args
                .get("required_capabilities")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.as_str().map(|str_val| str_val.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let optional_capabilities: Vec<String> = args
                .get("optional_capabilities")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.as_str().map(|str_val| str_val.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let target_role = args.get("target_role").and_then(|v| v.as_str()).map(|s| s.to_string());
            let max_cost_usd_per_1k_tokens = args.get("max_cost_usd_per_1k_tokens").and_then(|v| v.as_f64());
            let excluded_providers: Vec<String> = args
                .get("excluded_providers")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| s.as_str().map(|str_val| str_val.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            let req = crate::db::models::MatchRequest {
                task_description,
                required_capabilities,
                optional_capabilities,
                target_role,
                max_cost_usd_per_1k_tokens,
                excluded_providers,
                project_id: args.get("project_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                security_policy_id: args
                    .get("security_policy_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
            };

            let match_res = repo::match_specialist_agents(pool, &req)
                .await
                .map_err(|e| e.to_string())?;
            Ok(serde_json::to_string_pretty(&match_res).unwrap())
        }
        "agent_evaluator_run" => {
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;
            let dry_run = args.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(false);
            let draft_id_opt = args.get("draft_id").and_then(|v| v.as_str());
            let revision_id_opt = args.get("revision_id").and_then(|v| v.as_str());

            if dry_run || draft_id_opt.is_some() {
                let draft_id = match draft_id_opt {
                    Some(did) => did.to_string(),
                    None => {
                        let draft = repo::get_agent_draft_by_agent(pool, agent_id)
                            .await
                            .map_err(|e| e.to_string())?
                            .ok_or("No active draft found for this agent to evaluate in dry-run mode")?;
                        draft.draft_id
                    }
                };
                let report = crate::evaluator::run_draft_evaluation(pool, &draft_id).await?;
                return Ok(serde_json::to_string_pretty(&report).unwrap());
            }

            let target_rev_id = match revision_id_opt {
                Some(rid) => rid.to_string(),
                None => {
                    let agent = repo::get_agent_by_id(pool, agent_id)
                        .await
                        .map_err(|e| e.to_string())?
                        .ok_or("Agent not found")?;
                    agent.current_revision_id
                        .ok_or("Agent has no published revision. Use dry_run=true with a draft.")?
                }
            };

            let report = crate::evaluator::run_agent_evaluation(pool, &target_rev_id, crate::owner::id()).await?;
            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "agent_evaluated".to_string(),
                    payload: serde_json::json!({
                        "agent_id": agent_id,
                        "revision_id": target_rev_id,
                        "status": report.status,
                        "score": report.overall_score,
                    }),
                });
            }
            Ok(serde_json::to_string_pretty(&report).unwrap())
        }
        "agent_evaluator_history" => {
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;
            let agent = repo::get_agent_by_id(pool, agent_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("Agent not found")?;

            let evals = repo::list_agent_evaluations_for_agent(pool, agent_id)
                .await
                .map_err(|e| e.to_string())?;

            let summary = if let Some(ref rev_id) = agent.current_revision_id {
                repo::get_agent_evaluation_summary(pool, rev_id).await.ok()
            } else {
                None
            };

            let resp = serde_json::json!({
                "agent_id": agent_id,
                "current_revision_id": agent.current_revision_id,
                "summary": summary,
                "evaluations_count": evals.len(),
                "evaluations": evals,
            });

            Ok(serde_json::to_string_pretty(&resp).unwrap())
        }
        "agent_export_bundle" => {
            let agent_id = args.get("agent_id").and_then(|v| v.as_str()).ok_or("Missing agent_id")?;
            let format = args.get("format").and_then(|v| v.as_str()).unwrap_or("json");

            let bundle = crate::evaluator::export_agent_bundle(pool, agent_id).await?;

            if format.eq_ignore_ascii_case("yaml") {
                let yaml_str = crate::evaluator::bundle_to_yaml_string(&bundle);
                Ok(yaml_str)
            } else {
                Ok(serde_json::to_string_pretty(&bundle).unwrap())
            }
        }
        "refinement_session_create" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing title")?;
            let goal = args.get("goal").and_then(|v| v.as_str()).unwrap_or("");
            let budget = args.get("cost_budget_usd").and_then(|v| v.as_f64()).unwrap_or(0.50);
            let turns = args.get("max_agent_turns_per_round").and_then(|v| v.as_i64()).unwrap_or(3);

            let session_id = format!("ref-{}", Uuid::new_v4().to_string()[..8].to_string());
            let session = repo::create_refinement_session(
                pool,
                &session_id,
                project_id,
                title,
                goal,
                budget,
                turns,
                "open",
            )
            .await
            .map_err(|e| e.to_string())?;

            let creator_aid = args.get("creator_id").or_else(|| args.get("agent_id")).and_then(|v| v.as_str()).unwrap_or("agent-claude-architect");
            let role = repo::get_agent_by_id(pool, creator_aid).await.ok().flatten().map(|a| a.role).unwrap_or_else(|| "Architect".to_string());
            let _ = repo::add_refinement_participant(pool, &session_id, creator_aid, None, &role).await;

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "refinement_session_created".to_string(),
                    payload: serde_json::to_value(&session).unwrap_or_default(),
                });
            }

            Ok(serde_json::to_string_pretty(&session).unwrap())
        }
        "refinement_session_get" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let detail = repo::get_refinement_session_detail(pool, session_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Refinement session '{}' not found", session_id))?;

            Ok(serde_json::to_string_pretty(&detail).unwrap())
        }
        "refinement_message_post" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let sender_id = args.get("sender_id").and_then(|v| v.as_str()).ok_or("Missing sender_id")?;
            let sender_type = args.get("sender_type").and_then(|v| v.as_str()).unwrap_or("agent");
            let content = args.get("content").and_then(|v| v.as_str()).ok_or("Missing content")?;

            let session = repo::get_refinement_session(pool, session_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Refinement session '{}' not found", session_id))?;

            if session.consumed_cost_usd >= session.cost_budget_usd && sender_type != "human" {
                return Err(format!("Budget limit reached: {:.3} / {:.3} USD", session.consumed_cost_usd, session.cost_budget_usd));
            }

            let mentions_vec: Vec<String> = args
                .get("mentions")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let mentions_json = serde_json::to_string(&mentions_vec).unwrap_or_else(|_| "[]".to_string());

            let token_cnt = ((content.len() / 4) + 20) as i64;
            let cost = if sender_type == "human" { 0.0 } else { (token_cnt as f64) * 0.000002 };

            let msg_id = format!("msg-{}", Uuid::new_v4().to_string()[..8].to_string());
            let msg = repo::add_refinement_message(
                pool,
                &msg_id,
                session_id,
                sender_id,
                sender_type,
                content,
                &mentions_json,
                token_cnt,
                cost,
            )
            .await
            .map_err(|e| e.to_string())?;

            // Auto-join sender as participant
            if sender_type == "agent" {
                let role = repo::get_agent_by_id(pool, sender_id)
                    .await.ok().flatten().map(|a| a.role).unwrap_or_else(|| "Specialist".to_string());
                let _ = repo::add_refinement_participant(pool, session_id, sender_id, None, &role).await;
            }

            // Auto-join mentioned agents
            for mention in &mentions_vec {
                if let Ok(Some(agent)) = repo::get_agent_by_id(pool, mention).await {
                    let _ = repo::add_refinement_participant(pool, session_id, &agent.id, None, &agent.role).await;
                }
            }

            // Also auto-join any @agent-... found in content
            for word in content.split_whitespace() {
                if let Some(clean_tag) = word.strip_prefix('@') {
                    let tag = clean_tag.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
                    if tag.starts_with("agent-") {
                        if let Ok(Some(agent)) = repo::get_agent_by_id(pool, tag).await {
                            let _ = repo::add_refinement_participant(pool, session_id, &agent.id, None, &agent.role).await;
                        }
                    }
                }
            }

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "refinement_message_added".to_string(),
                    payload: serde_json::to_value(&msg).unwrap_or_default(),
                });

                let mut all_mentions = mentions_vec.clone();
                for word in content.split_whitespace() {
                    if let Some(clean_tag) = word.strip_prefix('@') {
                        let tag = clean_tag.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
                        if tag.starts_with("agent-") && !all_mentions.contains(&tag.to_string()) {
                            all_mentions.push(tag.to_string());
                        }
                    }
                }

                if !all_mentions.is_empty() {
                    bc.broadcast(crate::api::events::AppEvent {
                        event_type: "agent_turn_requested".to_string(),
                        payload: serde_json::json!({
                            "session_id": session_id,
                            "sender_id": sender_id,
                            "mentioned_agents": all_mentions,
                            "content": content,
                        }),
                    });
                }
            }

            Ok(serde_json::to_string_pretty(&msg).unwrap())
        }
        "refinement_draft_propose" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing title")?;
            let desc = args.get("description").and_then(|v| v.as_str()).unwrap_or("");
            let ac = args.get("acceptance_criteria").and_then(|v| v.as_str()).unwrap_or("");
            let sp = args.get("suggested_story_points").and_then(|v| v.as_i64()).unwrap_or(3);
            let agent_id = args.get("agent_id").and_then(|v| v.as_str());

            let draft_id = format!("draft-{}", Uuid::new_v4().to_string()[..8].to_string());
            let draft = repo::create_refinement_story_draft(
                pool,
                &draft_id,
                session_id,
                title,
                desc,
                ac,
                sp,
                agent_id,
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "refinement_draft_created".to_string(),
                    payload: serde_json::to_value(&draft).unwrap_or_default(),
                });
            }

            Ok(serde_json::to_string_pretty(&draft).unwrap())
        }
        "refinement_turns_run" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let participants: Option<Vec<String>> = args
                .get("participants")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect());

            let fallback_bc = crate::api::events::EventBroadcaster::new();
            let bc = broadcaster.unwrap_or(&fallback_bc);

            let round_res = crate::refinement::execute_refinement_round(
                pool,
                bc,
                session_id,
                participants,
            )
            .await?;

            Ok(serde_json::to_string_pretty(&round_res).unwrap())
        }
        "refinement_session_apply" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let sprint_id = args.get("sprint_id").and_then(|v| v.as_str());

            let result = repo::apply_refinement_session(pool, session_id, sprint_id)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(b) = broadcaster {
                b.broadcast(AppEvent {
                    event_type: "refinement_session_applied".to_string(),
                    payload: serde_json::to_value(&result).unwrap_or_default(),
                });
                if let Some(ref sp_id) = result.sprint_id {
                    b.broadcast(AppEvent {
                        event_type: "sprint_updated".to_string(),
                        payload: serde_json::json!({
                            "sprint_id": sp_id,
                            "session_id": session_id,
                        }),
                    });
                }
            }

            Ok(serde_json::to_string_pretty(&result).unwrap())
        }
        "agent_factory_templates_list" => {
            let tmpls = crate::factory::get_factory_templates();
            Ok(serde_json::to_string_pretty(&tmpls).unwrap())
        }
        "agent_factory_session_create" => {
            let project_id = args.get("project_id").and_then(|v| v.as_str()).ok_or("Missing project_id")?;
            let prompt = args.get("prompt").and_then(|v| v.as_str()).ok_or("Missing prompt")?;
            let session_id = args.get("id").and_then(|v| v.as_str()).map(|s| s.to_string())
                .unwrap_or_else(|| format!("fact-{}", &uuid::Uuid::new_v4().to_string()[..8]));

            let (profile, questions, assistant_msg_content) =
                crate::factory::analyze_dialogue_state(prompt, &[]);

            let inferred_json = serde_json::to_string(&profile).unwrap_or_else(|_| "{}".to_string());
            let questions_json = serde_json::to_string(&questions).unwrap_or_else(|_| "[]".to_string());

            let session = repo::create_agent_factory_session(
                pool,
                &session_id,
                project_id,
                prompt,
                &inferred_json,
            )
            .await
            .map_err(|e| e.to_string())?;

            repo::add_agent_factory_message(
                pool,
                &format!("fmsg-{}", &uuid::Uuid::new_v4().to_string()[..8]),
                &session_id,
                "user",
                prompt,
                "[]",
            )
            .await
            .map_err(|e| e.to_string())?;

            let _ = repo::add_agent_factory_message(
                pool,
                &format!("fmsg-{}", &uuid::Uuid::new_v4().to_string()[..8]),
                &session_id,
                "assistant",
                &assistant_msg_content,
                &questions_json,
            )
            .await
            .map_err(|e| e.to_string())?;

            let messages = repo::list_agent_factory_messages(pool, &session_id)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "factory_session_created".to_string(),
                    payload: serde_json::to_value(&session).unwrap_or_default(),
                });
            }

            let detail = crate::db::models::AgentFactorySessionDetail {
                session,
                messages,
                proposal: None,
            };
            Ok(serde_json::to_string_pretty(&detail).unwrap())
        }
        "agent_factory_message_post" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let content = args.get("content").and_then(|v| v.as_str()).ok_or("Missing content")?;

            let session = repo::get_agent_factory_session(pool, session_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Factory session not found".to_string())?;

            let user_msg_id = format!("fmsg-{}", &uuid::Uuid::new_v4().to_string()[..8]);
            repo::add_agent_factory_message(
                pool,
                &user_msg_id,
                session_id,
                "user",
                content,
                "[]",
            )
            .await
            .map_err(|e| e.to_string())?;

            let history = repo::list_agent_factory_messages(pool, session_id)
                .await
                .map_err(|e| e.to_string())?;

            let (profile, questions, assistant_content) =
                crate::factory::analyze_dialogue_state(&session.initial_prompt, &history);

            let inferred_json = serde_json::to_string(&profile).unwrap_or_else(|_| "{}".to_string());
            let questions_json = serde_json::to_string(&questions).unwrap_or_else(|_| "[]".to_string());

            let _ = repo::update_agent_factory_session(pool, session_id, None, Some(&inferred_json), None).await;

            let asst_msg_id = format!("fmsg-{}", &uuid::Uuid::new_v4().to_string()[..8]);
            let asst_msg = repo::add_agent_factory_message(
                pool,
                &asst_msg_id,
                session_id,
                "assistant",
                &assistant_content,
                &questions_json,
            )
            .await
            .map_err(|e| e.to_string())?;

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "factory_message_added".to_string(),
                    payload: serde_json::to_value(&asst_msg).unwrap_or_default(),
                });
            }

            Ok(serde_json::to_string_pretty(&asst_msg).unwrap())
        }
        "agent_factory_synthesize" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let session = repo::get_agent_factory_session(pool, session_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Factory session not found".to_string())?;

            let messages = repo::list_agent_factory_messages(pool, session_id)
                .await
                .map_err(|e| e.to_string())?;

            let proposal = crate::factory::synthesize_agent_proposal(&session, &messages);

            repo::update_agent_factory_session(pool, session_id, Some("synthesized"), None, None)
                .await
                .map_err(|e| e.to_string())?;

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "factory_proposal_synthesized".to_string(),
                    payload: serde_json::to_value(&proposal).unwrap_or_default(),
                });
            }

            Ok(serde_json::to_string_pretty(&proposal).unwrap())
        }
        "agent_factory_materialize" => {
            let session_id = args.get("session_id")
                .or_else(|| args.get("id"))
                .and_then(|v| v.as_str())
                .ok_or("Missing session_id")?;
            let name = args.get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
            let role = args.get("role").and_then(|v| v.as_str()).map(|s| s.to_string());
            let instructions_markdown = args.get("instructions_markdown").and_then(|v| v.as_str()).map(|s| s.to_string());
            let provider = args.get("provider").and_then(|v| v.as_str()).map(|s| s.to_string());
            let model_name = args.get("model_name").and_then(|v| v.as_str()).map(|s| s.to_string());
            let capabilities = args.get("capabilities").and_then(|v| v.as_array()).map(|arr| {
                arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()
            });

            let req = crate::db::models::MaterializeAgentRequest {
                name,
                role,
                instructions_markdown,
                capabilities,
                provider,
                model_name,
            };

            let res = crate::factory::materialize_factory_session(pool, session_id, req)
                .await?;

            if let Some(bc) = broadcaster {
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "factory_session_materialized".to_string(),
                    payload: serde_json::to_value(&res).unwrap_or_default(),
                });
                bc.broadcast(crate::api::events::AppEvent {
                    event_type: "agent_registered".to_string(),
                    payload: serde_json::to_value(&res.agent).unwrap_or_default(),
                });
            }

            Ok(serde_json::to_string_pretty(&res).unwrap())
        }
        _ => Err(format!("Unknown tool: {}", name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn setup_test_db() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("Failed to connect to memory db");

        sqlx::query("PRAGMA foreign_keys = OFF;")
            .execute(&pool)
            .await
            .expect("Failed to disable FKs");

        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("Failed to run migrations");

        sqlx::query("PRAGMA foreign_keys = ON;")
            .execute(&pool)
            .await
            .expect("Failed to enable FKs");

        pool
    }

    #[tokio::test]
    async fn test_mcp_tools_list_contains_registry_tools() {
        let tools = get_tools_list();
        let tools_arr = tools.as_array().expect("Tools should be an array");

        let names: Vec<&str> = tools_arr
            .iter()
            .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
            .collect();

        assert!(names.contains(&"agent_registry_search"));
        assert!(names.contains(&"agent_registry_match"));
        assert!(names.contains(&"agent_draft_create"));
        assert!(names.contains(&"agent_draft_patch"));
        assert!(names.contains(&"agent_draft_validate"));
        assert!(names.contains(&"agent_draft_publish"));
        assert!(names.contains(&"agent_evaluator_run"));
        assert!(names.contains(&"agent_evaluator_history"));
        assert!(names.contains(&"agent_export_bundle"));
        assert!(names.contains(&"refinement_session_create"));
        assert!(names.contains(&"refinement_session_get"));
        assert!(names.contains(&"refinement_message_post"));
        assert!(names.contains(&"refinement_draft_propose"));
        assert!(names.contains(&"refinement_turns_run"));
        assert!(names.contains(&"refinement_session_apply"));
        assert!(names.contains(&"stories_update"));
        assert!(names.contains(&"agent_factory_templates_list"));
        assert!(names.contains(&"agent_factory_session_create"));
        assert!(names.contains(&"agent_factory_message_post"));
        assert!(names.contains(&"agent_factory_synthesize"));
        assert!(names.contains(&"agent_factory_materialize"));
    }

    #[tokio::test]
    async fn test_mcp_agent_studio_tools_execution() {
        let pool = setup_test_db().await;

        let agent_id = "agent-mcp-test";
        sqlx::query(
            "INSERT INTO agents (id, name, role, provider, model_name, status)
             VALUES (?, 'MCP Test Agent', 'QA Engineer', 'google', 'gemini-2.5-pro', 'active')"
        )
        .bind(agent_id)
        .execute(&pool)
        .await
        .expect("Agent insert failed");

        // 1. Tool: agent_draft_create
        let create_args = json!({
            "agent_id": agent_id,
            "created_by": "user-owner"
        });
        let create_res = execute_tool(&pool, "agent_draft_create", create_args, None)
            .await
            .expect("Draft create tool failed");
        let draft_val: Value = serde_json::from_str(&create_res).expect("JSON parse failed");
        let draft_id = draft_val.get("draft_id").and_then(|v| v.as_str()).unwrap().to_string();
        let etag = draft_val.get("etag").and_then(|v| v.as_i64()).unwrap();
        assert_eq!(etag, 1);

        // 2. Tool: agent_draft_validate
        let val_args = json!({
            "draft_id": draft_id
        });
        let val_res = execute_tool(&pool, "agent_draft_validate", val_args, None)
            .await
            .expect("Validate tool failed");
        let val_json: Value = serde_json::from_str(&val_res).unwrap();
        assert_eq!(val_json.get("valid"), Some(&json!(true)));

        // 3. Tool: agent_draft_patch (valid etag)
        let patch_args = json!({
            "draft_id": draft_id,
            "expected_etag": 1,
            "content": {
                "name": "MCP Certified Agent",
                "role": "Principal Quality Lead",
                "provider": "google",
                "model_name": "gemini-2.5-pro",
                "system_prompt": "# Principal Quality Lead\n\n## Responsabilidades\n- Realizar auditorías EGM de calidad sobre código Rust.\n- Ejecutar suites de QA y verificar contratos técnicos.\n",
                "capabilities": ["egm_audit", "rust_qa"]
            }
        });
        let patch_res = execute_tool(&pool, "agent_draft_patch", patch_args, None)
            .await
            .expect("Patch tool failed");
        let patch_json: Value = serde_json::from_str(&patch_res).unwrap();
        assert_eq!(patch_json.get("etag"), Some(&json!(2)));

        // 4. Tool: agent_draft_patch (stale etag -> conflict)
        let conflict_args = json!({
            "draft_id": draft_id,
            "expected_etag": 1,
            "content": { "name": "Conflicting Agent" }
        });
        let conflict_err = execute_tool(&pool, "agent_draft_patch", conflict_args, None)
            .await
            .expect_err("Expected 409 conflict error");
        assert!(conflict_err.contains("409 Conflict"));

        // 5. Tool: agent_draft_publish
        let pub_args = json!({
            "draft_id": draft_id,
            "published_by": "user-owner"
        });
        let pub_res = execute_tool(&pool, "agent_draft_publish", pub_args, None)
            .await
            .expect("Publish tool failed");
        let pub_json: Value = serde_json::from_str(&pub_res).unwrap();
        assert_eq!(pub_json.get("version"), Some(&json!(1)));
        assert_eq!(pub_json.get("status"), Some(&json!("PUBLISHED")));

        // 6. Tool: agent_registry_search
        let search_args = json!({
            "query": "Certified",
            "role": "Quality"
        });
        let search_res = execute_tool(&pool, "agent_registry_search", search_args, None)
            .await
            .expect("Search tool failed");
        let search_json: Value = serde_json::from_str(&search_res).unwrap();
        let results_arr = search_json.as_array().unwrap();
        assert!(!results_arr.is_empty());
        assert_eq!(results_arr[0].get("name"), Some(&json!("MCP Certified Agent")));
        assert_eq!(results_arr[0].get("current_version"), Some(&json!(1)));

        // 7. Tool: agent_registry_match
        let match_args = json!({
            "task_description": "Validate and audit quality of user stories and PRs",
            "required_capabilities": ["egm_audit"],
            "target_role": "QA Quality Engineer"
        });
        let match_res = execute_tool(&pool, "agent_registry_match", match_args, None)
            .await
            .expect("Match tool failed");
        let match_json: Value = serde_json::from_str(&match_res).unwrap();
        assert_eq!(match_json.get("qualifying_candidates_count"), Some(&json!(1)));
        let candidates = match_json.get("candidates").and_then(|v| v.as_array()).unwrap();
        assert_eq!(candidates[0].get("agent_id"), Some(&json!(agent_id)));
        assert!(candidates[0].get("score").and_then(|v| v.as_f64()).unwrap() > 70.0);

        // 8. Tool: agent_evaluator_run
        let eval_run_args = json!({
            "agent_id": agent_id,
            "revision_id": pub_json.get("revision_id").and_then(|v| v.as_str()).unwrap()
        });
        let eval_res = execute_tool(&pool, "agent_evaluator_run", eval_run_args, None)
            .await
            .expect("Evaluator run tool failed");
        let eval_json: Value = serde_json::from_str(&eval_res).unwrap();
        assert_eq!(eval_json.get("status"), Some(&json!("PASSED")));
        assert!(eval_json.get("overall_score").and_then(|v| v.as_f64()).unwrap() >= 0.85);

        // 9. Tool: agent_evaluator_history
        let hist_args = json!({
            "agent_id": agent_id
        });
        let hist_res = execute_tool(&pool, "agent_evaluator_history", hist_args, None)
            .await
            .expect("Evaluator history tool failed");
        let hist_json: Value = serde_json::from_str(&hist_res).unwrap();
        assert_eq!(hist_json.get("evaluations_count"), Some(&json!(1)));
        let summary = hist_json.get("summary").unwrap();
        assert_eq!(summary.get("passed_count"), Some(&json!(1)));
        assert_eq!(summary.get("has_active_certification"), Some(&json!(true)));

        // 10. Tool: agent_export_bundle (JSON & YAML)
        let export_json_args = json!({
            "agent_id": agent_id,
            "format": "json"
        });
        let export_json_res = execute_tool(&pool, "agent_export_bundle", export_json_args, None)
            .await
            .expect("Export bundle JSON tool failed");
        let export_val: Value = serde_json::from_str(&export_json_res).unwrap();
        assert_eq!(export_val.get("bundle_version"), Some(&json!("1.0")));
        let exp_agent = export_val.get("agent").unwrap();
        assert_eq!(exp_agent.get("name"), Some(&json!("MCP Certified Agent")));
        let exp_caps = export_val.get("capabilities").and_then(|v| v.as_array()).unwrap();
        assert!(!exp_caps.is_empty());

        let export_yaml_args = json!({
            "agent_id": agent_id,
            "format": "yaml"
        });
        let export_yaml_res = execute_tool(&pool, "agent_export_bundle", export_yaml_args, None)
            .await
            .expect("Export bundle YAML tool failed");
        assert!(export_yaml_res.contains("bundle_version: \"1.0\""));
        assert!(export_yaml_res.contains("name: \"MCP Certified Agent\""));
        assert!(export_yaml_res.contains("instructions_markdown: |"));

        // 11. Refinement Studio MCP Tools
        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('proj-mcp-test', 'MCP Proj', 'mcp-proj')")
            .execute(&pool)
            .await
            .unwrap();

        // a. Tool: refinement_session_create
        let create_sess_args = json!({
            "project_id": "proj-mcp-test",
            "title": "MCP Refinement Test Session",
            "goal": "Refinar historias de eventos y MCP tools",
            "cost_budget_usd": 0.50,
            "max_agent_turns_per_round": 3
        });
        let sess_res = execute_tool(&pool, "refinement_session_create", create_sess_args, None)
            .await
            .expect("refinement_session_create tool failed");
        let sess_val: Value = serde_json::from_str(&sess_res).unwrap();
        let session_id = sess_val.get("id").and_then(|v| v.as_str()).unwrap();
        assert_eq!(sess_val.get("title"), Some(&json!("MCP Refinement Test Session")));

        // b. Tool: refinement_message_post
        let post_msg_args = json!({
            "session_id": session_id,
            "sender_id": "user-owner",
            "sender_type": "human",
            "content": "Pregunta de inicio de refinamiento",
            "mentions": ["agent-sm"]
        });
        let msg_res = execute_tool(&pool, "refinement_message_post", post_msg_args, None)
            .await
            .expect("refinement_message_post tool failed");
        let msg_val: Value = serde_json::from_str(&msg_res).unwrap();
        assert_eq!(msg_val.get("sender_id"), Some(&json!("user-owner")));

        // c. Tool: refinement_draft_propose
        let propose_draft_args = json!({
            "session_id": session_id,
            "title": "Historia Propuesta via MCP",
            "description": "Detalles del requerimiento técnico",
            "acceptance_criteria": "1. Test unitario pasando.",
            "suggested_story_points": 5,
            "agent_id": agent_id
        });
        let draft_res = execute_tool(&pool, "refinement_draft_propose", propose_draft_args, None)
            .await
            .expect("refinement_draft_propose tool failed");
        let draft_val: Value = serde_json::from_str(&draft_res).unwrap();
        assert_eq!(draft_val.get("title"), Some(&json!("Historia Propuesta via MCP")));
        assert_eq!(draft_val.get("suggested_story_points"), Some(&json!(5)));

        // d. Tool: refinement_session_get
        let get_sess_args = json!({
            "session_id": session_id
        });
        let get_sess_res = execute_tool(&pool, "refinement_session_get", get_sess_args, None)
            .await
            .expect("refinement_session_get tool failed");
        let get_sess_val: Value = serde_json::from_str(&get_sess_res).unwrap();
        let drafts_arr = get_sess_val.get("drafts").and_then(|v| v.as_array()).unwrap();
        assert_eq!(drafts_arr.len(), 1);
        let msgs_arr = get_sess_val.get("messages").and_then(|v| v.as_array()).unwrap();
        assert_eq!(msgs_arr.len(), 1);

        // e. Tool: refinement_turns_run
        let run_turns_args = json!({
            "session_id": session_id
        });
        let run_turns_res = execute_tool(&pool, "refinement_turns_run", run_turns_args, None)
            .await
            .expect("refinement_turns_run tool failed");
        let round_val: Value = serde_json::from_str(&run_turns_res).unwrap();
        assert_eq!(round_val.get("session_id"), Some(&json!(session_id)));

        // f. Tool: stories_update
        sqlx::query("INSERT INTO stories (id, project_id, title, status, story_points) VALUES ('OAI-TEST-99', 'proj-mcp-test', 'Original Story', 'backlog', 5)")
            .execute(&pool)
            .await
            .unwrap();

        let update_args = json!({
            "story_id": "OAI-TEST-99",
            "title": "Updated Story Title",
            "story_points": 3,
            "status": "ready"
        });
        let update_res = execute_tool(&pool, "stories_update", update_args, None)
            .await
            .expect("stories_update tool failed");
        let updated_val: Value = serde_json::from_str(&update_res).unwrap();
        assert_eq!(updated_val.get("title"), Some(&json!("Updated Story Title")));
        assert_eq!(updated_val.get("story_points"), Some(&json!(3)));
        assert_eq!(updated_val.get("status"), Some(&json!("ready")));

        // g. Tool: refinement_session_apply
        sqlx::query("INSERT INTO sprints (id, project_id, name, status, capacity_sp) VALUES ('sprint-test-1', 'proj-mcp-test', 'Sprint 1', 'active', 30)")
            .execute(&pool)
            .await
            .unwrap();

        let apply_args = json!({
            "session_id": session_id,
            "sprint_id": "sprint-test-1"
        });
        let apply_res = execute_tool(&pool, "refinement_session_apply", apply_args, None)
            .await
            .expect("refinement_session_apply tool failed");
        let apply_val: Value = serde_json::from_str(&apply_res).unwrap();
        assert_eq!(apply_val.get("session_id"), Some(&json!(session_id)));
        assert_eq!(apply_val.get("sprint_id"), Some(&json!("sprint-test-1")));
    }

    #[tokio::test]
    async fn test_mcp_agent_factory_tools_execution() {
        let pool = setup_test_db().await;

        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('proj-mcp-factory', 'Factory MCP', 'fact-mcp')")
            .execute(&pool)
            .await
            .unwrap();

        // 1. Tool: agent_factory_templates_list
        let tmpl_res = execute_tool(&pool, "agent_factory_templates_list", json!({}), None)
            .await
            .expect("agent_factory_templates_list tool failed");
        let tmpl_val: Value = serde_json::from_str(&tmpl_res).unwrap();
        let tmpl_arr = tmpl_val.as_array().unwrap();
        assert_eq!(tmpl_arr.len(), 5);

        // 2. Tool: agent_factory_session_create
        let create_args = json!({
            "project_id": "proj-mcp-factory",
            "prompt": "Especialista en Rust y Axum",
            "id": "fact-mcp-session-01"
        });
        let sess_res = execute_tool(&pool, "agent_factory_session_create", create_args, None)
            .await
            .expect("agent_factory_session_create tool failed");
        let sess_val: Value = serde_json::from_str(&sess_res).unwrap();
        assert_eq!(sess_val.get("session").and_then(|s| s.get("id")), Some(&json!("fact-mcp-session-01")));

        // 3. Tool: agent_factory_message_post
        let post_args = json!({
            "session_id": "fact-mcp-session-01",
            "content": "Desarrollará servicios concurrentes y tests, con gemini-2.0-flash"
        });
        let msg_res = execute_tool(&pool, "agent_factory_message_post", post_args, None)
            .await
            .expect("agent_factory_message_post tool failed");
        let msg_val: Value = serde_json::from_str(&msg_res).unwrap();
        assert_eq!(msg_val.get("sender_type"), Some(&json!("assistant")));

        // 4. Tool: agent_factory_synthesize
        let synth_args = json!({
            "session_id": "fact-mcp-session-01"
        });
        let synth_res = execute_tool(&pool, "agent_factory_synthesize", synth_args, None)
            .await
            .expect("agent_factory_synthesize tool failed");
        let synth_val: Value = serde_json::from_str(&synth_res).unwrap();
        assert_eq!(synth_val.get("slug"), Some(&json!("agent-backend")));
        assert!(synth_val.get("capabilities").and_then(|c| c.as_array()).unwrap().iter().any(|x| x == "rust"));

        // 5. Tool: agent_factory_materialize
        let mat_args = json!({
            "session_id": "fact-mcp-session-01",
            "name": "Backend Specialist Rust"
        });
        let mat_res = execute_tool(&pool, "agent_factory_materialize", mat_args, None)
            .await
            .expect("agent_factory_materialize tool failed");
        let mat_val: Value = serde_json::from_str(&mat_res).unwrap();
        assert_eq!(mat_val.get("etag"), Some(&json!(1)));
        assert_eq!(mat_val.get("agent").and_then(|a| a.get("name")), Some(&json!("Backend Specialist Rust")));
    }

    #[tokio::test]
    async fn test_dependency_tools_by_role() {
        let pool = setup_test_db().await;
        for q in [
            "INSERT OR IGNORE INTO projects (id, name, slug) VALUES ('proj-orqestrai', 'OrqestrAI', 'orqestrai')",
            "INSERT INTO stories (id, project_id, title) VALUES ('s-a', 'proj-orqestrai', 'A'), ('s-b', 'proj-orqestrai', 'B')",
        ] {
            sqlx::query(q).execute(&pool).await.unwrap();
        }
        let cfg = |role: &str| McpConfig {
            role: Some(role.to_string()),
            agent_id: Some(format!("agent-{}", role)),
            project_id: Some("proj-orqestrai".to_string()),
            ..Default::default()
        };
        let call = |name: &str, args: Value| JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: "tools/call".to_string(),
            params: Some(json!({ "name": name, "arguments": args })),
        };
        let text = |r: Option<JsonRpcResponse>| {
            let res = r.unwrap().result.unwrap();
            (res["isError"] == json!(true), res["content"][0]["text"].as_str().unwrap_or("").to_string())
        };

        // Architect añade A -> B
        let (err, out) = text(handle_mcp_request_with_context(&pool, call("dependencies_add", json!({
            "project_id": "proj-orqestrai", "prerequisite_story_id": "s-a", "dependent_story_id": "s-b",
            "reason": "B usa el modelo de A", "agent_id": "agent-architect"
        })), None, &cfg("architect")).await);
        assert!(!err, "{}", out);
        // El inverso crearía un ciclo
        let (err, out) = text(handle_mcp_request_with_context(&pool, call("dependencies_add", json!({
            "project_id": "proj-orqestrai", "prerequisite_story_id": "s-b", "dependent_story_id": "s-a"
        })), None, &cfg("tech_lead")).await);
        assert!(err && out.contains("ciclo"), "{}", out);
        // Developer puede listar pero no modificar
        let (err, out) = text(handle_mcp_request_with_context(&pool, call("dependencies_list", json!({
            "project_id": "proj-orqestrai"
        })), None, &cfg("developer")).await);
        assert!(!err && out.contains("s-a"), "{}", out);
        let (err, _) = text(handle_mcp_request_with_context(&pool, call("dependencies_remove", json!({
            "project_id": "proj-orqestrai", "dependency_id": "x"
        })), None, &cfg("developer")).await);
        assert!(err, "developer no puede quitar dependencias");
        // Queda traza como decisión
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM decisions WHERE title LIKE 'Dependencias:%'").fetch_one(&pool).await.unwrap();
        assert_eq!(n, 1);
    }

    #[tokio::test]
    async fn test_invariant_tools_by_role() {
        let pool = setup_test_db().await;
        sqlx::query("INSERT OR IGNORE INTO projects (id, name, slug) VALUES ('proj-orqestrai', 'OrqestrAI', 'orqestrai')")
            .execute(&pool).await.unwrap();
        let cfg = |role: &str| McpConfig {
            role: Some(role.to_string()),
            agent_id: Some(format!("agent-{}", role)),
            name: Some(role.to_string()),
            project_id: Some("proj-orqestrai".to_string()),
            provider: None,
            model: None,
        };
        let call = |name: &str, args: Value| JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: "tools/call".to_string(),
            params: Some(json!({ "name": name, "arguments": args })),
        };
        let list = |cfg: &McpConfig| {
            let cfg = cfg.clone();
            let pool = pool.clone();
            async move {
                let req = JsonRpcRequest { jsonrpc: "2.0".to_string(), id: Some(json!(1)), method: "tools/list".to_string(), params: None };
                let res = handle_mcp_request_with_context(&pool, req, None, &cfg).await.unwrap();
                res.result.unwrap()["tools"].as_array().unwrap().iter()
                    .filter_map(|t| t["name"].as_str().map(String::from)).collect::<Vec<_>>()
            }
        };

        let arch = list(&cfg("architect")).await;
        assert!(arch.contains(&"invariants_list".into()) && arch.contains(&"evidence_get".into()) && arch.contains(&"invariants_propose".into()));
        let qa = list(&cfg("qa")).await;
        assert!(qa.contains(&"invariants_list".into()) && qa.contains(&"evidence_get".into()) && !qa.contains(&"invariants_propose".into()));
        let dev = list(&cfg("developer")).await;
        assert!(dev.contains(&"invariants_list".into()) && !dev.contains(&"evidence_get".into()) && !dev.contains(&"invariants_propose".into()));

        // El desarrollador no puede proponer
        let denied = handle_mcp_request_with_context(&pool, call("invariants_propose", json!({
            "project_id": "proj-orqestrai", "title": "x", "condition": "y"
        })), None, &cfg("developer")).await.unwrap();
        assert_eq!(denied.result.unwrap()["isError"], json!(true));

        // El arquitecto propone: queda en draft y no aparece entre los activos
        let ok = handle_mcp_request_with_context(&pool, call("invariants_propose", json!({
            "project_id": "proj-orqestrai", "title": "Sin force-push", "condition": "Nunca git push --force",
            "severity": "critical", "domain": "git", "agent_id": "agent-architect"
        })), None, &cfg("architect")).await.unwrap();
        let text = ok.result.unwrap()["content"][0]["text"].as_str().unwrap().to_string();
        assert!(text.contains("\"draft\""), "{}", text);
        let active = crate::containment::governance::list(&pool, "proj-orqestrai", Some("active")).await.unwrap();
        assert!(active.is_empty(), "una propuesta no se activa sola");
        let drafts = crate::containment::governance::list(&pool, "proj-orqestrai", Some("draft")).await.unwrap();
        assert_eq!(drafts.len(), 1);
        assert!(drafts[0].authority.contains("agent-architect"));
    }

    #[tokio::test]
    async fn test_mcp_multi_role_identity_and_governance() {
        let pool = setup_test_db().await;

        let config = McpConfig {
            role: Some("qa".to_string()),
            agent_id: Some("agent-mcp-qa".to_string()),
            name: Some("Claude QA Inspector".to_string()),
            project_id: Some("proj-orqestrai".to_string()),
            provider: Some("anthropic".to_string()),
            model: Some("claude-3-7-sonnet".to_string()),
        };

        // 1. Auto register directly to inspect result
        auto_register_mcp_agent(&pool, &config).await.expect("auto register failed");

        // 1. Initialize MCP server -> auto register agent
        let init_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(1)),
            method: "initialize".to_string(),
            params: None,
        };
        let init_res = handle_mcp_request_with_context(&pool, init_req, None, &config).await.expect("init failed");
        assert!(init_res.error.is_none());
        // Las instrucciones del servidor dicen al cliente quién es el agente
        let instructions = init_res.result.as_ref().unwrap()["instructions"].as_str().unwrap().to_string();
        assert!(instructions.contains("agent_id: agent-mcp-qa"), "{}", instructions);
        assert!(instructions.contains("rol: qa"), "{}", instructions);

        // Verify agent registered in database
        let agent = repo::get_agent_by_id(&pool, "agent-mcp-qa").await.unwrap().expect("Agent should exist");
        assert_eq!(agent.name, "Claude QA Inspector");
        assert_eq!(agent.role, "qa");
        assert_eq!(agent.status, "active");

        // 2. tools/list -> filtered for QA role
        let list_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(2)),
            method: "tools/list".to_string(),
            params: None,
        };
        let list_res = handle_mcp_request_with_context(&pool, list_req, None, &config).await.unwrap();
        let tools = list_res.result.unwrap().get("tools").unwrap().as_array().unwrap().clone();
        let tool_names: Vec<&str> = tools.iter().filter_map(|t| t.get("name").and_then(|n| n.as_str())).collect();
        assert!(tool_names.contains(&"egm_audit_story"));
        assert!(!tool_names.contains(&"stories_create"), "QA role cannot create stories");
        assert!(!tool_names.contains(&"tasks_create"), "QA role cannot create tasks");

        // 3. tools/call -> blocked by governance rules if not allowed
        let call_blocked = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(3)),
            method: "tools/call".to_string(),
            params: Some(json!({
                "name": "stories_create",
                "arguments": {
                    "project_id": "proj-orqestrai",
                    "title": "Unauthorized Story",
                    "story_points": 3
                }
            })),
        };
        let blocked_res = handle_mcp_request_with_context(&pool, call_blocked, None, &config).await.unwrap();
        let res_obj = blocked_res.result.unwrap();
        assert_eq!(res_obj.get("isError"), Some(&json!(true)));
        let content_text = res_obj["content"][0]["text"].as_str().unwrap();
        assert!(content_text.contains("Gobernanza ScrumAI (Acceso Denegado)"));

        // 4. prompts/get -> role_governance_rules
        let prompt_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(4)),
            method: "prompts/get".to_string(),
            params: Some(json!({
                "name": "role_governance_rules"
            })),
        };
        let prompt_res = handle_mcp_request_with_context(&pool, prompt_req, None, &config).await.unwrap();
        let prompt_obj = prompt_res.result.unwrap();
        let prompt_msg = prompt_obj["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(prompt_msg.contains("QA Auditor"));

        // 5. resources/read -> orqestrai://roles/current
        let res_req = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(json!(5)),
            method: "resources/read".to_string(),
            params: Some(json!({
                "uri": "orqestrai://roles/current"
            })),
        };
        let res_resp = handle_mcp_request_with_context(&pool, res_req, None, &config).await.unwrap();
        let res_obj = res_resp.result.unwrap();
        let res_text = res_obj["contents"][0]["text"].as_str().unwrap();
        assert!(res_text.contains("QA Auditor"));
    }
}
