//! Point d'entrée du microservice `ttn-data-extract` :
//! charge la configuration, applique les migrations SQL, démarre le worker MQTT
//! en tâche de fond Tokio puis expose l'API REST `actix-web`.

use std::env;
use std::error::Error;

use actix_web::{App, HttpServer, web};
use ttn_data_extract::mqtt::MqttConfig;
use ttn_data_extract::{api, db, mqtt};

const DEFAULT_TTN_PORT: u16 = 8883;
const DEFAULT_API_PORT: u16 = 8080;

struct AppConfig {
    mqtt: MqttConfig,
    database_url: String,
    api_port: u16,
}

impl AppConfig {
    fn from_env() -> Result<Self, Box<dyn Error>> {
        let broker = required_env("TTN_BROKER")?;
        let app_id = required_env("TTN_APP_ID")?;
        let api_key = required_env("TTN_API_KEY")?;
        let database_url = required_env("DATABASE_URL")?;

        let port = optional_port("TTN_PORT", DEFAULT_TTN_PORT)?;
        let api_port = optional_port("API_PORT", DEFAULT_API_PORT)?;

        Ok(Self {
            mqtt: MqttConfig {
                broker,
                port,
                app_id,
                api_key,
            },
            database_url,
            api_port,
        })
    }
}

fn required_env(key: &str) -> Result<String, Box<dyn Error>> {
    match env::var(key) {
        Ok(val) if !val.trim().is_empty() => Ok(val),
        _ => Err(format!("missing required environment variable: {key}").into()),
    }
}

fn optional_port(key: &str, default: u16) -> Result<u16, Box<dyn Error>> {
    match env::var(key) {
        Ok(val) if !val.trim().is_empty() => val
            .parse::<u16>()
            .map_err(|err| format!("invalid port in {key} ({val}): {err}").into()),
        _ => Ok(default),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = AppConfig::from_env()?;

    let db_pool = db::connect(&config.database_url).await?;
    db::migrate(&db_pool).await?;
    eprintln!("[db] Pool connected and migrations applied");

    // PgPool est basé sur Arc en interne : clone peu coûteux partagé entre MQTT et HTTP.
    let mqtt_db = db_pool.clone();
    tokio::spawn(async move {
        mqtt::run_worker(config.mqtt, mqtt_db).await;
    });

    let bind_addr = ("0.0.0.0", config.api_port);
    eprintln!("[api] Listening on http://{}:{}", bind_addr.0, bind_addr.1);

    let db_data = web::Data::new(db_pool);
    HttpServer::new(move || {
        App::new()
            .app_data(db_data.clone())
            .configure(api::configure)
    })
    .bind(bind_addr)?
    .run()
    .await?;

    Ok(())
}
