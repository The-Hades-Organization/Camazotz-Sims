# Recompilar e mudar o comportamento

`src/` é um crate Rust gerado pelo Camazotz (`camazotz emit simulator`). Recompilar só é preciso para mudar o
comportamento ou rodar numa máquina com glibc mais antiga que 2.39.

## Compilar

Requisitos: Rust 1.88 ou mais novo (a versão mínima do Camazotz) e acesso de leitura ao repositório
`The-Hades-Organization/Camazotz` no GitHub, de onde o Cargo baixa as bibliotecas do Camazotz (revisão fixa em
`src/Cargo.toml`). Repositório privado: o Cargo usa as credenciais do git (por exemplo, `gh auth setup-git`); se o download falhar,
`CARGO_NET_GIT_FETCH_WITH_CLI=true` faz o Cargo usar o `git` da máquina.

O vídeo usa o OpenH264 compilado do fonte (crate `openh264` com a feature `source`), então a compilação pede também
um compilador C++ (`g++` ou `clang++`). O `nasm` é opcional: sem ele o OpenH264 compila sem as rotinas em assembly. O
produtor Kafka (`rskafka`) e o codificador JPEG dos recortes de placa (`jpeg-encoder`, sem as features padrão) são
Rust puro e não pedem biblioteca do sistema.

```sh
cd src
cargo build --release
cp target/release/camera-onvif ../bin/camera-onvif
```

## Onde fica cada coisa

| Arquivo | Conteúdo | Editar? |
|---|---|---|
| `src/channels/<canal>/spec.json` | Especificação inferida do protocolo do canal | Só para corrigir a inferência |
| `src/channels/<canal>/recording.jsonl` | Conversa gravada que o simulador repete; embutida no binário | Não |
| `src/src/handlers/<canal>.rs` | Ligação gerada entre o simulador e os ganchos, um método por tipo de mensagem | Não: o gerador sobrescreve |
| `src/src/hooks/onvif.rs` | Serviço de eventos ONVIF (PullPoint), troca de fabricante, modelo e `HardwareId`, serviço PTZ do ONVIF, `GetSnapshotUri`, e a entrada do app analítico, do WebSocket, do `ptz.cgi` e da foto na porta HTTP; variáveis `CAMERA_ONVIF_*` | Sim |
| `src/src/hooks/rtsp.rs` | Servidor RTSP e escolha entre a cena e o trecho gravado; variáveis `CAMERA_RTSP_*` | Sim |
| `src/src/hooks/scene.rs` | Cena de trânsito, função de (câmera, instante), com a placa fictícia de cada veículo; variáveis `CAMERA_SCENE_*`, `CAMERA_VIDEO_SIZE` e `CAMERA_VIDEO_FPS` | Sim |
| `src/src/hooks/video.rs` | Desenho da cena (com teste de profundidade), dos objetos e da placa, codificação H.264 e empacotamento RTP; quadro sem horário para o recorte de placa (`render_still`); demais variáveis `CAMERA_VIDEO_*` | Sim |
| `src/src/hooks/props.rs` | Objetos fixos da cena (prédios, postes, galhos, PMVs, semáforos): o preset `intersection` e a leitura de `CAMERA_SCENE_PROPS` | Sim |
| `src/src/hooks/ground.rs` | Chão desenhado pela rede da gravação: faixas, cruzamentos, calçadas e pinturas | Sim |
| `src/src/hooks/recording.rs` | Leitura da gravação do SUMO (`.camrec`) que a cena toca no lugar do tráfego sintético (`CAMERA_SCENE_RECORDING`) | Sim |
| `src/src/hooks/pmv.rs` | Leitura da matriz de LEDs no simulador de PMVs; variáveis `CAMERA_SCENE_PMV_URL` e `CAMERA_SCENE_PMV_POLL_S` | Sim |
| `src/src/hooks/analytic.rs` | API do app analítico e produtor Kafka; variáveis `CAMERA_ANALYTIC_*` | Sim |
| `src/src/hooks/alpr.rs` | Leitor de placas embarcado: passagens, sessão, buffer de recortes, leitura da placa e JPEG; variáveis `CAMERA_ALPR*` | Sim |
| `src/src/hooks/event_stream.rs` | Token e WebSocket de eventos do canal de saúde; variáveis `CAMERA_EVENT_STREAM*` | Sim |
| `src/src/hooks/ptz.rs` | PTZ digital: posição no tempo, movimentos, presets, `ptz.cgi` e o enquadramento que o vídeo e a foto mostram; variáveis `CAMERA_PTZ*` | Sim |
| `src/src/hooks/snapshot.rs` | Foto JPEG do quadro atual em `image.cgi` e `/onvif/snapshot`; variáveis `CAMERA_SNAPSHOT*` | Sim |
| `src/src/main.rs` | Ponto de entrada: os dois canais embutidos e a lista de módulos dos ganchos | Raramente |

Os ganchos recebem cada pedido antes da resposta. Os métodos que eles usam aqui:

- `answer_unknown`: responde um pedido que a especificação não sabe responder (todo o serviço de eventos e todo o RTSP
  passam por ele);
- `respond_other` e os métodos `*_respond`: alteram ou substituem a resposta gravada;
- `HookReply::with_stream` / `ReplyEdit::start_stream`: depois da resposta, começa um fluxo contínuo na mesma conexão
  (o vídeo do `PLAY`); `stopping_stream` / `stop_stream` param o fluxo (`PAUSE`, `TEARDOWN`);
- `HookReply::upgrading`: depois da resposta (o `101 Switching Protocols`), os bytes da conexão vão para o gancho, não
  para a especificação HTTP (o WebSocket de eventos).

Não rode `cargo fmt` no crate: ele reformataria os arquivos gerados de `src/src/handlers/`, que o gerador sobrescreve.

A interface completa dos ganchos está em `docs/hooks.md` do repositório do Camazotz.

## Testes dos ganchos

```sh
cd src && cargo test
```

São 50 testes de unidade, todos passando em 17/12/2026 (`cargo test --release`). Cobrem:

- `hooks/onvif.rs`: durações ISO 8601, operações com qualquer prefixo de namespace, a prova de senha do
  WS-UsernameToken e a troca dos campos do `GetDeviceInformation` com o `Content-Length` acompanhando;
- `hooks/rtsp.rs`: o laço do trecho gravado a partir de um IDR com SPS/PPS, sequência e timestamp contínuos entre
  voltas, o `461` para `SETUP` em UDP e a autenticação Digest e Basic;
- `hooks/scene.rs`: a cena como função pura de (câmera, instante), veículos que mantêm o id e andam no sentido da
  faixa, sem sobreposição na mesma faixa, o carro parado no acostamento e caixas que contêm o veículo desenhado;
- `hooks/video.rs`: a divisão em FU-A com marcador no fim do quadro, o RTCP SR que liga o timestamp RTP ao horário
  do quadro, o codificador que emite SPS/PPS e quadros decodificáveis, e os veículos desenhados dentro das caixas
  publicadas;
- `hooks/analytic.rs`: os veículos de cada região pela base da caixa, a persistência em `CAMERA_ANALYTIC_STATE_DIR`,
  o Digest e o teste de ponto no polígono;
- `hooks/alpr.rs`: placa fictícia com prefixo `ZZ` e estável por veículo, um recorte por passagem com entrada, saída e
  última região, resultado que não depende de quando se consulta, `after`, `limit`, `session` e confirmação com e sem
  token, chaves e tipos do item, sorteios de `miss` e de confiança baixa, buffer limitado com `evicted`, JPEG com as
  dimensões do item e os cabeçalhos de sessão e `seq`, e o formato da sessão;
- `hooks/event_stream.rs`: ping e quadro pela metade, fechamento com o código ecoado e a chave de aceite do RFC 6455;
- `hooks/ptz.rs`: conversão entre unidades nativas e o espaço genérico, rampa do movimento absoluto, movimento
  contínuo que para no `Stop`, no timeout e nos limites, pan que segue durante um zoom, presets por nome e número,
  respostas do `ptz.cgi`, presets que sobrevivem ao reinício e o enquadramento de cada posição;
- `hooks/onvif.rs`, `hooks/analytic.rs` e `hooks/alpr.rs`, também: os envelopes PTZ do cliente movendo o estado,
  presets por SOAP, o `GetSnapshotUri` reescrito para o `Host` do pedido, e nenhuma caixa nem recorte com a câmera
  fora da origem;
- `hooks/snapshot.rs`: JPEG válido no tamanho pedido, foto que muda com o zoom e coincide com o quadro do vídeo na
  origem, e a leitura de `resolution` e `compression`.

O teste de ponta a ponta: `ffprobe` na URL RTSP, o cliente de carga no ONVIF e, para a câmera com analítico, o
cadastro, o vínculo e a saúde no sistema cliente.
