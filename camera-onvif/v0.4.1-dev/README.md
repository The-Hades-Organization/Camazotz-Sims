# camera-onvif — v0.4.1-dev

Câmera IP com ONVIF (SOAP sobre HTTP) e RTSP com **vídeo H.264 contínuo**, mais o **serviço de eventos ONVIF
(PullPoint)** escrito nos ganchos. Os dois canais atendem na mesma porta, como numa câmera de verdade. Feita para ser
a frota de câmeras em testes de carga de sistemas de gerência de câmeras.

Não é release: o crate em `src/` depende do Camazotz no commit `5c0112e` do `main` (fluxo de mídia nos ganchos, porta
dividida entre canais e troca de protocolo por gancho), ainda sem versão publicada. Ao sair a v0.4.1, regenere o pacote pelo `sims-build.py`.

Conteúdo: `bin/camera-onvif` (executável, glibc 2.39+), `src/` (crate gerado, com os ganchos em `src/src/hooks/`),
`scripts/` (frota local), `carga/client.mjs` (cliente de carga) e
`docs/` (guias de uso: [referência](docs/simulador.md),
[carga](docs/carga.md), [problemas](docs/problemas.md), [recompilar](docs/recompilar.md)). Para recompilar: `cd src && cargo build --release`
e copiar `target/release/camera-onvif` para `bin/`.

## O que muda em relação ao v0.4.0

| | v0.4.0 | v0.4.1-dev |
|---|---|---|
| Device, Media, PTZ, Imaging | Replay da gravação; só responde cliente com o formato do gravado | Igual e, com `--loose-match`, responde também outro cliente (cabeçalhos, prefixos e ordem diferentes) |
| Eventos: `CreatePullPointSubscription`, `PullMessages` | Sem resposta (fora da captura) | Ganchos: assinatura por instância, long-poll que respeita o `Timeout` do pedido, `Renew`, `Unsubscribe`, `SetSynchronizationPoint`, `GetEventProperties`, `GetServiceCapabilities` |
| `NotificationMessage` | Não há | Opcional: uma por assinatura a cada `CAMERA_ONVIF_EVENT_EVERY_MS`, até o `MessageLimit` |
| WS-UsernameToken | Só com `--password-file`, nos tipos gravados | Os eventos conferem o `PasswordDigest` com `CAMERA_ONVIF_PASSWORD` (errado: `ter:NotAuthorized`) |
| Câmera estrita | Não há | `CAMERA_ONVIF_EXPIRE=1`: assinatura vencida (sem `Renew`) ou desconhecida recebe falha SOAP |
| Injeção de falha | Não há | `CAMERA_ONVIF_FAULT_EVERY=N`: o N-ésimo `PullMessages` de cada assinatura recebe falha |
| Log em escala | Uma linha JSON por mensagem | `--log-detail errors` e `--stats 10` (contagens por janela, com `PullMessagesResponse` por tipo) |
| RTSP | Replay: o vídeo para depois de ~8 mensagens; CSeq e Session gravados | Servidor RTSP nos ganchos: vídeo em laço sem fim, CSeq ecoado, Session própria, qualquer caminho |
| Porta | ONVIF e RTSP em portas separadas | Os dois na mesma porta por instância (`--listen onvif=X --listen rtsp=X`) |
| PTZ | Replay: só `GetStatus`, `ContinuousMove` e `Stop` gravados | PTZ digital nos ganchos: ONVIF e `ptz.cgi` do fabricante sobre o mesmo estado, com presets |
| Foto | `GetSnapshotUri` aponta para um endereço que o simulador não serve | JPEG do quadro atual em `image.cgi` e `/onvif/snapshot` |

O endereço da assinatura volta com o `Host` do pedido (`http://<host>:<porta>/onvif/subscription/<instância>-<n>`):
o cliente recebe o mesmo endereço que usou, sem precisar de `PUBLIC_HOST`.

## Rodar

```
./bin/camera-onvif --listen onvif=0.0.0.0:20000 --listen rtsp=0.0.0.0:20000 --instances 2000 --timing none \
  --loose-match --log-detail errors --stats 10
```

A câmera `i` atende em `20000 + i - 1` tanto o ONVIF (`http://host:porta/onvif/...`) quanto o RTSP
(`rtsp://usuario:senha@host:porta/stream0`). O `--listen onvif=` vem primeiro: uma conexão que nenhum dos dois canais
reconhece vai para o ONVIF. Só ONVIF, como antes: `--channel onvif --listen 0.0.0.0:20000`.

| Variável | Efeito |
|---|---|
| `CAMERA_ONVIF_PULL_HOLD_MS` | Espera fixa de cada `PullMessages` sem evento; sem ela vale o `Timeout` do pedido (clientes comuns mandam `PT5S`) |
| `CAMERA_ONVIF_MAX_HOLD_MS` | Teto da espera (padrão 60000) |
| `CAMERA_ONVIF_EVENT_EVERY_MS` | Uma notificação por assinatura a cada N ms |
| `CAMERA_ONVIF_EXPIRE` | `1`: câmera estrita (assinatura vence sem `Renew`) |
| `CAMERA_ONVIF_PASSWORD` | Confere o digest do WS-UsernameToken |
| `CAMERA_ONVIF_FAULT_EVERY` | Uma falha a cada N `PullMessages` |

## RTSP e vídeo

O `GetStreamUri` gravado devolve `rtsp://127.0.0.1:8554/stream0|1|2`; um sistema de gerência costuma trocar a autoridade
pela do ONVIF da câmera e pôr usuário e senha na URL, por isso o RTSP atende na mesma porta. O gancho `src/src/hooks/rtsp.rs`
responde todo pedido RTSP:

- `OPTIONS`, `DESCRIBE` (SDP do vídeo gravado, `Content-Base` com o caminho pedido), `SETUP`, `PLAY`, `PAUSE`,
  `GET_PARAMETER`, `SET_PARAMETER` e `TEARDOWN`, com o `CSeq` ecoado e `Session: <id>;timeout=60`;
- qualquer caminho (`/stream0`, `/stream1`, `/stream2`, `/cam1`...) entrega o mesmo vídeo;
- `SETUP` em UDP recebe `461 Unsupported Transport` e o cliente cai para TCP intercalado (o MediaMTX com
  `rtspTransport: automatic` e o ffmpeg sem `-rtsp_transport` fazem isso sozinhos);
- o `PLAY` liga o vídeo ao vivo de uma via vista do poste (`src/src/hooks/scene.rs` e `video.rs`): 640x360, 10 fps,
  H.264 codificado no processo (OpenH264 compilado do fonte), com carros, motos, ônibus e caminhões nas faixas e um
  relógio UTC no canto. A cena é função de (instância, horário): todas as sessões de uma câmera veem o mesmo quadro,
  um codificador por câmera, ligado só enquanto há sessão. O quadro do instante `t` sai `CAMERA_VIDEO_LATENCY_MS`
  depois de `t`, com RTCP SR apontando para `t`. `CAMERA_RTSP_VIDEO=recorded` volta ao vídeo gravado (320x240);
- `TEARDOWN`/`PAUSE` param o vídeo; o keepalive (`GET_PARAMETER`/`OPTIONS`) é respondido durante o `PLAY`.

| Variável | Efeito |
|---|---|
| `CAMERA_RTSP_PASSWORD` | Exige Digest (MD5) ou Basic com essa senha, qualquer usuário (`401` com `WWW-Authenticate` antes, como a gravação); sem ela, aceita qualquer credencial |
| `CAMERA_RTSP_REALM` | Realm do `WWW-Authenticate` (padrão `ipcam`) |
| `CAMERA_RTSP_VIDEO` | `scene` (padrão) ou `recorded` |
| `CAMERA_VIDEO_SIZE`, `CAMERA_VIDEO_FPS`, `CAMERA_VIDEO_BITRATE_KBPS`, `CAMERA_VIDEO_GOP_S`, `CAMERA_VIDEO_OSD` | Resolução (`640x360`), quadros por segundo (10), taxa (600 kbps), segundos entre IDR (2), relógio no quadro (`0` desliga) |
| `CAMERA_VIDEO_LATENCY_MS` | Atraso entre o instante do quadro e o envio (padrão 300; ver [docs/simulador.md](docs/simulador.md)) |
| `CAMERA_SCENE_LANES`, `CAMERA_SCENE_TWO_WAY`, `CAMERA_SCENE_DENSITY`, `CAMERA_SCENE_SPEED_KMH` | Faixas (4), mão dupla (`0` desliga), densidade (0.45), velocidade (60) |
| `CAMERA_SCENE_STOPPED_EVERY_S`, `CAMERA_SCENE_STOPPED_HOLD_S`, `CAMERA_SCENE_WRONG_WAY_EVERY_S` | Carro parado no acostamento a cada 120 s por 30 s; contramão desligada (0) |

Os pacotes de vídeo não viram linha no log: o `--stats` conta em `streamed`, `streamed_bytes` e `streamed_by_type`
(`rtp.h264`). Para a gravação: `channels/rtsp/spec.json` passou a separar também os quadros `$` que o cliente manda
(RTCP intercalado), com `to_device` em `interleaved_header_block`; antes eles grudavam no pedido seguinte.

Validação de 16/12/2026 (`--listen onvif=127.0.0.1:11000 --listen rtsp=127.0.0.1:11000 --instances 3`):

| Teste | Resultado |
|---|---|
| `node carga/client.mjs 127.0.0.1 11000 3 15` | 3/3 assinaturas, 9 heartbeats, 0 falhas |
| `ffprobe -rtsp_transport tcp ... rtsp://sim:sim@127.0.0.1:11001/stream1` | `codec_name=h264`, `320x240` |
| `ffmpeg -rtsp_transport tcp -i rtsp://sim:sim@127.0.0.1:11002/stream0 -t 60 -f null -` | 60 s, sem erro |
| `ffmpeg` sem `-rtsp_transport` (UDP primeiro) | `SETUP failed: 461`, cai para TCP, 601 quadros em 60 s |
| `ffmpeg -rtsp_transport tcp -i ... -frames:v 1 frame.png` | quadro decodificado (padrão de teste) |

Ponta a ponta com um sistema de gerência de câmeras e um MediaMTX 1.21.1 (60 câmeras cadastradas, mesma data): o
pedido de HLS de uma câmera simulada responde 200, a playlist anuncia `avc1.42c00b`, 320x240, 10 fps, e o ffmpeg lê
10 s dela sem erro. WebRTC não foi testado.

## Analítico embarcado e saúde por WebSocket

Com `CAMERA_ONVIF_MANUFACTURER`, `CAMERA_ONVIF_MODEL` e `CAMERA_ONVIF_HARDWARE_ID` o `GetDeviceInformation` declara o
fabricante e o hardware que um sistema de gerência pode exigir para oferecer o analítico embarcado. Na porta HTTP da câmera:

- `src/src/hooks/analytic.rs`: a API do app analítico (`/local/<app>/api/config|regions|producer|status|metrics|incidents`,
  Digest) e as rotas do fabricante que o cadastro consulta. Com produtor ligado, publica no Kafka configurado um frame
  por quadro de vídeo (`CAMERA_ANALYTIC_FRAME_MS`) com os veículos da cena cuja base está em cada região: as caixas
  são as dos veículos do vídeo no mesmo instante. Carro parado vira `stopped_flow`, contramão vira `wrong_way`.
  `CAMERA_ANALYTIC_STATE_DIR` grava config e regiões em disco e os recarrega ao subir;
- `src/src/hooks/event_stream.rs`: `wssession.cgi` (token com Digest) e o WebSocket de eventos que um monitor de saúde
  abre (configuração de eventos, `SystemReady`, ping e pong). `CAMERA_EVENT_STREAM=0` desliga.

As tabelas completas de variáveis estão no cabeçalho de cada módulo. O monitor só fica online se a câmera responder ao
WebSocket desde a primeira tentativa: um monitor que começou a acompanhar uma versão sem ele pode precisar ser
reiniciado.

Validação de 17/12/2026, ambiente local com Kafka, um sistema de gerência de câmeras e um serviço de analítico de
vídeo, câmera em `127.0.1.10` (portas 80 e 554): cadastro com analítico embarcado, vínculo com o serviço de analítico,
caixas do Kafka conferidas sobre o quadro de mesmo horário, saúde estável pelo WebSocket (latência 1 ms, sem perda) e reconexão em cerca de 6 s após
reiniciar o simulador.

## Leitura de placas embarcada

`src/src/hooks/alpr.rs` acrescenta ao app analítico um leitor de placas no formato que um coletor de placas consome:
`/capabilities`, `/captures`, `/captures/{id}` e `/captures/{id}/image`. Cada passagem de veículo pelas regiões
cadastradas gera um recorte com a leitura da placa e uma imagem JPEG desenhada a partir da cena, em que a placa é
legível e igual ao texto lido. As placas são fictícias, com prefixo `ZZ`. Parte das passagens sai sem leitura ou com
confiança baixa. Os recortes ficam num buffer limitado em memória, numa sessão por processo: o `seq` volta a 1 quando
o simulador reinicia. `/status` responde no formato que o coletor lê, com `clock_synced` e
`clock_source: ntp`. Rotas, formato e variáveis `CAMERA_ALPR_*` estão em
[docs/simulador.md](docs/simulador.md#leitor-de-placas-embarcado).

Validação de 17/12/2026, mesmo ambiente local e a mesma câmera em `127.0.1.10`: o coletor de placas descobriu a
câmera e coletou a cada 30 s. As leituras saíram com padrão `MERCOSUL`, classe, velocidade e região, com a foto do
veículo e o recorte da placa, e a placa da foto igual à do texto. A detecção pelo Kafka e a saúde pelo WebSocket
continuaram funcionando.

## Foto JPEG e PTZ

`src/src/hooks/snapshot.rs` serve a foto do quadro atual em `/axis-cgi/jpg/image.cgi` (Digest, com `resolution` e
`compression`) e em `/onvif/snapshot`, o endereço que o `GetSnapshotUri` devolve, com o `Host` que o cliente usou.

`src/src/hooks/ptz.rs` dá a cada câmera um PTZ digital, com dois caminhos para o mesmo estado:

- o `ptz.cgi` do fabricante (`/axis-cgi/com/ptz.cgi`): movimento absoluto, relativo e contínuo, `query=position`,
  presets, `204` para comando aceito e `400` para pedido sem comando reconhecido;
- o serviço PTZ do ONVIF: `AbsoluteMove`, `RelativeMove`, `ContinuousMove`, `Stop`, `GetStatus`, presets,
  `GetConfigurations` e `GetNodes`.

O vídeo e a foto seguem o enquadramento do PTZ. O analítico e o leitor de placas só publicam com a câmera na posição
de origem. Com `CAMERA_ANALYTIC_STATE_DIR`, os presets persistem em `ptz-<instância>.json`; a posição não persiste
entre reinícios. As variáveis `CAMERA_PTZ*` e `CAMERA_SNAPSHOT*` estão em
[docs/simulador.md](docs/simulador.md#ptz).

Validação de 17/12/2026, mesmo ambiente local: pelo sistema de gerência, foto e miniatura responderam 200 `image/jpeg`
em cerca de 50 ms; a foto direta em 1280x720 levou de 31 a 35 ms; as operações PTZ responderam em 1,4 a 6 ms.

O simulador segue a norma ONVIF no sentido do tilt: um cliente que mande tilt para cima como `y=-1` vê a imagem
descer (ver [docs/problemas.md](docs/problemas.md)).

## Carga (`carga/`)

`carga/client.mjs HOST PORTA_BASE N SEGUNDOS` faz o que um cliente de eventos ONVIF típico faz: WS-UsernameToken com
digest, `CreatePullPointSubscription` (`PT60S`) em `/onvif/event_service` e `PullMessages` (`PT5S`, limite 10) em loop
no endereço devolvido.

Medição de 16/12/2026, mesma máquina, mesmo cliente: 2000 câmeras por 60 s, um mock ONVIF de referência
(`HOLD_MS=5000`) contra este simulador (`--timing none --loose-match --log-detail errors --stats 10`).

| | Mock de referência | camera-onvif v0.4.1-dev |
|---|---|---|
| Assinaturas | 2000/2000 | 2000/2000 |
| Heartbeats (`PullMessages` ok) | 24000, 0 falhas | 24000, 0 falhas |
| Heartbeats por câmera a cada 15 s | 3 | 3 |
| Latência p50 / p99 / máx | 5002 / 5408 / 5416 ms | 5003 / 5432 / 5475 ms |
| CPU do simulador nos 60 s | 4 s | 2 s |
| Memória (pico RSS) | 102 MB | 42 MB (17 MB ocioso) |

Para um cliente que não chama `Renew` (assinatura de 60 s), com `CAMERA_ONVIF_EXPIRE=1` a assinatura cai a cada 60 s
e o cliente precisa assinar de novo, como numa câmera estrita. O padrão é a câmera tolerante, igual ao mock.

## Fidelidade

Device, Media e Imaging mantêm a fidelidade medida no v0.4.0 (ver `../v0.4.0/medida/`). Os eventos não vêm de
captura: seguem a especificação do ONVIF Event Service, escritos à mão (nível N5, `behavior` no log). O PTZ e a foto
também são escritos à mão nos ganchos e não foram medidos contra a captura.
