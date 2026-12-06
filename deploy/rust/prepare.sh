#!/usr/bin/env bash
set -euo pipefail

# À exécuter sur le poste de build : compile en release et prépare deploy/rust/ pour scp.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"

cd "$ROOT_DIR"
cargo build --release --bin ttn-data-extract --bin healthcheck
strip target/release/ttn-data-extract target/release/healthcheck

cp target/release/ttn-data-extract "$SCRIPT_DIR/ttn-data-extract"
cp target/release/healthcheck      "$SCRIPT_DIR/healthcheck"
chmod 0550 "$SCRIPT_DIR/ttn-data-extract" "$SCRIPT_DIR/healthcheck"

echo "[prepare] Prêt dans $SCRIPT_DIR (envoyer en scp puis lancer ./init.sh && ./deploy.sh)"
