use std::env;

use actix_web::{App, http::StatusCode, test, web};
use chrono::{TimeZone, Utc};
use serde_json::{Value, json};
use ttn_data_extract::{api, db};

/// Tests d'intégration PostgreSQL (`sqlx::PgPool`) + API REST.
/// Exécuter avec une base prête :
///   DATABASE_URL=postgres://ttn_user:change_me@localhost:5432/ttn_db cargo test --test api_db_test -- --ignored
#[actix_web::test]
#[ignore = "requires a running PostgreSQL instance via DATABASE_URL"]
async fn end_to_end_db_and_api_routes() {
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = db::connect(&database_url)
        .await
        .expect("connect to PostgreSQL pool");
    db::migrate(&pool).await.expect("run schema migration");

    let device_id = "test-v2-arduino-sensor";
    sqlx::query("DELETE FROM measurements WHERE device_id = $1")
        .bind(device_id)
        .execute(&pool)
        .await
        .expect("cleanup previous test rows");

    let t1 = Utc.with_ymd_and_hms(2026, 12, 1, 9, 13, 55).unwrap();
    let t2 = Utc.with_ymd_and_hms(2026, 12, 1, 9, 21, 23).unwrap();

    db::insert_measurement(
        &pool,
        device_id,
        t1,
        &json!({ "temperature": 6.07, "humidity": 73.6, "pm10": 7.69, "pm2_5": 9.42 }),
    )
    .await
    .expect("insert t1");

    db::insert_measurement(
        &pool,
        device_id,
        t2,
        &json!({ "temperature": 6.23, "humidity": 72.98, "pm10": 7.63, "pm2_5": 9.51 }),
    )
    .await
    .expect("insert t2");

    let app = test::init_service(
        App::new()
            .app_data(web::Data::new(pool.clone()))
            .configure(api::configure),
    )
    .await;

    // GET /health
    let req = test::TestRequest::get().uri("/health").to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);

    // GET /api/devices
    let req = test::TestRequest::get().uri("/api/devices").to_request();
    let devices: Vec<String> = test::call_and_read_body_json(&app, req).await;
    assert!(devices.contains(&device_id.to_string()));

    // GET /api/devices/{id}/latest
    let req = test::TestRequest::get()
        .uri(&format!("/api/devices/{device_id}/latest"))
        .to_request();
    let latest: Value = test::call_and_read_body_json(&app, req).await;
    assert_eq!(latest["device_id"], device_id);
    assert_eq!(latest["payload"]["temperature"], 6.23);

    // GET /api/devices/{unknown}/latest -> 404
    let req = test::TestRequest::get()
        .uri("/api/devices/does-not-exist/latest")
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // GET /api/devices/{id}/history?limit=1
    let req = test::TestRequest::get()
        .uri(&format!("/api/devices/{device_id}/history?limit=1"))
        .to_request();
    let history: Vec<Value> = test::call_and_read_body_json(&app, req).await;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0]["payload"]["pm2_5"], 9.51);

    // GET /api/devices/{id}/series?from=...&to=...&bucket=30m
    let req = test::TestRequest::get()
        .uri(&format!(
            "/api/devices/{device_id}/series?from=2026-12-01T09:00:00Z&to=2026-12-01T10:00:00Z&bucket=30m"
        ))
        .to_request();
    let series: Vec<Value> = test::call_and_read_body_json(&app, req).await;
    assert_eq!(series.len(), 1);
    assert_eq!(series[0]["t"], "2026-12-01T09:00:00Z");
    assert_eq!(series[0]["pm25"], 9.5);
    assert_eq!(series[0]["pm10"], 7.7);

    // GET /api/devices/{id}/series with invalid bucket -> 400
    let req = test::TestRequest::get()
        .uri(&format!(
            "/api/devices/{device_id}/series?from=2026-12-01T09:00:00Z&to=2026-12-01T10:00:00Z&bucket=invalid"
        ))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    sqlx::query("DELETE FROM measurements WHERE device_id = $1")
        .bind(device_id)
        .execute(&pool)
        .await
        .expect("cleanup test rows");
}
