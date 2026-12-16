# Problemas conhecidos

## O cliente vê a câmera como lenta ou instável pelo PullPoint

O simulador segura cada `PullMessages` pelo `Timeout` que o cliente pede (por exemplo `PT5S`), como uma câmera real
sem eventos. Um cliente que mede a conectividade pela duração do `PullMessages` vê 5 s de latência e pode marcar a
câmera como instável.

O que fazer: subir a frota com uma espera curta.

```sh
scripts/frota.sh stop
CAMERA_ONVIF_PULL_HOLD_MS=50 scripts/frota.sh start 60
```

O custo: cada câmera passa a fazer cerca de 20 `PullMessages` por segundo em vez de um a cada 5 s.

## Câmera com analítico embarcado não fica online pelo WebSocket

Causas, da mais barata de conferir para a mais cara:

1. O monitor começou a acompanhar a câmera quando ela ainda não respondia ao WebSocket (um binário anterior, ou
   `CAMERA_EVENT_STREAM=0`). Ele pode não tentar de novo: reinicie o monitor.
2. O cliente não monitora esse fabricante por WebSocket e usa PullPoint; vale a entrada anterior. Confira o fabricante
   que a câmera declara (entrada seguinte).
3. A senha do cliente não bate com `CAMERA_ONVIF_PASSWORD` (ou `CAMERA_ANALYTIC_PASSWORD`) da câmera: o pedido de
   token recebe `401`.

## O cliente não oferece o analítico embarcado

Clientes costumam decidir pelo `Manufacturer` e pelo `HardwareId` do `GetDeviceInformation` e pelo app analítico nas
portas 80 e 443 do endereço da câmera. Confira o que a câmera informa:

```sh
curl -s -X POST -H 'Content-Type: application/soap+xml' \
  --data '<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body><GetDeviceInformation xmlns="http://www.onvif.org/ver10/device/wsdl"/></s:Body></s:Envelope>' \
  http://127.0.1.10/onvif/device_service | grep -oE '<[a-z]*:?(Manufacturer|Model|HardwareId)>[^<]*'
```

Se vierem os valores gravados, faltam `CAMERA_ONVIF_MANUFACTURER` e `CAMERA_ONVIF_HARDWARE_ID` no ambiente da câmera.
Se a câmera foi cadastrada com porta no endereço (`127.0.1.10:10000`), o cliente não acha o app nas portas 80 e 443:
cadastre só o IP, com a câmera nas portas 80 e 554.

## Nenhum recorte de placa

A câmera não tem região. Sem região o simulador não gera recorte: `GET .../api/captures` volta com `latest: 0`.
Cadastre uma região pelo app analítico (`/local/<app>/api/regions`).

## `Warning:bEnableFrameSkip = 0,bitrate can't be controlled` no log

Aviso do OpenH264 ao criar o codificador de uma câmera, uma vez por câmera assistida. O vídeo sai normal: o ffprobe
e o ffmpeg leem o stream logo depois do aviso.

## A seta para cima desce a imagem

Diferença de sentido entre o cliente e a norma. O simulador segue a norma ONVIF, em que tilt positivo olha para cima.
Um cliente que manda tilt para cima como `y=-1` faz a câmera simulada olhar para baixo, e a imagem desce.

## A câmera volta à origem depois de reiniciar o simulador

A posição do PTZ não persiste: a câmera reinicia em pan 0, tilt 0 e zoom 1. Só os presets persistem, e só com
`CAMERA_ANALYTIC_STATE_DIR` ([simulador.md](simulador.md#ptz)).

## Analítico sem veículos depois de mexer no PTZ

Esperado. O analítico e o leitor de placas só publicam com a câmera na posição de origem, porque as caixas e os
recortes usam o enquadramento de origem. Volte a câmera para a origem (`GotoHomePosition`, `move=home` ou um preset
gravado nela) e a publicação recomeça.

## O vídeo não chega ao servidor de mídia

Um servidor de mídia (MediaMTX, por exemplo) puxa o RTSP da câmera no endereço que o cliente cadastrou. Teste a URL
RTSP com `ffprobe` a partir de onde o servidor de mídia roda; se a câmera está em `127.0.0.1`, ele precisa rodar no
host ou na rede do host.

## `ffprobe` ou `ffmpeg` param no tempo limite

- A frota está no ar? `scripts/frota.sh status`.
- A porta é a da câmera certa? A câmera `i` está em `PORTA_BASE + i`.
- A frota foi subida com os dois canais na mesma porta? Com só `--channel onvif` não há RTSP.
- Com `CAMERA_RTSP_PASSWORD` definida, a URL precisa da senha certa.

## O executável não abre: `GLIBC_2.39 not found`

O binário foi compilado contra glibc 2.39. Use uma distribuição com glibc 2.39 ou mais nova, rode num contêiner
`debian:trixie-slim` ou recompile na sua máquina ([recompilar.md](recompilar.md)).
