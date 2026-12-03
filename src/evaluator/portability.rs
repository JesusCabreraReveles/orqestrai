use chrono::Utc;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use crate::db::models::{
    AgentExportBundle, AgentExportCapability, AgentExportManifest,
};
use crate::db::repo::{
    get_agent_by_id, get_agent_draft_by_agent, get_agent_evaluation_summary, get_agent_revision,
    list_agent_revisions,
};

/// Strict sanitization function ensuring no API keys or credentials leak in exported bundles (OAI-S904)
pub fn sanitize_text_content(input: &str) -> String {
    let mut sanitized = input.to_string();

    // Regex-free robust string pattern replacement for known key prefixes
    let secret_prefixes = ["sk-", "aiza", "ghp_", "bearer "];
    
    for prefix in &secret_prefixes {
        let mut search_idx = 0;
        while let Some(found_idx) = sanitized[search_idx..].to_lowercase().find(prefix) {
            let actual_start = search_idx + found_idx;
            // Determine word boundary ending
            let end_idx = sanitized[actual_start..]
                .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == '`' || c == '\n')
                .map(|len| actual_start + len)
                .unwrap_or(sanitized.len());

            sanitized.replace_range(actual_start..end_idx, "[REDACTED_SECRET]");
            search_idx = actual_start + "[REDACTED_SECRET]".len();
            if search_idx >= sanitized.len() {
                break;
            }
        }
    }

    sanitized
}

/// Generates a standardized, sanitized export bundle for an agent (OAI-S904)
pub async fn export_agent_bundle(
    pool: &SqlitePool,
    agent_id: &str,
) -> Result<AgentExportBundle, String> {
    let agent = get_agent_by_id(pool, agent_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Agente no encontrado: {}", agent_id))?;

    // Resolve revision or draft
    let (manifest_val, instructions_raw, rev_id_opt) = if let Some(ref rev_id) = agent.current_revision_id {
        let rev = get_agent_revision(pool, rev_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Revisión no encontrada: {}", rev_id))?;
        let manifest: Value = serde_json::from_str(&rev.manifest_json).unwrap_or(Value::Null);
        (manifest, rev.instructions_markdown, Some(rev.revision_id))
    } else {
        // Fallback to latest revision if any
        let revisions = list_agent_revisions(pool, agent_id)
            .await
            .map_err(|e| e.to_string())?;
        if let Some(first_rev) = revisions.into_iter().next() {
            let manifest: Value = serde_json::from_str(&first_rev.manifest_json).unwrap_or(Value::Null);
            (manifest, first_rev.instructions_markdown, Some(first_rev.revision_id))
        } else if let Some(draft) = get_agent_draft_by_agent(pool, agent_id).await.map_err(|e| e.to_string())? {
            let draft_content: Value = serde_json::from_str(&draft.content_json).unwrap_or(Value::Null);
            let prompt = draft_content.get("system_prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
            (draft_content, prompt, None)
        } else {
            // Minimal baseline from agents table
            let dummy_content = serde_json::json!({
                "name": agent.name,
                "role": agent.role,
                "provider": agent.provider,
                "model_name": agent.model_name
            });
            (dummy_content, format!("# {}\nRol: {}", agent.name, agent.role), None)
        }
    };

    // Sanitize instructions
    let clean_instructions = sanitize_text_content(&instructions_raw);

    // Compute hash of clean instructions
    let mut hasher = Sha256::new();
    hasher.update(clean_instructions.as_bytes());
    let prompt_hash = format!("{:x}", hasher.finalize());

    // Extract manifest properties
    let name = manifest_val.get("name").and_then(|v| v.as_str()).unwrap_or(&agent.name).to_string();
    let role = manifest_val.get("role").and_then(|v| v.as_str()).unwrap_or(&agent.role).to_string();
    let provider = manifest_val.get("provider").and_then(|v| v.as_str()).unwrap_or(&agent.provider).to_string();
    let model_name = manifest_val.get("model_name").and_then(|v| v.as_str()).unwrap_or(&agent.model_name).to_string();
    let temperature = manifest_val.get("temperature").and_then(|v| v.as_f64()).unwrap_or(0.2);
    let timeout_seconds = manifest_val.get("timeout_seconds").and_then(|v| v.as_i64()).unwrap_or(45);
    let max_tokens_per_run = manifest_val.get("max_tokens_per_run").and_then(|v| v.as_i64()).unwrap_or(8192);

    let mut tags = Vec::new();
    if let Some(arr) = manifest_val.get("tags").and_then(|v| v.as_array()) {
        for t in arr {
            if let Some(s) = t.as_str() {
                tags.push(s.to_string());
            }
        }
    }

    let mut requested_tools = Vec::new();
    if let Some(arr) = manifest_val.get("requested_tools").and_then(|v| v.as_array()) {
        for t in arr {
            if let Some(s) = t.as_str() {
                requested_tools.push(s.to_string());
            }
        }
    }

    // Extract capabilities
    let mut capabilities = Vec::new();
    if let Some(ref rev_id) = rev_id_opt {
        let cap_rows = sqlx::query("SELECT capability_id, declared_level, is_verified, verification_score FROM agent_capabilities WHERE revision_id = ?")
            .bind(rev_id)
            .fetch_all(pool)
            .await
            .unwrap_or_default();

        use sqlx::Row;
        for row in cap_rows {
            capabilities.push(AgentExportCapability {
                capability_id: row.get("capability_id"),
                declared_level: row.get("declared_level"),
                is_verified: row.get("is_verified"),
                verification_score: row.get("verification_score"),
            });
        }
    }

    // Fallback if no rows in agent_capabilities but declared in manifest
    if capabilities.is_empty() {
        if let Some(arr) = manifest_val.get("capabilities").and_then(|v| v.as_array()) {
            for c in arr {
                if let Some(s) = c.as_str() {
                    capabilities.push(AgentExportCapability {
                        capability_id: s.to_string(),
                        declared_level: "intermediate".to_string(),
                        is_verified: false,
                        verification_score: None,
                    });
                }
            }
        }
    }

    // Summary of evaluations
    let evaluations_summary = if let Some(ref rev_id) = rev_id_opt {
        get_agent_evaluation_summary(pool, rev_id).await.ok()
    } else {
        None
    };

    Ok(AgentExportBundle {
        bundle_version: "1.0".to_string(),
        exported_at: Utc::now().to_rfc3339(),
        agent: AgentExportManifest {
            name,
            role,
            provider,
            model_name,
            temperature,
            timeout_seconds,
            max_tokens_per_run,
            tags,
            requested_tools,
            system_prompt_hash: prompt_hash,
        },
        instructions_markdown: clean_instructions,
        capabilities,
        evaluations_summary,
    })
}

/// Converts an export bundle into a readable declarative YAML document (OAI-S904)
pub fn bundle_to_yaml_string(bundle: &AgentExportBundle) -> String {
    let mut out = String::new();
    out.push_str("# ========================================================\n");
    out.push_str("# OrqestrAI Agent Portable Bundle\n");
    out.push_str(&format!("# Exported At: {}\n", bundle.exported_at));
    out.push_str("# ========================================================\n\n");
    out.push_str(&format!("bundle_version: \"{}\"\n", bundle.bundle_version));
    out.push_str(&format!("exported_at: \"{}\"\n\n", bundle.exported_at));

    out.push_str("agent:\n");
    out.push_str(&format!("  name: \"{}\"\n", bundle.agent.name.replace('"', "\\\"")));
    out.push_str(&format!("  role: \"{}\"\n", bundle.agent.role.replace('"', "\\\"")));
    out.push_str(&format!("  provider: \"{}\"\n", bundle.agent.provider));
    out.push_str(&format!("  model_name: \"{}\"\n", bundle.agent.model_name));
    out.push_str(&format!("  temperature: {}\n", bundle.agent.temperature));
    out.push_str(&format!("  timeout_seconds: {}\n", bundle.agent.timeout_seconds));
    out.push_str(&format!("  max_tokens_per_run: {}\n", bundle.agent.max_tokens_per_run));
    out.push_str(&format!("  system_prompt_hash: \"{}\"\n", bundle.agent.system_prompt_hash));

    if bundle.agent.tags.is_empty() {
        out.push_str("  tags: []\n");
    } else {
        out.push_str("  tags:\n");
        for t in &bundle.agent.tags {
            out.push_str(&format!("    - \"{}\"\n", t));
        }
    }

    if bundle.agent.requested_tools.is_empty() {
        out.push_str("  requested_tools: []\n");
    } else {
        out.push_str("  requested_tools:\n");
        for tool in &bundle.agent.requested_tools {
            out.push_str(&format!("    - \"{}\"\n", tool));
        }
    }

    out.push_str("\ncapabilities:\n");
    if bundle.capabilities.is_empty() {
        out.push_str("  []\n");
    } else {
        for cap in &bundle.capabilities {
            out.push_str(&format!("  - id: \"{}\"\n", cap.capability_id));
            out.push_str(&format!("    level: \"{}\"\n", cap.declared_level));
            out.push_str(&format!("    verified: {}\n", cap.is_verified));
            if let Some(sc) = cap.verification_score {
                out.push_str(&format!("    score: {}\n", sc));
            }
        }
    }

    out.push_str("\ninstructions_markdown: |\n");
    for line in bundle.instructions_markdown.lines() {
        out.push_str(&format!("  {}\n", line));
    }

    if let Some(ref sum) = bundle.evaluations_summary {
        out.push_str("\nevaluations_summary:\n");
        out.push_str(&format!("  total_evaluations: {}\n", sum.total_evaluations));
        out.push_str(&format!("  passed_count: {}\n", sum.passed_count));
        out.push_str(&format!("  failed_count: {}\n", sum.failed_count));
        out.push_str(&format!("  avg_score: {}\n", sum.avg_score));
        out.push_str(&format!("  has_active_certification: {}\n", sum.has_active_certification));
        if let Some(ref le) = sum.last_evaluated_at {
            out.push_str(&format!("  last_evaluated_at: \"{}\"\n", le));
        }
    }

    out
}

/// Parses an agent export bundle from either a JSON string or YAML string (OAI-S905)
pub fn parse_bundle_from_yaml_or_json(input: &str) -> Result<AgentExportBundle, String> {
    let trimmed = input.trim();
    if trimmed.starts_with('{') {
        return serde_json::from_str::<AgentExportBundle>(trimmed)
            .map_err(|e| format!("Error parseando bundle JSON: {}", e));
    }

    // YAML line-by-line parser for OrqestrAI Agent Bundles
    let mut bundle_version = "1.0".to_string();
    let mut exported_at = Utc::now().to_rfc3339();
    let mut name = String::new();
    let mut role = String::new();
    let mut provider = "google".to_string();
    let mut model_name = "gemini-2.0-flash".to_string();
    let mut temperature = 0.2;
    let mut timeout_seconds = 45;
    let mut max_tokens_per_run = 8192;
    let mut system_prompt_hash = String::new();
    let mut tags = Vec::new();
    let mut requested_tools = Vec::new();
    let mut capabilities = Vec::new();
    let mut instructions = Vec::new();

    enum Section {
        None,
        Agent,
        Tags,
        RequestedTools,
        Capabilities,
        Instructions,
    }

    let mut current_section = Section::None;
    let mut current_cap_id = String::new();
    let mut current_cap_level = "intermediate".to_string();
    let mut current_cap_verified = false;
    let mut current_cap_score: Option<f64> = None;

    for line in input.lines() {
        let trimmed_line = line.trim();

        // In instructions block scalar, treat all content as markdown lines unless leaving section
        if matches!(current_section, Section::Instructions) {
            if !line.starts_with("  ") && !line.starts_with('\t') && trimmed_line.ends_with(':') && !trimmed_line.starts_with('#') {
                // Section switch
            } else {
                if line.starts_with("  ") {
                    instructions.push(&line[2..]);
                } else {
                    instructions.push(line);
                }
                continue;
            }
        }

        if trimmed_line.starts_with('#') || trimmed_line.is_empty() {
            continue;
        }

        // Section header detections (unindented or major keys)
        if !line.starts_with("  ") && !line.starts_with('\t') {
            if trimmed_line.starts_with("bundle_version:") {
                bundle_version = trimmed_line
                    .trim_start_matches("bundle_version:")
                    .trim()
                    .trim_matches('"')
                    .to_string();
                current_section = Section::None;
                continue;
            } else if trimmed_line.starts_with("exported_at:") {
                exported_at = trimmed_line
                    .trim_start_matches("exported_at:")
                    .trim()
                    .trim_matches('"')
                    .to_string();
                current_section = Section::None;
                continue;
            } else if trimmed_line.starts_with("agent:") {
                current_section = Section::Agent;
                continue;
            } else if trimmed_line.starts_with("capabilities:") {
                current_section = Section::Capabilities;
                continue;
            } else if trimmed_line.starts_with("instructions_markdown:") {
                current_section = Section::Instructions;
                continue;
            } else if trimmed_line.starts_with("evaluations_summary:") {
                current_section = Section::None;
                continue;
            }
        }

        match current_section {
            Section::Instructions => {
                if line.starts_with("  ") {
                    instructions.push(&line[2..]);
                } else {
                    instructions.push(line);
                }
            }
            Section::Agent => {
                if trimmed_line.starts_with("tags:") {
                    current_section = Section::Tags;
                } else if trimmed_line.starts_with("requested_tools:") {
                    current_section = Section::RequestedTools;
                } else if let Some((k, v)) = trimmed_line.split_once(':') {
                    let key = k.trim();
                    let val = v.trim().trim_matches('"');
                    match key {
                        "name" => name = val.to_string(),
                        "role" => role = val.to_string(),
                        "provider" => provider = val.to_string(),
                        "model_name" => model_name = val.to_string(),
                        "temperature" => temperature = val.parse().unwrap_or(0.2),
                        "timeout_seconds" => timeout_seconds = val.parse().unwrap_or(45),
                        "max_tokens_per_run" => max_tokens_per_run = val.parse().unwrap_or(8192),
                        "system_prompt_hash" => system_prompt_hash = val.to_string(),
                        _ => {}
                    }
                }
            }
            Section::Tags => {
                if trimmed_line.starts_with('-') {
                    let tag = trimmed_line.trim_start_matches('-').trim().trim_matches('"');
                    if !tag.is_empty() {
                        tags.push(tag.to_string());
                    }
                } else if trimmed_line.starts_with("requested_tools:") {
                    current_section = Section::RequestedTools;
                }
            }
            Section::RequestedTools => {
                if trimmed_line.starts_with('-') {
                    let tool = trimmed_line.trim_start_matches('-').trim().trim_matches('"');
                    if !tool.is_empty() {
                        requested_tools.push(tool.to_string());
                    }
                }
            }
            Section::Capabilities => {
                if trimmed_line.starts_with("- id:") {
                    if !current_cap_id.is_empty() {
                        capabilities.push(AgentExportCapability {
                            capability_id: current_cap_id.clone(),
                            declared_level: current_cap_level.clone(),
                            is_verified: current_cap_verified,
                            verification_score: current_cap_score,
                        });
                    }
                    current_cap_id = trimmed_line
                        .trim_start_matches("- id:")
                        .trim()
                        .trim_matches('"')
                        .to_string();
                    current_cap_level = "intermediate".to_string();
                    current_cap_verified = false;
                    current_cap_score = None;
                } else if let Some((k, v)) = trimmed_line.split_once(':') {
                    let key = k.trim();
                    let val = v.trim().trim_matches('"');
                    match key {
                        "level" => current_cap_level = val.to_string(),
                        "verified" => current_cap_verified = val.parse().unwrap_or(false),
                        "score" => current_cap_score = val.parse().ok(),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    // Flush last capability if any
    if !current_cap_id.is_empty() {
        capabilities.push(AgentExportCapability {
            capability_id: current_cap_id,
            declared_level: current_cap_level,
            is_verified: current_cap_verified,
            verification_score: current_cap_score,
        });
    }

    if name.is_empty() {
        return Err("No se encontró el campo 'name' del agente en el bundle".to_string());
    }

    Ok(AgentExportBundle {
        bundle_version,
        exported_at,
        agent: AgentExportManifest {
            name,
            role,
            provider,
            model_name,
            temperature,
            timeout_seconds,
            max_tokens_per_run,
            tags,
            requested_tools,
            system_prompt_hash,
        },
        instructions_markdown: instructions.join("\n"),
        capabilities,
        evaluations_summary: None,
    })
}

/// Imports a declarative bundle into Agent Studio with quarantine validation (OAI-S905)
pub async fn import_agent_bundle(
    pool: &SqlitePool,
    req: &crate::db::models::AgentImportRequest,
    imported_by: &str,
) -> Result<crate::db::models::ImportAgentResponse, String> {
    let mut warnings = Vec::new();

    // 1. Resolve bundle (supports both JSON and YAML strings)
    let bundle = if let Some(ref b) = req.bundle {
        b.clone()
    } else if let Some(ref raw_str) = req.bundle_json {
        parse_bundle_from_yaml_or_json(raw_str)?
    } else {
        return Err("No se suministró ni 'bundle' ni 'bundle_json'".to_string());
    };

    // 2. Validate manifest fields
    let raw_name = req.target_name.as_deref().unwrap_or(&bundle.agent.name);
    let raw_role = req.target_role.as_deref().unwrap_or(&bundle.agent.role);

    if raw_name.trim().is_empty() {
        return Err("El nombre del agente importado no puede estar vacío".to_string());
    }
    if raw_role.trim().is_empty() {
        return Err("El rol del agente importado no puede estar vacío".to_string());
    }

    // Sanitize instructions
    let clean_instructions = sanitize_text_content(&bundle.instructions_markdown);
    if clean_instructions != bundle.instructions_markdown {
        warnings.push("Se redactaron credenciales o patrones sospechosos encontrados en las instrucciones".to_string());
    }

    // 3. Security quarantine: all declared capabilities start unverified
    let declared_capabilities: Vec<String> = bundle
        .capabilities
        .iter()
        .map(|c| c.capability_id.clone())
        .collect();
    if bundle.capabilities.iter().any(|c| c.is_verified) {
        warnings.push("Principio de Cuarentena: Las capacidades importadas deben re-evaluarse en el sandbox antes de certificarse".to_string());
    }

    // 4. Generate clean unique agent ID
    let slug = raw_name
        .to_lowercase()
        .replace(|c: char| !c.is_alphanumeric(), "-");
    let clean_slug = slug.trim_matches('-');
    let agent_id = format!("agent-{}-{}", clean_slug, &uuid::Uuid::new_v4().to_string()[..6]);

    // 5. Insert agent into agents table with optional target_project_id
    let project_id_opt = req.target_project_id.as_deref();
    sqlx::query(
        "INSERT INTO agents (id, name, role, provider, model_name, status, project_id, created_at)
         VALUES (?, ?, ?, ?, ?, 'active', ?, CURRENT_TIMESTAMP)"
    )
    .bind(&agent_id)
    .bind(raw_name)
    .bind(raw_role)
    .bind(&bundle.agent.provider)
    .bind(&bundle.agent.model_name)
    .bind(project_id_opt)
    .execute(pool)
    .await
    .map_err(|e| format!("Error creando registro de agente: {}", e))?;

    // 6. Create initial editable draft
    let draft_content = serde_json::json!({
        "name": raw_name,
        "role": raw_role,
        "provider": bundle.agent.provider,
        "model_name": bundle.agent.model_name,
        "temperature": bundle.agent.temperature,
        "timeout_seconds": bundle.agent.timeout_seconds,
        "max_tokens_per_run": bundle.agent.max_tokens_per_run,
        "tags": bundle.agent.tags,
        "requested_tools": bundle.agent.requested_tools,
        "system_prompt": clean_instructions,
        "capabilities": declared_capabilities
    });

    let draft_str = serde_json::to_string(&draft_content).unwrap_or_else(|_| "{}".to_string());
    let draft_id = format!("draft-{}", &uuid::Uuid::new_v4().to_string()[..8]);

    sqlx::query(
        "INSERT INTO agent_drafts (draft_id, agent_id, base_revision_id, content_json, etag, updated_by, updated_at)
         VALUES (?, ?, NULL, ?, 1, ?, CURRENT_TIMESTAMP)"
    )
    .bind(&draft_id)
    .bind(&agent_id)
    .bind(&draft_str)
    .bind(imported_by)
    .execute(pool)
    .await
    .map_err(|e| format!("Error creando borrador de importación: {}", e))?;

    // Record audit event
    crate::db::repo::record_agent_audit_event(
        pool,
        imported_by,
        &agent_id,
        None,
        "IMPORT_AGENT_BUNDLE",
        &serde_json::json!({
            "bundle_version": bundle.bundle_version,
            "capabilities_count": declared_capabilities.len(),
            "draft_id": draft_id,
        })
        .to_string(),
    )
    .await
    .map_err(|e| format!("Error registrando evento de auditoría: {}", e))?;

    let agent = crate::db::repo::get_agent_by_id(pool, &agent_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Error recuperando agente recién importado".to_string())?;

    Ok(crate::db::models::ImportAgentResponse {
        agent,
        draft_id,
        revision_id: None,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_text_content_removes_secrets() {
        let dirty = "Here is my key: sk-proj-1234567890abcdef and my google AIzaSySecretKey99. Do not leak it.";
        let clean = sanitize_text_content(dirty);

        assert!(!clean.contains("sk-proj"));
        assert!(!clean.contains("AIzaSy"));
        assert!(clean.contains("[REDACTED_SECRET]"));
        assert!(clean.contains("Do not leak it."));
    }

    #[test]
    fn test_bundle_to_yaml_formatting() {
        let bundle = AgentExportBundle {
            bundle_version: "1.0".to_string(),
            exported_at: "2026-11-13T12:00:00Z".to_string(),
            agent: AgentExportManifest {
                name: "Rust Architect".to_string(),
                role: "Senior System Architect".to_string(),
                provider: "google".to_string(),
                model_name: "gemini-2.5-pro".to_string(),
                temperature: 0.2,
                timeout_seconds: 45,
                max_tokens_per_run: 8192,
                tags: vec!["backend".to_string(), "rust".to_string()],
                requested_tools: vec!["fs_read".to_string()],
                system_prompt_hash: "abcd1234".to_string(),
            },
            instructions_markdown: "# Rust Architect\nDesign resilient microservices.\n".to_string(),
            capabilities: vec![AgentExportCapability {
                capability_id: "rust".to_string(),
                declared_level: "expert".to_string(),
                is_verified: true,
                verification_score: Some(0.95),
            }],
            evaluations_summary: None,
        };

        let yaml = bundle_to_yaml_string(&bundle);
        assert!(yaml.contains("bundle_version: \"1.0\""));
        assert!(yaml.contains("name: \"Rust Architect\""));
        assert!(yaml.contains("verified: true"));
        assert!(yaml.contains("instructions_markdown: |"));
        assert!(yaml.contains("  # Rust Architect"));

        // Roundtrip parse from YAML
        let parsed = parse_bundle_from_yaml_or_json(&yaml).expect("YAML roundtrip parse should succeed");
        assert_eq!(parsed.agent.name, "Rust Architect");
        assert_eq!(parsed.agent.role, "Senior System Architect");
        assert_eq!(parsed.agent.provider, "google");
        assert_eq!(parsed.agent.model_name, "gemini-2.5-pro");
        assert_eq!(parsed.agent.tags, vec!["backend", "rust"]);
        assert_eq!(parsed.agent.requested_tools, vec!["fs_read"]);
        assert_eq!(parsed.capabilities.len(), 1);
        assert_eq!(parsed.capabilities[0].capability_id, "rust");
        assert_eq!(parsed.capabilities[0].declared_level, "expert");
        assert!(parsed.instructions_markdown.contains("# Rust Architect"));
    }

    #[tokio::test]
    async fn test_import_agent_bundle_from_yaml_in_db() {
        use sqlx::sqlite::SqlitePoolOptions;

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("PRAGMA foreign_keys = ON;").execute(&pool).await.unwrap();

        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('proj-orqestrai', 'OrqestrAI', 'orqestrai');")
            .execute(&pool)
            .await
            .unwrap();

        let yaml_bundle = r#"
bundle_version: "1.0"
exported_at: "2026-11-13T12:00:00Z"

agent:
  name: "Imported YAML Specialist"
  role: "Site Reliability Engineer"
  provider: "google"
  model_name: "gemini-2.0-flash"
  temperature: 0.2
  timeout_seconds: 45
  max_tokens_per_run: 8192
  system_prompt_hash: "hash123"
  tags:
    - "sre"
  requested_tools: []

capabilities:
  - id: "devops"
    level: "expert"
    verified: true

instructions_markdown: |
  # SRE Specialist
  - Monitor clusters and maintain SLA.
"#;

        let req = crate::db::models::AgentImportRequest {
            bundle_json: Some(yaml_bundle.to_string()),
            bundle: None,
            target_name: None,
            target_role: None,
            target_project_id: Some("proj-orqestrai".to_string()),
        };

        let res = import_agent_bundle(&pool, &req, "user-owner").await.expect("Import YAML bundle should succeed");
        assert_eq!(res.agent.name, "Imported YAML Specialist");
        assert_eq!(res.agent.role, "Site Reliability Engineer");
        assert!(!res.draft_id.is_empty());
        assert!(!res.warnings.is_empty(), "Quarantine warning should be emitted for verified capabilities");

        let draft = crate::db::repo::get_agent_draft(&pool, &res.draft_id).await.unwrap().unwrap();
        assert!(draft.content_json.contains("devops"));
    }
}
