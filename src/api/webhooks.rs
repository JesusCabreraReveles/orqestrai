use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::sync::Arc;
use tracing::{info, warn};

use crate::api::events::AppEvent;
use crate::api::handlers::AppState;
use crate::db::models::Story;
use crate::db::repo;

type HmacSha256 = Hmac<Sha256>;

fn verify_github_signature(secret: &str, body: &[u8], signature_header: Option<&str>) -> bool {
    let Some(sig) = signature_header else {
        return false;
    };
    let hex_sig = if let Some(stripped) = sig.strip_prefix("sha256=") {
        stripped
    } else {
        sig
    };
    let Ok(expected_bytes) = hex::decode(hex_sig) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    mac.verify_slice(&expected_bytes).is_ok()
}

pub async fn github_webhook_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let secret_opt = std::env::var("GITHUB_WEBHOOK_SECRET")
        .or_else(|_| std::env::var("ORQESTRAI_WEBHOOK_SECRET"))
        .ok();

    if let Some(secret) = &secret_opt {
        let sig_header = headers
            .get("x-hub-signature-256")
            .and_then(|v| v.to_str().ok());
        if !verify_github_signature(secret, &body, sig_header) {
            warn!("🔒 [GitHub Webhook] Firma HMAC-SHA256 no válida o ausente");
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "error": "Unauthorized",
                    "message": "Firma HMAC-SHA256 inválida en encabezado X-Hub-Signature-256"
                })),
            )
                .into_response();
        }
    } else {
        warn!("⚠️ [GitHub Webhook] GITHUB_WEBHOOK_SECRET no configurada en el entorno. Procesando webhook en modo permisivo para desarrollo.");
    }

    let event_type = headers
        .get("x-github-event")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown");

    let payload: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(json) => json,
        Err(e) => {
            warn!("❌ [GitHub Webhook] Error deserializando payload JSON: {}", e);
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": "Bad Request",
                    "message": "Payload JSON inválido"
                })),
            )
                .into_response();
        }
    };

    info!(
        "📥 [GitHub Webhook] Recibido evento '{}' desde GitHub",
        event_type
    );

    match event_type {
        "ping" => {
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "pong",
                    "message": "GitHub Webhook configurado exitosamente en OrqestrAI"
                })),
            )
                .into_response()
        }
        "pull_request" => {
            let action = payload
                .get("action")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let pr = &payload["pull_request"];
            let pr_title = pr.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let pr_body = pr.get("body").and_then(|v| v.as_str()).unwrap_or("");
            let head_ref = pr
                .get("head")
                .and_then(|h| h.get("ref"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let pr_url = pr.get("html_url").and_then(|v| v.as_str()).unwrap_or("");
            let merged = pr.get("merged").and_then(|v| v.as_bool()).unwrap_or(false);

            let search_corpus = format!("{} {} {}", head_ref, pr_title, pr_body).to_lowercase();

            let stories = match sqlx::query_as::<_, Story>("SELECT * FROM stories WHERE status != 'done'")
                .fetch_all(&state.db)
                .await
            {
                Ok(s) => s,
                Err(e) => {
                    warn!("Error obteniendo historias activas: {}", e);
                    vec![]
                }
            };

            let mut matched_story_ids = Vec::new();

            for story in stories {
                let story_id_lower = story.id.to_lowercase();
                if search_corpus.contains(&story_id_lower) {
                    if action == "opened" || action == "synchronize" {
                        if let Ok(Some(updated_story)) = repo::update_story_status(&state.db, &story.id, "qa").await {
                            info!(
                                "🔀 [GitHub Webhook] PR #{}: historia '{}' movida reactivamente a 'qa' para auditoría EGM",
                                pr.get("number").and_then(|n| n.as_i64()).unwrap_or(0),
                                story.id
                            );
                            let _ = state.broadcaster.broadcast(AppEvent {
                                event_type: "story_updated".to_string(),
                                payload: serde_json::to_value(&updated_story).unwrap_or_default(),
                            });
                            for n in crate::notify::to_product_owners(
                                &state.db,
                                crate::notify::Note {
                                    project_id: &story.project_id,
                                    sender_id: Some("github-webhook"),
                                    sender_name: Some("GitHub"),
                                    kind: "pr_opened",
                                    title: &format!("PR abierto para {}", story.id),
                                    content: &format!("Se abrió/actualizó un PR ({}) vinculado a la historia {}. Movida a QA.", pr_url, story.id),
                                    link: Some(pr_url),
                                },
                            )
                            .await
                            {
                                state.broadcaster.broadcast(AppEvent { event_type: "notification_created".to_string(), payload: serde_json::json!(n) });
                            }
                            matched_story_ids.push(story.id);
                        }
                    } else if action == "closed" && merged {
                        if let Ok(Some(updated_story)) = repo::update_story_status(&state.db, &story.id, "done").await {
                            info!(
                                "🎉 [GitHub Webhook] PR #{}: historia '{}' fusionada (merged) y completada ('done')",
                                pr.get("number").and_then(|n| n.as_i64()).unwrap_or(0),
                                story.id
                            );
                            let _ = state.broadcaster.broadcast(AppEvent {
                                event_type: "story_updated".to_string(),
                                payload: serde_json::to_value(&updated_story).unwrap_or_default(),
                            });
                            for n in crate::notify::to_product_owners(
                                &state.db,
                                crate::notify::Note {
                                    project_id: &story.project_id,
                                    sender_id: Some("github-webhook"),
                                    sender_name: Some("GitHub"),
                                    kind: "pr_merged",
                                    title: &format!("PR mergeado para {}", story.id),
                                    content: &format!("El PR ({}) fue mergeado exitosamente. Historia marcada como DONE.", pr_url),
                                    link: Some(pr_url),
                                },
                            )
                            .await
                            {
                                state.broadcaster.broadcast(AppEvent { event_type: "notification_created".to_string(), payload: serde_json::json!(n) });
                            }
                            matched_story_ids.push(story.id);
                        }
                    }
                }
            }

            // Despertar reactivo del supervisor si hubo historias afectadas
            if !matched_story_ids.is_empty() {
                if let Some(supervisor) = &state.supervisor {
                    supervisor.wake();
                }
            }

            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "processed",
                    "event": "pull_request",
                    "action": action,
                    "matched_stories": matched_story_ids
                })),
            )
                .into_response()
        }
        "issue_comment" => {
            let action = payload
                .get("action")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let comment_body = payload
                .get("comment")
                .and_then(|c| c.get("body"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let commenter = payload
                .get("comment")
                .and_then(|c| c.get("user"))
                .and_then(|u| u.get("login"))
                .and_then(|v| v.as_str())
                .unwrap_or("github-user");
            let issue_title = payload
                .get("issue")
                .and_then(|i| i.get("title"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let issue_url = payload
                .get("issue")
                .and_then(|i| i.get("html_url"))
                .and_then(|v| v.as_str())
                .unwrap_or("");

            let search_corpus = format!("{} {}", issue_title, comment_body).to_lowercase();
            let stories = match sqlx::query_as::<_, Story>("SELECT * FROM stories WHERE status != 'done'")
                .fetch_all(&state.db)
                .await
            {
                Ok(s) => s,
                Err(e) => {
                    warn!("Error obteniendo historias activas: {}", e);
                    vec![]
                }
            };

            let mut matched = Vec::new();
            for story in stories {
                if search_corpus.contains(&story.id.to_lowercase()) {
                    for n in crate::notify::to_product_owners(
                                &state.db,
                                crate::notify::Note {
                                    project_id: &story.project_id,
                                    sender_id: Some(commenter),
                                    sender_name: Some(commenter),
                                    kind: "github_comment",
                                    title: &format!("Nuevo comentario en GitHub para {}", story.id),
                                    content: &format!("{} comentó: \"{}\"", commenter, comment_body),
                                    link: Some(issue_url),
                                },
                            )
                            .await
                            {
                                state.broadcaster.broadcast(AppEvent { event_type: "notification_created".to_string(), payload: serde_json::json!(n) });
                            }
                    matched.push(story.id);
                }
            }

            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "processed",
                    "event": "issue_comment",
                    "action": action,
                    "matched_stories": matched
                })),
            )
                .into_response()
        }
        _ => {
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "ignored",
                    "event": event_type,
                    "message": "Evento no requiere acción automática en OrqestrAI"
                })),
            )
                .into_response()
        }
    }
}
