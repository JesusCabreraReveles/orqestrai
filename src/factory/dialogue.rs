use crate::db::models::{FactoryQuestion, InferredAgentProfile, AgentFactoryMessage};

/// Resuelve términos libres a capacidades canónicas con identificadores estables
pub fn resolve_canonical_capabilities(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut caps = Vec::new();

    let taxonomy: &[(&[&str], &str)] = &[
        (&["svelte", "svelte 5", "sveltejs", "runes"], "svelte"),
        (&["tailwind", "tailwindcss", "css", "estilos"], "tailwind"),
        (&["rust", "axum", "tokio", "cargo"], "rust"),
        (&["sqlite", "sql", "wal", "base de datos", "database"], "sql"),
        (&["qa", "testing", "pruebas", "test", "tdd", "audit", "egm"], "qa-testing"),
        (&["seguridad", "security", "rbac", "auth", "autenticación", "jwt"], "security-audit"),
        (&["finops", "tokens", "costes", "budget", "presupuesto"], "finops-control"),
        (&["arquitectura", "architect", "adr", "diseño de sistemas"], "system-architecture"),
        (&["scrum", "agile", "dor", "dod", "backlog", "refinamiento"], "scrum-facilitation"),
    ];

    for (keywords, canonical) in taxonomy {
        for kw in *keywords {
            if lower.contains(kw) && !caps.contains(&canonical.to_string()) {
                caps.push(canonical.to_string());
                break;
            }
        }
    }

    if caps.is_empty() {
        caps.push("general-engineering".to_string());
    }

    caps
}

/// Analiza el prompt y el historial para formular inferencias y únicamente preguntas relevantes
pub fn analyze_dialogue_state(
    initial_prompt: &str,
    history: &[AgentFactoryMessage],
) -> (InferredAgentProfile, Vec<FactoryQuestion>, String) {
    let mut combined_text = initial_prompt.to_string();
    for msg in history {
        combined_text.push(' ');
        combined_text.push_str(&msg.content);
    }
    let lower = combined_text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let has_word = |w: &str| words.iter().any(|&item| item.trim_matches(|c: char| !c.is_alphanumeric()) == w);

    // 1. Detección de Rol
    let (suggested_role, default_name, default_slug) = if lower.contains("frontend") || lower.contains("svelte") || has_word("ui") || has_word("ux") || lower.contains("interfaz") {
        ("Frontend Engineer (Svelte 5 / UI)", "Frontend Specialist", "agent-frontend")
    } else if lower.contains("rust") || lower.contains("backend") || lower.contains("axum") {
        ("Backend Systems Engineer (Rust / API)", "Backend Specialist", "agent-backend")
    } else if lower.contains("qa") || lower.contains("testing") || lower.contains("auditor") || lower.contains("calidad") || (lower.contains("test") && !lower.contains("rust") && !lower.contains("backend")) {
        ("QA Engineer (Testing / EGM)", "QA Specialist", "agent-qa")
    } else if lower.contains("arquitect") || lower.contains("architect") || has_word("adr") {
        ("Software Architect", "System Architect", "agent-architect")
    } else if lower.contains("seguridad") || lower.contains("security") || lower.contains("auth") {
        ("Security Engineer", "Security Sentinel", "agent-security")
    } else if lower.contains("scrum") || lower.contains("agile") || lower.contains("facilitador") {
        ("Scrum Master Facilitator", "Scrum Master", "agent-scrum-master")
    } else {
        ("Fullstack / Systems Engineer", "Systems Specialist", "agent-specialist")
    };

    // 2. Detección de Stack
    let mut stack = Vec::new();
    if lower.contains("svelte") || lower.contains("runes") { stack.push("Svelte 5".to_string()); }
    if lower.contains("tailwind") { stack.push("Tailwind CSS".to_string()); }
    if lower.contains("rust") || lower.contains("axum") { stack.push("Rust & Axum".to_string()); }
    if lower.contains("sqlite") || lower.contains("sql") { stack.push("SQLite WAL".to_string()); }

    // 3. Capacidades normalizadas
    let declared_capabilities = resolve_canonical_capabilities(&combined_text);

    // 4. Supuestos Explícitos ("Qué infirió la Factory")
    let mut explicit_assumptions = Vec::new();
    explicit_assumptions.push(format!("Rol operativo inferido: '{}'", suggested_role));
    if !stack.is_empty() {
        explicit_assumptions.push(format!("Stack tecnológico prioritario: [{}]", stack.join(", ")));
    }
    explicit_assumptions.push("Modo de ejecución: Stateless run con sandbox aislado y dead-man switch".to_string());
    explicit_assumptions.push("Permisos: Lectura de código y generación de propuestas (sin auto-aprobación)".to_string());

    // 5. Detección de Vacíos Críticos de Información
    let mut missing_aspects = Vec::new();
    let mut questions = Vec::new();

    // Pregunta sobre entorno de pruebas / verificación si no se ha mencionado
    let has_mentioned_scope = lower.contains("generar") || lower.contains("crear") || lower.contains("auditar") || lower.contains("solo lectura") || lower.contains("revisar");
    if !has_mentioned_scope && history.len() < 2 {
        missing_aspects.push("Alcance de acción (¿Debe modificar código o solo auditar/revisar?)".to_string());
        questions.push(FactoryQuestion {
            id: "q_scope".to_string(),
            question: "¿Este especialista tendrá permisos para modificar archivos y crear commits, o debe operar estrictamente como auditor/asesor de solo lectura?".to_string(),
            purpose: "Separación estricta de permisos de escritura vs auditoría".to_string(),
            options: Some(vec![
                "Modificación de código y commits (Developer)".to_string(),
                "Solo lectura y auditoría (Advisor / QA)".to_string(),
            ]),
        });
    }

    // Pregunta sobre límites o modelo si no se ha mencionado
    let has_mentioned_runtime = lower.contains("gemini") || lower.contains("claude") || lower.contains("rápido") || lower.contains("complejo");
    if !has_mentioned_runtime && questions.is_empty() && history.len() < 2 {
        missing_aspects.push("Preferencia de Runtime/Modelo (Velocidad vs Razonamiento profundo)".to_string());
        questions.push(FactoryQuestion {
            id: "q_model".to_string(),
            question: "¿Prefieres optimizar el agente para respuestas ultrarrápidas y bajo costo (gemini-2.0-flash), o razonamiento arquitectónico profundo (gemini-2.5-pro)?".to_string(),
            purpose: "Asignación de política de modelo y límites de tokens".to_string(),
            options: Some(vec![
                "Rápido y económico (gemini-2.0-flash)".to_string(),
                "Razonamiento profundo (gemini-2.5-pro)".to_string(),
            ]),
        });
    }

    let is_ready = questions.is_empty() || history.len() >= 2 || lower.contains("listo") || lower.contains("procede") || lower.contains("genera");

    let assistant_response = if is_ready {
        format!(
            "¡Excelente! He recopilado la información necesaria para estructurar a tu especialista **{}**.\n\n\
            He inferido:\n\
            - **Rol:** {}\n\
            - **Capacidades Normalizadas:** [{}]\n\
            - **Supuesto Clave:** Operará en sandbox aislado con instrucciones operativas breves.\n\n\
            Puedes pulsar en **Generar Propuesta** para revisar el perfil completo antes de materializar el borrador.",
            default_name, suggested_role, declared_capabilities.join(", ")
        )
    } else {
        let first_q = &questions[0];
        format!(
            "Entendido. Para afinar el perfil de tu especialista **{}**:\n\n\
            {}\n\n\
            *(Pregunta enfocada para configurar permisos y runtime sin abrumarte con formularios)*",
            default_name, first_q.question
        )
    };

    let profile = InferredAgentProfile {
        suggested_name: default_name.to_string(),
        suggested_slug: default_slug.to_string(),
        suggested_role: suggested_role.to_string(),
        suggested_stack: stack,
        suggested_provider: "google".to_string(),
        suggested_model: if lower.contains("pro") || lower.contains("profundo") || lower.contains("arquitect") {
            "gemini-2.5-pro".to_string()
        } else {
            "gemini-2.0-flash".to_string()
        },
        raw_instructions: format!(
            "Eres un especialista en {}. Tu objetivo es ejecutar tareas con máxima precisión, respetando los estándares de código, modularidad y cobertura de pruebas.",
            suggested_role
        ),
        declared_capabilities,
        explicit_assumptions,
        missing_aspects,
    };

    (profile, questions, assistant_response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_canonical_capabilities() {
        let text = "Necesito un experto en Svelte 5 con Tailwind y SQLite para testing de UI";
        let caps = resolve_canonical_capabilities(text);
        assert!(caps.contains(&"svelte".to_string()));
        assert!(caps.contains(&"tailwind".to_string()));
        assert!(caps.contains(&"sql".to_string()));
        assert!(caps.contains(&"qa-testing".to_string()));
    }

    #[test]
    fn test_analyze_dialogue_relevant_question() {
        let initial = "Quiero crear un especialista en Rust y Axum";
        let history = Vec::new();

        let (profile, questions, response) = analyze_dialogue_state(initial, &history);
        assert_eq!(profile.suggested_slug, "agent-backend");
        assert!(profile.declared_capabilities.contains(&"rust".to_string()));
        // Should ask at most 1 relevant question (e.g. scope)
        assert!(questions.len() <= 1);
        assert!(response.contains("especialista"));
    }

    #[test]
    fn test_dialogue_readiness_after_answers() {
        let initial = "Experto en Svelte 5";
        let history = vec![
            AgentFactoryMessage {
                id: "m1".to_string(),
                session_id: "s1".to_string(),
                sender_type: "assistant".to_string(),
                content: "¿Modificará código?".to_string(),
                questions_json: "[]".to_string(),
                created_at: None,
            },
            AgentFactoryMessage {
                id: "m2".to_string(),
                session_id: "s1".to_string(),
                sender_type: "user".to_string(),
                content: "Sí, creará componentes y pruebas con gemini-2.0-flash, listo".to_string(),
                questions_json: "[]".to_string(),
                created_at: None,
            },
        ];

        let (profile, questions, response) = analyze_dialogue_state(initial, &history);
        assert_eq!(profile.suggested_slug, "agent-frontend");
        assert!(questions.is_empty());
        assert!(response.contains("Generar Propuesta"));
    }
}
