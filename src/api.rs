use actix_web::{HttpResponse, Responder, get, web};
use serde_json::json;
use sqlx::PgPool;

use crate::db;
use crate::models::HistoryQuery;

/// Registers all HTTP routes on the Actix service config.
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(health)
        .service(list_devices)
        .service(latest_measurement)
        .service(device_history);
}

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

#[get("/api/devices/{device_id}/history")]
async fn device_history(
    db_client: web::Data<PgPool>,
    device_id: web::Path<String>,
    query: web::Query<HistoryQuery>,
) -> impl Responder {
    let limit = query.resolved_limit();
    match db::device_history(&db_client, &device_id, limit).await {
        Ok(measurements) => HttpResponse::Ok().json(measurements),
        Err(err) => {
            eprintln!("[api] Failed to fetch history for {device_id}: {err}");
            HttpResponse::InternalServerError().json(json!({ "error": "database error" }))
        }
    }
}
