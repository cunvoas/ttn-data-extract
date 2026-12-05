use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{Error, PgPool, postgres::PgPoolOptions};

use crate::models::Measurement;

pub const MIGRATION_SQL: &str = include_str!("../sql/02_schema.sql");

const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const ACQUIRE_TIMEOUT_SECS: u64 = 5;

/// Creates a PostgreSQL connection pool with automatic reconnection.
pub async fn connect(database_url: &str) -> Result<PgPool, Error> {
    PgPoolOptions::new()
        .max_connections(DEFAULT_MAX_CONNECTIONS)
        .acquire_timeout(Duration::from_secs(ACQUIRE_TIMEOUT_SECS))
        .connect(database_url)
        .await
}

/// Runs the idempotent schema migration at startup.
pub async fn migrate(pool: &PgPool) -> Result<(), Error> {
    sqlx::raw_sql(MIGRATION_SQL).execute(pool).await.map(|_| ())
}

/// Verifies database connectivity for the `/health` endpoint.
pub async fn health_check(pool: &PgPool) -> Result<(), Error> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .map(|_| ())
}

/// Inserts a single LoRaWAN uplink measurement.
pub async fn insert_measurement(
    pool: &PgPool,
    device_id: &str,
    received_at: DateTime<Utc>,
    payload: &Value,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO measurements (device_id, received_at, payload) VALUES ($1, $2, $3)")
        .bind(device_id)
        .bind(received_at)
        .bind(payload)
        .execute(pool)
        .await
        .map(|_| ())
}

/// Returns all distinct `device_id` values sorted alphabetically.
pub async fn list_devices(pool: &PgPool) -> Result<Vec<String>, Error> {
    sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT device_id FROM measurements ORDER BY device_id ASC",
    )
    .fetch_all(pool)
    .await
}

/// Returns the most recent measurement for a given device, if any.
pub async fn latest_measurement(
    pool: &PgPool,
    device_id: &str,
) -> Result<Option<Measurement>, Error> {
    sqlx::query_as::<_, Measurement>(
        "SELECT device_id, received_at, payload
         FROM measurements
         WHERE device_id = $1
         ORDER BY received_at DESC
         LIMIT 1",
    )
    .bind(device_id)
    .fetch_optional(pool)
    .await
}

/// Returns up to `limit` most recent measurements for a given device.
pub async fn device_history(
    pool: &PgPool,
    device_id: &str,
    limit: i64,
) -> Result<Vec<Measurement>, Error> {
    sqlx::query_as::<_, Measurement>(
        "SELECT device_id, received_at, payload
         FROM measurements
         WHERE device_id = $1
         ORDER BY received_at DESC
         LIMIT $2",
    )
    .bind(device_id)
    .bind(limit)
    .fetch_all(pool)
    .await
}
