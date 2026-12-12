//! Retrospectiva basada en evidencia.
//!
//! - Causas de retrabajo: cada rechazo de una entrega (verificación automática, QA o PO) se guarda en
//!   `rework_events` con una causa de una lista fija, para medir de dónde viene el retrabajo sin
//!   depender de lo que opine un modelo.
//! - [`role_versions`]: historial de las reglas de cada rol.
//! - [`report`]: informe de retrospectiva de un sprint, calculado sin LLM.

pub mod report;
pub mod role_versions;

use sqlx::SqlitePool;
use tracing::warn;

/// Causas de retrabajo: clave estable y etiqueta para la UI.
pub const CAUSES: &[(&str, &str)] = &[
    ("ambiguous_criteria", "Criterio ambiguo"),
    ("missing_context", "Falta de contexto"),
    ("architecture_pattern", "Patrón de arquitectura"),
    ("failing_tests", "Prueba fallida"),
    ("invariant_violation", "Violación de invariante"),
    ("regression", "Regresión"),
    ("incomplete", "Entrega incompleta"),
    ("other", "Otra"),
];

/// Causa de un rechazo que nadie clasificó.
pub const UNCLASSIFIED: &str = "unclassified";

/// Orígenes de un rechazo.
pub const SOURCES: &[&str] = &["verify", "qa", "po"];

fn fold(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'u',
            ' ' | '-' => '_',
            c => c,
        })
        .collect()
}

/// Lleva una causa escrita por una persona o un agente a una clave de [`CAUSES`]. Acepta la clave, la
/// etiqueta o un sinónimo corto en español; cualquier otra cosa queda como [`UNCLASSIFIED`].
pub fn normalize_cause(raw: &str) -> String {
    let f = fold(raw.trim_matches(|c| c == '[' || c == ']' || c == '`' || c == '*'));
    if f.is_empty() {
        return UNCLASSIFIED.into();
    }
    for (key, label) in CAUSES {
        if f == *key || f == fold(label) {
            return (*key).into();
        }
    }
    let alias = match f.as_str() {
        "criterio_ambiguo" | "ambiguo" | "ambiguedad" | "criterios_ambiguos" => "ambiguous_criteria",
        "falta_contexto" | "contexto" | "sin_contexto" => "missing_context",
        "arquitectura" | "patron_arquitectura" | "patron" => "architecture_pattern",
        "prueba_fallida" | "pruebas" | "pruebas_fallidas" | "tests" | "test" => "failing_tests",
        "invariante" | "violacion_invariante" => "invariant_violation",
        "regresion" => "regression",
        "incompleto" | "incompleta" | "entrega_incompleta" => "incomplete",
        "otra" | "otro" => "other",
        _ => UNCLASSIFIED,
    };
    alias.into()
}

/// Etiqueta legible de una causa.
pub fn cause_label(key: &str) -> &'static str {
    CAUSES
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, l)| *l)
        .unwrap_or("Sin clasificar")
}

/// Lista de causas para un prompt: `ambiguous_criteria | missing_context | …`.
pub fn causes_for_prompt() -> String {
    CAUSES.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(" | ")
}

/// Separa la causa del motivo de un veredicto de QA: `[failing_tests] — falta el test` devuelve
/// (`failing_tests`, `falta el test`). Sin causa entre corchetes, la causa queda sin clasificar.
pub fn split_cause(reason: &str) -> (String, String) {
    let r = reason.trim();
    if let Some(rest) = r.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let cause = normalize_cause(&rest[..end]);
            let tail = rest[end + 1..]
                .trim_start_matches(|c: char| c == '—' || c == '-' || c == ':' || c.is_whitespace())
                .trim();
            return (cause, if tail.is_empty() { "sin motivo".into() } else { tail.to_string() });
        }
    }
    (UNCLASSIFIED.into(), r.to_string())
}

/// Registra un rechazo. El proyecto, el sprint y el agente asignado se toman de la historia.
pub async fn record_rework(pool: &SqlitePool, story_id: &str, source: &str, cause: &str, reason: &str, actor_id: Option<&str>) {
    let story: Option<(String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT project_id, sprint_id, assigned_agent_id FROM stories WHERE id = ?")
            .bind(story_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    let Some((project_id, sprint_id, agent_id)) = story else {
        warn!("[Retro] No existe la historia {} para registrar su retrabajo", story_id);
        return;
    };
    let cause = if cause == UNCLASSIFIED || CAUSES.iter().any(|(k, _)| *k == cause) {
        cause.to_string()
    } else {
        normalize_cause(cause)
    };
    let reason: String = reason.chars().take(2000).collect();
    let id = format!("rw-{}", uuid::Uuid::new_v4());
    if let Err(e) = sqlx::query(
        "INSERT INTO rework_events (id, project_id, sprint_id, story_id, source, cause, reason, actor_id, agent_id)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&project_id)
    .bind(&sprint_id)
    .bind(story_id)
    .bind(source)
    .bind(&cause)
    .bind(&reason)
    .bind(actor_id)
    .bind(&agent_id)
    .execute(pool)
    .await
    {
        warn!("[Retro] No se pudo registrar el retrabajo de {}: {}", story_id, e);
    }
}

#[cfg(test)]
pub(crate) async fn test_db() -> SqlitePool {
    let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::query("PRAGMA foreign_keys = OFF;").execute(&pool).await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    pool
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn causes_are_normalized() {
        assert_eq!(normalize_cause("failing_tests"), "failing_tests");
        assert_eq!(normalize_cause("[Criterio ambiguo]"), "ambiguous_criteria");
        assert_eq!(normalize_cause("Regresión"), "regression");
        assert_eq!(normalize_cause("patron-arquitectura"), "architecture_pattern");
        assert_eq!(normalize_cause("algo raro"), UNCLASSIFIED);
        assert_eq!(normalize_cause(""), UNCLASSIFIED);
        assert_eq!(cause_label("incomplete"), "Entrega incompleta");
        assert_eq!(cause_label(UNCLASSIFIED), "Sin clasificar");
    }

    #[test]
    fn qa_reason_carries_its_cause() {
        let v = crate::runner::git_flow::parse_qa_verdict("informe\nVEREDICTO: RECHAZADA [failing_tests] — falta el test de 049\n");
        let Some(crate::runner::git_flow::QaVerdict::Rejected(reason)) = v else { panic!("esperaba rechazo") };
        assert_eq!(split_cause(&reason), ("failing_tests".into(), "falta el test de 049".into()));
        assert_eq!(split_cause("[Criterio ambiguo]: no dice qué pasa con 0"), ("ambiguous_criteria".into(), "no dice qué pasa con 0".into()));
        assert_eq!(split_cause("falta el test"), (UNCLASSIFIED.into(), "falta el test".into()));
    }

    #[tokio::test]
    async fn rework_takes_project_sprint_and_agent_from_the_story() {
        let pool = test_db().await;
        sqlx::query("INSERT INTO stories (id, project_id, sprint_id, title, status, assigned_agent_id) VALUES ('s1','p1','sp1','S','qa','agent-dev')")
            .execute(&pool)
            .await
            .unwrap();
        record_rework(&pool, "s1", "qa", "Prueba fallida", "no compila", Some("agent-qa")).await;
        record_rework(&pool, "no-existe", "qa", "other", "x", None).await;
        let rows: Vec<(String, Option<String>, String, String, Option<String>, Option<String>)> =
            sqlx::query_as("SELECT project_id, sprint_id, source, cause, actor_id, agent_id FROM rework_events").fetch_all(&pool).await.unwrap();
        assert_eq!(
            rows,
            vec![("p1".into(), Some("sp1".into()), "qa".into(), "failing_tests".into(), Some("agent-qa".into()), Some("agent-dev".into()))]
        );
    }
}
