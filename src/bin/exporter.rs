//! Binaire CLI d'export JSON partitionné par périodes calendaires fixes
//! (`week`, `month`, `quarter`, `year`) + manifeste `index.json` pour `frontend-vue`.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, SecondsFormat, TimeZone, Utc, Weekday};
use log::{info, warn};
use log4rs::{
    Config,
    append::console::ConsoleAppender,
    config::{Appender, Root},
    encode::pattern::PatternEncoder,
};
use serde::Serialize;
use sqlx::{PgPool, postgres::PgPoolOptions};

const DEFAULT_OUTPUT_DIR: &str = "frontend-vue/public/data";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Current,
    Backfill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PeriodKind {
    Week,
    Month,
    Quarter,
    Year,
}

impl PeriodKind {
    const ALL: [Self; 4] = [Self::Week, Self::Month, Self::Quarter, Self::Year];

    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "week" => Ok(Self::Week),
            "month" => Ok(Self::Month),
            "quarter" => Ok(Self::Quarter),
            "year" => Ok(Self::Year),
            other => Err(format!(
                "invalid --period '{other}' (expected week|month|quarter|year)"
            )),
        }
    }

    fn dir_name(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Month => "month",
            Self::Quarter => "quarter",
            Self::Year => "year",
        }
    }

    fn sql(self) -> &'static str {
        match self {
            Self::Week => {
                r#"
                SELECT
                    date_bin('30 minutes', received_at, TIMESTAMPTZ '2000-01-01 00:00:00+00') AS bucket,
                    AVG((payload->>'pm2_5')::DOUBLE PRECISION) FILTER (WHERE payload ? 'pm2_5') AS pm25,
                    AVG((payload->>'pm10')::DOUBLE PRECISION)  FILTER (WHERE payload ? 'pm10')  AS pm10
                FROM measurements
                WHERE received_at >= $1 AND received_at < $2
                  AND ($3::TEXT IS NULL OR device_id = $3)
                GROUP BY bucket
                ORDER BY bucket ASC
                "#
            }
            Self::Month => {
                r#"
                SELECT
                    date_trunc('hour', received_at AT TIME ZONE 'UTC') AT TIME ZONE 'UTC' AS bucket,
                    AVG((payload->>'pm2_5')::DOUBLE PRECISION) FILTER (WHERE payload ? 'pm2_5') AS pm25,
                    AVG((payload->>'pm10')::DOUBLE PRECISION)  FILTER (WHERE payload ? 'pm10')  AS pm10
                FROM measurements
                WHERE received_at >= $1 AND received_at < $2
                  AND ($3::TEXT IS NULL OR device_id = $3)
                GROUP BY bucket
                ORDER BY bucket ASC
                "#
            }
            Self::Quarter => {
                r#"
                SELECT
                    date_bin('6 hours', received_at, TIMESTAMPTZ '2000-01-01 00:00:00+00') AS bucket,
                    AVG((payload->>'pm2_5')::DOUBLE PRECISION) FILTER (WHERE payload ? 'pm2_5') AS pm25,
                    AVG((payload->>'pm10')::DOUBLE PRECISION)  FILTER (WHERE payload ? 'pm10')  AS pm10
                FROM measurements
                WHERE received_at >= $1 AND received_at < $2
                  AND ($3::TEXT IS NULL OR device_id = $3)
                GROUP BY bucket
                ORDER BY bucket ASC
                "#
            }
            Self::Year => {
                r#"
                SELECT
                    date_trunc('day', received_at AT TIME ZONE 'UTC') AT TIME ZONE 'UTC' AS bucket,
                    AVG((payload->>'pm2_5')::DOUBLE PRECISION) FILTER (WHERE payload ? 'pm2_5') AS pm25,
                    AVG((payload->>'pm10')::DOUBLE PRECISION)  FILTER (WHERE payload ? 'pm10')  AS pm10
                FROM measurements
                WHERE received_at >= $1 AND received_at < $2
                  AND ($3::TEXT IS NULL OR device_id = $3)
                GROUP BY bucket
                ORDER BY bucket ASC
                "#
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CliArgs {
    mode: Mode,
    period: Option<PeriodKind>,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<CliArgs, String> {
    let mut mode = Mode::Current;
    let mut period = None;
    let mut iter = args.into_iter().skip(1);

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--mode" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "missing value after --mode (current|backfill)".to_string())?;
                mode = match val.as_str() {
                    "current" => Mode::Current,
                    "backfill" => Mode::Backfill,
                    other => {
                        return Err(format!(
                            "invalid --mode '{other}' (expected current|backfill)"
                        ));
                    }
                };
            }
            "--period" => {
                let val = iter.next().ok_or_else(|| {
                    "missing value after --period (week|month|quarter|year)".to_string()
                })?;
                period = Some(PeriodKind::from_str(&val)?);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(CliArgs { mode, period })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Partition {
    kind: PeriodKind,
    id: String,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

impl Partition {
    fn from_datetime(kind: PeriodKind, dt: DateTime<Utc>) -> Option<Self> {
        let date = dt.date_naive();
        match kind {
            PeriodKind::Week => {
                let iso = date.iso_week();
                let start_date = NaiveDate::from_isoywd_opt(iso.year(), iso.week(), Weekday::Mon)?;
                let end_date = start_date + chrono::Days::new(7);
                Some(Self {
                    kind,
                    id: format!("{:04}-W{:02}", iso.year(), iso.week()),
                    start: Utc.from_utc_datetime(&start_date.and_hms_opt(0, 0, 0)?),
                    end: Utc.from_utc_datetime(&end_date.and_hms_opt(0, 0, 0)?),
                })
            }
            PeriodKind::Month => {
                let year = date.year();
                let month = date.month();
                let start_date = NaiveDate::from_ymd_opt(year, month, 1)?;
                let (ny, nm) = if month == 12 {
                    (year + 1, 1)
                } else {
                    (year, month + 1)
                };
                let end_date = NaiveDate::from_ymd_opt(ny, nm, 1)?;
                Some(Self {
                    kind,
                    id: format!("{year:04}-{month:02}"),
                    start: Utc.from_utc_datetime(&start_date.and_hms_opt(0, 0, 0)?),
                    end: Utc.from_utc_datetime(&end_date.and_hms_opt(0, 0, 0)?),
                })
            }
            PeriodKind::Quarter => {
                let year = date.year();
                let q = (date.month() - 1) / 3 + 1;
                let start_month = (q - 1) * 3 + 1;
                let start_date = NaiveDate::from_ymd_opt(year, start_month, 1)?;
                let (ny, nm) = if q == 4 {
                    (year + 1, 1)
                } else {
                    (year, start_month + 3)
                };
                let end_date = NaiveDate::from_ymd_opt(ny, nm, 1)?;
                Some(Self {
                    kind,
                    id: format!("{year:04}-Q{q}"),
                    start: Utc.from_utc_datetime(&start_date.and_hms_opt(0, 0, 0)?),
                    end: Utc.from_utc_datetime(&end_date.and_hms_opt(0, 0, 0)?),
                })
            }
            PeriodKind::Year => {
                let year = date.year();
                let start_date = NaiveDate::from_ymd_opt(year, 1, 1)?;
                let end_date = NaiveDate::from_ymd_opt(year + 1, 1, 1)?;
                Some(Self {
                    kind,
                    id: format!("{year:04}"),
                    start: Utc.from_utc_datetime(&start_date.and_hms_opt(0, 0, 0)?),
                    end: Utc.from_utc_datetime(&end_date.and_hms_opt(0, 0, 0)?),
                })
            }
        }
    }

    fn enumerate(kind: PeriodKind, min_dt: DateTime<Utc>, max_dt: DateTime<Utc>) -> Vec<Self> {
        let mut out = Vec::new();
        let mut cursor = min_dt;
        while cursor <= max_dt {
            let Some(part) = Self::from_datetime(kind, cursor) else {
                break;
            };
            let next_start = part.end;
            out.push(part);
            if next_start <= cursor {
                break;
            }
            cursor = next_start;
        }
        out
    }

    fn relative_path(&self) -> PathBuf {
        PathBuf::from(self.kind.dir_name()).join(format!("{}.json", self.id))
    }
}

fn format_label(kind: PeriodKind, id: &str) -> String {
    match kind {
        PeriodKind::Week => {
            if let Some((y, w)) = id.split_once("-W") {
                return format!("Semaine {} ({y})", w.trim_start_matches('0'));
            }
            id.to_string()
        }
        PeriodKind::Month => {
            const MONTHS_FR: [&str; 12] = [
                "Janvier",
                "Février",
                "Mars",
                "Avril",
                "Mai",
                "Juin",
                "Juillet",
                "Août",
                "Septembre",
                "Octobre",
                "Novembre",
                "Décembre",
            ];
            if let Some((y, m)) = id.split_once('-')
                && let Ok(idx) = m.parse::<usize>()
                && (1..=12).contains(&idx)
            {
                return format!("{} {y}", MONTHS_FR[idx - 1]);
            }
            id.to_string()
        }
        PeriodKind::Quarter => {
            const QUARTERS_FR: [&str; 4] = ["Jan–Mar", "Avr–Juin", "Juil–Sep", "Oct–Déc"];
            if let Some((y, q)) = id.split_once("-Q")
                && let Ok(idx) = q.parse::<usize>()
                && (1..=4).contains(&idx)
            {
                return format!("T{idx} {y} ({})", QUARTERS_FR[idx - 1]);
            }
            id.to_string()
        }
        PeriodKind::Year => format!("Année {id}"),
    }
}

#[derive(Debug, sqlx::FromRow)]
struct RawBucket {
    bucket: DateTime<Utc>,
    pm25: Option<f64>,
    pm10: Option<f64>,
}

/// Compact JSON point emitted to partitioned data files.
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

#[derive(Debug, Serialize, PartialEq, Eq)]
struct PeriodEntry {
    id: String,
    label: String,
    file: String,
}

#[derive(Debug, Serialize)]
struct IndexPeriods {
    week: Vec<PeriodEntry>,
    month: Vec<PeriodEntry>,
    quarter: Vec<PeriodEntry>,
    year: Vec<PeriodEntry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexManifest {
    generated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    device_id: Option<String>,
    periods: IndexPeriods,
}

fn scan_period_entries(
    output_dir: &Path,
    kind: PeriodKind,
) -> Result<Vec<PeriodEntry>, Box<dyn Error>> {
    let dir = output_dir.join(kind.dir_name());
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    for item in fs::read_dir(&dir)? {
        let path = item?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        entries.push(PeriodEntry {
            id: id.to_string(),
            label: format_label(kind, id),
            file: format!("data/{}/{id}.json", kind.dir_name()),
        });
    }

    // Newest first (ISO IDs sort chronologically in lexicographic order).
    entries.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(entries)
}

fn write_index(
    output_dir: &Path,
    device_id: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), Box<dyn Error>> {
    let manifest = IndexManifest {
        generated_at: now.to_rfc3339_opts(SecondsFormat::Secs, true),
        device_id: device_id.map(ToOwned::to_owned),
        periods: IndexPeriods {
            week: scan_period_entries(output_dir, PeriodKind::Week)?,
            month: scan_period_entries(output_dir, PeriodKind::Month)?,
            quarter: scan_period_entries(output_dir, PeriodKind::Quarter)?,
            year: scan_period_entries(output_dir, PeriodKind::Year)?,
        },
    };

    let json = serde_json::to_string_pretty(&manifest)?;
    fs::write(output_dir.join("index.json"), json)?;
    Ok(())
}

async fn export_partition(
    pool: &PgPool,
    partition: &Partition,
    device_id: Option<&str>,
    output_dir: &Path,
) -> Result<usize, Box<dyn Error>> {
    let rows = sqlx::query_as::<_, RawBucket>(partition.kind.sql())
        .bind(partition.start)
        .bind(partition.end)
        .bind(device_id)
        .fetch_all(pool)
        .await?;

    if rows.is_empty() {
        return Ok(0);
    }

    let points: Vec<AirPoint> = rows.into_iter().map(AirPoint::from).collect();
    let count = points.len();
    let full_path = output_dir.join(partition.relative_path());
    if let Some(parent) = full_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&full_path, serde_json::to_string(&points)?)?;
    info!("Wrote {count} points to {}", full_path.display());
    Ok(count)
}

#[derive(Debug, sqlx::FromRow)]
struct TimeBounds {
    min_at: Option<DateTime<Utc>>,
    max_at: Option<DateTime<Utc>>,
}

async fn fetch_time_bounds(
    pool: &PgPool,
    device_id: Option<&str>,
) -> Result<Option<(DateTime<Utc>, DateTime<Utc>)>, sqlx::Error> {
    let bounds = sqlx::query_as::<_, TimeBounds>(
        "SELECT MIN(received_at) AS min_at, MAX(received_at) AS max_at
         FROM measurements
         WHERE ($1::TEXT IS NULL OR device_id = $1)",
    )
    .bind(device_id)
    .fetch_one(pool)
    .await?;

    Ok(bounds.min_at.zip(bounds.max_at))
}

fn init_logging() -> Result<(), Box<dyn Error>> {
    let path = env::var("LOG4RS_CONFIG")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "log4rs.yaml".to_string());

    if Path::new(&path).exists() {
        log4rs::init_file(&path, Default::default())?;
        return Ok(());
    }

    let stdout = ConsoleAppender::builder()
        .encoder(Box::new(PatternEncoder::new(
            "{d(%Y-%m-%dT%H:%M:%S%.3fZ)(utc)} {l:<5} [{t}] {m}{n}",
        )))
        .build();
    let cfg = Config::builder()
        .appender(Appender::builder().build("stdout", Box::new(stdout)))
        .build(
            Root::builder()
                .appender("stdout")
                .build(log::LevelFilter::Info),
        )?;
    log4rs::init_config(cfg)?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    init_logging()?;

    let cli = parse_args(env::args()).map_err(|err| {
        format!(
            "{err}\nUsage: exporter [--mode current|backfill] [--period week|month|quarter|year]"
        )
    })?;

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

    let kinds: Vec<PeriodKind> = match cli.period {
        Some(k) => vec![k],
        None => PeriodKind::ALL.to_vec(),
    };

    let now = Utc::now();

    match cli.mode {
        Mode::Current => {
            for kind in kinds {
                if let Some(partition) = Partition::from_datetime(kind, now) {
                    export_partition(&pool, &partition, device_id.as_deref(), &output_dir).await?;
                }
            }
        }
        Mode::Backfill => {
            let Some((min_dt, max_dt)) = fetch_time_bounds(&pool, device_id.as_deref()).await?
            else {
                warn!("No measurements found in database");
                write_index(&output_dir, device_id.as_deref(), now)?;
                return Ok(());
            };

            for kind in kinds {
                let current_id = Partition::from_datetime(kind, now).map(|p| p.id);
                for partition in Partition::enumerate(kind, min_dt, max_dt) {
                    let full_path = output_dir.join(partition.relative_path());
                    let is_current = current_id.as_deref() == Some(partition.id.as_str());
                    if !is_current && full_path.exists() {
                        continue;
                    }
                    export_partition(&pool, &partition, device_id.as_deref(), &output_dir).await?;
                }
            }
        }
    }

    write_index(&output_dir, device_id.as_deref(), now)?;
    info!("Updated {}", output_dir.join("index.json").display());

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags() {
        let default_args = parse_args(["exporter".to_string()]).expect("default args");
        assert_eq!(
            default_args,
            CliArgs {
                mode: Mode::Current,
                period: None
            }
        );

        let backfill = parse_args([
            "exporter".to_string(),
            "--mode".to_string(),
            "backfill".to_string(),
            "--period".to_string(),
            "quarter".to_string(),
        ])
        .expect("backfill quarter");
        assert_eq!(
            backfill,
            CliArgs {
                mode: Mode::Backfill,
                period: Some(PeriodKind::Quarter)
            }
        );

        assert!(
            parse_args([
                "exporter".to_string(),
                "--mode".to_string(),
                "bad".to_string()
            ])
            .is_err()
        );
        assert!(
            parse_args([
                "exporter".to_string(),
                "--period".to_string(),
                "decade".to_string()
            ])
            .is_err()
        );
    }

    #[test]
    fn builds_calendar_partitions_and_labels() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 5, 22, 0, 0).unwrap();

        let week = Partition::from_datetime(PeriodKind::Week, dt).expect("week");
        assert_eq!(week.id, "2026-W49");
        assert_eq!(
            format_label(PeriodKind::Week, &week.id),
            "Semaine 49 (2026)"
        );

        let month = Partition::from_datetime(PeriodKind::Month, dt).expect("month");
        assert_eq!(month.id, "2026-12");
        assert_eq!(format_label(PeriodKind::Month, &month.id), "Décembre 2026");

        let quarter = Partition::from_datetime(PeriodKind::Quarter, dt).expect("quarter");
        assert_eq!(quarter.id, "2026-Q4");
        assert_eq!(
            format_label(PeriodKind::Quarter, &quarter.id),
            "T4 2026 (Oct–Déc)"
        );

        let year = Partition::from_datetime(PeriodKind::Year, dt).expect("year");
        assert_eq!(year.id, "2026");
        assert_eq!(format_label(PeriodKind::Year, &year.id), "Année 2026");
    }

    #[test]
    fn enumerates_quarters_across_years() {
        let min_dt = Utc.with_ymd_and_hms(2025, 10, 15, 0, 0, 0).unwrap();
        let max_dt = Utc.with_ymd_and_hms(2026, 5, 2, 0, 0, 0).unwrap();
        let ids: Vec<String> = Partition::enumerate(PeriodKind::Quarter, min_dt, max_dt)
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(ids, vec!["2025-Q4", "2026-Q1", "2026-Q2"]);
    }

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
