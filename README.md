# Sims

Simuladores gerados pelo Camazotz, por tipo e versão. Montados por `Camazotz/targets/sims-build.py`; fora do clone e do git.

| Tipo | Versões | Descrição |
|---|---|---|
| `controlador-semaforico` | v0.3.0, v0.3.1, v0.3.2, v0.3.3, v0.4.0, v0.4.1-dev, v0.5.0 | Controlador semafórico (o simulador é o controlador e disca para a central). A v0.5.0 junta o modelo com estado e o motor de sinais medido às opções de operação da v0.4.1-dev (`--state-dir`, seriais, falhas injetadas, detectores coerentes com as cores, revisão 03 do quadro); onde divergem, vale o comportamento medido. |
| `camera-onvif` | v0.3.1, v0.3.2, v0.3.3, v0.4.0, v0.4.1-dev | Câmera IP com ONVIF (SOAP sobre HTTP) e RTSP com autenticação digest. A v0.4.1-dev acrescenta eventos PullPoint, vídeo H.264 ao vivo de uma via por RTSP, com ONVIF e RTSP na mesma porta, app analítico embarcado que publica as caixas dos veículos no Kafka e serve recortes com leitura de placa a um coletor de placas, o WebSocket de eventos do monitor de saúde, foto JPEG e PTZ; serve de frota para testes de carga de sistemas de gerência de câmeras. |
| `placa-microcontrolador` | v0.3.1, v0.3.2, v0.3.3, v0.4.0 | Placa microcontroladora com protocolo serial binário, exposta por ponte TCP. |
| `tomada-inteligente` | v0.3.1, v0.3.2, v0.3.3, v0.4.0 | Tomada inteligente: JSON ofuscado (XOR autokey) sobre TCP com prefixo de 4 bytes. |
| `lampada-inteligente` | v0.3.1, v0.3.2, v0.3.3, v0.4.0 | Lâmpada inteligente: JSON por linha sobre TCP, com notificações espontâneas. |
| `pmv` | v0.3.0, v0.3.1, v0.3.2, v0.3.3, v0.4.0 | Painel de mensagem variável (PMV): agente de gerência binário, TLV aninhado sobre UDP; uma instância por painel, portas consecutivas. |

## Licença

MIT. Ver [LICENSE](LICENSE). Os dispositivos gravados aqui usam identidades fictícias; o aviso de responsabilidade do
[Camazotz](https://github.com/The-Hades-Organization/Camazotz#disclaimer) vale também para estes simuladores.
