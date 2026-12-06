//! Worker MQTT asynchrone (`rumqttc`) abonné aux uplinks TTN v3 (`v3/+/devices/+/up`).

use std::fmt;
use std::time::Duration;

use log::{debug, error, info, warn};
use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS, Transport};
use sqlx::PgPool;

use crate::db;
use crate::models::TtnUplink;

const TTN_UPLINK_TOPIC: &str = "v3/+/devices/+/up";
const MQTT_TLS_PORT: u16 = 8883;
const MQTT_KEEP_ALIVE_SECS: u16 = 30;
const MQTT_CHANNEL_CAP: usize = 64;
const RECONNECT_BACKOFF_SECS: u64 = 5;

#[derive(Clone)]
pub struct MqttConfig {
    pub broker: String,
    pub port: u16,
    pub app_id: String,
    pub api_key: String,
}

// Masque `api_key` dans les logs Debug pour éviter toute fuite de secret.
impl fmt::Debug for MqttConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MqttConfig")
            .field("broker", &self.broker)
            .field("port", &self.port)
            .field("app_id", &self.app_id)
            .field("api_key", &"[REDACTED]")
            .finish()
    }
}

/// Runs the TTN v3 MQTT consumer loop until the process shuts down.
///
/// Errors are logged and retried with a fixed backoff so transient network or
/// broker outages never crash the HTTP server.
pub async fn run_worker(cfg: MqttConfig, db_pool: PgPool) {
    let client_id = format!("ttn-data-extract-{}", cfg.app_id);
    let mut opts = MqttOptions::new(client_id, (cfg.broker.as_str(), cfg.port));
    opts.set_credentials(format!("{}@ttn", cfg.app_id), cfg.api_key);
    opts.set_keep_alive(MQTT_KEEP_ALIVE_SECS);

    // Active TLS automatiquement sur le port standard MQTTS (8883).
    if cfg.port == MQTT_TLS_PORT {
        opts.set_transport(Transport::tls_with_default_config());
    }

    let (mqtt_client, mut eventloop) = AsyncClient::builder(opts)
        .capacity(MQTT_CHANNEL_CAP)
        .build();

    loop {
        match eventloop.poll().await {
            // Ré-abonnement systématique sur ConnAck (connexion initiale + après chaque reconnexion).
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                info!("Connected to MQTT broker {}:{}", cfg.broker, cfg.port);
                if let Err(err) = mqtt_client
                    .subscribe(TTN_UPLINK_TOPIC, QoS::AtLeastOnce)
                    .await
                {
                    error!("Failed to subscribe to {TTN_UPLINK_TOPIC}: {err}");
                }
            }
            Ok(Event::Incoming(Packet::Publish(publish))) => {
                handle_publish(&db_pool, &publish.payload).await;
            }
            Ok(_) => {}
            Err(err) => {
                warn!("MQTT connection error: {err}. Retrying in {RECONNECT_BACKOFF_SECS}s...");
                tokio::time::sleep(Duration::from_secs(RECONNECT_BACKOFF_SECS)).await;
            }
        }
    }
}

async fn handle_publish(db_pool: &PgPool, raw_payload: &[u8]) {
    let uplink = match TtnUplink::from_slice(raw_payload) {
        Ok(u) => u,
        Err(err) => {
            warn!("Invalid TTN uplink JSON: {err}");
            return;
        }
    };

    let Some(decoded_payload) = uplink.uplink_message.decoded_payload else {
        warn!(
            "Skipping uplink for {}: missing decoded_payload",
            uplink.end_device_ids.device_id
        );
        return;
    };

    if let Err(err) = db::insert_measurement(
        db_pool,
        &uplink.end_device_ids.device_id,
        uplink.received_at,
        &decoded_payload,
    )
    .await
    {
        error!(
            "Failed to persist measurement for {}: {err}",
            uplink.end_device_ids.device_id
        );
    } else {
        debug!(
            "Persisted uplink for {} at {}",
            uplink.end_device_ids.device_id, uplink.received_at
        );
    }
}
