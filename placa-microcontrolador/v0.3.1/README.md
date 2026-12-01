# placa-microcontrolador — v0.3.1

Placa microcontroladora com protocolo serial binário, exposta por ponte TCP.

Simulador inferido pelo Camazotz v0.3.1 (binário `camazotz` nesta pasta) a partir das capturas do alvo
`target-03`. Fica fora do clone do Camazotz: nada daqui vai para o git.

## Rodar

```
./run.sh
```

| Canal | Rodada de origem | Gravação | Porta padrão |
|---|---|---|---|
| `serial` | `targets/target-03/runs/2026-11-30-v0.3.1-final` | session.rec | 22611 |

Variáveis: `PORT`.
O comando completo de cada canal está no `run.sh`. Fidelidade medida na rodada: `fidelity.*` e `coverage.txt`.
