# Manuel de déploiement production (`deploy/`)

Ce répertoire contient les packages de déploiement Docker **distroless** (`gcr.io/distroless/cc-debian12`, non-root `1001:1001`, `read_only: true`) pour les deux applications de `ttn-data-extract` :

- **`deploy/rust/`** : collecteur MQTT TTN v3 + API REST (`ttn-data-extract`, port hôte `7082` par défaut)
- **`deploy/front/`** : interface statique Vue 3 + Apache ECharts (`ttn-frontend`, port hôte `7083` par défaut)

Les binaires et assets sont **compilés sur le poste de build** (hors Docker), puis transférés en `scp` sur le serveur de production où `docker compose` assemble l'image distroless minimale.

---

## Architecture de déploiement

```mermaid
flowchart LR
    subgraph BUILD["Poste de build"]
        PR["deploy/rust/prepare.sh<br/>cargo build --release"]
        PF["deploy/front/prepare.sh<br/>npm run build + healthcheck"]
    end

    subgraph PROD["Serveur de production (Docker / ttn-vlan)"]
        SR["docker/ttn-rust/"]
        SF["docker/ttn-front/"]
        CR["ttn-data-extract<br/>distroless :7082 -> 8080"]
        CF["ttn-frontend<br/>distroless :7083 -> 8080"]
        PG[("PostgreSQL")]
        LOG["VOLUMES_PATH/log/ttn<br/>rotation 1 sem. x 2 .gz"]
        CFG["VOLUMES_PATH/front/ttn/config.json"]

        SR --> CR
        SF --> CF
        CR <--> PG
        CR --> LOG
        CFG --> CF
    end

    PR -->|scp| SR
    PF -->|scp| SF
```

---

## Prérequis

- **Poste de build** : Rust (`cargo`, `strip`), Node.js 22 (`npm`), même architecture CPU et glibc compatible Debian 12 (`bookworm`) que le serveur de prod.
- **Serveur de prod** : Docker + plugin `docker compose` (BuildKit actif), accès `sudo`, base PostgreSQL initialisée (`sql/01_create_db.sql` + `sql/02_schema.sql`).

---

## 1. Préparer les artefacts (poste de build)

Depuis la racine du dépôt `ttn-data-extract` :

```bash
# Backend Rust (compile ttn-data-extract + healthcheck en release)
./deploy/rust/prepare.sh

# Frontend Vue 3 (compile frontend-vue/dist + healthcheck)
./deploy/front/prepare.sh
```

Les fichiers générés (`ttn-data-extract`, `healthcheck`, `dist/`) sont ignorés par `.gitignore` et déposés directement dans `deploy/rust/` et `deploy/front/`.

---

## 2. Transférer en `scp` vers le serveur de prod

Adapter `<user>@<host>` et les répertoires cibles sur le serveur :

```bash
# Backend Rust
scp -r deploy/rust/ <user>@<host>:~/docker/ttn-rust/

# Frontend Vue 3
scp -r deploy/front/ <user>@<host>:~/docker/ttn-front/
```

---

## 3. Déployer le backend Rust (`deploy/rust/`)

Sur le serveur de prod, dans `~/docker/ttn-rust/` :

```bash
# 1. Créer et renseigner .env (une seule fois)
cp .env.example .env
chmod 600 .env
nano .env
# Renseigner : VOLUMES_PATH, DOCKER_NETWORK, HOST_PORT, TTN_APP_ID, TTN_API_KEY, DATABASE_URL

# 2. Initialiser les dossiers de logs (1001:1001, 774) et le réseau Docker
./init.sh

# 3. Construire l'image distroless et démarrer le conteneur
./deploy.sh
```

### Vérification backend
```bash
docker ps --filter name=ttn-data-extract
curl -s http://127.0.0.1:7082/health | jq
# {"database":"up","status":"ok"}

# Logs stdout (json-file) et fichier roulant hebdomadaire (.gz)
docker logs --tail 50 ttn-data-extract
ls -lh "${VOLUMES_PATH}/log/ttn/"
```

---

## 4. Déployer le frontend Vue 3 (`deploy/front/`)

Sur le serveur de prod, dans `~/docker/ttn-front/` :

```bash
# 1. Créer et renseigner .env (une seule fois)
cp .env.example .env
chmod 600 .env
nano .env
# Renseigner : VOLUMES_PATH, DOCKER_NETWORK, HOST_PORT (défaut 7083)

# 2. Initialiser le volume config.json (1001:1001, 754) et le réseau Docker
./init.sh

# 3. Adapter la configuration métier sans recompiler l'image
nano "${VOLUMES_PATH}/front/ttn/config.json"
# Ex: dataSource.staticBaseUrl = "https://raw.githubusercontent.com/cunvoas/ttn-data-public/main"
# ou dataSource.mode = "api" avec apiBaseUrl

# 4. Construire l'image distroless et démarrer le conteneur
./deploy.sh
```

### Vérification frontend
```bash
docker ps --filter name=ttn-frontend
curl -I http://127.0.0.1:7083/health
# HTTP/1.1 200 OK
curl -s http://127.0.0.1:7083/config.json | jq '.stationName, .dataSource'
```

---

## 5. Mise à jour d'une application

1. Relancer `./deploy/rust/prepare.sh` ou `./deploy/front/prepare.sh` sur le poste de build.
2. Transférer le dossier correspondant en `scp` (sans écraser `.env` ni `${VOLUMES_PATH}/front/ttn/config.json`).
3. Lancer `./deploy.sh` sur le serveur de prod (`build` → `down` → `up -d`).

> **Modification de `config.json` (front) ou `log4rs.yaml` (rust) :**
> - `config.json` est monté en volume (`${VOLUMES_PATH}/front/ttn/config.json`) : toute modification est prise en compte immédiatement sans relancer le conteneur.
> - Les logs Rust tournent automatiquement chaque semaine dans `${VOLUMES_PATH}/log/ttn/ttn-data-extract.{1,2}.log.gz` (2 archives conservées).

---

## 6. Dépannage rapide

| Symptôme | Cause probable | Action |
|---|---|---|
| Conteneur `unhealthy` (`ttn-data-extract`) | PostgreSQL injoignable ou mauvais `DATABASE_URL` | Vérifier `docker logs ttn-data-extract` ; si PG est sur l'hôte, vérifier `host.docker.internal` et `pg_hba.conf` |
| `GLIBC_2.xx not found` au démarrage | Binaire compilé sur une glibc plus récente que Debian 12 | Compiler sur Debian 12 (ou via `docker run --rm -v "$PWD":/app -w /app rust:1-bookworm cargo build --release`) |
| `Permission denied` sur `/var/log/ttn-data-extract.log` | Droits du volume hôte non alignés sur `1001:1001` | Relancer `./init.sh` dans `deploy/rust/` |
| `network ttn-vlan declared as external, but could not be found` | `./init.sh` non exécuté | Lancer `./init.sh` avant `./deploy.sh` |
| `config.json` est monté comme répertoire | Fichier absent avant `docker compose up` | Supprimer le dossier erroné et lancer `./init.sh` |
