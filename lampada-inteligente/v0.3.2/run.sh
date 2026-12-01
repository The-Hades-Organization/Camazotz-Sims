#!/usr/bin/env bash
# lampada-inteligente v0.3.2: sobe o simulador gerado pelo Camazotz v0.3.2.
# Portas e destino por variável de ambiente (ver README.md). Ctrl+C encerra.
set -euo pipefail
cd "$(dirname "$0")"
PIDS=()
trap 'kill ${PIDS[@]} 2>/dev/null' EXIT INT TERM
( cd ./. && exec ./camazotz simulate --spec spec.json --recording session.rec --role server --listen 127.0.0.1:${PORT:-22750} --allow-captured-identity --seed 42 --log sim-session.jsonl ) & PIDS+=($!)
wait
