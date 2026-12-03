pub mod models;
pub mod repo;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::str::FromStr;
use tracing::info;

pub async fn init_db(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    // Configure SQLite with WAL mode, foreign keys, and busy timeout
    let connection_options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_millis(5000));

    let pool = SqlitePoolOptions::new()
        .max_connections(10)
        .connect_with(connection_options)
        .await?;

    // Run migrations with foreign keys temporarily disabled during schema evolution
    sqlx::query("PRAGMA foreign_keys = OFF;")
        .execute(&pool)
        .await?;

    info!("Running database migrations...");
    sqlx::migrate!("./migrations").run(&pool).await?;
    info!("Database migrations applied successfully.");

    // Re-enable foreign keys for runtime integrity
    sqlx::query("PRAGMA foreign_keys = ON;")
        .execute(&pool)
        .await?;

    // Seed initial demo data if database is empty
    repo::seed_initial_data(&pool).await?;

    Ok(pool)
}
