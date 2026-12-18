# Referência do simulador

`bin/camera-onvif` serve dois canais, `onvif` e `rtsp`. Com `--instances N` cada canal vira N câmeras, uma por porta,
a partir da porta dada em `--listen`. Quando os dois canais recebem o mesmo endereço, dividem a porta: o simulador lê
o primeiro pedido de cada conexão e entrega ao canal que o reconhece (HTTP vai para `onvif`, RTSP para `rtsp`).

Na porta HTTP, além do ONVIF, cada câmera responde à API do app analítico embarcado, com o leitor de placas, ao WebSocket de eventos que um
monitor de saúde abre, ao PTZ do fabricante e à foto JPEG. O RTSP entrega vídeo ao vivo de uma via, com os mesmos veículos que o analítico
publica no Kafka. Cada módulo de `src/src/hooks/` traz no cabeçalho a tabela das suas variáveis de ambiente; as
tabelas abaixo as reúnem.

## Linha de comando recomendada

```sh
./bin/camera-onvif \
  --listen onvif=127.0.0.1:10000 --listen rtsp=127.0.0.1:10000 --instances 60 \
  --timing none --loose-match --log-detail sessions --stats 10 \
  --log onvif=run/onvif.log --log rtsp=run/rtsp.log
```

A câmera `i` (de 0 a N-1) atende em `10000 + i`:

- ONVIF em `http://127.0.0.1:<porta>/onvif/device_service`, `/onvif/media_service`, `/onvif/event_service` etc.;
- RTSP em `rtsp://<usuario>:<senha>@127.0.0.1:<porta>/stream0` (qualquer caminho serve).

`--listen onvif=` vem antes de `--listen rtsp=`: uma conexão que nenhum canal reconhece vai para o primeiro da lista.

## Opções

As opções mais usadas; `./bin/camera-onvif --help` lista todas.

| Opção | Efeito | Uso |
|---|---|---|
| `--listen <canal>=<end>` | Endereço de escuta do canal; o mesmo endereço nos dois canais divide a porta | Sempre os dois, com o mesmo endereço |
| `--channel <canal>` | Serve só um canal | `--channel onvif --listen 0.0.0.0:20000` para ONVIF sem vídeo |
| `--instances <N>` | N câmeras em portas consecutivas | Frotas |
| `--timing none` | Responde sem os atrasos medidos na captura (padrão `recorded`) | Carga e testes funcionais |
| `--loose-match` | Responde também pedidos que não batem com o formato gravado (outros cabeçalhos, prefixos, ordem), com a resposta mais parecida | Sempre com um cliente diferente do da captura |
| `--log <canal>=<arquivo>` | Log de sessão (JSON por linha) do canal; sem ele vai para a saída padrão | Com dois canais, um arquivo por canal |
| `--log-detail <nivel>` | `full` (uma linha por mensagem, padrão), `sessions` (aberturas, fechamentos, erros) ou `errors` | `sessions` em frotas pequenas, `errors` em carga |
| `--stats <segundos>` | Uma linha `stats` por janela com contagens, mesmo com `--log-detail` reduzido | `--stats 10` |
| `--serial`, `--mac`, `--identity-file` | Identidade fictícia que a câmera informa | Quando o teste confere serial ou MAC |

## Canal ONVIF

Device, Media e Imaging respondem a partir da gravação: `GetCapabilities`, `GetDeviceInformation`, `GetServices`,
`GetSystemDateAndTime`, `GetProfiles` (três perfis), `GetVideoSources`, `GetStreamUri`, `GetSnapshotUri` e a consulta
de Imaging. `GetStreamUri` devolve `rtsp://127.0.0.1:8554/stream0`, `stream1` ou `stream2`; um sistema de gerência
costuma trocar o endereço pelo da câmera. O `GetSnapshotUri` sai reescrito para o endereço da própria câmera e o serviço PTZ responde
pelo estado do PTZ digital: as duas coisas estão em [PTZ](#ptz) e [foto JPEG](#foto-jpeg).

`CAMERA_ONVIF_MANUFACTURER`, `CAMERA_ONVIF_MODEL` e `CAMERA_ONVIF_HARDWARE_ID` trocam os campos `Manufacturer`, `Model`
e `HardwareId` do `GetDeviceInformation` gravado (`src/src/hooks/onvif.rs`). Um cliente pode ler esses campos
para decidir se a câmera roda o analítico embarcado.

O serviço de eventos é escrito à mão nos ganchos, seguindo o ONVIF Event Service:

| Operação | Resposta |
|---|---|
| `CreatePullPointSubscription` | Assinatura própria da câmera, no endereço `http://<Host do pedido>/onvif/subscription/<câmera>-<n>` |
| `PullMessages` | Espera até o `Timeout` do pedido (long-poll) e responde vazio, ou com notificações se `CAMERA_ONVIF_EVENT_EVERY_MS` estiver definida |
| `Renew`, `Unsubscribe`, `SetSynchronizationPoint` | Respostas do padrão |
| `GetEventProperties`, `GetServiceCapabilities` | Respostas do padrão |

Erros saem como falha SOAP com HTTP 400.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_ONVIF_PULL_HOLD_MS` | Espera fixa de cada `PullMessages` sem evento, no lugar do `Timeout` do pedido | o `Timeout` do pedido |
| `CAMERA_ONVIF_MAX_HOLD_MS` | Teto da espera de `PullMessages` | 60000 |
| `CAMERA_ONVIF_EVENT_EVERY_MS` | Uma notificação por assinatura a cada N ms | sem notificações |
| `CAMERA_ONVIF_PASSWORD` | Confere o `PasswordDigest` do WS-UsernameToken dos eventos; senha errada recebe `ter:NotAuthorized` | aceita qualquer senha |
| `CAMERA_ONVIF_EXPIRE` | `1`: a assinatura vence no prazo pedido se não houver `Renew`, e a assinatura vencida ou desconhecida recebe falha | assinatura não vence |
| `CAMERA_ONVIF_FAULT_EVERY` | O N-ésimo `PullMessages` de cada assinatura recebe falha | sem falhas |
| `CAMERA_ONVIF_MANUFACTURER` | `Manufacturer` do `GetDeviceInformation` | o gravado |
| `CAMERA_ONVIF_MODEL` | `Model` do `GetDeviceInformation` | o gravado |
| `CAMERA_ONVIF_HARDWARE_ID` | `HardwareId` do `GetDeviceInformation` | o gravado |

## Canal RTSP

O gancho RTSP (`src/src/hooks/rtsp.rs`) responde todo pedido: `OPTIONS`, `DESCRIBE`, `SETUP`, `PLAY`, `PAUSE`,
`GET_PARAMETER`, `SET_PARAMETER` e `TEARDOWN`, com o `CSeq` do pedido e uma `Session` própria (`timeout=60`).

- O vídeo padrão é a cena de trânsito ao vivo, descrita na seção seguinte. Com `CAMERA_RTSP_VIDEO=recorded` volta o
  trecho H.264 da gravação, em 320x240 e 10 quadros por segundo, repetido em laço sem fim.
- Todo caminho (`/stream0`, `/stream1`, `/cam1`...) entrega o mesmo vídeo da câmera.
- O transporte é RTP intercalado no TCP. Um `SETUP` em UDP recebe `461 Unsupported Transport`, e o cliente cai para
  TCP: o ffmpeg sem `-rtsp_transport` e o MediaMTX com transporte automático fazem isso sozinhos.
- `PLAY` liga o vídeo; `PAUSE` e `TEARDOWN` desligam. O keepalive (`GET_PARAMETER` ou `OPTIONS`) é respondido durante
  o vídeo.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_RTSP_PASSWORD` | Exige autenticação Digest (MD5) ou Basic com essa senha, para qualquer usuário; o primeiro pedido recebe `401` com `WWW-Authenticate` | aceita qualquer credencial |
| `CAMERA_RTSP_REALM` | Realm do `WWW-Authenticate` | `ipcam` |
| `CAMERA_RTSP_VIDEO` | `scene` (cena ao vivo) ou `recorded` (trecho gravado) | `scene` |

## Vídeo ao vivo da cena

O vídeo mostra uma via vista do alto de um poste, com carros, motos, ônibus e caminhões nas faixas e o horário UTC
no canto. `src/src/hooks/scene.rs` calcula a cena e `src/src/hooks/video.rs` a desenha e codifica em H.264 dentro do
processo, com o OpenH264 compilado do fonte. O ffprobe lê `h264`, perfil Constrained Baseline, 640x360, 10 quadros
por segundo.

A cena é função da câmera e do instante: o mesmo par dá sempre os mesmos veículos nas mesmas posições. Cada câmera
tem um codificador, ligado só enquanto alguma sessão RTSP assiste, e todas as sessões dela veem o mesmo quadro. O
quadro do instante `t` sai `CAMERA_VIDEO_LATENCY_MS` depois de `t`, e o timestamp RTP e o relatório RTCP SR apontam
para `t`. O app analítico usa o mesmo `t` como `frame_id`, então a caixa publicada para um instante cobre o veículo
que o quadro daquele instante mostra.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_VIDEO_SIZE` | Resolução, `LARGURAxALTURA` em pixels pares | `640x360` |
| `CAMERA_VIDEO_FPS` | Quadros por segundo do vídeo e grade de tempo das detecções, de 1 a 30 | 10 |
| `CAMERA_VIDEO_BITRATE_KBPS` | Taxa alvo do codificador | 600 |
| `CAMERA_VIDEO_GOP_S` | Segundos entre quadros IDR | 2 |
| `CAMERA_VIDEO_OSD` | `0` tira o horário desenhado no quadro | com horário |
| `CAMERA_VIDEO_LATENCY_MS` | Atraso entre o instante do quadro e o envio dele, de 0 a 5000. Um player que casa vídeo e caixas pode descontar um atraso fixo entre a captura e a chegada do vídeo; o padrão imita 300 ms | 300 |
| `CAMERA_SCENE_LANES` | Número de faixas, de 1 a 6 | 4 |
| `CAMERA_SCENE_TWO_WAY` | `0`: todas as faixas no mesmo sentido, afastando-se da câmera | mão dupla |
| `CAMERA_SCENE_DENSITY` | Chance de um veículo entrar em cada fatia de tempo de cada faixa, de 0 a 1 | 0.45 |
| `CAMERA_SCENE_SPEED_KMH` | Velocidade média das faixas; cada faixa varia em torno dela | 60 |
| `CAMERA_SCENE_STOPPED_EVERY_S` | A cada N s um carro para no acostamento (`0` desliga) | 120 |
| `CAMERA_SCENE_STOPPED_HOLD_S` | Quanto tempo o carro fica parado no acostamento | 30 |
| `CAMERA_SCENE_WRONG_WAY_EVERY_S` | A cada N s um carro na contramão numa faixa que se afasta | 0 (desligado) |

## PTZ

`src/src/hooks/ptz.rs` dá a cada câmera da frota um PTZ digital sobre a cena: a posição muda o enquadramento do vídeo
e da foto. Há dois caminhos para o mesmo estado, o serviço PTZ do ONVIF e o `ptz.cgi` do fabricante.

A posição fica em unidades nativas: pan e tilt em graus (tilt positivo olha para cima) e zoom de 1 a 9999. O ONVIF
usa o espaço genérico (pan e tilt de -1 a 1, zoom de 0 a 1), convertido linearmente sobre os limites. Cada comando
move a câmera no tempo, a partir da posição daquele instante: o movimento até um alvo segue a velocidade pedida, o
contínuo segue até o `Stop` ou o fim do timeout, e os dois param nos limites. Um comando que não toca um eixo deixa
o movimento dele seguir: zoom contínuo não interrompe um pan em andamento. O pan não dá a volta.

O zoom amplia a cena desenhada, de 1x até `CAMERA_PTZ_MAX_ZOOM`, e pan e tilt deslocam a janela pelo campo de visão
`CAMERA_PTZ_HFOV_DEG`. Como a cena é desenhada, a janela ampliada não perde nitidez e pode mostrar o que fica fora
do quadro de origem.

O analítico e o leitor de placas usam o enquadramento de origem (pan 0, tilt 0, zoom 1) e só publicam com a câmera
nele. Fora da origem, o frame do analítico sai sem veículos e nenhuma passagem abre; as passagens abertas fecham pela
saída. Voltar à origem, por exemplo por um preset gravado nela, retoma a publicação. Assim as caixas e os recortes
nunca descrevem um quadro diferente do que o vídeo mostra.

### Serviço PTZ do ONVIF

Toda operação PTZ responde na hora, gravada ou não na captura:

| Operação | Resposta |
|---|---|
| `GetStatus` | Posição do instante do pedido e estado do movimento |
| `AbsoluteMove`, `RelativeMove`, `ContinuousMove` | Movimento a partir da posição atual. No `RelativeMove`, 1 é um campo de visão inteiro no pan e no tilt e dobra a ampliação no zoom |
| `Stop` | Para os eixos pedidos; eixo omitido também para, como manda a norma |
| `GotoHomePosition` | Volta à posição de origem |
| `SetHomePosition` | Falha `ter:CannotOverwriteHome`: a origem é fixa |
| `GetPresets`, `SetPreset`, `GotoPreset`, `RemovePreset` | Presets da câmera; token desconhecido recebe a falha `ter:NoToken` |
| `GetConfigurations`, `GetConfiguration`, `GetNodes`, `GetNode`, `GetServiceCapabilities` | Configuração e nó PTZ da câmera simulada |

### `ptz.cgi` do fabricante

`GET /axis-cgi/com/ptz.cgi`, com Digest quando há senha (a do app analítico, `CAMERA_ANALYTIC_PASSWORD`, senão
`CAMERA_ONVIF_PASSWORD`; sem as duas, sem autenticação).

| Parâmetro | Efeito |
|---|---|
| `pan`, `tilt`, `zoom` | Movimento absoluto, só nos eixos dados |
| `rpan`, `rtilt`, `rzoom` | Movimento relativo |
| `speed` | Velocidade, de 1 a 100 |
| `continuouspantiltmove=x,y`, `continuouszoommove=z` | Movimento contínuo, de -100 a 100; 0 para o eixo |
| `move=home\|stop\|up\|down\|left\|right\|upleft\|...` | Origem, parada ou um passo de 25% do campo de visão |
| `setserverpresetname`, `setserverpresetno` | Grava a posição atual como preset, por nome ou número |
| `gotoserverpresetname`, `gotoserverpresetno` | Vai ao preset |
| `removeserverpresetname`, `removeserverpresetno` | Apaga o preset |
| `query=position\|limits\|speed\|presetposall\|presetposcam` | Responde 200 em texto `chave=valor` (`pan=`, `tilt=`, `zoom=` na posição) |

Comando aceito responde `204` sem corpo. Parâmetro desconhecido (`camera`, foco, íris) é ignorado. Pedido sem nenhum
comando reconhecido, preset inexistente, `move` ou `query` desconhecidos e movimento contínuo mal formado respondem
`400` com a causa em texto.

Os presets valem para os dois caminhos: o `PresetToken` do ONVIF é o `presetposno` do fabricante. Com
`CAMERA_ANALYTIC_STATE_DIR`, cada câmera grava os presets em `<dir>/ptz-<câmera>.json` a cada mudança e os lê no
primeiro uso. A posição não é gravada: a câmera reinicia na origem.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_PTZ` | `0` desliga o PTZ: o `ptz.cgi` some, o ONVIF volta à gravação e o vídeo fica no enquadramento fixo | ligado |
| `CAMERA_PTZ_VAPIX` | `0` deixa só o PTZ do ONVIF; o `ptz.cgi` responde 404, como numa câmera ONVIF pura | ligado |
| `CAMERA_PTZ_PAN_MIN`, `CAMERA_PTZ_PAN_MAX` | Limites do pan, em graus | -180 e 180 |
| `CAMERA_PTZ_TILT_MIN`, `CAMERA_PTZ_TILT_MAX` | Limites do tilt, em graus (positivo olha para cima) | -90 e 90 |
| `CAMERA_PTZ_MAX_ZOOM` | Ampliação no zoom 9999, de 1 a 40 | 10 |
| `CAMERA_PTZ_HFOV_DEG` | Campo de visão horizontal no zoom 1, de 10 a 120 graus | 60 |
| `CAMERA_PTZ_PAN_SPEED_DPS` | Velocidade de pan e tilt na velocidade máxima, em graus por segundo | 90 |
| `CAMERA_PTZ_ZOOM_TIME_S` | Segundos para cruzar o zoom inteiro na velocidade máxima | 2 |
| `CAMERA_PTZ_CONTINUOUS_TIMEOUT_S` | Fim do movimento contínuo do `ptz.cgi` e do ONVIF sem `Timeout` | 30 |
| `CAMERA_ANALYTIC_STATE_DIR` | Diretório onde os presets de cada câmera persistem | só em memória |

## Foto JPEG

`src/src/hooks/snapshot.rs` serve a foto do quadro atual em duas rotas: `GET /axis-cgi/jpg/image.cgi`, a do
fabricante, e `GET /onvif/snapshot`, a que o `GetSnapshotUri` devolve. O `GetSnapshotUri` aponta para
`http://<Host do pedido>/onvif/snapshot`, o endereço que o cliente usou.

A foto é o quadro da cena no instante da grade de vídeo em que o pedido cai, desenhado pela mesma função do vídeo e no
enquadramento do PTZ daquele instante: a foto mostra o que o vídeo mostra, com o horário quando `CAMERA_VIDEO_OSD`
deixa. A resolução pedida não estica a imagem. A cena é desenhada direto no tamanho pedido, e uma proporção
diferente da do vídeo corta as bordas, como num sensor. A senha do Digest é a do `ptz.cgi`.

| Parâmetro | Efeito |
|---|---|
| `resolution=<L>x<A>` | Tamanho da foto, par, de 16x16 a 1920x1080. Valor fora do formato responde `400` |
| `compression=<0..100>` | Como no fabricante, 0 é a menor compressão: a qualidade do JPEG é `100 - compression`, no mínimo 10 |
| `camera`, `profile`, `squarepixel` e outros | Aceitos e ignorados |

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_SNAPSHOT` | `0` desliga as duas rotas, que respondem 404 | ligado |
| `CAMERA_SNAPSHOT_SIZE` | Tamanho da foto sem `resolution` | o do vídeo, `CAMERA_VIDEO_SIZE` |
| `CAMERA_SNAPSHOT_COMPRESSION` | Compressão sem `compression` | 30 (qualidade 70) |

### Cruzamento, prédios, postes, galhos e PMVs

A cena pode ganhar uma rua cruzando a via, com semáforo, e objetos fixos: prédios, postes, luminárias, galhos, árvores,
grupos focais e painéis de PMV. Os objetos não mudam o tráfego, só o que a câmera vê dele, e o vídeo, o app analítico
e o leitor de placas usam a mesma conta:

- **Caixa:** sai só a parte do veículo que nenhum objeto mais perto da câmera tapa. Com menos de 40% à vista, a
  detecção some naquele quadro.
- **Placa:** com menos de 95% da placa à vista, o leitor não usa aquele quadro; se o melhor quadro da passagem tem a
  placa tapada, a leitura sai como `NOT_DETECTED`.

No cruzamento os veículos nunca param: o semáforo alterna verde da via, 3 s de amarelo, verde da transversal e 3 s de
amarelo, e um veículo que ocuparia o cruzamento fora do verde da rua dele simplesmente não entra na cena. As duas ruas
nunca ocupam o cruzamento ao mesmo tempo. Quem cruza aparece de lado e não tem placa à vista.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_SCENE_PRESET` | `intersection`: esquina pronta, com transversal a 50 m, quatro prédios nas esquinas, duas luminárias, um poste, uma copa de árvore sobre as faixas que vêm para a câmera, uma árvore, o semáforo e, com `CAMERA_SCENE_PMV_ID`, um PMV na margem direita a 30 m | sem preset |
| `CAMERA_SCENE_CROSS_AT` | Distância da transversal até a câmera, de 25 a 150 m (`0` tira a transversal) | 50 com o preset; sem transversal |
| `CAMERA_SCENE_CROSS_LANES` | Faixas da transversal; a metade mais perto da câmera vai para a direita | 2 |
| `CAMERA_SCENE_CROSS_SPEED_KMH` | Velocidade na transversal | 40 |
| `CAMERA_SCENE_CROSS_DENSITY` | Chance de entrada por fatia de tempo na transversal, de 0 a 1 | a de `CAMERA_SCENE_DENSITY` |
| `CAMERA_SCENE_SIGNAL_S` | Verdes da via e da transversal, em segundos, `VIA,TRANSVERSAL` | `35,25` |
| `CAMERA_SCENE_PROPS` | Objetos em JSON (abaixo); somam-se aos do preset | nenhum |
| `CAMERA_SCENE_PMV_ID` | Id do painel no simulador de PMVs para o PMV do preset | sem PMV |
| `CAMERA_SCENE_PMV_URL` | Endereço do simulador de PMVs, só `http://`, por exemplo `http://pmv-simulator:3700` | sem PMV ligado |
| `CAMERA_SCENE_PMV_POLL_S` | Intervalo de leitura de cada painel, de 0,2 a 60 s | 1 |

**PMV ligado ao simulador de PMVs.** Cada painel da cena lê `GET <CAMERA_SCENE_PMV_URL>/api/pmvs/<id>` a cada
`CAMERA_SCENE_PMV_POLL_S` e desenha a matriz de LEDs (`widthPixels`, `heightPixels`, `leds`) na cor do texto do painel
(`currentForegroundRGB` ou `defaultForegroundRGB`). Trocar a mensagem do PMV no Attlas muda o vídeo em um ou dois
segundos. Painel desligado (`online: false`) fica escuro; sem resposta, fica a última leitura, e a falha vai ao log uma
vez por sequência de erros. Sem `CAMERA_SCENE_PMV_URL`, o painel aparece apagado.

**`CAMERA_SCENE_PROPS`.** Uma lista JSON; item inválido é ignorado com aviso no log. Posição: `d` é a distância à
câmera em metros; o lado é `u` (metros do eixo da câmera, negativo à esquerda) ou `side` (`left`/`right`) mais
`offset` (metros além da borda do asfalto; negativo entra na via). Cor no formato `"#rrggbb"`.

| `type` | Campos (padrões entre parênteses) |
|---|---|
| `building` | `side` (obrigatório), `offset` (3,5: distância da fachada ao asfalto), `from`, `to` (distâncias), `height` (12), `depth` (14), `color` (`"#rrggbb"`) |
| `pole` | `u`/`side`+`offset`, `d`, `height` (8) |
| `light` | luminária: poste com braço sobre a via, `u`/`side`+`offset`, `d`, `height` (9), `arm` (2,5) |
| `branch` | galho com copa: `u`/`side`+`offset`, `d`, `width` (5), `z` (altura da base, 5), `height` (3), `depth` (1,5), `density` (0 a 1, 0,6) |
| `tree` | árvore inteira: `u`/`side`+`offset`, `d`, `height` (7), `crown` (4: largura da copa) |
| `pmv` | `pmv` (id no simulador), `u`/`side`+`offset`, `d`, `z` (altura da base, 5), `width` (3), `height` (1,5) |
| `signal` | grupo focal num poste com braço: `u`/`side`+`offset`, `d`, `height` (5,5), `arm` (3) |

Exemplo: PMV na margem direita a 35 m, poste na frente das faixas que vêm e um galho baixo sobre a faixa da esquerda.

```sh
CAMERA_SCENE_PRESET=intersection
CAMERA_SCENE_PMV_URL=http://pmv-simulator:3700
CAMERA_SCENE_PMV_ID=fleet-001
CAMERA_SCENE_PROPS='[{"type":"pmv","pmv":"fleet-002","side":"right","offset":1.5,"d":35},
  {"type":"pole","side":"left","offset":-0.3,"d":22},
  {"type":"branch","side":"left","offset":-2,"d":28,"z":3.2,"width":5}]'
```

### Tráfego gravado no SUMO

`tools/sumo/gravar.py` roda o SUMO uma vez, fora do cluster, e grava num arquivo `.camrec` a posição de cada veículo
a cada meio segundo, o tipo dele, a linha do tempo dos semáforos e os pontos de câmera. A câmera toca o arquivo em
laço no lugar do tráfego sintético (`src/src/hooks/recording.rs`): nenhum SUMO fica ligado, e o custo da câmera não
muda.

```
pip install eclipse-sumo
python3 tools/sumo/gravar.py --saida cidade.camrec --duracao 1800 --cameras 10
```

Sem `--rede`, o gravador gera uma grade de 5x5 cruzamentos com semáforo, quarteirões de 180 m, duas faixas por sentido
e nove tipos de veículo (hatch, sedã, SUV, picape, van, moto, ônibus, caminhão e VUC). Cada ponto de câmera fica no
eixo de uma rua, até 53 m antes de um cruzamento (primeiro os com semáforo), olhando para ele. Meia hora de gravação
dá uns 11 MB.

Com `--rede` vale qualquer rede do SUMO: uma tirada do OpenStreetMap pelo `netconvert`, ou a de um recorte do
Attlas. Duas opções ajudam numa rede real:

| Opção | Efeito |
|---|---|
| `--rua "Adalberto Simão Nader"` | Só põe câmera nas ruas com esse trecho no nome |
| `--cameras-de outra.camrec` | Usa os pontos de câmera de outra gravação, cada um preso à rua mais próxima no mesmo rumo. As duas redes precisam da mesma projeção. Serve para comparar duas redes do mesmo lugar pela mesma câmera |

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_SCENE_RECORDING` | Caminho do `.camrec`. Arquivo que não abre fica no log, e a câmera volta ao tráfego sintético | sem gravação |
| `CAMERA_SCENE_RECORDING_VIEW` | Ponto de câmera, por nome (`cam-03`) ou número a partir de 1 | o da instância |

Com a gravação:

- o chão é o da rede (`src/src/hooks/ground.rs`): cada faixa no desenho dela, os cruzamentos pelo contorno, calçada
  de 3,5 m do lado de fora, bordas, divisas tracejadas (contínuas nos 15 m antes do cruzamento), a divisa amarela com
  o sentido contrário e, antes de semáforo, a faixa de pedestres e a linha de retenção. Gravação antiga, sem a rede no
  cabeçalho, volta à via reta com a transversal no cruzamento;
- os veículos são os do SUMO no instante `t mod duração`: param no vermelho, fazem fila, convertem e trocam de faixa;
- o id e a placa são do veículo, não da câmera: o mesmo veículo passa com a mesma placa por todas as câmeras que tocam
  o arquivo. Cada volta da gravação dá ids novos;
- o semáforo do preset mostra o estado gravado da rua da câmera;
- ninguém para no acostamento nem anda na contramão. O carro parado na fila do vermelho não conta como parado
  (`stopped_flow` não sai).

Sobre o chão da rede os objetos do preset e de `CAMERA_SCENE_PROPS` não entram: eles são montados pela via reta e
cairiam fora do lugar. No lugar deles entram os que o gravador espalha pela beira de cada rua: casas e prédios depois
da calçada, postes de luz no meio-fio, árvores na calçada e uma placa antes de alguns cruzamentos. Não querem ser
fiéis, só pôr na imagem o que atrapalha o analítico (encobrem veículo e placa, como os do preset). Rodovia fica
limpa: via `motorway`/`trunk` do OpenStreetMap ou com 80 km/h ou mais. Nada fica a menos de 0,5 m do asfalto, e o
prédio fica longe o bastante para caber girado em qualquer rumo. O veículo é desenhado no rumo real dele; a placa só é lida quando ele está a
menos de 20° do eixo da câmera.

## App analítico embarcado

`src/src/hooks/analytic.rs` responde, na porta HTTP da câmera, à API do app analítico em `/local/<app>/api/` (com
Digest quando há senha) e às rotas do fabricante que um cadastro costuma consultar. O resto da porta segue para o
ONVIF. Cada câmera da frota guarda o próprio estado.

| Rota | Resposta |
|---|---|
| `GET`, `PUT`, `POST /config` | Configuração do app: broker Kafka, tópico, `source_id` e os demais campos que o vínculo escreve |
| `GET`, `POST`, `PUT /regions`; `DELETE /regions/<id>` | Regiões de detecção (polígonos, classes, incidentes habilitados) |
| `GET`, `POST`, `PUT /producer` | Liga e desliga o produtor (`?enable=false` desliga) |
| `GET /status` | Estado do app no formato que o coletor de placas lê: `status: ok`, `engine_running`, `clock_synced: true`, `clock_source: ntp`, blocos `analytic` e `hardware` com valores fixos, o bloco `capture` do leitor de placas, o estado do produtor e o horário do último frame |
| `GET /capabilities` | O que o app sabe fazer: `capture: true` e o bloco `alpr` (ver [leitor de placas](#leitor-de-placas-embarcado)) |
| `GET /captures`, `GET /captures/{id}`, `GET /captures/{id}/image` | Recortes do leitor de placas, descritos na seção seguinte |
| `POST /metrics`, `POST /incidents` | Listas vazias |

Com o produtor ligado e a configuração com broker, tópico e `source_id`, a câmera publica no Kafka um frame JSON por
quadro de vídeo. O frame lista, por região, os veículos da cena cujo ponto do meio da base da caixa cai dentro do
polígono, com a caixa em percentual do quadro. O carro parado no acostamento sai com o incidente `stopped_flow` e o da
contramão com `wrong_way`, quando a região habilita o tipo ou não lista nenhum. Sem o tópico no broker, a câmera o
cria com uma partição.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_ANALYTIC` | `0` desliga a API e o produtor | ligado |
| `CAMERA_ANALYTIC_APP` | Nome do app, que dá o caminho `/local/<app>/api` | `traffic_analytics` |
| `CAMERA_ANALYTIC_PASSWORD` | Senha do Digest | `CAMERA_ONVIF_PASSWORD`; sem as duas, sem autenticação |
| `CAMERA_ANALYTIC_BROKER` | Broker inicial (`host:porta`), antes de o vínculo escrever o dele | nenhum |
| `CAMERA_ANALYTIC_TOPIC` | Tópico inicial | `traffic-motion-detection.detections` |
| `CAMERA_ANALYTIC_SOURCE_ID` | `source_id` inicial; `{i}` vira o número da câmera | vazio |
| `CAMERA_ANALYTIC_PRODUCER` | `0`: o produtor começa desligado | ligado |
| `CAMERA_ANALYTIC_FRAME_MS` | Intervalo entre frames | um quadro de vídeo (100 ms a 10 fps) |
| `CAMERA_ANALYTIC_INCIDENT_EVERY_MS` | Um incidente por região a cada N ms, num veículo presente | nenhum |
| `CAMERA_ANALYTIC_INCIDENTS` | Tipos sorteados quando a região não habilita nenhum | `stopped_flow` |
| `CAMERA_ANALYTIC_CREATE_TOPIC` | `0`: não cria o tópico que falta no broker | cria |
| `CAMERA_ANALYTIC_STATE_DIR` | Diretório onde configuração, regiões e produtor de cada câmera são gravados (`analytic-<câmera>.json`) a cada escrita e lidos na partida | só em memória |
| `CAMERA_ANALYTIC_DEBUG` | `1` liga `GET .../api/sim/frame?t=<época>` e `.../api/sim/scene?t=<época>`, que devolvem o frame e a cena de um instante | desligado |

Sem `CAMERA_ANALYTIC_STATE_DIR`, um reinício do simulador perde a configuração e as regiões que o cliente
escreveu ao vincular a câmera.

## Leitor de placas embarcado

`src/src/hooks/alpr.rs` gera, para cada câmera, um recorte por passagem de veículo pelas regiões cadastradas, com a
leitura da placa e a imagem JPEG do veículo. As rotas ficam sob `/local/<app>/api/`, com o mesmo Digest do app
analítico. Sem região cadastrada, a câmera não gera recorte.

| Rota | Resposta |
|---|---|
| `GET /captures?after=<seq>&limit=<n>&session=<sessão>` | Os recortes com `seq` maior que `after` (padrão 0), no máximo `limit` (de 1 a 500, padrão 50), em ordem de `seq`. Corpo: `session`, `source_id`, `oldest`, `latest`, `evicted` e `captures`. Parâmetro fora da faixa ou não numérico recebe `422` com `detail` |
| `GET /captures/{id}` | Um recorte, no mesmo formato de um item da lista; fora do buffer recebe `404` (`"<id> not in the buffer (session <sessão>)"`) |
| `GET /captures/{id}/image` | O JPEG do recorte, com os cabeçalhos `x-capture-session` e `x-capture-seq`. Com `?session=` diferente da sessão corrente, `404` |

O `id` tem a forma `cap-000001`. Um item da lista:

```json
{"v": 1, "source_id": "", "session": "20261217T144534Z-f5eac4", "capture_id": "cap-000001", "seq": 1,
 "timestamp": "2026-12-17T14:45:34.400Z",
 "object": {"track_id": 193876051, "class_name": "car", "confidence": 0.874, "bbox": [37, 37, 489, 464],
            "px_per_m": 157.9, "mean_speed": 43.0, "direction": 1, "stopped_time": 0.0, "stops": 0},
 "region": {"id": "faixa", "entry": "2026-12-17T14:45:34.400Z", "exit": "2026-12-17T14:45:35.200Z"},
 "image_width": 526, "image_height": 500,
 "plate": {"bbox": [315, 375, 379, 396], "detector_confidence": 0.89, "char_px": 10.3, "text": "ZZM2V67",
           "text_confidence": 0.869, "char_confidence": [0.984, 0.805, 0.873, 0.791, 0.895, 0.934, 0.801],
           "accepted": true}}
```

`source_id` é o da configuração do app, vazio até o vínculo escrevê-lo. `object.bbox`, `plate.bbox`, `px_per_m` e
`char_px` estão em pixels do recorte. `direction` vale `1` para o veículo que se afasta da câmera e `-1` para o que vem.

### Passagem, sessão e buffer

- O veículo abre a passagem no primeiro quadro em que o meio da base da caixa cai numa região, a mesma
  regra do produtor Kafka. A passagem fecha quando o veículo fica 1 s fora de todas as regiões (`region.exit` é o
  quadro em que saiu) ou quando some do quadro ainda dentro de uma (`exit` nulo). `region.id` é a última região
  visitada. O `timestamp` é o melhor quadro da passagem: o de mais pixels por metro com a face da placa inteira no
  quadro.
- A câmera processa a cena quando recebe `/captures`, `/captures/{id}` ou `/status`, e antes
  de qualquer escrita em `/regions`. O resultado não depende de quando se consulta. Um intervalo sem consulta maior
  que `CAMERA_ALPR_CATCHUP_S` é cortado: só a parte final, desse tamanho, vira recorte.
- A sessão tem a forma `<AAAAMMDDTHHMMSSZ>-<6 hex>` e nasce com o estado da câmera no processo: na
  partida, quando `CAMERA_ANALYTIC_STATE_DIR` tem o estado dela, ou no primeiro pedido à API do app. Cada reinício do
  simulador abre uma sessão nova e o `seq` volta a 1. Os recortes não vão para `CAMERA_ANALYTIC_STATE_DIR`.
- Cada câmera guarda até `CAMERA_ALPR_BUFFER` recortes e descarta o mais antigo quando enche. `oldest` e
  `latest` são o menor e o maior `seq` servidos, e `evicted` é o maior `seq` descartado (0 se nenhum). O recorte guarda
  só os metadados; a imagem é desenhada de novo a cada pedido.
- `GET /captures` com `session` igual à sessão corrente confirma os recortes até `after`. Com
  `CAMERA_ALPR_ACK_TOKEN` definido, a confirmação exige o mesmo valor no cabeçalho `x-capture-ack-token`; sem ele, a
  lista sai igual e nada é confirmado. A confirmação só aparece em `/status` (`capture.confirmed`): o buffer descarta
  por tamanho, confirmado ou não.

O bloco `capture` de `/status` traz `session`, `oldest`, `latest`, `evicted`, `confirmed`, `buffered`, `capacity` e
`open_passages`.

### Placa e leitura

A placa é fictícia por construção: começa com `ZZ` e segue o padrão Mercosul (`ZZA1B23`) ou, em cerca de 10% dos
veículos, o formato antigo (`ZZA1234`). As letras depois do prefixo excluem I, O e Q. A placa depende da câmera e do
veículo, e não muda durante a passagem. Ela aparece na traseira de quem se afasta e na frente de quem vem; a moto só
tem placa atrás.

O bloco `plate` traz a leitura (`text`, `text_confidence`, `char_confidence` por caractere, `bbox`,
`detector_confidence`, `char_px` e `accepted`) ou só `miss` com o motivo:

| `miss` | Quando |
|---|---|
| `NOT_DETECTED` | Moto vindo na direção da câmera, ou o sorteio de `CAMERA_ALPR_MISS_RATE` |
| `TOO_FAR` | O caractere no recorte tem menos de `CAMERA_ALPR_MIN_CHAR_PX` pixels de altura |
| `OTHER` | A placa não está inteira no quadro ou no recorte |

Das leituras, a fração `CAMERA_ALPR_LOW_CONFIDENCE_RATE` sai com confiança baixa: ao menos um caractere abaixo de
0,40 e `accepted: false`. As demais saem com todos os caracteres de 0,78 a 1 e `accepted: true`. Com
`CAMERA_ALPR=0`, `/capabilities` anuncia `alpr: null` e os recortes saem sem o bloco `plate`.

### Imagem

O recorte é a caixa do veículo no melhor quadro, com folga de 8% do maior lado e no máximo 2048 pixels por lado. O
simulador desenha só essa janela da cena numa resolução `CAMERA_ALPR_IMAGE_SCALE` vezes a do vídeo (5120x2880 com o
padrão), com a mesma função que desenha o vídeo, sem o horário no quadro. A placa sai em fundo branco com a faixa azul
em cima e o texto legível, igual ao `text` da leitura. As dimensões do JPEG são `image_width` e `image_height`.

No vídeo de 640x360 a placa é desenhada no mesmo lugar, mas o caractere fica abaixo de 5 pixels e sai só o retângulo
branco com a faixa azul.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_ALPR` | `0` desliga o leitor: `/capabilities` anuncia `alpr: null` e os recortes saem sem `plate` | ligado |
| `CAMERA_ALPR_MISS_RATE` | Fração das passagens legíveis que sai `NOT_DETECTED`, de 0 a 1 | 0.05 |
| `CAMERA_ALPR_LOW_CONFIDENCE_RATE` | Fração das leituras com confiança baixa e `accepted: false`, de 0 a 1 | 0.15 |
| `CAMERA_ALPR_BUFFER` | Recortes guardados por câmera, de 10 a 100000 | 2000 |
| `CAMERA_ALPR_IMAGE_SCALE` | Escala da cena do recorte sobre o vídeo, de 1 a 12 | 8 |
| `CAMERA_ALPR_JPEG_QUALITY` | Qualidade do JPEG, de 30 a 100 | 85 |
| `CAMERA_ALPR_MIN_CHAR_PX` | Altura mínima do caractere no recorte, em pixels, para ler a placa | 6 |
| `CAMERA_ALPR_ACK_TOKEN` | Valor exigido em `x-capture-ack-token` para confirmar | nenhum: confirma sem token |
| `CAMERA_ALPR_CATCHUP_S` | Segundos de cena que a câmera processa de uma vez depois de um intervalo sem consulta, de 10 a 86400 | 3600 |

## Fluxo de eventos por WebSocket

`src/src/hooks/event_stream.rs` atende o canal de saúde por WebSocket que um monitor pode abrir em vez de acompanhar a
câmera por PullPoint. O cliente pede um token em
`wssession.cgi` (com Digest quando há senha), abre o WebSocket de eventos com esse token e manda `events:configure`.
A câmera confirma e manda a notificação de estado `SystemReady`; daí em diante responde ping com pong e fecha quando
o cliente fecha. O token vale para uma abertura só.

| Variável | Efeito | Padrão |
|---|---|---|
| `CAMERA_EVENT_STREAM` | `0` desliga o token e o WebSocket (os caminhos respondem 404) | ligado |
| `CAMERA_EVENT_STREAM_EVERY_MS` | Repete a notificação de estado a cada N ms | só a do `events:configure` |

A senha é a do app analítico (`CAMERA_ANALYTIC_PASSWORD`, senão `CAMERA_ONVIF_PASSWORD`). Sem senha, o token sai sem
autenticação e qualquer token abre o WebSocket.

## Logs

O log de sessão tem uma linha JSON por evento. Os pacotes de vídeo não geram linha; o vídeo aparece como
`stream started` e `stream ended: <motivo>`, e nas contagens.

A linha `stats` (com `--stats`) traz, por janela de tempo: `received`, `sent`, `unanswered`, `errors`,
`sessions_opened`, `sessions_closed`, `sessions_open`, `sent_by_type`, e no RTSP `streamed`, `streamed_bytes` e
`streamed_by_type` (`rtp.h264`). Para ver a última:

```sh
grep '"stats"' run/rtsp.log | tail -1
```

O ffmpeg manda relatórios RTCP de tempos em tempos; com `--log-detail full` cada um vira uma linha `received` sem
resposta. É esperado.

## Limites

- Um vídeo por câmera para os três perfis (primário, secundário e terciário).
- Sem RTSP em UDP: o cliente precisa aceitar TCP.
- O trecho gravado (`CAMERA_RTSP_VIDEO=recorded`) sai sem relatórios RTCP do lado da câmera; a cena ao vivo os manda.
- `/metrics` e `/incidents` do app analítico respondem listas vazias.
- A cena e as placas dependem da câmera: o mesmo veículo nunca aparece em duas câmeras, então não há como parear o
  trajeto de uma placa entre câmeras.
- No vídeo a placa é só um retângulo; o texto só fica legível na imagem do recorte.
- O leitor de placas não tem cartão SD: os recortes vivem na memória do processo e somem no reinício.
- A escrita de perfis de mídia não existe na câmera simulada (ver [problemas.md](problemas.md)).
- O PTZ é digital: amplia e desloca a janela sobre a cena desenhada, sem foco nem íris.
- A posição do PTZ não persiste entre reinícios; só os presets, com `CAMERA_ANALYTIC_STATE_DIR`.
- O analítico e o leitor de placas só publicam com a câmera na posição de origem.
