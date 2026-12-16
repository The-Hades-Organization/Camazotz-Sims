# Teste de carga

Uma frota de 2000 câmeras cabe num processo: 42 MB de memória no pico e 2 s de CPU em 60 s de eventos ONVIF (medição
abaixo). Para carga, reduza o log com `--log-detail errors` e acompanhe pelas linhas `stats`.

```sh
./bin/camera-onvif --listen onvif=0.0.0.0:20000 --listen rtsp=0.0.0.0:20000 --instances 2000 \
  --timing none --loose-match --log-detail errors --stats 10
```

Com milhares de conexões, suba o limite de arquivos abertos antes (`ulimit -n 65535`).

## Cliente de carga

`carga/client.mjs` faz o que um cliente de eventos ONVIF típico faz: WS-UsernameToken com digest,
`CreatePullPointSubscription` (`PT60S`) em `/onvif/event_service`, depois `PullMessages` (`PT5S`, até 10 mensagens) em
laço no endereço devolvido, e mede a latência de cada `PullMessages`.

```sh
node carga/client.mjs HOST PORTA_BASE N SEGUNDOS
node carga/client.mjs 127.0.0.1 10000 60 30
```

Ao fim imprime uma linha JSON com assinaturas feitas e falhas, heartbeats (`PullMessages` respondidos), falhas e
latência p50 e p99 em ms.

## Medição

16/12/2026, mesma máquina, mesmo cliente: 2000 câmeras por 60 s, só o canal ONVIF, comparando com um mock ONVIF de
referência em Node (`HOLD_MS=5000`). Simulador com `--timing none --loose-match --log-detail errors --stats 10`.

| | Mock de referência | camera-onvif |
|---|---|---|
| Assinaturas | 2000/2000 | 2000/2000 |
| Heartbeats | 24000, 0 falhas | 24000, 0 falhas |
| Latência p50 / p99 / máx | 5002 / 5408 / 5416 ms | 5003 / 5432 / 5475 ms |
| CPU nos 60 s | 4 s | 2 s |
| Memória (pico RSS) | 102 MB | 42 MB (17 MB ocioso) |

A latência de 5 s é a espera do long-poll que o próprio cliente pede (`Timeout PT5S`), não lentidão do simulador.

Vídeo não entrou nessa medição. Cada câmera só codifica enquanto alguma sessão RTSP assiste, e o custo é por câmera
assistida, não por sessão. Medição de 17/12/2026, frota de 3 câmeras com a cena padrão (640x360, 10 fps, 600 kbps
alvo), um ffmpeg lendo uma câmera por 30 s: cerca de 1,14 MB enviados (perto de 38 KB/s), 0,98 s de CPU do processo
(cerca de 3% de um núcleo) e 30 MB de pico de memória do processo inteiro. Uma frota grande com todas as câmeras
assistidas não foi medida.
