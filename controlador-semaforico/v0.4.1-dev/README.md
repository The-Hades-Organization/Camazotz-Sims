# controlador-semaforico v0.4.1-dev

Controlador semafórico vivo: o simulador é o controlador, disca para a central ACP e responde a toda rota da API do
controlador, leituras e escritas, a partir de um modelo que roda os planos em tempo real.

Não é release: o crate em `src/` foi gerado pelo Camazotz (`camazotz emit simulator`) no commit `16233df` e depende
dele por git, ainda sem versão publicada. Os ganchos em `src/src/hooks/` são escritos à mão e o gerador não os
sobrescreve.

- `bin/controlador-semaforico`: executável pronto (Linux x86_64, release).
- `src/`: o crate. `src/README.md` descreve as opções que os ganchos leem e os desvios da gravação, e
  `src/src/hooks/mod.rs` descreve os módulos. Para recompilar: `cd src && cargo build --release` e copiar
  `target/release/controlador-semaforico` para `bin/`.

A especificação (`src/spec.json`) e a gravação (`src/recording.jsonl`) vão embutidas no executável.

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
| `--connect <end>` | Endereço da central ACP para onde o controlador disca; reconecta quando a conexão cai |
| `--instances <N>` | N controladores no processo, cada um com o próprio estado |
| `--serial`, `--identity-file` | Serial de cada controlador. Uma serial igual à gravada exige `--allow-captured-identity` |
| `--state-dir <dir>` | Cada controlador guarda a configuração em `controller-<serial>.json` e retoma dela ao subir. Sem ela, o estado vive só na memória |
| `--password-file <arquivo>` | Senha do usuário padrão (`0`); sem ela, vale a da gravação |

As demais opções são as do `camazotz simulate`; `--help` lista todas.

| Variável | Efeito | Padrão |
|---|---|---|
| `CTL_SERIALS` | Serial de cada instância, na ordem, separadas por vírgula, no lugar de `--serial` e `--identity-file`. Serve para seriais de largura diferente da gravada (10 bytes), que o simulador recusa em `--identity-file`: rode com `--instances N` e sem identidade | nenhuma |
| `CTL_START_SAFE_MODE` | `1`: um controlador novo começa com `BaseController.Config.ForceSafeMode` ligado, como o gravado. O estado de `--state-dir` prevalece | começa rodando os planos |
| `CTL_TRAFFIC_SCALE` | Escala do fluxo sintético dos detectores; `0` desliga as passagens | 1.0 |
| `CTL_FAULTS` | Falhas injetadas, separadas por vírgula: `door` (porta do gabinete aberta, evento 841), `lamp:<grupo>` (verde do grupo sem corrente, evento 1000), `detector:<n>` (detector n, de 1 a 48, em falha) | nenhuma |

## O que é vivo

- Plano no tempo: cada um dos 4 controladores virtuais executa o plano no tempo, com estágios e intervalos
  em décimos de segundo como no firmware. O plano coordenado segue o relógio: a posição no ciclo é
  `(agora - CycleOffset) mod CycleTime`, o que mantém controladores vizinhos sincronizados.
- Seleção de plano, nesta ordem: tempo real, emergência, forçado, manual, agenda especial, tabela horária e,
  por fim, o plano padrão.
- Comandos: `PUT /RealTimeControls` liga e desliga o plano de tempo real de cada controlador virtual, com o
  timeout do pedido. O forçamento de plano e o modo seguro (`ForceSafeMode`) mudam o estado e geram eventos.
- Detectores: passagens sintéticas coerentes com as cores (fluxo no verde, fila no vermelho, tráfego esparso no
  amarelo, piscante ou apagado). A amostra é função do tempo, então janelas passadas podem ser recalculadas
  (`/DetectorRaw/latest`, `/DetectorRaw/5s`, `10s` e `30s`, `/DetectorData`, `/DetectorStates`,
  `/RealTime/Detectors`).
- Eventos e histórico: `/Events` e `/Histories/Commands`, até 1000 entradas cada.

## Rotas e escritas

O controlador responde a toda rota ACP: as 37 rotas da gravação e as de fora dela. Leituras, `PUT`, `POST` e `DELETE`
mudam a árvore de configuração de cada controlador, persistida em `--state-dir`. `/Device`, `/GPS` e
`/BaseController` respondem sem credencial, como no aperto de mão do conector; as demais conferem login e senha.

Os erros saem nos envelopes do firmware:

| `statusCode` | Mensagem | Quando |
|---|---|---|
| 200 | `Sucesso` (com `id` na criação) | Escrita aceita |
| 404 | `Rota/Método não reconhecido` | Rota ou método desconhecido |
| 501 | `Não implementado` | `/PowerInfo`, `/CriticalConfig/FaultDetectionSensitivity`, `/Bin` e `/Map` |
| 400 | `Não foi possível editar`, `Não foi possível criar` | Edição ou criação recusada |
| 400 | `Não é possível criar novos itens pois o limite foi excedido` | Criação além do limite de itens |
| 403 | `Não foi possível remover` | Remoção recusada |
| 600 | `Usuário sem permissão` | Credencial errada |
| 831 | `Credencial inválida, tente novamente em alguns instantes` | Por 30 s, depois de 5 erros de credencial seguidos |

O conector traduz qualquer `statusCode` diferente de 200 para HTTP 406, com o envelope original na mensagem (conferido
em 17/12/2026: `/PowerInfo` volta 406 com `{"message":"Não implementado","statusCode":501}`).

## Medições

17/12/2026, ambiente local:

- 61 rotas respondidas pela central, todas em até 56 ms;
- frota de 12 instâncias num processo, 60 s com um pedido por segundo para cada controlador (1008 pedidos, nenhum
  erro): 54 MB de RSS no processo inteiro (cerca de 4,6 MB por instância) e 1,8% de um núcleo (cerca de 0,15% por
  instância).

## Desvios da gravação

Os arquivos embutidos diferem dos inferidos em dois pontos, para contornar limitações do gerador do Camazotz:

- `src/spec.json`: os 4 campos finais de `to_device.key_002` passaram de `constant` a `volatile`. Como constantes,
  faziam o simulador esperar 4332 bytes antes de desistir de um pedido de tipo desconhecido. A especificação também
  ganhou os tipos `to_device.key_001` (POST) e `to_device.key_003` (DELETE), com as respostas.
- `src/recording.jsonl`: 4 linhas sintéticas no fim, uma troca de POST e uma de DELETE, para que esses pedidos sejam
  enquadrados por `SOH`/`EOT`. Sem o tipo, um POST maior que um bloco de leitura chegava cortado e um DELETE curto
  ficava sem resposta.

## Decisões

- O controlador sobe fora do modo seguro, rodando os planos. `CTL_START_SAFE_MODE=1` reproduz o controlador gravado.
- Editar a configuração crítica (`/CriticalConfig`) não exige modo seguro.

## Limitações

- A revisão 02 do quadro ACP (cifra própria) não é suportada. O controlador atende a 01 (texto puro) e a 03 (XOR com o
  CRC32), e a 03 só foi testada em teste de unidade.
- O controlador não foi verificado ponta a ponta contra uma central em produção.
- Unidades não confirmadas: a ocupação (`OR`) dos detectores e as chaves de `/DetectorRaw/5s`.
