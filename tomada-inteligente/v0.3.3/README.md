# tomada-inteligente — v0.3.3

Tomada inteligente: JSON ofuscado (XOR autokey) sobre TCP com prefixo de 4 bytes.

Simulador inferido pelo Camazotz v0.3.3 (binário `camazotz` nesta pasta) a partir das capturas do alvo
`target-04`. Fica fora do clone do Camazotz: nada daqui vai para o git.

## Rodar

```
./run.sh
```

| Canal | Rodada de origem | Gravação | Porta padrão |
|---|---|---|---|
| `controle` | `targets/target-04/runs/2026-12-01-v0.3.3-final` | session.rec | 22700 |

Variáveis: `PORT`.
O comando completo de cada canal está no `run.sh`. Fidelidade medida na rodada: `fidelity.*` e `coverage.txt`.
