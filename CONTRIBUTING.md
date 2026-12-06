# Contribuer à `ttn-data-extract`

Merci de ton intérêt pour le projet !

## Résumé du projet

`ttn-data-extract` collecte les mesures de capteurs LoRaWAN (qualité de l'air PM2.5 / PM10, température, humidité) depuis **The Things Network (TTN v3)** via MQTT, les stocke en **PostgreSQL** (`JSONB`), les expose via une **API REST** (`actix-web`), et les exporte en fichiers JSON partitionnés consommés par une interface **Vue 3 + Apache ECharts** (`frontend-vue/`).

- **Backend & exporteur** : Rust (edition 2024), `tokio`, `rumqttc`, `sqlx`, `actix-web`, `log4rs`
- **Frontend** : Vue 3, TypeScript, Vite, Tailwind CSS, Apache ECharts
- **Déploiement** : GitHub Pages (front) & Docker distroless (`deploy/rust/`, `deploy/front/`)

## Apprendre Rust

Si tu découvres Rust, voici deux excellentes ressources gratuites :
- **The Rust Programming Language (The Book)** : https://doc.rust-lang.org/book/
- **Comprehensive Rust (Google, PDF)** : https://google.github.io/comprehensive-rust/comprehensive-rust.pdf

## Démarrer en local

### Option rapide — Dev Container (VS Code)
Ouvrir le dépôt dans VS Code → **Dev Containers: Reopen in Container** (Rust + PostgreSQL 17 prêt à l'emploi sur `127.0.0.1:54321`).

### En local
```bash
# Backend Rust
cargo test

# Frontend Vue 3 (fonctionne directement avec les mocks dans public/data/)
cd frontend-vue
npm install
npm run dev
```

## Avant d'ouvrir une Pull Request

Vérifier que les contrôles passent sans erreur ni warning :

```bash
# Rust
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Tests d'intégration PostgreSQL + HTTP (via Dev Container)
docker compose -f .devcontainer/compose.yaml run --rm app cargo test -- --include-ignored
docker compose -f .devcontainer/compose.yaml down

# Frontend Vue 3
cd frontend-vue && npm run build
```

### Bonnes pratiques
- Utiliser des messages de commit clairs (ex. `feat:`, `fix:`, `docs:`, `chore:`).
- Ne jamais committer de secrets (`.env`, `secret.env`, clés API TTN).
- Éviter `.unwrap()` dans le code de production Rust ; privilégier `Result` et les logs `log4rs`.
- Ajouter ou mettre à jour un test dans `tests/` pour toute nouvelle logique métier.
