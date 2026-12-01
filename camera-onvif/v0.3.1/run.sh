#!/usr/bin/env bash
# camera-onvif v0.3.1: sobe o simulador gerado pelo Camazotz v0.3.1.
# Portas e destino por variável de ambiente (ver README.md). Ctrl+C encerra.
set -euo pipefail
cd "$(dirname "$0")"
PIDS=()
trap 'kill ${PIDS[@]} 2>/dev/null' EXIT INT TERM
( cd ./onvif/ && exec ./../camazotz simulate --spec spec.json --recording session.rec --manifest ../manifest.toml --channel onvif --listen 127.0.0.1:${PORT_ONVIF:-22581} --password-file "${ONVIF_PASSWORD_FILE:-../onvif-password.txt}" --allow-captured-identity --seed 42 --log sim-session.jsonl ) & PIDS+=($!)
( cd ./rtsp/ && exec ./../camazotz simulate --spec spec.json --recording session.rec --manifest ../manifest.toml --channel rtsp --listen 127.0.0.1:${PORT_RTSP:-22554} --allow-captured-identity --seed 42 --log sim-session.jsonl ) & PIDS+=($!)
wait
