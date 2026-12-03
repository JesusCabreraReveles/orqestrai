use crate::db::models::{
    AgentFactoryMessage, AgentFactorySession, InferredAgentProfile, SynthesizedAgentProposal,
};

/// Genera la propuesta formal sintetizada de un especialista a partir de una sesión de diálogo
pub fn synthesize_agent_proposal(
    session: &AgentFactorySession,
    messages: &[AgentFactoryMessage],
) -> SynthesizedAgentProposal {
    // 1. Recuperar o recalcular el perfil inferido
    let inferred: InferredAgentProfile = serde_json::from_str(&session.inferred_data_json)
        .unwrap_or_else(|_| {
            let (prof, _, _) =
                crate::factory::analyze_dialogue_state(&session.initial_prompt, messages);
            prof
        });

    // 2. Extraer preguntas formuladas y confirmaciones del usuario
    let mut questions_asked = Vec::new();
    let mut user_confirmations = Vec::new();

    for m in messages {
        if m.sender_type == "assistant" {
            if let Ok(qs) =
                serde_json::from_str::<Vec<crate::db::models::FactoryQuestion>>(&m.questions_json)
            {
                for q in qs {
                    if !questions_asked.contains(&q.question) {
                        questions_asked.push(q.question);
                    }
                }
            }
        } else if m.sender_type == "user" && m.content != session.initial_prompt {
            user_confirmations.push(format!("Confirmado por usuario: \"{}\"", m.content));
        }
    }

    // 3. Ensamblar lista de supuestos explicados (Inferencia vs Confirmación)
    let mut assumptions_explanation = Vec::new();
    assumptions_explanation.push(format!(
        "Rol inferido a partir del objetivo inicial: '{}'",
        inferred.suggested_role
    ));
    for assumption in &inferred.explicit_assumptions {
        if !assumptions_explanation.contains(assumption) {
            assumptions_explanation.push(assumption.clone());
        }
    }
    assumptions_explanation.extend(user_confirmations);

    // 4. Redactar instrucciones breves, operativas y verificables (Cumplimiento estricto Sección 4.2)
    let stack_line = if !inferred.suggested_stack.is_empty() {
        format!(
            "- **Stack Tecnológico:** {}.\n",
            inferred.suggested_stack.join(", ")
        )
    } else {
        String::new()
    };

    let capabilities_list = inferred.declared_capabilities.join(", ");

    let instructions_markdown = format!(
        "# Instrucciones de Especialista: {}\n\n\
        ## Rol y Responsabilidades\n\
        Operas como **{}** en OrqestrAI. Tu responsabilidad es ejecutar tareas técnicas asignadas con máxima precisión y rigor ingenieril.\n\n\
        ## Entorno y Alcance Técnico\n\
        {}\
        - **Competencias Declaradas:** [{}].\n\
        - **Ejecución Aislada (Stateless Run):** Opera en sandbox limpio; no asumas estado en RAM entre ejecuciones independientes.\n\
        - **Gobernanza:** Respeta estrictamente los contratos de API, esquemas relacionales y decisiones de arquitectura (ADRs).\n\n\
        ## Criterios de Calidad (Definition of Done)\n\
        1. **Brevedad y Enfoque:** Implementa directamente la solución sin preámbulos decorativos ni resúmenes inflados.\n\
        2. **Verificabilidad Obligatoria:** Todo cambio debe acompañarse de pruebas unitarias o de integración automatizadas.\n\
        3. **Transparencia:** Si detectas discrepancias técnicas o cuellos de botella, documéntalas de inmediato.\n",
        inferred.suggested_name,
        inferred.suggested_role,
        stack_line,
        capabilities_list,
    );

    let description = format!(
        "Especialista en {} con competencias en [{}] y enfoque en modularidad.",
        inferred.suggested_role, capabilities_list
    );

    SynthesizedAgentProposal {
        session_id: session.id.clone(),
        name: inferred.suggested_name,
        slug: inferred.suggested_slug,
        role: inferred.suggested_role,
        description,
        provider: inferred.suggested_provider,
        model_name: inferred.suggested_model,
        instructions_markdown,
        capabilities: inferred.declared_capabilities,
        assumptions_explanation,
        questions_asked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_synthesize_agent_proposal_quality() {
        let session = AgentFactorySession {
            id: "fact-test-01".to_string(),
            project_id: "proj-1".to_string(),
            initial_prompt: "Necesito un experto en Svelte 5 y UX".to_string(),
            status: "in_dialogue".to_string(),
            inferred_data_json: r#"{
                "suggested_name": "Frontend Specialist",
                "suggested_slug": "agent-frontend",
                "suggested_role": "Frontend Engineer (Svelte 5 / UI)",
                "suggested_stack": ["Svelte 5", "Tailwind CSS"],
                "suggested_provider": "google",
                "suggested_model": "gemini-2.0-flash",
                "raw_instructions": "Instrucciones base",
                "declared_capabilities": ["svelte", "tailwind"],
                "explicit_assumptions": ["Inferencia de UI reactiva"],
                "missing_aspects": []
            }"#.to_string(),
            materialized_agent_id: None,
            created_at: None,
            updated_at: None,
        };

        let messages = vec![
            AgentFactoryMessage {
                id: "m1".to_string(),
                session_id: "fact-test-01".to_string(),
                sender_type: "user".to_string(),
                content: "Necesito un experto en Svelte 5 y UX".to_string(),
                questions_json: "[]".to_string(),
                created_at: None,
            },
            AgentFactoryMessage {
                id: "m2".to_string(),
                session_id: "fact-test-01".to_string(),
                sender_type: "assistant".to_string(),
                content: "¿Modificará código?".to_string(),
                questions_json: r#"[{"id":"q1","question":"¿Modificará código?","purpose":"Permisos","options":["Sí","No"]}]"#.to_string(),
                created_at: None,
            },
            AgentFactoryMessage {
                id: "m3".to_string(),
                session_id: "fact-test-01".to_string(),
                sender_type: "user".to_string(),
                content: "Sí, desarrollará componentes".to_string(),
                questions_json: "[]".to_string(),
                created_at: None,
            },
        ];

        let proposal = synthesize_agent_proposal(&session, &messages);

        assert_eq!(proposal.name, "Frontend Specialist");
        assert_eq!(proposal.slug, "agent-frontend");
        assert_eq!(proposal.provider, "google");
        assert_eq!(proposal.model_name, "gemini-2.0-flash");
        assert!(proposal.capabilities.contains(&"svelte".to_string()));
        assert!(proposal.questions_asked.contains(&"¿Modificará código?".to_string()));
        assert!(proposal.instructions_markdown.contains("# Instrucciones de Especialista"));
        assert!(proposal.instructions_markdown.contains("Svelte 5"));
        // Instructions must be concise and operative (< 1500 chars)
        assert!(proposal.instructions_markdown.len() < 1500);
    }
}
