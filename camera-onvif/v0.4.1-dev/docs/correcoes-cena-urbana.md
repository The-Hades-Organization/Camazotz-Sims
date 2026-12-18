# Revisão da cena urbana (cruzamento, objetos e PMV ao vivo)

Compilamos e validamos a sua entrega. `bin/camera-onvif` já é o binário dela, com as correções abaixo. Elas estão em
`src/` e, separadas, em `cena-urbana-correcoes.patch` (aplique sobre a sua árvore com `git apply`). O comportamento
da cena e as variáveis de ambiente não mudaram.

## Validação

- `cargo build --release`: sem avisos.
- `cargo test`: 47 testes passam (os 46 da entrega, mais um novo, abaixo).
- `cargo clippy --all-targets`: sem achados nos arquivos da cena.
- `cargo fmt --check`: sem diferenças nos arquivos da cena.
- Vídeo de ponta a ponta, uma câmera a 640x360 e 10 qps, puxando o RTSP com `ffmpeg`, com um simulador de PMV falso
  de matriz 96x32: prédios, faixa de pedestres, semáforo e LEDs do PMV aparecem no vídeo, e a mensagem do PMV acompanha
  o servidor.

## Correções

1. **Cor vazando nas bordas dos objetos.** O teste de profundidade comparava a crominância em pontos diferentes dos
   da luminância. Nas bordas, um objeto de trás pintava a cor por cima do da frente. Agora a crominância é testada no
   centro do bloco 2x2 de luminância que ela cobre. Contamos os pixels em que a luminância é igual e a crominância
   difere em mais de 60 entre quadros seguidos, em 600 quadros: 2810 na versão anterior à cena urbana, 6343 na
   entrega, 2810 com a correção.
2. **Objetos parados desenhados a cada quadro.** Prédios, postes e árvores entram uma vez no fundo, junto com a
   profundidade deles. Cada quadro copia o fundo e desenha só o que muda: LEDs do PMV, lâmpadas do semáforo e
   veículos.
3. **Buffer de profundidade alocado a cada quadro.** O buffer agora fica no quadro e é reaproveitado, em `f32`. Para
   voltar ao fundo, o quadro restaura só as faixas de linha que foram escritas.
4. **Conversão para YUV por pixel.** A cor de cada face é convertida uma vez, e a face é varrida uma vez em resolução
   de luminância e outra em resolução de crominância, sem alocar memória.
5. **Clippy.**
   - `rect` recebe os cantos como pares.
   - `props_for` ganhou um alias para o tipo do cache.
   - `solid` tem um `allow(too_many_arguments)` comentado.
6. **Aviso de `CAMERA_SCENE_PROPS` inválido.** Com N câmeras, o aviso saía N vezes, uma por câmera, com o mesmo
   texto. Agora sai uma vez por processo.
7. **Teste novo.** `a_frame_drawn_after_others_matches_one_drawn_from_scratch` desenha 120 quadros do cruzamento
   reaproveitando o quadro e compara cada um com o mesmo quadro desenhado do zero. Ele protege as correções 2 e 3.
8. `rustfmt` nos arquivos da cena (`pmv.rs`, `props.rs`, `scene.rs`, `video.rs`).

## Medições

Tempo de desenho por quadro, em ms (medido só o desenho, sem codificação):

| Cena | Antes da cena urbana | Entrega | Com as correções |
|---|---|---|---|
| 640x360, via simples | 0,030 | 0,087 | 0,047 |
| 640x360, cruzamento | — | 1,224 | 0,155 |
| 1920x1080, via simples | 0,118 | 1,500 | 0,290 |

Uma câmera, de ponta a ponta, a 640x360 e 10 qps:

| Versão | Cena | CPU | Memória |
|---|---|---|---|
| Antes da cena urbana | via simples | 2% | 24 MiB |
| Entrega | via simples | 2% | — |
| Entrega | cruzamento | 4% | 27 MiB |
| Com as correções | via simples ou cruzamento | 2–3% | 26 MiB |

## Pontos em aberto

Ficaram como estavam:

- **Uma thread por PMV.** `pmv.rs` abre uma thread do sistema por id de PMV, e ela nunca termina. A thread é
  compartilhada entre as câmeras, então o custo cresce com o número de painéis, não com o de câmeras. Isso só pesa com
  muitos PMVs distintos.
- **Pontos vermelhos isolados.** Nos primeiros quadros do vídeo da entrega apareceram pontos vermelhos soltos.
  Procuramos pixels vermelhos sem vizinho vermelho numa janela de 5x5. Não achamos nenhum nos quadros desenhados,
  nem antes nem depois das correções. Os pontos parecem vir da codificação, e não dá para afirmar que as correções os
  removeram.
- **Clippy e fmt fora da cena.** Os achados de clippy e as diferenças de fmt que restam são anteriores à entrega:
  - `handlers/onvif.rs` e `handlers/rtsp.rs`, que são gerados;
  - `hooks/rtsp.rs:144` (`is_multiple_of`);
  - fmt em `hooks/onvif.rs`, `hooks/rtsp.rs` e `main.rs`.
