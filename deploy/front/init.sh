#!/bin/bash
set -euo pipefail

# À exécuter sur le serveur de prod avant le premier ./deploy.sh
# shellcheck disable=SC1091
source .env

: "${VOLUMES_PATH:?VOLUMES_PATH must be set in .env}"
DOCKER_NETWORK="${DOCKER_NETWORK:-ttn-vlan}"
TARGET_DIR="${VOLUMES_PATH}/front/ttn"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

sudo mkdir -p "${TARGET_DIR}"
if [[ ! -f "${TARGET_DIR}/config.json" && -f "${SCRIPT_DIR}/dist/config.json" ]]; then
  sudo cp "${SCRIPT_DIR}/dist/config.json" "${TARGET_DIR}/config.json"
fi

sudo chown -R 1001:1001 "${TARGET_DIR}"
sudo chmod -R 754       "${TARGET_DIR}"

docker network inspect "${DOCKER_NETWORK}" >/dev/null 2>&1 || docker network create "${DOCKER_NETWORK}"
