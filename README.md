# ttn-data-extract

Microservice Rust asynchrone qui collecte les mesures de capteurs LoRaWAN depuis **The Things Network (TTN v3)** via MQTT, les persiste en **PostgreSQL** (`JSONB`) et les expose via une **API REST**.

## Architecture

```mermaid
flowchart LR
    S[Capteurs LoRaWAN] -->|Uplink| TTN[(TTN v3 MQTT Broker<br/>v3/+/devices/+/up)]
    subgraph Service["ttn-data-extract (Rust / Tokio)"]
        MQTT[Worker MQTT<br/>rumqttc + TLS 8883]
        POOL[Pool PostgreSQL<br/>sqlx::PgPool]
        API[API REST<br/>actix-web]
        MQTT -->|INSERT JSONB| POOL
        API -->|SELECT| POOL
    end
    TTN -->|MQTT Subscribe| MQTT
    POOL <-->|SQL / TLS| PG[(PostgreSQL<br/>table measurements)]
    APP[Application cliente] -->|HTTP / JSON| API
```

### Fonctionnement
1. **Au démarrage** : chargement de la configuration depuis les variables d'environnement, initialisation du pool `sqlx::PgPool` (10 connexions max, reconnexion automatique) et exécution idempotente de la migration SQL (`sql/02_schema.sql`).
2. **Worker MQTT (tâche Tokio en arrière-plan)** : connexion au broker TTN v3 (`{TTN_APP_ID}@ttn`, TLS automatique sur le port `8883`), abonnement au topic `v3/+/devices/+/up` (ré-abonnement automatique à chaque `ConnAck`), désérialisation des uplinks TTN v3 (format MQTT direct ou enveloppé `{"result": ...}` de Storage Integration) et insertion asynchrone de `decoded_payload` en `JSONB`. Les erreurs réseau sont loguées avec backoff (5 s) sans faire tomber le serveur HTTP.
3. **API REST (`actix-web`)** : partage le `PgPool` via `web::Data<PgPool>` et expose les endpoints de consultation et de santé.

## Stack technique

- **Runtime async** : `tokio` (Rust edition 2024)
- **MQTT** : `rumqttc` (TLS via `rustls` sur port 8883)
- **Base de données** : `sqlx` (`sqlx-postgres` 100 % async, pool intégré, `chrono` + `serde_json`)
- **API HTTP** : `actix-web`
- **Sérialisation** : `serde`, `serde_json`, `chrono`

## Arborescence

```text
ttn-data-extract/
├── .devcontainer/
│   ├── compose.yaml          # Stack Rust + PostgreSQL 17 pour dev & tests
│   └── devcontainer.json     # Configuration VS Code Dev Containers
├── sql/
│   ├── 01_create_db.sql      # Création du rôle ttn_user et de la base ttn_db
│   └── 02_schema.sql         # Table measurements (JSONB) + index (embarqué dans le binaire)
├── src/
│   ├── lib.rs                # Export des modules pour les tests d'intégration
│   ├── main.rs               # Point d'entrée, config env, migration, spawn MQTT + HTTP
│   ├── models.rs             # Modèles TTN v3, Measurement, HistoryQuery
│   ├── db.rs                 # Pool sqlx, migration et requêtes SQL
│   ├── mqtt.rs               # Worker MQTT rumqttc avec reconnexion/ré-abonnement
│   └── api.rs                # Routes REST actix-web
├── tests/
│   ├── models_test.rs        # Tests unitaires de parsing JSON & paramètres
│   └── api_db_test.rs        # Tests d'intégration PostgreSQL + routes HTTP
├── .env.example              # Exemple de configuration
└── Cargo.toml
```

## Configuration

Variables d'environnement requises (voir `.env.example`) :

| Variable | Obligatoire | Défaut | Exemple |
|---|---|---|---|
| `TTN_BROKER` | Oui | — | `eu1.cloud.thethings.network` |
| `TTN_PORT` | Non | `8883` | `8883` (TLS) ou `1883` (TCP) |
| `TTN_APP_ID` | Oui | — | `sensorcommunity-mkr1310` |
| `TTN_API_KEY` | Oui | — | `NNSXS.XXXX...` |
| `DATABASE_URL` | Oui | — | `postgres://ttn_user:change_me@localhost:5432/ttn_db` |
| `API_PORT` | Non | `8080` | `8080` |

## Base de données PostgreSQL

Création initiale (en tant que superutilisateur PostgreSQL) :

```bash
psql -U postgres -f sql/01_create_db.sql
psql -U ttn_user -d ttn_db -f sql/02_schema.sql
```

> `sql/02_schema.sql` est également exécuté automatiquement au démarrage de `ttn-data-extract` (`CREATE TABLE IF NOT EXISTS` et `CREATE INDEX IF NOT EXISTS`).

## Démarrage

### En local

```bash
cp .env.example .env
# Éditer .env avec vos identifiants TTN et PostgreSQL
set -a && source .env && set +a
cargo run
```

### Avec Dev Container (VS Code / Docker Compose)

Ouvrir le dossier dans VS Code et lancer **Dev Containers: Reopen in Container** (démarre Rust + PostgreSQL 17 pré-initialisé avec `sql/02_schema.sql`), ou en ligne de commande :

```bash
docker compose -f .devcontainer/compose.yaml up -d db
# PostgreSQL du Dev Container accessible depuis l'hôte sur 127.0.0.1:54321 (et db:5432 dans le conteneur)
```

## API REST

| Méthode | Endpoint | Description | Codes |
|---|---|---|---|
| `GET` | `/health` | Vérifie le serveur HTTP et la connexion PostgreSQL | `200`, `503` |
| `GET` | `/api/devices` | Liste triée des `device_id` distincts | `200`, `500` |
| `GET` | `/api/devices/{device_id}/latest` | Dernière mesure reçue pour un capteur | `200`, `404`, `500` |
| `GET` | `/api/devices/{device_id}/history?limit=50` | Historique récent (`limit` borné dans `1..=1000`, défaut `50`) | `200`, `500` |

### Exemples `curl`

```bash
# Santé du service et de la BDD
curl -s http://localhost:8080/health | jq
# {"database":"up","status":"ok"}

# Liste des capteurs connus
curl -s http://localhost:8080/api/devices | jq
# ["v2-arduino-sensor"]

# Dernière mesure d'un capteur
curl -s http://localhost:8080/api/devices/v2-arduino-sensor/latest | jq
# {
#   "device_id": "v2-arduino-sensor",
#   "received_at": "2026-12-01T09:13:55.069863Z",
#   "payload": {
#     "humidity": 73.6,
#     "pm10": 7.69,
#     "pm2_5": 9.42,
#     "temperature": 6.07
#   }
# }

# Historique des 10 dernières mesures
curl -s "http://localhost:8080/api/devices/v2-arduino-sensor/history?limit=10" | jq
```

## Tests & qualité

```bash
# Formatage & lints stricts
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# Tests unitaires (sans PostgreSQL)
cargo test

# Tests complets (unitaires + intégration PostgreSQL/HTTP) via Dev Container
docker compose -f .devcontainer/compose.yaml run --rm app cargo test -- --include-ignored
docker compose -f .devcontainer/compose.yaml down
```
