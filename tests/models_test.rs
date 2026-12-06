use ttn_data_extract::models::{HistoryQuery, TtnUplink};

#[test]
fn parses_direct_mqtt_uplink() {
    let raw = r#"{
        "end_device_ids": {
            "device_id": "v2-arduino-sensor",
            "application_ids": { "application_id": "sensorcommunity-mkr1310" }
        },
        "received_at": "2026-10-14T00:11:02.615129831Z",
        "uplink_message": {
            "f_port": 2,
            "decoded_payload": {
                "humidity": 72.97,
                "pm10": 6.34,
                "pm2_5": 31.63,
                "temperature": 16.01
            }
        }
    }"#;

    let uplink = TtnUplink::from_slice(raw.as_bytes()).expect("valid direct MQTT JSON");
    assert_eq!(uplink.end_device_ids.device_id, "v2-arduino-sensor");
    assert_eq!(
        uplink.received_at.to_rfc3339(),
        "2026-10-14T00:11:02.615129831+00:00"
    );
    let payload = uplink
        .uplink_message
        .decoded_payload
        .expect("decoded_payload present");
    assert_eq!(payload["temperature"], 16.01);
    assert_eq!(payload["humidity"], 72.97);
    assert_eq!(payload["pm10"], 6.34);
    assert_eq!(payload["pm2_5"], 31.63);
}

#[test]
fn parses_storage_integration_wrapped_uplink() {
    let raw = r#"{"result":{"end_device_ids":{"device_id":"v2-arduino-sensor","application_ids":{"application_id":"sensorcommunity-mkr1310"}},"received_at":"2026-12-01T09:13:55.069863023Z","uplink_message":{"f_port":2,"decoded_payload":{"humidity":73.6,"pm10":7.69,"pm2_5":9.42,"temperature":6.07}}}}"#;

    let uplink = TtnUplink::from_slice(raw.as_bytes()).expect("valid wrapped TTN JSON");
    assert_eq!(uplink.end_device_ids.device_id, "v2-arduino-sensor");
    let payload = uplink
        .uplink_message
        .decoded_payload
        .expect("decoded_payload present");
    assert_eq!(payload["pm2_5"], 9.42);
    assert_eq!(payload["temperature"], 6.07);
}

#[test]
fn handles_missing_decoded_payload() {
    let raw = r#"{
        "end_device_ids": { "device_id": "sensor-no-formatter" },
        "received_at": "2026-12-01T09:13:55Z",
        "uplink_message": {}
    }"#;

    let uplink = TtnUplink::from_slice(raw.as_bytes()).expect("valid JSON without decoded_payload");
    assert!(uplink.uplink_message.decoded_payload.is_none());
}

#[test]
fn rejects_invalid_json() {
    assert!(TtnUplink::from_slice(b"{not valid json").is_err());
    assert!(TtnUplink::from_slice(b"{}").is_err());
}

#[test]
fn clamps_history_limit() {
    assert_eq!(HistoryQuery { limit: None }.resolved_limit(), 50);
    assert_eq!(HistoryQuery { limit: Some(0) }.resolved_limit(), 1);
    assert_eq!(HistoryQuery { limit: Some(-10) }.resolved_limit(), 1);
    assert_eq!(HistoryQuery { limit: Some(25) }.resolved_limit(), 25);
    assert_eq!(HistoryQuery { limit: Some(9999) }.resolved_limit(), 1000);
}

#[test]
fn parses_log4rs_yaml_with_weekly_gzip_rolling_file() {
    let cfg = log4rs::config::load_config_file("log4rs.yaml", Default::default())
        .expect("log4rs.yaml must be valid");
    assert!(
        cfg.appenders()
            .iter()
            .any(|appender| appender.name() == "rolling_file"),
        "rolling_file appender must be registered"
    );
}
