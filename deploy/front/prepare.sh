#!/usr/bin/env bash
set -euo pipefail

# À exécuter sur le poste de build : compile frontend-vue + healthcheck et prépare deploy/front/ pour scp.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"

cd "$ROOT_DIR/frontend-vue"
npm ci
npm run build

rm -rf "$SCRIPT_DIR/dist"
cp -r dist "$SCRIPT_DIR/dist"

cd "$ROOT_DIR"
cargo build --release --bin healthcheck
strip target/release/healthcheck
cp target/release/healthcheck "$SCRIPT_DIR/healthcheck"
chmod 0550 "$SCRIPT_DIR/healthcheck"

echo "[prepare] Prêt dans $SCRIPT_DIR (envoyer en scp puis lancer ./init.sh && ./deploy.sh)"
