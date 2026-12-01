#!/usr/bin/env bash
# controlador-semaforico v0.3.1: sobe o simulador gerado pelo Camazotz v0.3.1.
# Portas e destino por variável de ambiente (ver README.md). Ctrl+C encerra.
set -euo pipefail
cd "$(dirname "$0")"
PIDS=()
trap 'kill ${PIDS[@]} 2>/dev/null' EXIT INT TERM
( cd ./. && exec ./camazotz simulate --spec spec.json --recording session.rec --role client --connect ${CENTRAL:-127.0.0.1:21079} --allow-captured-identity --seed 42 --log sim-session.jsonl ) & PIDS+=($!)
wait
