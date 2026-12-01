#!/usr/bin/env bash
# pmv v0.3.3: sobe o simulador gerado pelo Camazotz v0.3.3.
# Portas e destino por variável de ambiente (ver README.md). Ctrl+C encerra.
set -euo pipefail
cd "$(dirname "$0")"
PIDS=()
trap 'kill ${PIDS[@]} 2>/dev/null' EXIT INT TERM
( cd ./. && exec ./camazotz simulate --spec spec.json --recording ref-1.rec --role server --listen 127.0.0.1:${PORT:-22921} --instances ${PAINEIS:-2} --udp-retransmit-ms 6000 --allow-captured-identity --seed 42 --log sim-session.jsonl ) & PIDS+=($!)
wait
