# lampada-inteligente — v0.3.1

Lâmpada inteligente: JSON por linha sobre TCP, com notificações espontâneas.

Simulador inferido pelo Camazotz v0.3.1 (binário `camazotz` nesta pasta) a partir das capturas do alvo
`target-05`. Fica fora do clone do Camazotz: nada daqui vai para o git.

## Rodar

```
./run.sh
```

| Canal | Rodada de origem | Gravação | Porta padrão |
|---|---|---|---|
| `controle` | `targets/target-05/runs/2026-11-30-v0.3.1-final` | session.rec | 22750 |

Variáveis: `PORT`.
O comando completo de cada canal está no `run.sh`. Fidelidade medida na rodada: `fidelity.*` e `coverage.txt`.
