# Medições da v0.5.0

18/12/2026, ambiente local (Linux, 16 núcleos), executável de `bin/`.

## Paridade com o dispositivo de referência

O roteiro de coleta roda contra a central de verdade duas vezes: uma com o dispositivo de referência conectado e outra
com o simulador no lugar dele (`CTL_START_SAFE_MODE=1`, porque a referência foi gravada em modo seguro). Fases do
roteiro: leitura inicial, ida e volta de escrita, CRUD, erros e motor de sinais.

**Protocolo.** Os 11743 passos comparáveis batem em status e em formato do corpo. Nenhum diverge.

**Motor.** O plano ativo bate em todas as fases, e os comandos voltam com os mesmos códigos. A distância entre as
distribuições de cor dos grupos 1 e 2 (variação total, de 0 a 1) fica assim:

| Fase | Distância | Observação |
|---|---|---|
| plano livre, forçado e a volta | 0,03–0,06 | diferença de fase do ciclo nas trocas |
| setpoint e plano livre depois dele | 0,08–0,16 | o setpoint é aceito sem efeito nos dois |
| emergência | 0,03–0,07 | a demanda é sorteada no simulador |
| saída da emergência | 0,15–0,25 | a referência fica mais um ciclo no plano de emergência (44 leituras); o simulador volta na hora |
| manutenção manual | 1,0 | os dois seguram o estágio em curso; a referência estava no 2 e o simulador no 1 |
| relógio | 0,25–0,65 | mudança de relógio não está modelada |

## Consumo

Uma frota por processo (`--instances N`), cada instância discando para uma central falsa, 45 s por medida. A RAM é o
pico de memória residente do processo (VmHWM). A CPU é medida em tempo de núcleo: a subida conta os primeiros 5 s, o
regime é a média dos 40 s seguintes (100% = um núcleo inteiro).

**Parado:** a central aceita a conexão e não pede nada.

| Instâncias | RAM | CPU na subida | CPU em regime | CPU total |
|---|---|---|---|---|
| 100 | 19 MiB | 0,19 s | 0,0% | 0,20 s |
| 500 | 41 MiB | 0,86 s | 0,1% | 0,90 s |
| 1000 | 68 MiB | 1,69 s | 0,1% | 1,75 s |
| 2000 | 121 MiB | 3,35 s | 0,3% | 3,49 s |

**Sob consulta:** a central faz o aperto de mão e passa a consultar cada controlador como a central de verdade:
`/RealTime/1` e `/SignalGroupsStates` a cada segundo; `/BaseController`, `/Clock/State`, `/DetectorRaw/latest` e
`/Events/LastEvent` a cada 5 s.

| Instâncias | RAM | CPU na subida | CPU em regime | CPU total | Respostas em 45 s |
|---|---|---|---|---|---|
| 100 | 22 MiB | 0,54 s | 9,0% | 4,14 s | 11996 |
| 500 | 47 MiB | 2,66 s | 46,4% | 21,21 s | 59007 |
| 1000 | 76 MiB | 5,19 s | 101,8% | 45,91 s | 116032 |
| 2000 | 133 MiB | 7,76 s | 208,7% | 91,26 s | 217692 |

Parada, cada instância custa cerca de 60 KiB. Sob consulta, o custo é de cerca de 0,1% de um núcleo por instância,
por volta de 2,4 respostas por segundo. O motor não tem tarefa nem timer por instância: o estado avança quando chega
um pedido, por isso a frota parada não gasta CPU.
