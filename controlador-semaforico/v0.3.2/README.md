# controlador-semaforico — v0.3.2

Controlador semafórico (o simulador é o controlador e disca para a central).

Simulador inferido pelo Camazotz v0.3.2 (binário `camazotz` nesta pasta) a partir das capturas do alvo
`target-01`. Fica fora do clone do Camazotz: nada daqui vai para o git.

## Rodar

```
./run.sh
```

| Canal | Rodada de origem | Gravação | Porta padrão |
|---|---|---|---|
| `controlador` | `targets/target-01/runs/2026-12-01-v0.3.2-final` | session.rec | — |

Variáveis: `CENTRAL` (host:porta da central).
O comando completo de cada canal está no `run.sh`. Fidelidade medida na rodada: `fidelity.*` e `coverage.txt`.
