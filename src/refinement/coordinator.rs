use crate::api::events::{AppEvent, EventBroadcaster};
use crate::db::models::{RefinementMessage, RefinementParticipant, RefinementSession, RefinementStoryDraft};
use crate::db::repo;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::Path;
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefinementRoundResult {
    pub session_id: String,
    pub turns_executed: usize,
    pub total_tokens_used: i64,
    pub total_cost_usd: f64,
    pub messages_generated: Vec<RefinementMessage>,
    pub drafts_proposed: Vec<RefinementStoryDraft>,
    pub discrepancies_detected: Vec<String>,
    pub budget_exhausted: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedStoryDraft {
    pub title: String,
    pub description: String,
    pub acceptance_criteria: String,
    pub suggested_story_points: i64,
}

/// Parsea menciones con formato @identificador del texto.
pub fn parse_mentions(text: &str) -> Vec<String> {
    let mut mentions = Vec::new();
    for word in text.split_whitespace() {
        let clean = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '@' && c != '-' && c != '_');
        if let Some(stripped) = clean.strip_prefix('@') {
            let identifier = stripped.to_lowercase();
            if !identifier.is_empty() && !mentions.contains(&identifier) {
                mentions.push(identifier);
            }
        }
    }
    mentions
}

/// Filtra participantes que coincidan por agent_id o por role_alias normalizado
pub fn resolve_mentioned_participants(
    mentions: &[String],
    participants: &[RefinementParticipant],
) -> Vec<RefinementParticipant> {
    let mut matched = Vec::new();
    for p in participants {
        let agent_id_norm = p.agent_id.to_lowercase();
        let role_norm = p.role_alias.to_lowercase().replace(' ', "-");
        for m in mentions {
            if &agent_id_norm == m || agent_id_norm.contains(m) || &role_norm == m || role_norm.contains(m) {
                if !matched.iter().any(|existing: &RefinementParticipant| existing.agent_id == p.agent_id) {
                    matched.push(p.clone());
                }
            }
        }
    }
    matched
}

/// Detecta si el contenido de una intervención presenta una postura discrepante o alerta técnica.
/// Preserva la discrepancia explícita sin forzar consenso ficticio.
pub fn detect_technical_discrepancy(content: &str) -> Option<String> {
    let lower = content.to_lowercase();
    let markers = [
        "[discrepancia]",
        "[riesgo]",
        "[advertencia]",
        "[bloqueante]",
        "discrepo",
        "en desacuerdo",
        "no es viable",
        "inviable",
        "inconsistente con adr",
        "cuello de botella",
        "riesgo crítico",
    ];

    for marker in &markers {
        if lower.contains(marker) {
            return Some(format!("Discrepancia/Riesgo detectado bajo marcador: '{}'", marker));
        }
    }
    None
}

/// Extrae múltiples propuestas estructuradas de historias de usuario a partir del texto del agente
pub fn parse_story_draft_proposals(content: &str) -> Vec<ExtractedStoryDraft> {
    let mut drafts = Vec::new();

    // Si contiene delimitadores explícitos de propuestas
    let sections: Vec<&str> = if content.contains("### Propuesta de Historia") {
        content.split("### Propuesta de Historia").collect()
    } else if content.contains("### Historia:") {
        content.split("### Historia:").collect()
    } else if content.contains("### Historia ") {
        content.split("### Historia ").collect()
    } else {
        vec![content]
    };

    for section in sections {
        if let Some(draft) = parse_single_story_draft(section) {
            drafts.push(draft);
        }
    }

    drafts
}

/// Extrae una propuesta de historia individual
fn parse_single_story_draft(content: &str) -> Option<ExtractedStoryDraft> {
    if !content.contains("**Título:**") && !content.contains("Título:") {
        return None;
    }

    let mut title = String::new();
    let mut description = String::new();
    let mut acceptance_criteria = String::new();
    let mut story_points = 3;

    let mut current_section = "";

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("**Título:**") || trimmed.starts_with("Título:") {
            title = trimmed.trim_start_matches("**Título:**").trim_start_matches("Título:").trim().to_string();
            current_section = "title";
        } else if trimmed.starts_with("**Descripción:**") || trimmed.starts_with("Descripción:") {
            description = trimmed.trim_start_matches("**Descripción:**").trim_start_matches("Descripción:").trim().to_string();
            current_section = "desc";
        } else if trimmed.starts_with("**Criterios de Aceptación:**") || trimmed.starts_with("Criterios de Aceptación:") {
            acceptance_criteria = trimmed.trim_start_matches("**Criterios de Aceptación:**").trim_start_matches("Criterios de Aceptación:").trim().to_string();
            current_section = "ac";
        } else if trimmed.starts_with("**Estimación:**") || trimmed.starts_with("Estimación:") {
            let sp_str = trimmed.trim_start_matches("**Estimación:**").trim_start_matches("Estimación:").trim();
            for word in sp_str.split_whitespace() {
                if let Ok(sp) = word.parse::<i64>() {
                    story_points = sp;
                    break;
                }
            }
        } else if !trimmed.is_empty() {
            match current_section {
                "desc" => {
                    if !description.is_empty() {
                        description.push(' ');
                    }
                    description.push_str(trimmed);
                }
                "ac" => {
                    if !acceptance_criteria.is_empty() {
                        acceptance_criteria.push('\n');
                    }
                    acceptance_criteria.push_str(trimmed);
                }
                _ => {}
            }
        }
    }

    if !title.is_empty() {
        Some(ExtractedStoryDraft {
            title,
            description,
            acceptance_criteria,
            suggested_story_points: story_points,
        })
    } else {
        None
    }
}

/// Extrae el código identificador de una historia (ej. "PROJ-S3-05a" de "PROJ-S3-05a: Función única...")
fn extract_story_code_prefix(title: &str) -> Option<String> {
    let trimmed = title.trim();
    if let Some((prefix, _)) = trimmed.split_once(':') {
        let p = prefix.trim().to_lowercase();
        if !p.is_empty() && p.len() <= 36 && (p.contains('-') || p.chars().any(|c| c.is_ascii_digit())) {
            return Some(p);
        }
    }
    None
}

/// Extrae propuestas estructuradas de historias de usuario a partir del texto del agente (retrocompatibilidad)
pub fn parse_story_draft_proposal(content: &str) -> Option<ExtractedStoryDraft> {
    parse_story_draft_proposals(content).into_iter().next()
}

/// Orquesta una ronda colaborativa de turnos para una sesión de refinamiento activa.
pub async fn execute_refinement_round(
    pool: &SqlitePool,
    broadcaster: &EventBroadcaster,
    session_id: &str,
    manual_participants: Option<Vec<String>>,
) -> Result<RefinementRoundResult, String> {
    let session = repo::get_refinement_session(pool, session_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Sesión de refinamiento '{}' no encontrada", session_id))?;

    if session.status != "active" {
        return Err(format!("La sesión está en estado '{}', debe estar 'active'", session.status));
    }

    // Dead-man switch: verificar presupuesto previo a la ronda
    if session.consumed_cost_usd >= session.cost_budget_usd {
        let _ = repo::update_refinement_session_status(pool, session_id, "paused").await;
        broadcaster.broadcast(AppEvent {
            event_type: "refinement_budget_alert".to_string(),
            payload: serde_json::json!({
                "session_id": session_id,
                "consumed_cost_usd": session.consumed_cost_usd,
                "cost_budget_usd": session.cost_budget_usd,
                "status": "paused",
                "message": "Presupuesto FinOps agotado. Sesión pausada automáticamente esperando autorización del PO."
            }),
        });

        return Ok(RefinementRoundResult {
            session_id: session_id.to_string(),
            turns_executed: 0,
            total_tokens_used: 0,
            total_cost_usd: 0.0,
            messages_generated: Vec::new(),
            drafts_proposed: Vec::new(),
            discrepancies_detected: Vec::new(),
            budget_exhausted: true,
            message: "Límite de presupuesto FinOps alcanzado. Se requiere aprobación o ampliación del PO.".to_string(),
        });
    }

    let all_participants = repo::list_refinement_participants(pool, session_id)
        .await
        .map_err(|e| e.to_string())?;

    if all_participants.is_empty() {
        return Ok(RefinementRoundResult {
            session_id: session_id.to_string(),
            turns_executed: 0,
            total_tokens_used: 0,
            total_cost_usd: 0.0,
            messages_generated: Vec::new(),
            drafts_proposed: Vec::new(),
            discrepancies_detected: Vec::new(),
            budget_exhausted: false,
            message: "No hay participantes registrados en la sesión.".to_string(),
        });
    }

    let recent_messages = repo::list_refinement_messages(pool, session_id)
        .await
        .map_err(|e| e.to_string())?;

    let mut interactive_participants: Vec<RefinementParticipant> = Vec::new();

    if let Some(explicit_ids) = manual_participants {
        interactive_participants = all_participants
            .iter()
            .filter(|p| explicit_ids.contains(&p.agent_id))
            .cloned()
            .collect();
    } else if let Some(last_msg) = recent_messages.last() {
        let mentions = parse_mentions(&last_msg.content);
        if !mentions.is_empty() {
            let mentioned = resolve_mentioned_participants(&mentions, &all_participants);
            if !mentioned.is_empty() {
                // Primero responden los participantes arrobados explícitamente
                interactive_participants = mentioned;
                // Si solo se arrobó a 1 especialista (ej. @tech-lead), agregar también al Architect o Scrum Master
                // como segundo turno de la ronda para que la mesa continúe la discusión y no se quede en silencio.
                if interactive_participants.len() == 1 {
                    if let Some(followup) = all_participants.iter().find(|p| {
                        let r = p.role_alias.to_lowercase();
                        !interactive_participants.iter().any(|ip| ip.agent_id == p.agent_id)
                            && (r.contains("architect") || r.contains("scrum") || r.contains("master"))
                    }) {
                        interactive_participants.push(followup.clone());
                    }
                }
            }
        }
    }

    if interactive_participants.is_empty() {
        // Sin menciones explícitas: priorizar al Scrum Master + siguiente especialista (máx 2 por ronda interactiva)
        if let Some(sm) = all_participants.iter().find(|p| {
            let r = p.role_alias.to_lowercase();
            r.contains("scrum master") || r.contains("master")
        }) {
            interactive_participants.push(sm.clone());
        }
        for p in &all_participants {
            if interactive_participants.len() >= 2 {
                break;
            }
            if !interactive_participants.iter().any(|ip| ip.agent_id == p.agent_id) {
                interactive_participants.push(p.clone());
            }
        }
        if interactive_participants.is_empty() {
            interactive_participants = all_participants.iter().take(2).cloned().collect();
        }
    }

    let mut generated_messages = Vec::new();
    let mut generated_drafts = Vec::new();
    let mut detected_discrepancies = Vec::new();
    let mut round_tokens = 0i64;
    let mut round_cost = 0.0f64;
    let mut budget_hit = false;

    for participant in &interactive_participants {
        // Verificar si se alcanzó el presupuesto durante la ronda
        let current_session = repo::get_refinement_session(pool, session_id)
            .await
            .map_err(|e| e.to_string())?
            .unwrap_or(session.clone());

        if current_session.consumed_cost_usd >= current_session.cost_budget_usd {
            budget_hit = true;
            let _ = repo::update_refinement_session_status(pool, session_id, "paused").await;
            broadcaster.broadcast(AppEvent {
                event_type: "refinement_budget_alert".to_string(),
                payload: serde_json::json!({
                    "session_id": session_id,
                    "consumed_cost_usd": current_session.consumed_cost_usd,
                    "cost_budget_usd": current_session.cost_budget_usd,
                    "status": "paused"
                }),
            });
            break;
        }

        // Generar respuesta según el rol del especialista con IA real autónoma (o fallback)
        let response_content = generate_agent_perspective(
            pool,
            &session,
            participant,
            &recent_messages,
            &generated_messages,
        )
        .await;

        // Discrepancia explícita sin consenso forzado
        if let Some(disc) = detect_technical_discrepancy(&response_content) {
            detected_discrepancies.push(format!("{}: {}", participant.role_alias, disc));
        }

        // Cálculo de métricas
        let token_count = ((response_content.len() / 4) + 60) as i64;
        let cost_usd = (token_count as f64) * 0.000003; // ~$0.003 por 1k tokens

        let msg_id = format!("msg-{}", Uuid::new_v4().to_string()[..8].to_string());
        let saved_msg = repo::add_refinement_message(
            pool,
            &msg_id,
            session_id,
            &participant.agent_id,
            "agent",
            &response_content,
            "[]",
            token_count,
            cost_usd,
        )
        .await
        .map_err(|e| e.to_string())?;

        round_tokens += token_count;
        round_cost += cost_usd;

        broadcaster.broadcast(AppEvent {
            event_type: "refinement_message_added".to_string(),
            payload: serde_json::to_value(&saved_msg).unwrap_or_default(),
        });

        // Extraer propuestas de historia si aplica (soporte multi-historia autónomo con upsert por código de historia)
        let draft_props = parse_story_draft_proposals(&response_content);
        if !draft_props.is_empty() {
            let mut existing_drafts = repo::list_refinement_story_drafts(pool, session_id)
                .await
                .unwrap_or_default();

            for draft_prop in draft_props {
                let new_code = extract_story_code_prefix(&draft_prop.title);

                // Si una historia se subdividió (ej. PROJ-S3-05b -> PROJ-S3-05b1), eliminar el borrador padre obsoleto
                if let Some(ref code) = new_code {
                    if code.ends_with(|c: char| c.is_ascii_digit()) && code.len() > 2 {
                        let parent_candidate = &code[..code.len() - 1];
                        if parent_candidate.ends_with(|c: char| c.is_ascii_alphabetic()) {
                            for old in existing_drafts.iter().filter(|d| d.status == "draft") {
                                if extract_story_code_prefix(&old.title).as_deref() == Some(parent_candidate) {
                                    let _ = sqlx::query("DELETE FROM refinement_story_drafts WHERE id = ?")
                                        .bind(&old.id)
                                        .execute(pool)
                                        .await;
                                }
                            }
                        }
                    }
                }

                let existing_match = existing_drafts.iter().find(|d| {
                    if d.status != "draft" {
                        return false;
                    }
                    if let (Some(c1), Some(c2)) = (extract_story_code_prefix(&d.title), new_code.as_ref()) {
                        if &c1 == c2 {
                            return true;
                        }
                    }
                    d.title.trim().eq_ignore_ascii_case(draft_prop.title.trim())
                });

                if let Some(existing) = existing_match.cloned() {
                    if let Ok(Some(updated)) = repo::update_refinement_story_draft(
                        pool,
                        &existing.id,
                        Some(&draft_prop.title),
                        Some(&draft_prop.description),
                        Some(&draft_prop.acceptance_criteria),
                        Some(draft_prop.suggested_story_points),
                        None,
                    )
                    .await
                    {
                        broadcaster.broadcast(AppEvent {
                            event_type: "refinement_draft_updated".to_string(),
                            payload: serde_json::to_value(&updated).unwrap_or_default(),
                        });
                        if let Some(slot) = existing_drafts.iter_mut().find(|d| d.id == updated.id) {
                            *slot = updated.clone();
                        }
                        generated_drafts.push(updated);
                    }
                } else {
                    let draft_id = format!("draft-{}", Uuid::new_v4().to_string()[..8].to_string());
                    if let Ok(draft) = repo::create_refinement_story_draft(
                        pool,
                        &draft_id,
                        session_id,
                        &draft_prop.title,
                        &draft_prop.description,
                        &draft_prop.acceptance_criteria,
                        draft_prop.suggested_story_points,
                        Some(&participant.agent_id),
                    )
                    .await
                    {
                        broadcaster.broadcast(AppEvent {
                            event_type: "refinement_draft_created".to_string(),
                            payload: serde_json::to_value(&draft).unwrap_or_default(),
                        });
                        existing_drafts.push(draft.clone());
                        generated_drafts.push(draft);
                    }
                }
            }
        }

        generated_messages.push(saved_msg);
    }

    let summary_msg = if budget_hit {
        "Ronda completada parcialmente: límite de presupuesto FinOps alcanzado. Sesión pausada.".to_string()
    } else {
        format!("Ronda ejecutada exitosamente con {} turno(s) de agentes.", generated_messages.len())
    };

    Ok(RefinementRoundResult {
        session_id: session_id.to_string(),
        turns_executed: generated_messages.len(),
        total_tokens_used: round_tokens,
        total_cost_usd: round_cost,
        messages_generated: generated_messages,
        drafts_proposed: generated_drafts,
        discrepancies_detected: detected_discrepancies,
        budget_exhausted: budget_hit,
        message: summary_msg,
    })
}

/// Genera la perspectiva especializada del agente de acuerdo a su rol en el refinamiento,
/// invocando la IA real (Claude o AGY CLI) con el contexto completo de la sesión.
async fn generate_agent_perspective(
    pool: &SqlitePool,
    session: &RefinementSession,
    participant: &RefinementParticipant,
    history: &[RefinementMessage],
    current_round_messages: &[RefinementMessage],
) -> String {
    let role_lower = participant.role_alias.to_lowercase();
    let is_scrum_master = role_lower.contains("scrum master") || role_lower.contains("master");

    let mut history_str = String::new();
    for msg in history.iter().chain(current_round_messages.iter()) {
        let sender = if msg.sender_type == "human" {
            "Product Owner (PO - Jesús)"
        } else {
            &msg.sender_id
        };
        history_str.push_str(&format!("### Mensaje de {}:\n{}\n\n", sender, msg.content));
    }

    let agent_opt = repo::get_agent_by_id(pool, &participant.agent_id).await.ok().flatten();
    let is_claude = agent_opt.as_ref().map(|a| {
        a.provider == "anthropic" || a.provider == "claude" || a.model_name.contains("claude")
    }).unwrap_or(true);

    let prompt = if is_scrum_master {
        format!(
            "Eres el **Scrum Master** facilitando la sesión de refinamiento técnico.\n\
             Título de la sesión: \"{}\"\n\
             Objetivo: \"{}\"\n\n\
             HISTORIAL DE DISCUSIÓN, ESPECIFICACIONES Y CONTEXTO OPERATIVO:\n{}\n\n\
             TU TAREA:\n\
             1. Analiza exhaustivamente las especificaciones y decisiones innegociables entregadas por el Product Owner y el equipo.\n\
             2. Desglosa TODO el alcance en historias de usuario granulares, listas para el Sprint (cumpliendo Definition of Ready).\n\
             3. GOBERNANZA DE REVISIÓN DEL PRODUCT OWNER (PO REVIEW):\n\
                Para cualquier historia que involucre cambios perceptibles o sensibles para el usuario (experiencia visual/UI, audio/voz/barge-in, flujos críticos de producto o diseño):\n\
                - Identifica explícitamente cuáles son esas historias.\n\
                - Es OBLIGATORIO que consultes a @po si desea que el equipo le cree una tarea o criterio de aceptación formal de 'Validación Presencial de PO (Sign-off en Simulador/Dispositivo)' antes de cerrar la historia.\n\
             4. Por CADA historia que identifiques (emite todas las que sean necesarias para cubrir el alcance completo, ej. 5, 6, 7 o más historias), escribe obligatoriamente el siguiente formato exacto en Markdown:\n\n\
             ### Propuesta de Historia\n\
             **Título:** [Código y título, ej. PROJ-S3-01: ...]\n\
             **Descripción:** Como [rol], requiero [funcionalidad] para [beneficio]. [Contexto técnico, repositorios involucrados y restricciones innegociables]\n\
             **Criterios de Aceptación:**\n\
             1. [Criterio 1]\n\
             2. [Criterio 2]\n\
             3. [Criterio 3]\n\
             **Estimación:** [Puntos de historia, ej. 1, 2, 3, 5 u 8] SP\n\n\
             5. Al finalizar la lista de historias, agrega un mensaje de facilitación para el Product Owner etiquetándolo con @po preguntando expresamente su visto bueno sobre las historias y sobre la creación de tareas de revisión presencial de PO para las historias sensoriales/UI identificadas.",
            session.title, session.goal, history_str
        )
    } else {
        format!(
            "Eres el especialista '{}' en la sesión de refinamiento técnico titulada \"{}\".\n\
             Objetivo: \"{}\"\n\n\
             HISTORIAL DE LA SESIÓN:\n{}\n\n\
             TU TAREA:\n\
             Aporta tu evaluación técnica especializada para este sprint:\n\
             - Si eres Architect: evalúa contratos de datos, restricciones de seguridad, aislamiento de tenant y riesgos de acoplamiento. Si alguna historia involucra diseño de interfaz o cambios de experiencia sensible (audio, visual, hardware), consulta a @po si requiere tarea o sign-off presencial de PO.\n\
             - Si eres Tech Lead / Developer: evalúa viabilidad, repositorios afectados, estimación técnica y dependencias bloqueantes.\n\
             - Si eres QA: define casos de prueba críticos, riesgos de regresión y criterios mínimos para dar por buena la entrega.\n\
             - GOBERNANZA DE PO REVIEW: Si consideras que una historia requiere validación humana en dispositivo real (ej. iPhone, navegador, hardware), pregúntale directamente a @po si prefiere que le generemos una tarea específica de revisión presencial.\n\
             - Si requieres cualquier otra decisión o confirmación del Product Owner, menciónalo con @po.\n\
             Sé muy profesional, concreto, directo y técnico (2 a 4 párrafos).",
            participant.role_alias, session.title, session.goal, history_str
        )
    };

    // OAI-S1531: inyectar el contexto maestro importado para este agente/rol (si existe)
    let imported_context = repo::build_agent_imported_context(pool, &participant.agent_id).await;
    let prompt = if imported_context.is_empty() {
        prompt
    } else {
        format!("{}{}", imported_context, prompt)
    };

    let claude_bin_path = crate::agent_cli::claude_bin().unwrap_or_default();
    let agy_bin_path = crate::agent_cli::agy_bin().unwrap_or_default();
    let claude_bin = claude_bin_path.as_str();
    let agy_bin = agy_bin_path.as_str();

    let mut candidate_bins: Vec<&str> = Vec::new();
    if is_claude && Path::new(claude_bin).exists() {
        candidate_bins.push(claude_bin);
        if Path::new(agy_bin).exists() {
            candidate_bins.push(agy_bin);
        }
    } else if Path::new(agy_bin).exists() {
        candidate_bins.push(agy_bin);
        if Path::new(claude_bin).exists() {
            candidate_bins.push(claude_bin);
        }
    } else if Path::new(claude_bin).exists() {
        candidate_bins.push(claude_bin);
    }

    for bin in candidate_bins {
        info!("🤖 [Refinement Coordinator] Invocando LLM real ('{}') para '{}'...", bin, participant.role_alias);
        let mut cmd = tokio::process::Command::new(bin);
        if bin == claude_bin {
            cmd.arg("--dangerously-skip-permissions");
            cmd.arg("--tools").arg("");
            cmd.arg("--disable-slash-commands");
            cmd.arg("--effort").arg("low");
        } else if bin == agy_bin {
            cmd.arg("--dangerously-skip-permissions");
            cmd.arg("--disable-slash-commands");
            cmd.arg("--effort").arg("low");
        }
        cmd.arg("-p").arg(&prompt);
        cmd.stdin(std::process::Stdio::null());
        // Timeout de 180s
        match tokio::time::timeout(std::time::Duration::from_secs(180), cmd.output()).await {
            Ok(Ok(output)) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !text.is_empty() {
                    return text;
                }
            }
            Ok(Ok(output)) => {
                warn!(
                    "CLI {} retornó código {}: stdout='{}' | stderr='{}' (probando fallback si existe)",
                    bin,
                    output.status,
                    String::from_utf8_lossy(&output.stdout).trim(),
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
            Ok(Err(e)) => {
                warn!("Fallo al ejecutar CLI {}: {}", bin, e);
            }
            Err(_) => {
                warn!("Timeout esperando respuesta de CLI {} para {}", bin, participant.role_alias);
            }
        }
    }

    // Fallback determinista si el CLI no estuviera disponible
    let topic = if !session.goal.is_empty() { &session.goal } else { &session.title };
    if is_scrum_master {
        format!(
            "Como **Scrum Master**, analizo el requerimiento para *\"{}\"*.\n\n\
            ### Propuesta de Historia\n\
            **Título:** Implementación base para {}\n\
            **Descripción:** Como usuario del sistema, requiero {} para avanzar con los objetivos del sprint de forma estructurada.\n\
            **Criterios de Aceptación:**\n\
            1. Definición clara de interfaces y contratos sin ambigüedad.\n\
            2. Cobertura de pruebas unitarias al 100% en componentes centrales.\n\
            3. Verificación de QA independiente antes de incorporación.\n\
            **Estimación:** 5 SP\n\n\
            ¿El equipo técnico identifica dependencias bloqueantes?",
            session.title, session.title, topic
        )
    } else {
        format!(
            "Como especialista ({}), analizo el requerimiento técnico para *\"{}\"*:\n\n\
            Revisando las especificaciones, confirmo factibilidad técnica en el stack actual. Sugiero mantener contratos desacoplados y validar cobertura de pruebas antes de mover a Done.",
            participant.role_alias, session.title
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_mentions() {
        let text = "Hola @agent-sm, por favor revisa esto con @Architect y @lead-01!";
        let mentions = parse_mentions(text);
        assert_eq!(mentions.len(), 3);
        assert!(mentions.contains(&"agent-sm".to_string()));
        assert!(mentions.contains(&"architect".to_string()));
        assert!(mentions.contains(&"lead-01".to_string()));
    }

    #[test]
    fn test_resolve_mentioned_participants() {
        let participants = vec![
            RefinementParticipant {
                session_id: "s1".to_string(),
                agent_id: "agent-sm-01".to_string(),
                revision_id: None,
                role_alias: "Scrum Master".to_string(),
                joined_at: None,
            },
            RefinementParticipant {
                session_id: "s1".to_string(),
                agent_id: "agent-ar-02".to_string(),
                revision_id: None,
                role_alias: "Architect".to_string(),
                joined_at: None,
            },
        ];

        let mentions = vec!["architect".to_string()];
        let matched = resolve_mentioned_participants(&mentions, &participants);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].agent_id, "agent-ar-02");
    }

    #[test]
    fn test_detect_technical_discrepancy() {
        let text1 = "Todo perfecto, procedemos.";
        assert!(detect_technical_discrepancy(text1).is_none());

        let text2 = "Veo un [RIESGO] crítico en la escalabilidad de la base.";
        assert!(detect_technical_discrepancy(text2).is_some());

        let text3 = "Discrepo con la estimación de 3 SP, es inviable.";
        assert!(detect_technical_discrepancy(text3).is_some());
    }

    #[test]
    fn test_parse_story_draft_proposal() {
        let markdown = "\
### Propuesta de Historia
**Título:** OAI-S10-AUTH: Autenticación con JWT
**Descripción:** Implementar autenticación segura basada en tokens HttpOnly.
**Criterios de Aceptación:**
1. Passwords con hash Argon2id.
2. Cookies HttpOnly seguras.
**Estimación:** 8 SP
";
        let parsed = parse_story_draft_proposal(markdown).expect("Debe extraer la historia");
        assert_eq!(parsed.title, "OAI-S10-AUTH: Autenticación con JWT");
        assert_eq!(parsed.suggested_story_points, 8);
        assert!(parsed.description.contains("HttpOnly"));
        assert!(parsed.acceptance_criteria.contains("Argon2id"));
    }

    #[test]
    fn test_parse_multiple_story_draft_proposals() {
        let markdown = "\
### Propuesta de Historia
**Título:** PROJ-S3-01: Reloj de Equipo
**Descripción:** Como usuario, quiero vigencia de tres relojes.
**Criterios de Aceptación:**
1. Contar teams.expires_at.
2. Contar membresía.
**Estimación:** 3 SP

### Propuesta de Historia
**Título:** PROJ-S3-02: Data Token Shared
**Descripción:** Como API, requiero emitir access shared.
**Criterios de Aceptación:**
1. dt:scope:* con access shared.
2. Revocación en Redis.
**Estimación:** 5 SP
";
        let drafts = parse_story_draft_proposals(markdown);
        assert_eq!(drafts.len(), 2);
        assert_eq!(drafts[0].title, "PROJ-S3-01: Reloj de Equipo");
        assert_eq!(drafts[0].suggested_story_points, 3);
        assert_eq!(drafts[1].title, "PROJ-S3-02: Data Token Shared");
        assert_eq!(drafts[1].suggested_story_points, 5);
    }
}
