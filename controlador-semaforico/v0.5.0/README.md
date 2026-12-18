# controlador-semaforico v0.5.0

Controlador semafórico com estado: o simulador é o controlador e disca para a central. Cada pedido é lido e
respondido a partir do estado da instância. O motor de sinais reproduz o comportamento medido no dispositivo de
referência: modo seguro, partida, intervalos dos estágios, coordenação com correção, agenda, plano forçado, emergência
e manutenção manual.

Esta versão junta duas linhas anteriores:

- `estado`: o modelo com estado e o motor medido;
- `v0.4.1-dev`: as opções de operação, os detectores coerentes com as cores, a revisão 03 do quadro, as rotas
  extras e as falhas injetadas.

Onde as duas divergiam, vale o comportamento medido.

O crate em `src/` foi gerado pelo Camazotz (`camazotz emit simulator`) e depende dele por git, no commit `5c0112e`.

- `bin/controlador-semaforico`: executável pronto (Linux x86_64, release).
- `src/`: o crate. `src/README.md` descreve os módulos. Para recompilar: `cd src && cargo build --release` e copiar
  `target/release/controlador-semaforico` para `bin/`.
- `medida/`: medições desta versão (paridade e consumo).

A especificação (`src/spec.json`), a gravação (`src/recording.jsonl`) e os documentos iniciais (`src/baseline.json`)
vão embutidos no executável.

## Rodar

Um controlador:

```
./bin/controlador-semaforico --connect 127.0.0.1:21079 --serial <SERIAL> --state-dir state/
```

N controladores no mesmo processo, cada um com a própria serial e o próprio estado:

```
CTL_SERIALS=SIM0000001,SIM0000002,SIM0000003 \
  ./bin/controlador-semaforico --connect 127.0.0.1:21079 --instances 3 --state-dir state/
```

| Opção | Efeito |
|---|---|
| `--connect <end>` | Endereço da central para onde o controlador disca; reconecta quando a conexão cai |
| `--instances <N>` | N controladores no processo, cada um com o próprio estado, criado no primeiro pedido |
| `--serial`, `--identity-file` | Serial de cada controlador. Uma serial igual à gravada exige `--allow-captured-identity` |
| `--state-dir <dir>` | Cada controlador guarda o estado em `controller-<serial>.state.json` e retoma dele ao subir. Sem a opção, o estado vive só na memória |
| `--password-file <arquivo>` | Senha do usuário padrão (`0`), na primeira linha do arquivo; sem a opção, vale a da gravação |

As demais opções são as do `camazotz simulate`; `--help` lista todas.

| Variável | Efeito | Padrão |
|---|---|---|
| `CTL_SERIALS` | Serial de cada instância, na ordem, separadas por vírgula, no lugar de `--serial` e `--identity-file` | nenhuma |
| `CTL_START_SAFE_MODE` | `1`: o controlador sobe como o gravado, em modo seguro (`ForceSafeMode` ligado, amarelo piscante) | sobe rodando os planos |
| `CTL_TRAFFIC_SCALE` | Escala do tráfego sintético dos detectores; `0` desliga as passagens | 1.0 |
| `CTL_FAULTS` | Falhas injetadas, separadas por vírgula: `door` (porta do gabinete aberta, evento 841), `lamp:<grupo>` (verde do grupo sem corrente, evento 1000), `detector:<n>` (detector n, de 1 a 48, em falha) | nenhuma |
| `CTL_LOGIN_RETRIES` | Erros de credencial seguidos que bloqueiam o controlador por 30 s com 831 | 0 (sem bloqueio, como o medido) |
| `CTL_EXTRA_ROUTES` | `1`: responde rotas que o dispositivo de referência não mostrou (ver abaixo) | desligado |

Sem `CTL_START_SAFE_MODE=1`, o controlador sobe com a configuração com que o dispositivo de referência foi posto a
rodar livre:

- `ForceSafeMode` desligado;
- tabela de conflitos G1↔G2, quando a gravada está vazia;
- controle manual do VC1 desligado.

Um teste de paridade contra a gravação deve rodar com `CTL_START_SAFE_MODE=1`.

## O que é vivo

- Sinais: os 4 controladores virtuais rodam o plano da agenda (manual, evento agendado, tabela horária, padrão), o
  forçado ou o de emergência, com a coordenação e a correção medidas. O estado avança no pedido; não há tarefa nem
  temporizador por instância.
- Detectores: as passagens seguem as cores do grupo ligado a cada detector (fluxo no verde, fila no vermelho, esparso
  no resto). As cores vêm dos últimos 16 estágios de cada controlador virtual. `/DetectorStates`,
  `/RealTime/Detectors` e `/DetectorRaw/latest` saem no formato medido.
- Eventos: anel de 1000 entradas com as rajadas de saúde dos detectores, os eventos de boot, de sessão e de escrita.
- Relógio: por instância, com fuso e horário de verão de `/Clock/Config`.

## Rotas e respostas

As escritas seguem o medido: o `PUT` troca o registro inteiro no formato do original. Com `--state-dir`, o estado
sobrevive a um reinício: escritas, eventos (os ids continuam) e fontes de relógio.

`/Device`, `/GPS` e `/BaseController` respondem a `GET` sem credencial, como no aperto de mão da central. Nas demais
rotas, uma credencial errada recebe de volta o eco do pedido, como no dispositivo de referência.

| Resposta | Quando |
|---|---|
| 200 `Sucesso` | Escrita aceita |
| 501 `Não implementado` (com o tamanho errado do dispositivo) | Rota ou método que o dispositivo de referência não atende, como `/Histories/Commands` e `/PowerInfo` |
| eco do pedido | Credencial errada |
| 400 `Não é possível criar novos itens pois o limite foi excedido` | Criação além do limite |
| 400 `Não foi possível criar` | Criação com corpo que não é objeto |
| 403 `Não foi possível remover` | Remover item inexistente ou o plano em execução |
| 400 `Não é possível remover o último usuário que é administrador` | Remover o último usuário |
| 831 `Credencial inválida, tente novamente em alguns instantes` | Com `CTL_LOGIN_RETRIES` |

As mensagens de 400, 403 e 831 vêm da v0.4.1-dev; o dispositivo de referência não foi visto nesses casos.

Com `CTL_EXTRA_ROUTES=1` respondem também:

- `/Histories/Commands`;
- `/DetectorData` com agregados sintéticos (sem a opção, os zeros gravados);
- `/DetectorRaw/5s`, `/DetectorRaw/10s` e `/DetectorRaw/30s`;
- `/Events` e `/Events/EventList/{offset}/{count}`;
- `/RealTime/TrafficPlans`;
- `/CriticalConfig` agregado.

## Limitações

- O estado salvo pela v0.4.1-dev (`controller-<serial>.json`) não é lido.
- A revisão 02 do quadro (cifra própria) não é atendida. A 03 (XOR com o CRC32) só foi testada em teste de unidade.
- Os detectores e `/Histories/Commands` só enxergam os últimos 16 estágios de cada controlador virtual. Depois de
  muito tempo sem pedidos, o histórico anterior ao último ciclo aparece como piscante.
