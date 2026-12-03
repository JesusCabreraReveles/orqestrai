//! Entregables de producto por sprint: lo que el PO evalúa en la Sprint Review.
//!
//! GET    /api/sprints/{sprint_id}/deliverables
//! POST   /api/sprints/{sprint_id}/deliverables
//! PUT    /api/deliverables/{id}
//! DELETE /api/deliverables/{id}

use crate::api::handlers::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Deliverable {
    pub id: String,
    pub project_id: String,
    pub sprint_id: String,
    pub number: i64,
    pub title: String,
    pub icon_type: String,
    pub tag: String,
    pub what_to_evaluate: String,
    pub test_instruction: String,
    pub expected_outcome: String,
    pub linked_story_ids: Vec<String>,
    pub technical_titles: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct DeliverableInput {
    pub number: Option<i64>,
    pub title: String,
    pub icon_type: Option<String>,
    pub tag: Option<String>,
    pub what_to_evaluate: Option<String>,
    pub test_instruction: Option<String>,
    pub expected_outcome: Option<String>,
    pub linked_story_ids: Option<Vec<String>>,
    pub technical_titles: Option<Vec<String>>,
}

type Row = (String, String, String, i64, String, String, String, String, String, String, String, String);

const SELECT: &str = "SELECT id, project_id, sprint_id, number, title, icon_type, tag, what_to_evaluate, \
                      test_instruction, expected_outcome, linked_story_ids, technical_titles FROM sprint_deliverables";

fn from_row(r: Row) -> Deliverable {
    Deliverable {
        id: r.0,
        project_id: r.1,
        sprint_id: r.2,
        number: r.3,
        title: r.4,
        icon_type: r.5,
        tag: r.6,
        what_to_evaluate: r.7,
        test_instruction: r.8,
        expected_outcome: r.9,
        linked_story_ids: serde_json::from_str(&r.10).unwrap_or_default(),
        technical_titles: serde_json::from_str(&r.11).unwrap_or_default(),
    }
}

fn normalize_icon(icon: Option<String>) -> String {
    match icon.as_deref() {
        Some(i @ ("voice" | "bargein" | "memory" | "generic")) => i.to_string(),
        _ => "generic".to_string(),
    }
}

pub async fn list_for_sprint(pool: &SqlitePool, sprint_id: &str) -> Result<Vec<Deliverable>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(&format!("{SELECT} WHERE sprint_id = ? ORDER BY number, created_at"))
        .bind(sprint_id)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(from_row).collect())
}

async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Deliverable>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(&format!("{SELECT} WHERE id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(from_row))
}

pub async fn create(pool: &SqlitePool, sprint_id: &str, input: DeliverableInput) -> Result<Option<Deliverable>, sqlx::Error> {
    let project_id: Option<(String,)> = sqlx::query_as("SELECT project_id FROM sprints WHERE id = ?")
        .bind(sprint_id)
        .fetch_optional(pool)
        .await?;
    let Some((project_id,)) = project_id else { return Ok(None) };

    let number = match input.number {
        Some(n) => n,
        None => {
            let (max,): (Option<i64>,) = sqlx::query_as("SELECT MAX(number) FROM sprint_deliverables WHERE sprint_id = ?")
                .bind(sprint_id)
                .fetch_one(pool)
                .await?;
            max.unwrap_or(0) + 1
        }
    };
    let id = format!("deliv-{}", &Uuid::new_v4().to_string()[..8]);
    sqlx::query(
        "INSERT INTO sprint_deliverables (id, project_id, sprint_id, number, title, icon_type, tag, what_to_evaluate, \
         test_instruction, expected_outcome, linked_story_ids, technical_titles) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&project_id)
    .bind(sprint_id)
    .bind(number)
    .bind(input.title.trim())
    .bind(normalize_icon(input.icon_type))
    .bind(input.tag.unwrap_or_default())
    .bind(input.what_to_evaluate.unwrap_or_default())
    .bind(input.test_instruction.unwrap_or_default())
    .bind(input.expected_outcome.unwrap_or_default())
    .bind(serde_json::to_string(&input.linked_story_ids.unwrap_or_default()).unwrap_or_else(|_| "[]".into()))
    .bind(serde_json::to_string(&input.technical_titles.unwrap_or_default()).unwrap_or_else(|_| "[]".into()))
    .execute(pool)
    .await?;
    get(pool, &id).await
}

pub async fn update(pool: &SqlitePool, id: &str, input: DeliverableInput) -> Result<Option<Deliverable>, sqlx::Error> {
    let Some(current) = get(pool, id).await? else { return Ok(None) };
    sqlx::query(
        "UPDATE sprint_deliverables SET number = ?, title = ?, icon_type = ?, tag = ?, what_to_evaluate = ?, \
         test_instruction = ?, expected_outcome = ?, linked_story_ids = ?, technical_titles = ?, \
         updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(input.number.unwrap_or(current.number))
    .bind(input.title.trim())
    .bind(normalize_icon(input.icon_type.or(Some(current.icon_type))))
    .bind(input.tag.unwrap_or(current.tag))
    .bind(input.what_to_evaluate.unwrap_or(current.what_to_evaluate))
    .bind(input.test_instruction.unwrap_or(current.test_instruction))
    .bind(input.expected_outcome.unwrap_or(current.expected_outcome))
    .bind(serde_json::to_string(&input.linked_story_ids.unwrap_or(current.linked_story_ids)).unwrap_or_else(|_| "[]".into()))
    .bind(serde_json::to_string(&input.technical_titles.unwrap_or(current.technical_titles)).unwrap_or_else(|_| "[]".into()))
    .bind(id)
    .execute(pool)
    .await?;
    get(pool, id).await
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM sprint_deliverables WHERE id = ?").bind(id).execute(pool).await?;
    Ok(res.rows_affected() > 0)
}

// ---------------------------------------------------------------- handlers

fn internal(e: sqlx::Error) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

fn validate(input: &DeliverableInput) -> Result<(), (StatusCode, String)> {
    if input.title.trim().is_empty() {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "El título es obligatorio".into()));
    }
    Ok(())
}

pub async fn list_handler(
    State(state): State<Arc<AppState>>,
    Path(sprint_id): Path<String>,
) -> Result<Json<Vec<Deliverable>>, (StatusCode, String)> {
    list_for_sprint(&state.db, &sprint_id).await.map(Json).map_err(internal)
}

pub async fn create_handler(
    State(state): State<Arc<AppState>>,
    Path(sprint_id): Path<String>,
    Json(input): Json<DeliverableInput>,
) -> Result<(StatusCode, Json<Deliverable>), (StatusCode, String)> {
    validate(&input)?;
    match create(&state.db, &sprint_id, input).await.map_err(internal)? {
        Some(d) => Ok((StatusCode::CREATED, Json(d))),
        None => Err((StatusCode::NOT_FOUND, format!("Sprint {} no existe", sprint_id))),
    }
}

pub async fn update_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(input): Json<DeliverableInput>,
) -> Result<Json<Deliverable>, (StatusCode, String)> {
    validate(&input)?;
    update(&state.db, &id, input)
        .await
        .map_err(internal)?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, format!("Entregable {} no existe", id)))
}

pub async fn delete_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    if delete(&state.db, &id).await.map_err(internal)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err((StatusCode::NOT_FOUND, format!("Entregable {} no existe", id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        sqlx::query("INSERT INTO projects (id, name, slug) VALUES ('p1', 'P1', 'p1')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO sprints (id, project_id, name) VALUES ('s1', 'p1', 'Sprint 1')").execute(&pool).await.unwrap();
        pool
    }

    fn input(title: &str) -> DeliverableInput {
        DeliverableInput {
            number: None,
            title: title.into(),
            icon_type: Some("rocket".into()),
            tag: None,
            what_to_evaluate: Some("Qué".into()),
            test_instruction: None,
            expected_outcome: None,
            linked_story_ids: Some(vec!["st-1".into()]),
            technical_titles: None,
        }
    }

    #[tokio::test]
    async fn crud_roundtrip() {
        let pool = pool().await;
        let a = create(&pool, "s1", input("A")).await.unwrap().unwrap();
        let b = create(&pool, "s1", input("B")).await.unwrap().unwrap();
        assert_eq!((a.number, b.number), (1, 2), "numeración automática");
        assert_eq!(a.icon_type, "generic", "icono desconocido se normaliza");
        assert_eq!(a.project_id, "p1");
        assert_eq!(a.linked_story_ids, vec!["st-1".to_string()]);

        let mut upd = input("A2");
        upd.number = Some(5);
        let a2 = update(&pool, &a.id, upd).await.unwrap().unwrap();
        assert_eq!((a2.title.as_str(), a2.number), ("A2", 5));

        let list = list_for_sprint(&pool, "s1").await.unwrap();
        assert_eq!(list.iter().map(|d| d.title.as_str()).collect::<Vec<_>>(), vec!["B", "A2"]);

        assert!(delete(&pool, &b.id).await.unwrap());
        assert!(!delete(&pool, &b.id).await.unwrap());
        assert_eq!(list_for_sprint(&pool, "s1").await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn unknown_sprint_is_none() {
        let pool = pool().await;
        assert!(create(&pool, "nope", input("X")).await.unwrap().is_none());
    }
}
