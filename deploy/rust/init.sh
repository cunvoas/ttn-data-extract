#!/bin/bash
set -euo pipefail

# À exécuter sur le serveur de prod avant le premier ./deploy.sh
# shellcheck disable=SC1091
source .env

: "${VOLUMES_PATH:?VOLUMES_PATH must be set in .env}"
DOCKER_NETWORK="${DOCKER_NETWORK:-ttn-vlan}"

sudo mkdir -p "${VOLUMES_PATH}/log/ttn"
sudo chown -R 1001:1001 "${VOLUMES_PATH}/log/ttn"
sudo chmod -R 774       "${VOLUMES_PATH}/log/ttn"

docker network inspect "${DOCKER_NETWORK}" >/dev/null 2>&1 || docker network create "${DOCKER_NETWORK}"
