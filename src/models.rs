//! Modèles de données partagés entre MQTT, PostgreSQL et l'API REST.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Top-level TTN v3 MQTT uplink message (`v3/+/devices/+/up`).
#[derive(Debug, Deserialize)]
pub struct TtnUplink {
    pub end_device_ids: EndDeviceIds,
    pub received_at: DateTime<Utc>,
    pub uplink_message: UplinkMessage,
}

#[derive(Debug, Deserialize)]
pub struct EndDeviceIds {
    pub device_id: String,
}

#[derive(Debug, Deserialize)]
pub struct UplinkMessage {
    /// Absent when no payload formatter is configured on TTN.
    pub decoded_payload: Option<Value>,
}

/// Accepts both direct MQTT uplinks and TTN Storage Integration `{"result": ...}` wrappers.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum TtnEnvelope {
    Wrapped { result: TtnUplink },
    Direct(TtnUplink),
}

impl TtnUplink {
    pub fn from_slice(raw: &[u8]) -> Result<Self, serde_json::Error> {
        match serde_json::from_slice::<TtnEnvelope>(raw)? {
            TtnEnvelope::Wrapped { result } => Ok(result),
            TtnEnvelope::Direct(uplink) => Ok(uplink),
        }
    }
}

/// Sensor measurement stored in PostgreSQL and returned by the REST API.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Measurement {
    pub device_id: String,
    pub received_at: DateTime<Utc>,
    pub payload: Value,
}

/// Query parameters for `GET /api/devices/{device_id}/history`.
#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub limit: Option<i64>,
}

/// Query parameters for `GET /api/devices/{device_id}/series`.
#[derive(Debug, Deserialize)]
pub struct SeriesQuery {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub bucket: Option<String>,
}

/// Supported aggregation bucket sizes for `/api/devices/{device_id}/series`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesBucket {
    ThirtyMin,
    OneHour,
    SixHours,
    OneDay,
}

impl SeriesBucket {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.unwrap_or("1h") {
            "30m" | "30min" => Ok(Self::ThirtyMin),
            "1h" | "hour" => Ok(Self::OneHour),
            "6h" => Ok(Self::SixHours),
            "1d" | "day" => Ok(Self::OneDay),
            other => Err(format!("invalid bucket '{other}' (expected 30m|1h|6h|1d)")),
        }
    }
}

/// Compact aggregated point shared between static JSON exports and `/series`.
#[derive(Debug, Serialize, PartialEq)]
pub struct AirPoint {
    pub t: String,
    pub pm25: Option<f64>,
    pub pm10: Option<f64>,
}

const DEFAULT_HISTORY_LIMIT: i64 = 50;
const MAX_HISTORY_LIMIT: i64 = 1000;

impl HistoryQuery {
    /// Returns a bounded row limit in `1..=1000`, defaulting to 50.
    pub fn resolved_limit(&self) -> i64 {
        self.limit
            .unwrap_or(DEFAULT_HISTORY_LIMIT)
            .clamp(1, MAX_HISTORY_LIMIT)
    }
}
