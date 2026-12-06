#!/bin/sh
set -eu

export DOCKER_BUILDKIT=1
sudo docker compose build
sudo docker compose down
sudo docker compose up -d
