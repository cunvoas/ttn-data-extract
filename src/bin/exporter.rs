use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use sqlx::{PgPool, postgres::PgPoolOptions};

const DEFAULT_OUTPUT_DIR: &str = "frontend-vue/public/data";

#[derive(Debug, sqlx::FromRow)]
struct RawBucket {
    bucket: DateTime<Utc>,
    pm25: Option<f64>,
    pm10: Option<f64>,
}

/// Compact JSON point emitted to `30min.json`, `daily.json` and `weekly.json`.
#[derive(Debug, Serialize, PartialEq)]
struct AirPoint {
    t: String,
    pm25: Option<f64>,
    pm10: Option<f64>,
}

impl From<RawBucket> for AirPoint {
    fn from(row: RawBucket) -> Self {
        Self {
            t: row.bucket.to_rfc3339_opts(SecondsFormat::Secs, true),
            pm25: row.pm25.map(round1),
            pm10: row.pm10.map(round1),
        }
    }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

const SQL_30MIN: &str = r#"
SELECT
    date_bin('30 minutes', received_at, TIMESTAMPTZ '2000-01-01 00:00:00+00') AS bucket,
    AVG((payload->>'pm2_5')::DOUBLE PRECISION) FILTER (WHERE payload ? 'pm2_5') AS pm25,
    AVG((payload->>'pm10')::DOUBLE PRECISION)  FILTER (WHERE payload ? 'pm10')  AS pm10
FROM measurements
WHERE received_at >= NOW() - INTERVAL '48 hours'
  AND ($1::TEXT IS NULL OR device_id = $1)
GROUP BY bucket
ORDER BY bucket ASC
"#;

const SQL_DAILY: &str = r#"
SELECT
    date_trunc('day', received_at AT TIME ZONE 'UTC') AT TIME ZONE 'UTC' AS bucket,
    AVG((payload->>'pm2_5')::DOUBLE PRECISION) FILTER (WHERE payload ? 'pm2_5') AS pm25,
    AVG((payload->>'pm10')::DOUBLE PRECISION)  FILTER (WHERE payload ? 'pm10')  AS pm10
FROM measurements
WHERE received_at >= NOW() - INTERVAL '12 months'
  AND ($1::TEXT IS NULL OR device_id = $1)
GROUP BY bucket
ORDER BY bucket ASC
"#;

const SQL_WEEKLY: &str = r#"
SELECT
    date_trunc('week', received_at AT TIME ZONE 'UTC') AT TIME ZONE 'UTC' AS bucket,
    AVG((payload->>'pm2_5')::DOUBLE PRECISION) FILTER (WHERE payload ? 'pm2_5') AS pm25,
    AVG((payload->>'pm10')::DOUBLE PRECISION)  FILTER (WHERE payload ? 'pm10')  AS pm10
FROM measurements
WHERE ($1::TEXT IS NULL OR device_id = $1)
GROUP BY bucket
ORDER BY bucket ASC
"#;

async fn export_resolution(
    pool: &PgPool,
    sql: &'static str,
    device_id: Option<&str>,
    output_path: &Path,
) -> Result<usize, Box<dyn Error>> {
    let rows = sqlx::query_as::<_, RawBucket>(sql)
        .bind(device_id)
        .fetch_all(pool)
        .await?;

    let points: Vec<AirPoint> = rows.into_iter().map(AirPoint::from).collect();
    let count = points.len();
    let json = serde_json::to_string(&points)?;
    fs::write(output_path, json)?;
    Ok(count)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let database_url = env::var("DATABASE_URL")
        .map_err(|_| "missing required environment variable: DATABASE_URL")?;
    let output_dir = PathBuf::from(
        env::var("OUTPUT_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_OUTPUT_DIR.to_string()),
    );
    let device_id = env::var("DEVICE_ID").ok().filter(|v| !v.trim().is_empty());

    fs::create_dir_all(&output_dir)?;

    let pool = PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&database_url)
        .await?;

    let targets = [
        ("30min.json", SQL_30MIN),
        ("daily.json", SQL_DAILY),
        ("weekly.json", SQL_WEEKLY),
    ];

    for (filename, sql) in targets {
        let path = output_dir.join(filename);
        let count = export_resolution(&pool, sql, device_id.as_deref(), &path).await?;
        eprintln!("[exporter] Wrote {count} points to {}", path.display());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn formats_compact_air_point() {
        let bucket = Utc.with_ymd_and_hms(2025, 1, 15, 12, 0, 0).unwrap();
        let point = AirPoint::from(RawBucket {
            bucket,
            pm25: Some(14.24),
            pm10: Some(23.76),
        });

        let json = serde_json::to_string(&point).expect("serialize point");
        assert_eq!(
            json,
            r#"{"t":"2025-01-15T12:00:00Z","pm25":14.2,"pm10":23.8}"#
        );
    }
}
