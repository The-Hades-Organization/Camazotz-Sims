# camera-onvif — v0.3.3

Câmera IP com ONVIF (SOAP sobre HTTP) e RTSP com autenticação digest.

Simulador inferido pelo Camazotz v0.3.3 (binário `camazotz` nesta pasta) a partir das capturas do alvo
`target-02`. Fica fora do clone do Camazotz: nada daqui vai para o git.

## Rodar

```
./run.sh
```

| Canal | Rodada de origem | Gravação | Porta padrão |
|---|---|---|---|
| `onvif` | `targets/target-02/runs/2026-12-01-v0.3.3-final-onvif` | session.rec | 22581 |
| `rtsp` | `targets/target-02/runs/2026-12-01-v0.3.3-final` | session.rec | 22554 |

Variáveis: `PORT_ONVIF`, `PORT_RTSP`.
A senha do ONVIF não vem no repositório: grave-a em `onvif-password.txt` nesta pasta (ignorado pelo git) ou aponte `ONVIF_PASSWORD_FILE` para o arquivo. O comando completo de cada canal está no `run.sh`. Fidelidade medida na rodada: `fidelity.*` e `coverage.txt` em cada canal.
