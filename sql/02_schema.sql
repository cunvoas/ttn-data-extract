-- Schéma PostgreSQL pour ttn-data-extract (idempotent, aussi embarqué au démarrage dans src/db.rs)

CREATE TABLE IF NOT EXISTS measurements (
    id          BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    device_id   TEXT        NOT NULL,
    received_at TIMESTAMPTZ NOT NULL,
    payload     JSONB       NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_measurements_device_received
    ON measurements (device_id, received_at DESC);

CREATE INDEX IF NOT EXISTS idx_measurements_received_at
    ON measurements (received_at DESC);
