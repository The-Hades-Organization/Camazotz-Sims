#!/usr/bin/env bash
# Frota local de câmeras simuladas, em segundo plano. ONVIF e RTSP na mesma porta por câmera.
# Uso:
#   scripts/frota.sh start N [PORTA_BASE] [ENDERECO]   sobe N câmeras em PORTA_BASE..PORTA_BASE+N-1 (padrão 10000, 127.0.0.1)
#   scripts/frota.sh stop                              para a frota subida por este script
#   scripts/frota.sh status                            mostra o processo e a última linha de --stats
# As variáveis CAMERA_ONVIF_* e CAMERA_RTSP_* do ambiente valem para a frota (ver README.md).
set -euo pipefail
cd "$(dirname "$0")/.."
RUN=run; PID=$RUN/frota.pid
mkdir -p "$RUN"

running() { [ -f "$PID" ] && kill -0 "$(cat "$PID")" 2>/dev/null; }

case "${1:-}" in
  start)
    N=${2:?uso: frota.sh start N [PORTA_BASE] [ENDERECO]}; BASE=${3:-10000}; HOST=${4:-127.0.0.1}
    if running; then echo "frota já rodando (pid $(cat "$PID")); use stop antes" >&2; exit 1; fi
    nohup ./bin/camera-onvif --listen "onvif=$HOST:$BASE" --listen "rtsp=$HOST:$BASE" --instances "$N" \
      --timing none --loose-match --log-detail sessions --stats 10 \
      --log "onvif=$RUN/onvif.log" --log "rtsp=$RUN/rtsp.log" >"$RUN/frota.err" 2>&1 </dev/null &
    echo $! >"$PID"
    sleep 1
    if ! running; then cat "$RUN/frota.err" >&2; exit 1; fi
    echo "frota: $N câmeras em $HOST:$BASE..$((BASE + N - 1)) (pid $(cat "$PID")); logs em $RUN/"
    ;;
  stop)
    if running; then kill "$(cat "$PID")"; echo "frota parada"; else echo "nenhuma frota rodando"; fi
    rm -f "$PID"
    ;;
  status)
    if running; then
      echo "rodando (pid $(cat "$PID"))"
      grep -h '"stats"' "$RUN/onvif.log" 2>/dev/null | tail -1 || true
      grep -h '"stats"' "$RUN/rtsp.log" 2>/dev/null | tail -1 || true
    else
      echo "parada"
    fi
    ;;
  *) sed -n '2,7p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
