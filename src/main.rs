//! Point d'entrée du microservice `ttn-data-extract` :
//! charge la configuration, applique les migrations SQL, démarre le worker MQTT
//! en tâche de fond Tokio puis expose l'API REST `actix-web`.

use std::env;
use std::error::Error;

use actix_web::{App, HttpServer, middleware::Logger, web};
use log::{error, info};
use log4rs::{
    Config,
    append::console::ConsoleAppender,
    config::{Appender, Root},
    encode::pattern::PatternEncoder,
};
use ttn_data_extract::mqtt::MqttConfig;
use ttn_data_extract::{api, db, mqtt};

const DEFAULT_TTN_PORT: u16 = 8883;
const DEFAULT_API_PORT: u16 = 8080;
const DEFAULT_LOG4RS_CONFIG: &str = "log4rs.yaml";

/// Initialise `log4rs` depuis `LOG4RS_CONFIG` (défaut `log4rs.yaml`), avec fallback stdout.
fn init_logging() -> Result<(), Box<dyn Error>> {
    let path = env::var("LOG4RS_CONFIG")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_LOG4RS_CONFIG.to_string());

    if std::path::Path::new(&path).exists() {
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
    init_logging()?;

    let config =
        AppConfig::from_env().inspect_err(|err| error!("Configuration invalide : {err}"))?;

    let db_pool = db::connect(&config.database_url).await?;
    db::migrate(&db_pool).await?;
    info!("PostgreSQL pool connected and migrations applied");

    // PgPool est basé sur Arc en interne : clone peu coûteux partagé entre MQTT et HTTP.
    let mqtt_db = db_pool.clone();
    tokio::spawn(async move {
        mqtt::run_worker(config.mqtt, mqtt_db).await;
    });

    let bind_addr = ("0.0.0.0", config.api_port);
    info!(
        "HTTP API listening on http://{}:{}",
        bind_addr.0, bind_addr.1
    );

    let db_data = web::Data::new(db_pool);
    HttpServer::new(move || {
        App::new()
            .wrap(Logger::default())
            .app_data(db_data.clone())
            .configure(api::configure)
    })
    .bind(bind_addr)?
    .run()
    .await?;

    Ok(())
}
