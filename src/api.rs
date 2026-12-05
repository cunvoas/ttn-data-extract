//! Routes HTTP REST (`actix-web`) exposant l'état du service et les mesures PostgreSQL.

use actix_web::{HttpResponse, Responder, get, web};
use serde_json::json;
use sqlx::PgPool;

use crate::db;
use crate::models::{HistoryQuery, SeriesBucket, SeriesQuery};

/// Registers all HTTP routes on the Actix service config.
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(health)
        .service(list_devices)
        .service(latest_measurement)
        .service(device_history)
        .service(device_series);
}

/// `GET /health` : vérifie que le serveur HTTP et PostgreSQL répondent.
#[get("/health")]
async fn health(db_client: web::Data<PgPool>) -> impl Responder {
    match db::health_check(&db_client).await {
        Ok(()) => HttpResponse::Ok().json(json!({ "status": "ok", "database": "up" })),
        Err(err) => {
            eprintln!("[api] Health check DB failure: {err}");
            HttpResponse::ServiceUnavailable()
                .json(json!({ "status": "degraded", "database": "down" }))
        }
    }
}

/// `GET /api/devices` : liste tous les `device_id` distincts enregistrés.
#[get("/api/devices")]
async fn list_devices(db_client: web::Data<PgPool>) -> impl Responder {
    match db::list_devices(&db_client).await {
        Ok(devices) => HttpResponse::Ok().json(devices),
        Err(err) => {
            eprintln!("[api] Failed to list devices: {err}");
            HttpResponse::InternalServerError().json(json!({ "error": "database error" }))
        }
    }
}

/// `GET /api/devices/{device_id}/latest` : dernière mesure connue pour un capteur (404 si absent).
#[get("/api/devices/{device_id}/latest")]
async fn latest_measurement(
    db_client: web::Data<PgPool>,
    device_id: web::Path<String>,
) -> impl Responder {
    match db::latest_measurement(&db_client, &device_id).await {
        Ok(Some(measurement)) => HttpResponse::Ok().json(measurement),
        Ok(None) => HttpResponse::NotFound().json(json!({ "error": "device not found" })),
        Err(err) => {
            eprintln!("[api] Failed to fetch latest for {device_id}: {err}");
            HttpResponse::InternalServerError().json(json!({ "error": "database error" }))
        }
    }
}

/// `GET /api/devices/{device_id}/history?limit=50` : historique brut récent (borné dans `1..=1000`).
#[get("/api/devices/{device_id}/history")]
async fn device_history(
    db_client: web::Data<PgPool>,
    device_id: web::Path<String>,
    query: web::Query<HistoryQuery>,
) -> impl Responder {
    let limit = query.resolved_limit();
    match db::device_history(&db_client, &device_id, limit).await {
        Ok(measurements) => HttpResponse::Ok()
            .insert_header(("Access-Control-Allow-Origin", "*"))
            .json(measurements),
        Err(err) => {
            eprintln!("[api] Failed to fetch history for {device_id}: {err}");
            HttpResponse::InternalServerError().json(json!({ "error": "database error" }))
        }
    }
}

/// `GET /api/devices/{device_id}/series?from=...&to=...&bucket=30m|1h|6h|1d` :
/// retourne des moyennes agrégées au même format compact que les JSON statiques.
#[get("/api/devices/{device_id}/series")]
async fn device_series(
    db_client: web::Data<PgPool>,
    device_id: web::Path<String>,
    query: web::Query<SeriesQuery>,
) -> impl Responder {
    if query.from >= query.to {
        return HttpResponse::BadRequest()
            .insert_header(("Access-Control-Allow-Origin", "*"))
            .json(json!({ "error": "'from' must be earlier than 'to'" }));
    }

    let bucket = match SeriesBucket::parse(query.bucket.as_deref()) {
        Ok(b) => b,
        Err(msg) => {
            return HttpResponse::BadRequest()
                .insert_header(("Access-Control-Allow-Origin", "*"))
                .json(json!({ "error": msg }));
        }
    };

    match db::device_series(&db_client, &device_id, query.from, query.to, bucket).await {
        Ok(points) => HttpResponse::Ok()
            .insert_header(("Access-Control-Allow-Origin", "*"))
            .json(points),
        Err(err) => {
            eprintln!("[api] Failed to fetch series for {device_id}: {err}");
            HttpResponse::InternalServerError()
                .insert_header(("Access-Control-Allow-Origin", "*"))
                .json(json!({ "error": "database error" }))
        }
    }
}
