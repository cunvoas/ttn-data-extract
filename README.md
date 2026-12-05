# ttn-data-extract

Microservice Rust asynchrone qui collecte les mesures de capteurs LoRaWAN depuis **The Things Network (TTN v3)** via MQTT, les persiste en **PostgreSQL** (`JSONB`), les expose via une **API REST**, et les agrège en JSON statiques pour une application de visualisation **Vue 3 + Apache ECharts** hébergée sur **GitHub Pages**.

## Architecture

```mermaid
flowchart LR
    S[Capteurs LoRaWAN] -->|Uplink| TTN[(TTN v3 MQTT Broker<br/>v3/+/devices/+/up)]
    subgraph Service["ttn-data-extract (Rust / Tokio)"]
        MQTT[Worker MQTT<br/>rumqttc + TLS 8883]
        POOL[Pool PostgreSQL<br/>sqlx::PgPool]
        API[API REST<br/>actix-web]
        EXP[Exporteur<br/>bin/exporter]
        MQTT -->|INSERT JSONB| POOL
        API -->|SELECT| POOL
        EXP -->|date_bin / date_trunc| POOL
    end
    TTN -->|MQTT Subscribe| MQTT
    POOL <-->|SQL / TLS| PG[(PostgreSQL<br/>table measurements)]
    API -->|HTTP / JSON| APP[Application cliente]
    EXP -->|30min / daily / weekly .json| VUE[frontend-vue<br/>Vue 3 + ECharts]
    VUE -->|GitHub Actions| PAGES[GitHub Pages]
```

### Fonctionnement
1. **Au démarrage** : chargement de la configuration depuis les variables d'environnement, initialisation du pool `sqlx::PgPool` (10 connexions max, reconnexion automatique) et exécution idempotente de la migration SQL (`sql/02_schema.sql`).
2. **Worker MQTT (tâche Tokio en arrière-plan)** : connexion au broker TTN v3 (`{TTN_APP_ID}@ttn`, TLS automatique sur le port `8883`), abonnement au topic `v3/+/devices/+/up` (ré-abonnement automatique à chaque `ConnAck`), désérialisation des uplinks TTN v3 (format MQTT direct ou enveloppé `{"result": ...}` de Storage Integration) et insertion asynchrone de `decoded_payload` en `JSONB`. Les erreurs réseau sont loguées avec backoff (5 s) sans faire tomber le serveur HTTP.
3. **API REST (`actix-web`)** : partage le `PgPool` via `web::Data<PgPool>` et expose les endpoints de consultation et de santé.
4. **Exporteur & Frontend statique** : le binaire `exporter` agrège PM2.5 / PM10 en 3 fichiers JSON compacts (`30min.json`, `daily.json`, `weekly.json`) consommés par `frontend-vue/` (Vue 3 + Tailwind CSS + Apache ECharts).

## Stack technique

- **Backend Rust** : `tokio` (edition 2024), `rumqttc` (TLS via `rustls`), `sqlx` (`sqlx-postgres` 100 % async + pool), `actix-web`, `serde`, `chrono`
- **Frontend** : `Vue 3`, `TypeScript`, `Vite` (`base: './'`), `Tailwind CSS v4`, `Apache ECharts` (`vue-echarts`, rendu Canvas + `lttb`)
- **CI / CD** : GitHub Actions (déploiement GitHub Pages) & Dependabot (mises à jour `minor`/`patch` Rust et Vue)

## Arborescence

```text
ttn-data-extract/
├── .devcontainer/
│   ├── compose.yaml              # Stack Rust + PostgreSQL 17 (port hôte 54321)
│   └── devcontainer.json         # Configuration VS Code Dev Containers
├── .github/
│   ├── dependabot.yml            # PR auto minor/patch pour Cargo et npm
│   └── workflows/
│       └── deploy.yml            # Build frontend-vue + déploiement GitHub Pages
├── frontend-vue/
│   ├── public/
│   │   ├── config.json           # Station, polluants, seuils OMS, résolutions
│   │   └── data/                 # JSON précalculés (30min, daily, weekly)
│   ├── scripts/
│   │   └── generate-mocks.mjs    # Générateur de données mockées réalistes
│   ├── src/
│   │   ├── components/
│   │   │   ├── AirQualityChart.vue   # Graphique ECharts (Canvas, lttb, zoom, PNG)
│   │   │   └── ThresholdSummary.vue  # Repères OMS + synthèse dynamique
│   │   ├── App.vue
│   │   └── types.ts
│   └── vite.config.ts
├── sql/
│   ├── 01_create_db.sql          # Création du rôle ttn_user et de la base ttn_db
│   └── 02_schema.sql             # Table measurements (JSONB) + index
├── src/
│   ├── bin/
│   │   └── exporter.rs           # Export SQL agrégé -> frontend-vue/public/data/*.json
│   ├── lib.rs                    # Export des modules pour les tests d'intégration
│   ├── main.rs                   # Point d'entrée MQTT + API REST
│   ├── models.rs                 # Modèles TTN v3, Measurement, HistoryQuery
│   ├── db.rs                     # Pool sqlx, migration et requêtes SQL
│   ├── mqtt.rs                   # Worker MQTT rumqttc avec reconnexion/ré-abonnement
│   └── api.rs                    # Routes REST actix-web
├── tests/
│   ├── models_test.rs            # Tests unitaires de parsing JSON & paramètres
│   └── api_db_test.rs            # Tests d'intégration PostgreSQL + routes HTTP
├── .env.example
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

## Exporteur JSON & Frontend Vue 3 (`frontend-vue/`)

### 1. Générer les données JSON

Depuis PostgreSQL (agrégation `30min.json` sur 48 h, `daily.json` sur 12 mois, `weekly.json` sur tout l'historique) :

```bash
DATABASE_URL=postgres://ttn_user:change_me@127.0.0.1:54321/ttn_db \
OUTPUT_DIR=frontend-vue/public/data \
cargo run --bin exporter
# Optionnel : DEVICE_ID=v2-arduino-sensor pour filtrer sur un seul capteur
```

Ou régénérer le jeu de données mockées (sans PostgreSQL) :

```bash
cd frontend-vue
npm run generate-mocks
```

### 2. Personnaliser la station (`frontend-vue/public/config.json`)

Sans recompiler l'application, modifiez `frontend-vue/public/config.json` pour adapter :
- `stationName` et `sourceAttribution` ;
- `pollutants` (`pm25`, `pm10`) : libellé, unité, couleur de courbe et seuils OMS (`label`, `value`, `color`, `lineStyle`, `description`) ;
- `resolutions` : mapping vers `data/30min.json`, `data/daily.json`, `data/weekly.json`.

### 3. Développement local & build statique

```bash
cd frontend-vue
npm install
npm run dev      # serveur de dev Vite (http://localhost:5173)
npm run build    # vérification TypeScript (vue-tsc) + build statique dans dist/
npm run preview  # prévisualisation du build dist/
```

### 4. Déploiement GitHub Pages & Dependabot

- **GitHub Pages** (`.github/workflows/deploy.yml`) : à chaque push sur `main`, compile `frontend-vue` (en embarquant `public/config.json` et `public/data/`) et publie `frontend-vue/dist`. Activer *Settings → Pages → Source: GitHub Actions* sur le dépôt.
- **Dependabot** (`.github/dependabot.yml`) : ouvre automatiquement chaque semaine des PR groupées pour les mises à jour `minor` et `patch` de Cargo (`/`) et npm (`/frontend-vue`), en ignorant les versions majeures.

## Dev Container & Tests

Le dossier `.devcontainer/` fournit un environnement isolé **Rust + PostgreSQL 17** prêt pour les tests d'intégration sans impacter le poste hôte :
- Le service `db` initialise automatiquement `sql/02_schema.sql` et est exposé sur `127.0.0.1:54321` (interne `db:5432`) pour éviter tout conflit avec un PostgreSQL déjà installé sur le port `5432`.
- Le volume nommé `cargo_target` isole le dossier `target/` du conteneur de celui de l'hôte (évite les conflits de permissions root/utilisateur).

### Dans VS Code
Ouvrir le dépôt puis exécuter **Dev Containers: Reopen in Container** — le `postCreateCommand` lance automatiquement `cargo test -- --include-ignored`.

### En ligne de commande

```bash
# Formatage & lints Rust
cargo fmt --check
cargo clippy --all-targets -- -D warnings

# Tests unitaires Rust (sans PostgreSQL)
cargo test

# Tests complets Rust (unitaires + intégration PostgreSQL/HTTP) dans le Dev Container
docker compose -f .devcontainer/compose.yaml run --rm app cargo test -- --include-ignored
docker compose -f .devcontainer/compose.yaml down

# Tests d'intégration depuis l'hôte contre le PostgreSQL du Dev Container
docker compose -f .devcontainer/compose.yaml up -d db
DATABASE_URL=postgres://ttn_user:change_me@127.0.0.1:54321/ttn_db cargo test --test api_db_test -- --ignored
docker compose -f .devcontainer/compose.yaml down

# Vérification TypeScript & build Frontend Vue 3
cd frontend-vue && npm run build
```
