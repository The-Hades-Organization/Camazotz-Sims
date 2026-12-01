# pmv — v0.3.0

Painel de mensagem variável (PMV): agente de gerência binário, TLV aninhado sobre UDP; uma instância por painel, portas consecutivas.

Simulador inferido pelo Camazotz v0.3.0 (binário `camazotz` nesta pasta) a partir das capturas do alvo
`target-06`. Fica fora do clone do Camazotz: nada daqui vai para o git.

## Rodar

```
./run.sh
```

| Canal | Rodada de origem | Gravação | Porta padrão |
|---|---|---|---|
| `paineis` | `targets/target-06/runs/2026-11-30-pmv-v0.3.0` | ref-1.rec, ref-2.rec | 22921 |

Variáveis: `PORT`, `PAINEIS` (instâncias).
O comando completo de cada canal está no `run.sh`. Fidelidade medida na rodada: `fidelity.*` e `coverage.txt`.
