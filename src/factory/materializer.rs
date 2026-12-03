use crate::db::models::{
    AgentDraft, MaterializeAgentRequest, MaterializeAgentResponse,
};
use crate::db::repo;
use sqlx::SqlitePool;

/// Materializa una sesión de Agent Factory en un especialista registrado con borrador editable
pub async fn materialize_factory_session(
    pool: &SqlitePool,
    session_id: &str,
    request: MaterializeAgentRequest,
) -> Result<MaterializeAgentResponse, String> {
    // 1. Obtener la sesión y sus mensajes
    let session = repo::get_agent_factory_session(pool, session_id)
        .await
        .map_err(|e| format!("Error consultando sesión: {}", e))?
        .ok_or_else(|| format!("Sesión de factory '{}' no encontrada", session_id))?;

    let messages = repo::list_agent_factory_messages(pool, session_id)
        .await
        .map_err(|e| format!("Error consultando mensajes: {}", e))?;

    // 2. Obtener propuesta base de la síntesis
    let proposal = crate::factory::synthesize_agent_proposal(&session, &messages);

    // 3. Aplicar overrides opcionales del usuario si fueron proporcionados
    let name = request.name.unwrap_or(proposal.name);
    let role = request.role.unwrap_or(proposal.role);
    let provider = request.provider.unwrap_or(proposal.provider);
    let model_name = request.model_name.unwrap_or(proposal.model_name);
    let instructions_markdown = request
        .instructions_markdown
        .unwrap_or(proposal.instructions_markdown);
    let capabilities = request.capabilities.unwrap_or(proposal.capabilities);

    // Generar o derivar un ID canónico y estable para el agente
    let base_slug = proposal.slug;
    let agent_id = if base_slug.is_empty() {
        format!("agent-{}", &uuid::Uuid::new_v4().to_string()[..8])
    } else {
        base_slug
    };

    // 4. Upsert del agente en la tabla `agents`
    let agent = repo::upsert_agent(
        pool,
        Some(&agent_id),
        Some(&session.project_id),
        &name,
        &role,
        &provider,
        &model_name,
        Some(&instructions_markdown),
    )
    .await
    .map_err(|e| format!("Error creando agente: {}", e))?;

    // 5. Asignar agente al proyecto de la sesión (status ACTIVE, política default)
    let _ = repo::assign_agent_to_project(
        pool,
        &session.project_id,
        &agent.id,
        "default",
        "factory-assistant",
        None,
    )
    .await;

    // 6. Crear o actualizar el borrador en `agent_drafts` con etag atómico
    let draft_content = serde_json::json!({
        "name": name,
        "role": role,
        "provider": provider,
        "model_name": model_name,
        "system_prompt": instructions_markdown,
        "capabilities": capabilities,
        "source": "agent_factory",
        "factory_session_id": session_id,
    });
    let draft_content_str = serde_json::to_string(&draft_content).unwrap_or_else(|_| "{}".to_string());

    let draft = if let Some(existing_draft) = repo::get_agent_draft_by_agent(pool, &agent.id)
        .await
        .map_err(|e| format!("Error consultando borrador existente: {}", e))?
    {
        // Actualizar el borrador existente
        match repo::patch_agent_draft(
            pool,
            &existing_draft.draft_id,
            existing_draft.etag,
            &draft_content_str,
            "factory-assistant",
        )
        .await
        .map_err(|e| format!("Error actualizando borrador: {}", e))?
        {
            repo::PatchDraftResult::Success(d) => d,
            repo::PatchDraftResult::Conflict { current_draft } => current_draft,
            repo::PatchDraftResult::NotFound => {
                return Err("Borrador no encontrado durante la actualización".to_string());
            }
        }
    } else {
        // Crear nuevo borrador en estado draft
        let draft_id = format!("draft-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let draft_obj = AgentDraft {
            draft_id: draft_id.clone(),
            agent_id: agent.id.clone(),
            base_revision_id: None,
            content_json: draft_content_str,
            etag: 1,
            updated_by: "factory-assistant".to_string(),
            updated_at: None,
        };

        sqlx::query(
            "INSERT INTO agent_drafts (draft_id, agent_id, base_revision_id, content_json, etag, updated_by)
             VALUES (?, ?, ?, ?, ?, ?)"
        )
        .bind(&draft_obj.draft_id)
        .bind(&draft_obj.agent_id)
        .bind(&draft_obj.base_revision_id)
        .bind(&draft_obj.content_json)
        .bind(draft_obj.etag)
        .bind(&draft_obj.updated_by)
        .execute(pool)
        .await
        .map_err(|e| format!("Error insertando borrador de agente: {}", e))?;

        draft_obj
    };

    // 7. Actualizar la sesión de la Factory a 'materialized'
    repo::update_agent_factory_session(
        pool,
        session_id,
        Some("materialized"),
        None,
        Some(&agent.id),
    )
    .await
    .map_err(|e| format!("Error actualizando estado de sesión: {}", e))?;

    Ok(MaterializeAgentResponse {
        session_id: session_id.to_string(),
        agent,
        draft_id: draft.draft_id,
        etag: draft.etag,
        message: format!(
            "Especialista '{}' materializado exitosamente en Agent Registry (Borrador v1 listo para validación).",
            name
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn test_materialize_factory_session_lifecycle() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("PRAGMA foreign_keys = ON;").execute(&pool).await.unwrap();

        // Crear proyecto de prueba
        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('proj-mat-test', 'Mat Project', 'mat-proj')")
            .execute(&pool)
            .await
            .unwrap();

        // 1. Crear sesión de factory
        let session = repo::create_agent_factory_session(
            &pool,
            "fact-mat-01",
            "proj-mat-test",
            "Experto en Svelte 5 y UX",
            "{}",
        )
        .await
        .unwrap();
        assert_eq!(session.status, "in_dialogue");

        // 2. Agregar mensajes
        repo::add_agent_factory_message(
            &pool,
            "m1",
            "fact-mat-01",
            "assistant",
            "¿Qué permisos tendrá?",
            "[]",
        )
        .await
        .unwrap();

        repo::add_agent_factory_message(
            &pool,
            "m2",
            "fact-mat-01",
            "user",
            "Tendrá acceso a Frontend y pruebas",
            "[]",
        )
        .await
        .unwrap();

        // 3. Materializar especialista
        let req = MaterializeAgentRequest {
            name: Some("Custom Svelte Specialist".to_string()),
            role: None,
            instructions_markdown: None,
            capabilities: Some(vec!["svelte".to_string(), "ux".to_string()]),
            provider: None,
            model_name: None,
        };

        let response = materialize_factory_session(&pool, "fact-mat-01", req)
            .await
            .expect("Materialización debe ser exitosa");

        assert_eq!(response.session_id, "fact-mat-01");
        assert_eq!(response.agent.name, "Custom Svelte Specialist");
        assert_eq!(response.agent.role, "Frontend Engineer (Svelte 5 / UI)");
        assert_eq!(response.etag, 1);
        assert!(!response.draft_id.is_empty());

        // Verificar estado de sesión en BD
        let updated_session = repo::get_agent_factory_session(&pool, "fact-mat-01")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated_session.status, "materialized");
        assert_eq!(updated_session.materialized_agent_id, Some(response.agent.id.clone()));

        // Verificar que el borrador fue creado en agent_drafts
        let draft = repo::get_agent_draft(&pool, &response.draft_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(draft.agent_id, response.agent.id);
        assert!(draft.content_json.contains("Custom Svelte Specialist"));
        assert!(draft.content_json.contains("svelte"));
    }
}
