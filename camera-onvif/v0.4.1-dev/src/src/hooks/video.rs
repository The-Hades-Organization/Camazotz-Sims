//! Vídeo ao vivo da cena de trânsito (`scene.rs`): desenho em I420, codificação H.264 no processo (OpenH264 compilado
//! do fonte, sem biblioteca do sistema) e empacotamento RTP (RFC 6184) intercalado no TCP.
//!
//! Cada instância tem um alimentador: uma thread que desenha e codifica um quadro por período, só enquanto há sessão
//! RTSP assistindo, e guarda os últimos quadros codificados. Todas as sessões da instância leem dele (um codificador
//! por câmera, não por cliente). O quadro `n` mostra a cena no instante `n / fps` (segundos desde a época) e sai
//! `CAMERA_VIDEO_LATENCY_MS` depois dele (como numa câmera real), com timestamp RTP e relatório RTCP SR que apontam
//! para o instante da cena: o horário do vídeo é o mesmo `frame_id` que o analítico publica para aquele quadro.
//! Uma sessão nova pede um IDR e começa nele.
//!
//! O quadro segue o PTZ (`ptz.rs`) no instante dele: a cena é vista pela janela do enquadramento, e o fundo é
//! redesenhado só quando a posição muda (um por quadro durante o movimento, cerca de 4 ms em 640x360; parado, nada).
//!
//! Ajustes por variável de ambiente (opcionais; resolução, fps e cena ficam em `scene.rs`):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_VIDEO_BITRATE_KBPS` | Taxa alvo do codificador (padrão 600) |
//! | `CAMERA_VIDEO_GOP_S` | Segundos entre quadros IDR (padrão 2) |
//! | `CAMERA_VIDEO_OSD` | `0`: sem o relógio desenhado no canto do quadro (padrão: com) |
//! | `CAMERA_VIDEO_LATENCY_MS` | Atraso entre o instante do quadro e o envio dele (padrão 300, de 0 a 5000) |

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use openh264::OpenH264API;
use openh264::encoder::{BitRate, Encoder, EncoderConfig, FrameRate, FrameType, IntraFramePeriod, RateControlMode};
use openh264::formats::YUVSlices;

use crate::hooks::ground::Surface;
use crate::hooks::pmv;
use crate::hooks::props::{Look, Solid};
use crate::hooks::ptz::Ptz;
use crate::hooks::scene::{Class, Crossing, Light, Part, Plane, PlateView, Scene, SceneSettings, Vehicle, hash, unit};

/// Marcador de quadro intercalado (RFC 2326, 10.12).
const INTERLEAVED: u8 = b'$';
/// Maior payload RTP: cabe num quadro Ethernet mesmo se o cliente repassar por UDP.
const MAX_PAYLOAD: usize = 1400;
/// Quanto antes da hora o quadro é codificado: a sessão já o encontra pronto quando chega a hora de mandá-lo.
const LEAD: Duration = Duration::from_millis(150);
/// Sem sessão por este tempo, a thread do alimentador para.
const IDLE_STOP: Duration = Duration::from_secs(10);
/// Espera entre consultas enquanto o primeiro IDR não sai.
const POLL: Duration = Duration::from_millis(20);
/// Segundos entre 1900 (época do NTP) e 1970.
const NTP_OFFSET: u64 = 2_208_988_800;

struct VideoSettings {
    bitrate_bps: u32,
    gop_frames: u32,
    osd: bool,
    /// Quanto depois da captura o quadro sai, como numa câmera real (codificação e rede): o player do
    /// cliente desconta esse atraso ao casar o vídeo com a detecção, e sem ele as caixas ficam para trás.
    latency: f64,
}

impl VideoSettings {
    fn get() -> &'static VideoSettings {
        static SETTINGS: OnceLock<VideoSettings> = OnceLock::new();
        SETTINGS.get_or_init(|| {
            let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
            let number = |name: &str| var(name).and_then(|value| value.trim().parse::<f64>().ok());
            let fps = SceneSettings::get().fps;
            VideoSettings {
                bitrate_bps: (number("CAMERA_VIDEO_BITRATE_KBPS")
                    .unwrap_or(600.0)
                    .clamp(50.0, 20_000.0)
                    * 1000.0) as u32,
                gop_frames: ((number("CAMERA_VIDEO_GOP_S").unwrap_or(2.0).clamp(0.2, 60.0) * f64::from(fps)).round()
                    as u32)
                    .max(1),
                osd: var("CAMERA_VIDEO_OSD").is_none_or(|value| value.trim() != "0"),
                latency: number("CAMERA_VIDEO_LATENCY_MS").unwrap_or(300.0).clamp(0.0, 5000.0) / 1000.0,
            }
        })
    }
}

fn encoder_config(fps: u32) -> EncoderConfig {
    let settings = VideoSettings::get();
    EncoderConfig::new()
        .bitrate(BitRate::from_bps(settings.bitrate_bps))
        .max_frame_rate(FrameRate::from_hz(fps as f32))
        .rate_control_mode(RateControlMode::Bitrate)
        .skip_frames(false)
        .intra_frame_period(IntraFramePeriod::from_num_frames(settings.gop_frames))
        .num_threads(1)
}

fn new_encoder(fps: u32) -> Result<Encoder, String> {
    Encoder::with_api_config(OpenH264API::from_source(), encoder_config(fps)).map_err(|failure| failure.to_string())
}

/// NAL units de um quadro codificado, sem o código de início do Annex B.
fn encode_nals(encoder: &mut Encoder, frame: &Frame) -> Result<(Vec<Vec<u8>>, bool), String> {
    let (width, height) = (frame.width, frame.height);
    let (luma, chroma) = (width * height, width * height / 4);
    let planes = (
        &frame.yuv[..luma],
        &frame.yuv[luma..luma + chroma],
        &frame.yuv[luma + chroma..],
    );
    let source = YUVSlices::new(planes, (width, height), (width, width / 2, width / 2));
    let encoded = encoder.encode(&source).map_err(|failure| failure.to_string())?;
    let idr = encoded.frame_type() == FrameType::IDR;
    let mut nals = Vec::new();
    for index in 0..encoded.num_layers() {
        let Some(layer) = encoded.layer(index) else { continue };
        for nal in 0..layer.nal_count() {
            if let Some(unit) = layer
                .nal_unit(nal)
                .map(strip_start_code)
                .filter(|unit| !unit.is_empty())
            {
                nals.push(unit.to_vec());
            }
        }
    }
    Ok((nals, idr))
}

fn strip_start_code(nal: &[u8]) -> &[u8] {
    if nal.starts_with(&[0, 0, 0, 1]) {
        &nal[4..]
    } else if nal.starts_with(&[0, 0, 1]) {
        &nal[3..]
    } else {
        nal
    }
}

/// SPS e PPS que o SDP anuncia: os de um codificador com a mesma configuração dos alimentadores (o OpenH264 com id
/// constante gera os mesmos conjuntos para a mesma resolução e configuração).
pub fn parameter_sets() -> &'static (Vec<u8>, Vec<u8>) {
    static SETS: OnceLock<(Vec<u8>, Vec<u8>)> = OnceLock::new();
    SETS.get_or_init(|| {
        let settings = SceneSettings::get();
        let frame = Frame::blank(settings.width, settings.height);
        let nals = new_encoder(settings.fps)
            .and_then(|mut encoder| encode_nals(&mut encoder, &frame))
            .map(|(nals, _)| nals)
            .unwrap_or_else(|failure| {
                eprintln!("video: H.264 encoder unavailable: {failure}");
                Vec::new()
            });
        let find = |kind: u8| {
            nals.iter()
                .find(|nal| nal[0] & 0x1f == kind)
                .cloned()
                .unwrap_or_default()
        };
        (find(7), find(8))
    })
}

/// Quadro I420 (Y, depois U e V em meia resolução). `depth` é a profundidade do que está pintado em cada amostra, na
/// mesma ordem (luminância, depois crominância em meia resolução); vazia num quadro que ainda não passou pelo teste de
/// profundidade.
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub yuv: Vec<u8>,
    depth: Vec<f32>,
    /// Trecho de cada linha (luminância, depois crominância) cuja profundidade o último quadro mudou: só ele volta à
    /// do fundo no quadro seguinte. Linha intocada: `(usize::MAX, 0)`.
    dirty: Vec<(usize, usize)>,
}

/// Cor em Y, U, V (BT.601, faixa limitada: o que o decodificador assume sem VUI).
fn yuv(rgb: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = rgb.map(f64::from);
    // Os três valores são positivos: somar meio e truncar arredonda como `round`, sem a chamada de biblioteca.
    [
        (16.5 + (65.738 * r + 129.057 * g + 25.064 * b) / 256.0) as u8,
        (128.5 + (-37.945 * r - 74.494 * g + 112.439 * b) / 256.0) as u8,
        (128.5 + (112.439 * r - 94.154 * g - 18.285 * b) / 256.0) as u8,
    ]
}

fn shade(rgb: [u8; 3], factor: f64) -> [u8; 3] {
    rgb.map(|channel| (f64::from(channel) * factor).round().clamp(0.0, 255.0) as u8)
}

fn blend(a: [f64; 3], b: [f64; 3], weight: f64) -> [f64; 3] {
    [0, 1, 2].map(|index| a[index] + (b[index] - a[index]) * weight)
}

impl Frame {
    fn blank(width: usize, height: usize) -> Self {
        let mut yuv = vec![128u8; width * height * 3 / 2];
        yuv[..width * height].fill(16);
        Self {
            width,
            height,
            yuv,
            depth: Vec::new(),
            dirty: Vec::new(),
        }
    }

    /// Converte RGB (um pixel por posição) em I420, com a crominância pela média de cada bloco 2x2. Mesma conta de
    /// [`yuv`], separada por plano: a luminância de cada pixel e a cor só uma vez por bloco (é o que pesa no fundo
    /// redesenhado a cada quadro durante um movimento do PTZ).
    fn from_rgb(width: usize, height: usize, rgb: &[[f64; 3]]) -> Self {
        let mut frame = Self::blank(width, height);
        let luma = width * height;
        // Arredonda somando meio e truncando (o mesmo que `round` para valores não negativos): `round` vira chamada
        // de biblioteca sem SSE4.1 e custava a maior parte do quadro.
        let byte = |c: f64| f64::from((c.clamp(0.0, 255.0) + 0.5) as u8);
        for (out, pixel) in frame.yuv[..luma].iter_mut().zip(rgb) {
            let [r, g, b] = pixel.map(byte);
            *out = (16.5 + (65.738 * r + 129.057 * g + 25.064 * b) / 256.0) as u8;
        }
        let chroma_width = width / 2;
        let (u_plane, v_plane) = frame.yuv[luma..].split_at_mut(luma / 4);
        for cy in 0..height / 2 {
            let (top, bottom) = (&rgb[2 * cy * width..], &rgb[(2 * cy + 1) * width..]);
            for cx in 0..chroma_width {
                let (a, b, c, d) = (top[2 * cx], top[2 * cx + 1], bottom[2 * cx], bottom[2 * cx + 1]);
                let mean = [0, 1, 2].map(|k| (a[k] + b[k] + c[k] + d[k]) / 4.0);
                let [_, u, v] = yuv(mean.map(|c| byte(c) as u8));
                u_plane[cy * chroma_width + cx] = u;
                v_plane[cy * chroma_width + cx] = v;
            }
        }
        frame
    }

    /// Pinta só a luminância de um retângulo (texto do relógio: branco ou preto, sem mexer na cor).
    fn fill_luma(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, value: u8) {
        for y in y0.min(self.height)..y1.min(self.height) {
            let row = y * self.width;
            self.yuv[row + x0.min(self.width)..row + x1.min(self.width)].fill(value);
        }
    }
}

/// Pixels (coluna, linha) cujo centro cai dentro do polígono convexo, linha a linha.
fn scan(quad: &[(f64, f64)], width: usize, height: usize, mut visit: impl FnMut(usize, usize)) {
    let (min_y, max_y) = quad
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), (_, y)| (lo.min(*y), hi.max(*y)));
    let first = (min_y - 0.5).ceil().max(0.0) as usize;
    let last = ((max_y - 0.5).floor().min(height as f64 - 1.0)).max(-1.0);
    if last < 0.0 {
        return;
    }
    for row in first..=last as usize {
        let center = row as f64 + 0.5;
        let (mut left, mut right) = (f64::MAX, f64::MIN);
        for index in 0..quad.len() {
            let (a, b) = (quad[index], quad[(index + 1) % quad.len()]);
            if (a.1 <= center) != (b.1 <= center) {
                let x = a.0 + (center - a.1) * (b.0 - a.0) / (b.1 - a.1);
                (left, right) = (left.min(x), right.max(x));
            }
        }
        if left > right {
            continue;
        }
        let from = (left - 0.5).ceil().max(0.0) as usize;
        let to = ((right - 0.5).floor().min(width as f64 - 1.0)).max(-1.0);
        if to < 0.0 || from as f64 > to {
            continue;
        }
        for column in from..=to as usize {
            visit(column, row);
        }
    }
}

/// Linha sem profundidade mudada desde o fundo.
const CLEAN: (usize, usize) = (usize::MAX, 0);

/// Elevação de um detalhe sobre a face em que está (vidro, lanterna, placa, janela, LED): ganha da própria face no
/// teste de profundidade sem passar na frente de mais nada.
const LIFT: f64 = 1e-3;

/// O quadro com teste de profundidade: cada amostra guarda a distância do que já foi pintado nela, e uma face só pinta
/// onde fica mais perto. A ordem de pintura não importa (fora o detalhe, que vem depois da face). A luminância e a
/// crominância têm cada uma o seu teste: a crominância é amostrada no centro do bloco 2x2, como no quadro sem
/// profundidade, para a cor de um pixel de borda não tingir o bloco inteiro.
struct Canvas<'a> {
    scene: &'a Scene,
    out: &'a mut Frame,
}

impl<'a> Canvas<'a> {
    /// Começa do que `out` já tem: a profundidade do fundo (objetos fixos), ou nada pintado se o quadro não tem.
    fn new(scene: &'a Scene, out: &'a mut Frame) -> Self {
        let samples = out.width * out.height + (out.width / 2) * (out.height / 2);
        if out.depth.len() != samples {
            out.depth = vec![f32::INFINITY; samples];
        }
        let rows = out.height + out.height / 2;
        if out.dirty.len() != rows {
            out.dirty = vec![CLEAN; rows];
        }
        Self { scene, out }
    }

    /// Grava a amostra `at` se o ponto do plano em (`x`, `y`) fica mais perto que o que já está nela; (`row`,
    /// `column`) é a posição dela em `Frame::dirty`.
    fn closer(
        &mut self,
        at: usize,
        (row, column): (usize, usize),
        plane: Plane,
        (x, y): (f64, f64),
        lift: f64,
    ) -> bool {
        // f32 basta: a 1 km a resolução é de 0,06 mm, bem abaixo de `LIFT`.
        let d = (self.scene.depth_at(plane, x, y) - lift) as f32;
        if d >= self.out.depth[at] {
            return false;
        }
        self.out.depth[at] = d;
        let span = &mut self.out.dirty[row];
        *span = (span.0.min(column), span.1.max(column));
        true
    }

    fn luma(&mut self, column: usize, row: usize, plane: Plane, lift: f64, y: u8) {
        let at = row * self.out.width + column;
        if self.closer(at, (row, column), plane, (column as f64 + 0.5, row as f64 + 0.5), lift) {
            self.out.yuv[at] = y;
        }
    }

    /// Amostra de crominância (`cx`, `cy`), no centro do bloco 2x2 da luminância.
    fn chroma(&mut self, cx: usize, cy: usize, plane: Plane, lift: f64, [_, u, v]: [u8; 3]) {
        let luma = self.out.width * self.out.height;
        let at = cy * (self.out.width / 2) + cx;
        let (x, y) = (2.0 * cx as f64 + 1.0, 2.0 * cy as f64 + 1.0);
        if self.closer(luma + at, (self.out.height + cy, cx), plane, (x, y), lift) {
            self.out.yuv[luma + at] = u;
            self.out.yuv[luma + luma / 4 + at] = v;
        }
    }

    /// Pinta o pixel (`column`, `row`); a crominância do bloco sai do pixel de baixo à direita, o mais perto do centro.
    fn pixel(&mut self, column: usize, row: usize, plane: Plane, lift: f64, rgb: [u8; 3]) {
        let (width, height) = (self.out.width, self.out.height);
        if column >= width || row >= height {
            return;
        }
        let color = yuv(rgb);
        self.luma(column, row, plane, lift, color[0]);
        if column % 2 == 1 && row % 2 == 1 {
            self.chroma(column / 2, row / 2, plane, lift, color);
        }
    }

    fn face(&mut self, quad: &[(f64, f64)], plane: Plane, lift: f64, rgb: [u8; 3]) {
        let (width, height) = (self.out.width, self.out.height);
        let color = yuv(rgb);
        scan(quad, width, height, |column, row| {
            self.luma(column, row, plane, lift, color[0])
        });
        let mut half = [(0.0, 0.0); 8];
        for (slot, (x, y)) in half.iter_mut().zip(quad) {
            *slot = (x / 2.0, y / 2.0);
        }
        let half = &half[..quad.len().min(half.len())];
        scan(half, width / 2, height / 2, |cx, cy| {
            self.chroma(cx, cy, plane, lift, color)
        });
    }

    /// Retângulo do canto de cima à esquerda (`x0`, `y0`) ao de baixo à direita (`x1`, `y1`).
    fn rect(&mut self, (x0, y0): (f64, f64), (x1, y1): (f64, f64), plane: Plane, lift: f64, rgb: [u8; 3]) {
        self.face(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], plane, lift, rgb);
    }
}

/// Fundo fixo da câmera: céu, linha de árvores, pasto, asfalto, acostamento e faixas pintadas.
pub fn background(scene: &Scene) -> Frame {
    let (width, height) = (scene.width as usize, scene.height as usize);
    let mut rgb = vec![[0.0; 3]; width * height];
    let sky_top = [150.0, 175.0, 205.0];
    let haze = [196.0, 205.0, 214.0];
    let grass = [86.0, 112.0, 62.0];
    let asphalt = [92.0, 94.0, 98.0];
    let shoulder = [112.0, 112.0, 110.0];
    let white = [228.0, 228.0, 228.0];
    let yellow = [222.0, 180.0, 40.0];
    let trees = [52.0, 74.0, 50.0];
    let sidewalk = [168.0, 164.0, 156.0];
    // Copas e ruído presos à cena, não ao pixel do quadro: contados a partir do centro e do horizonte e na escala do
    // foco, então num PTZ (`ptz.rs`) ou num recorte (`Scene::window`) a textura anda e cresce junto com a via. Na
    // origem, a faixa das copas e a largura de cada copa ficam como antes (2,5% e 3 pixels de 360).
    let tree_band = scene.focal * 0.025;
    let crown_width = (scene.focal / 120.0).max(1.0);
    let anchor_x = scene.center_x.floor() as i64;
    let anchor_y = scene.horizon.floor() as i64;
    let (asphalt_left, asphalt_right) = (scene.asphalt_left(), scene.asphalt_right());
    let band = scene.cross_band();
    for y in 0..height {
        let row_center = y as f64 + 0.5;
        let cell_y = (y as i64 - anchor_y) as u64;
        let row = &mut rgb[y * width..(y + 1) * width];
        if row_center < scene.horizon {
            let above = scene.horizon - row_center;
            let sky = blend(haze, sky_top, (above / scene.horizon).clamp(0.0, 1.0));
            for (x, pixel) in row.iter_mut().enumerate() {
                let offset = x as f64 + 0.5 - scene.center_x;
                // Copas recortadas logo acima do horizonte, de altura variável por coluna.
                let crown_cell = (offset / crown_width).floor() as i64;
                let crown = tree_band * (0.4 + 0.6 * unit(hash(&[crown_cell as u64, 5])));
                *pixel = if above < crown {
                    let noise = (unit(hash(&[(x as i64 - anchor_x) as u64, cell_y, 77])) - 0.5) * 10.0;
                    trees.map(|c| c + noise * 0.8)
                } else {
                    sky
                };
            }
            continue;
        }
        // Distância, tamanho do pixel, neblina e a transversal dependem só da linha.
        let d = scene.focal * scene.camera_height() / (row_center - scene.horizon);
        let pixel_m = d / scene.focal;
        let fog = 1.0 - (-d / 450.0).exp();
        let cross = band.filter(|(near, far)| d >= *near && d <= *far);
        let on_divider = cross.is_some_and(|(near, far)| {
            let row_m = d * d / (scene.focal * scene.camera_height());
            (d - (near + far) / 2.0).abs() < 0.12 + row_m / 2.0
        });
        for (x, pixel) in row.iter_mut().enumerate() {
            let noise = (unit(hash(&[(x as i64 - anchor_x) as u64, cell_y, 77])) - 0.5) * 10.0;
            let u = (x as f64 + 0.5 - scene.center_x) * pixel_m;
            if let Some(spot) = scene.ground_at(u, d, pixel_m) {
                let (surface, grain) = match spot.surface {
                    Surface::Asphalt => (asphalt, 0.6),
                    Surface::Sidewalk => (sidewalk, 0.8),
                    Surface::Off => (grass, 1.5),
                };
                let painted = blend(blend(surface, white, spot.white), yellow, spot.yellow);
                *pixel = blend(painted.map(|c| c + noise * grain), haze, fog);
                continue;
            }
            let on_main = u >= asphalt_left && u <= asphalt_right;
            let base = if cross.is_some() {
                // A transversal: asfalto de ponta a ponta, com a divisa amarela fora do cruzamento.
                let color = if on_divider && !on_main { yellow } else { asphalt };
                color.map(|c| c + noise * 0.6)
            } else if on_main {
                let surface = if u < scene.lanes_left || u > scene.lanes_right {
                    shoulder
                } else {
                    asphalt
                };
                let painted = paint(scene, u, d, pixel_m, surface, white, yellow);
                crossing_paint(scene, u, d, painted, white).map(|c| c + noise * 0.6)
            } else if band.is_some() && u >= asphalt_left - SIDEWALK_M && u <= asphalt_right + SIDEWALK_M {
                sidewalk.map(|c| c + noise * 0.8)
            } else {
                grass.map(|c| c + noise * 1.5)
            };
            // Neblina leve: o fundo some no horizonte.
            *pixel = blend(base, haze, fog);
        }
    }
    let mut frame = Frame::from_rgb(width, height, &rgb);
    let mut canvas = Canvas::new(scene, &mut frame);
    for prop in scene.props() {
        for solid in &prop.solids {
            draw_solid(&mut canvas, solid);
        }
    }
    frame
}

/// Largura da calçada de cada lado da via, quando há transversal (cena urbana), em metros.
const SIDEWALK_M: f64 = 3.5;

/// Faixa de pedestres e linha de retenção da via principal antes e depois da transversal.
fn crossing_paint(scene: &Scene, u: f64, d: f64, color: [f64; 3], white: [f64; 3]) -> [f64; 3] {
    let Some((near, far)) = scene.cross_band() else {
        return color;
    };
    let on_lanes = u >= scene.lanes_left && u <= scene.lanes_right;
    if !on_lanes {
        return color;
    }
    // Zebrado de 0,5 m a cada 1 m, de 3 m de largura, a 1 m da transversal.
    let zebra = (d >= near - 4.0 && d <= near - 1.0) || (d >= far + 1.0 && d <= far + 4.0);
    if zebra && (u - scene.lanes_left).rem_euclid(1.0) < 0.5 {
        return white;
    }
    // Retenção: quem se afasta para antes da transversal (do lado de cá); quem vem, do lado de lá.
    let outbound = scene.median.is_none_or(|median| u >= median);
    let stop = if outbound {
        d >= near - 5.0 && d <= near - 4.6
    } else {
        d >= far + 4.6 && d <= far + 5.0
    };
    if stop { white } else { color }
}

/// Mistura as faixas pintadas no asfalto, pela fração do pixel (em metros) que cada linha cobre.
fn paint(
    scene: &Scene,
    u: f64,
    d: f64,
    pixel_m: f64,
    surface: [f64; 3],
    white: [f64; 3],
    yellow: [f64; 3],
) -> [f64; 3] {
    let coverage = |center: f64, half: f64| {
        let (lo, hi) = (u - pixel_m / 2.0, u + pixel_m / 2.0);
        ((hi.min(center + half) - lo.max(center - half)).max(0.0) / pixel_m).min(1.0)
    };
    let mut color = surface;
    for edge in [scene.lanes_left, scene.lanes_right] {
        color = blend(color, white, coverage(edge, 0.1));
    }
    // Tracejado: 3 m pintados a cada 10 m.
    if d.rem_euclid(10.0) < 3.0 {
        for divider in &scene.dividers {
            color = blend(color, white, coverage(*divider, 0.08));
        }
    }
    if let Some(median) = scene.median {
        color = blend(color, yellow, coverage(median - 0.15, 0.07));
        color = blend(color, yellow, coverage(median + 0.15, 0.07));
    }
    color
}

/// Pinta os objetos fixos e os veículos do instante `t` sobre o fundo, com teste de profundidade, e o relógio no
/// canto.
pub fn render(scene: &Scene, background: &Frame, t: f64, out: &mut Frame) {
    out.yuv.clone_from(&background.yuv);
    restore_depth(background, out);
    paint_scene(scene, t, out);
    if VideoSettings::get().osd {
        draw_clock(out, t);
    }
}

/// Volta a profundidade de `out` à do fundo: inteira na primeira vez, depois só os trechos que o quadro anterior mudou.
fn restore_depth(background: &Frame, out: &mut Frame) {
    if out.depth.len() != background.depth.len() || out.dirty.len() != background.dirty.len() {
        out.depth.clone_from(&background.depth);
        out.dirty = vec![CLEAN; background.dirty.len()];
        return;
    }
    let (width, height) = (out.width, out.height);
    for (row, span) in out.dirty.iter_mut().enumerate() {
        if span.0 > span.1 {
            continue;
        }
        let start = if row < height {
            row * width
        } else {
            width * height + (row - height) * (width / 2)
        };
        let range = start + span.0..start + span.1 + 1;
        out.depth[range.clone()].copy_from_slice(&background.depth[range]);
        *span = CLEAN;
    }
}

/// O quadro da cena no instante `t` sem o relógio, para o recorte do leitor de placas (`alpr.rs`): `scene` costuma
/// ser a janela de uma cena em resolução maior (`Scene::window`).
pub fn render_still(scene: &Scene, t: f64) -> Frame {
    let mut out = background(scene);
    paint_scene(scene, t, &mut out);
    out
}

/// O quadro que a câmera mostra no instante `t`, como o vídeo (com o relógio, se ligado): a foto (`snapshot.rs`).
pub fn render_view(scene: &Scene, t: f64) -> Frame {
    let mut out = (*cached_background(scene)).clone();
    paint_scene(scene, t, &mut out);
    if VideoSettings::get().osd {
        draw_clock(&mut out, t);
    }
    out
}

/// O fundo da cena, guardado pelo enquadramento: fotos seguidas da mesma câmera (e da mesma posição do PTZ) não
/// redesenham o chão e os objetos fixos a cada pedido. Guarda os últimos `KEPT` enquadramentos.
fn cached_background(scene: &Scene) -> Arc<Frame> {
    const KEPT: usize = 16;
    type Cache = Mutex<Vec<(u64, Arc<Frame>)>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let key = scene.framing_key();
    let cache = CACHE.get_or_init(Cache::default);
    if let Some(found) = lock_cache(cache).iter().find(|(stored, _)| *stored == key) {
        return found.1.clone();
    }
    let painted = Arc::new(background(scene));
    let mut entries = lock_cache(cache);
    if entries.len() >= KEPT {
        entries.remove(0);
    }
    entries.push((key, painted.clone()));
    painted
}

fn lock_cache<T>(cache: &Mutex<T>) -> MutexGuard<'_, T> {
    cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// O que muda com `t` sobre o fundo (que já traz os objetos fixos e a profundidade deles): LEDs dos PMVs, lâmpadas
/// dos semáforos e os veículos.
fn paint_scene(scene: &Scene, t: f64, out: &mut Frame) {
    let mut canvas = Canvas::new(scene, out);
    for prop in scene.props() {
        for solid in &prop.solids {
            draw_live(&mut canvas, solid, t);
        }
    }
    for vehicle in scene.vehicles_at(t) {
        paint_vehicle(&mut canvas, &vehicle);
    }
}

#[cfg(test)]
fn draw_vehicle(scene: &Scene, vehicle: &Vehicle, out: &mut Frame) {
    paint_vehicle(&mut Canvas::new(scene, out), vehicle);
}

fn paint_vehicle(canvas: &mut Canvas<'_>, vehicle: &Vehicle) {
    for face in canvas.scene.faces(vehicle) {
        let color = if face.shade == 0.0 {
            [38, 38, 40]
        } else {
            shade(vehicle.color, face.shade)
        };
        canvas.face(&face.quad, face.plane, 0.0, color);
        if let Some(part) = face.part {
            draw_details(vehicle, part, &face.quad, face.plane, canvas);
        }
    }
    if let Some(plate) = canvas.scene.plate(vehicle) {
        draw_plate(&plate, canvas.scene.plate_plane(vehicle), canvas);
    }
}

/// A parte fixa de um sólido da cena, pintada uma vez no fundo: as faces com a cor sombreada e as janelas.
fn draw_solid(canvas: &mut Canvas<'_>, solid: &Solid) {
    let scene = canvas.scene;
    for face in scene.solid_faces(solid) {
        let color = match solid.look {
            Look::Lamp => solid.color,
            _ => shade(solid.color, face.shade),
        };
        canvas.face(&face.quad, face.plane, 0.0, color);
    }
    if let Look::Facade = solid.look {
        draw_windows(canvas, solid);
    }
}

/// A parte de um sólido que muda a cada quadro: os LEDs do PMV e as lâmpadas do semáforo.
fn draw_live(canvas: &mut Canvas<'_>, solid: &Solid, t: f64) {
    let scene = canvas.scene;
    let front = solid.near >= scene.clip_distance();
    match &solid.look {
        Look::PmvBoard(id) if front => draw_board(canvas, solid, pmv::board(id).as_deref()),
        Look::SignalHead if front => {
            let light = scene.lights_at(t).map_or(Light::Green, |(main, _)| main);
            draw_signal(canvas, solid, light);
        }
        _ => {}
    }
}

/// Janelas da fachada: térreo com vitrine e um andar a cada 3 m, na face da frente e na lateral virada para a via.
fn draw_windows(canvas: &mut Canvas<'_>, solid: &Solid) {
    let scene = canvas.scene;
    let key = |n: u64| unit(hash(&[solid.near.to_bits(), solid.left.to_bits(), 70, n]));
    let glass = |n: u64| {
        let tone = 0.75 + 0.5 * key(n);
        [52.0 * tone, 64.0 * tone, 80.0 * tone].map(|c: f64| c.min(255.0) as u8)
    };
    let mut floors = vec![(0.4, 2.6)];
    let mut z = 3.0;
    while z + 2.2 <= solid.top {
        floors.push((z + 0.8, z + 2.2));
        z += 3.0;
    }
    if solid.near >= scene.clip_distance() {
        let plane = Plane::Depth(solid.near);
        let mut u = solid.left + 0.8;
        let mut n = 0u64;
        while u + 1.2 <= solid.right - 0.6 {
            for (floor, (z0, z1)) in floors.iter().enumerate() {
                let (x0, y0) = scene.project(u, solid.near, *z1);
                let (x1, y1) = scene.project(u + 1.2, solid.near, *z0);
                canvas.rect((x0, y0), (x1, y1), plane, LIFT, glass(n * 64 + floor as u64));
            }
            u += 2.4;
            n += 1;
        }
    }
    let side = if solid.left > 0.0 {
        Some(solid.left)
    } else if solid.right < 0.0 {
        Some(solid.right)
    } else {
        None
    };
    if let Some(at) = side {
        let plane = Plane::Lateral(at);
        let mut d = solid.near.max(scene.clip_distance()) + 0.8;
        let mut n = 1000u64;
        while d + 1.6 <= solid.far - 0.6 {
            for (floor, (z0, z1)) in floors.iter().enumerate() {
                let quad = [
                    scene.project(at, d, *z0),
                    scene.project(at, d + 1.6, *z0),
                    scene.project(at, d + 1.6, *z1),
                    scene.project(at, d, *z1),
                ];
                canvas.face(&quad, plane, LIFT, glass(n * 64 + floor as u64));
            }
            d += 3.0;
            n += 1;
        }
    }
}

/// O painel do PMV: a matriz de LEDs do simulador de PMVs reduzida aos pixels que o painel ocupa no quadro, cada
/// pixel com o brilho médio dos LEDs que cobre. Sem conteúdo (sem `CAMERA_SCENE_PMV_URL` ou antes da primeira
/// leitura), fica a face escura.
fn draw_board(canvas: &mut Canvas<'_>, solid: &Solid, board: Option<&pmv::Board>) {
    let Some(board) = board else { return };
    let scene = canvas.scene;
    let (margin_u, margin_z) = ((solid.right - solid.left) * 0.04, (solid.top - solid.bottom) * 0.06);
    let (x0, y0) = scene.project(solid.left + margin_u, solid.near, solid.top - margin_z);
    let (x1, y1) = scene.project(solid.right - margin_u, solid.near, solid.bottom + margin_z);
    if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
        return;
    }
    let dark = [16.0, 16.0, 16.0];
    let lit = board.lit.map(f64::from);
    let plane = Plane::Depth(solid.near);
    let (first_x, last_x) = (x0.floor().max(0.0) as usize, x1.ceil().max(0.0) as usize);
    let (first_y, last_y) = (y0.floor().max(0.0) as usize, y1.ceil().max(0.0) as usize);
    for row in first_y..last_y {
        for column in first_x..last_x {
            let (px0, px1) = (column as f64, column as f64 + 1.0);
            let (py0, py1) = (row as f64, row as f64 + 1.0);
            let (fx0, fx1) = (((px0.max(x0)) - x0) / (x1 - x0), ((px1.min(x1)) - x0) / (x1 - x0));
            let (fy0, fy1) = (((py0.max(y0)) - y0) / (y1 - y0), ((py1.min(y1)) - y0) / (y1 - y0));
            if fx1 <= fx0 || fy1 <= fy0 {
                continue;
            }
            let level = board.coverage(fx0, fy0, fx1, fy1);
            let color = blend(dark, lit, level.clamp(0.0, 1.0)).map(|c| c.round().clamp(0.0, 255.0) as u8);
            canvas.pixel(column, row, plane, LIFT, color);
        }
    }
}

/// Grupo focal: vermelho, amarelo e verde de cima para baixo, aceso o da cor de agora.
fn draw_signal(canvas: &mut Canvas<'_>, solid: &Solid, light: Light) {
    let scene = canvas.scene;
    let plane = Plane::Depth(solid.near);
    let height = solid.top - solid.bottom;
    let size = ((solid.right - solid.left) * 0.7).min(height / 3.0 * 0.8);
    let center_u = (solid.left + solid.right) / 2.0;
    let lamps = [
        (Light::Red, [255, 40, 30], [70, 22, 20]),
        (Light::Yellow, [255, 190, 20], [72, 58, 16]),
        (Light::Green, [40, 230, 90], [16, 60, 30]),
    ];
    for (index, (color, on, off)) in lamps.iter().enumerate() {
        let center_z = solid.top - height * (index as f64 * 2.0 + 1.0) / 6.0;
        let (x0, y0) = scene.project(center_u - size / 2.0, solid.near, center_z + size / 2.0);
        let (x1, y1) = scene.project(center_u + size / 2.0, solid.near, center_z - size / 2.0);
        canvas.rect(
            (x0, y0),
            (x1, y1),
            plane,
            LIFT,
            if *color == light { *on } else { *off },
        );
    }
}

/// Placa no padrão Mercosul: fundo branco, faixa azul em cima e o texto em preto com a fonte do relógio. Pequena
/// demais para caber um glifo legível, sai só o retângulo.
fn draw_plate(plate: &PlateView, plane: Plane, canvas: &mut Canvas<'_>) {
    let [x0, y0, x1, y1] = plate.rect;
    if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
        return;
    }
    canvas.rect((x0, y0), (x1, y1), plane, 2.0 * LIFT, [236, 236, 232]);
    let band = y0 + (y1 - y0) * plate.band;
    canvas.rect((x0, y0), (x1, band), plane, 3.0 * LIFT, [20, 60, 150]);
    // Abaixo de 5 pixels por caractere o glifo vira borrão: o vídeo em resolução normal não chega lá.
    if plate.char_height < 5.0 {
        return;
    }
    let cell = plate.char_height / 7.0;
    let lines = plate.lines.len() as f64;
    let spacing = ((y1 - band) - plate.char_height * lines) / (lines + 1.0);
    for (row, line) in plate.lines.iter().enumerate() {
        let width = (line.len() as f64 * 6.0 - 1.0) * cell;
        let left = (x0 + x1) / 2.0 - width / 2.0;
        let top = band + spacing + row as f64 * (plate.char_height + spacing);
        for (index, character) in line.chars().enumerate() {
            for (glyph_row, bits) in glyph(character).iter().enumerate() {
                for column in 0..5 {
                    if bits & (0x10 >> column) != 0 {
                        let x = left + (index as f64 * 6.0 + column as f64) * cell;
                        let y = top + glyph_row as f64 * cell;
                        canvas.rect((x, y), (x + cell, y + cell), plane, 3.0 * LIFT, [16, 16, 18]);
                    }
                }
            }
        }
    }
}

/// Vidro, faróis ou lanternas na face mais próxima de cada bloco.
fn draw_details(vehicle: &Vehicle, part: Part, face: &[(f64, f64); 4], plane: Plane, out: &mut Canvas<'_>) {
    // A face é um quadrilátero (base à esquerda, base à direita, topo à direita, topo à esquerda): reto na via,
    // trapézio num veículo girado. Os detalhes vão em frações dela.
    let (w, h) = (face[1].0 - face[0].0, face[0].1 - face[3].1);
    if w.abs() < 3.0 || h < 2.0 {
        return;
    }
    let at = |fx: f64, fy: f64| {
        let bottom = (
            face[0].0 + (face[1].0 - face[0].0) * fx,
            face[0].1 + (face[1].1 - face[0].1) * fx,
        );
        let top = (
            face[3].0 + (face[2].0 - face[3].0) * fx,
            face[3].1 + (face[2].1 - face[3].1) * fx,
        );
        (bottom.0 + (top.0 - bottom.0) * fy, bottom.1 + (top.1 - bottom.1) * fy)
    };
    // De um canto (fração `a`) ao oposto (`b`), como a face: um retângulo na via, um trapézio girado.
    let area = |out: &mut Canvas<'_>, a: (f64, f64), b: (f64, f64), lift: f64, rgb| {
        let quad = [at(a.0, b.1), at(b.0, b.1), at(b.0, a.1), at(a.0, a.1)];
        out.face(&quad, plane, lift, rgb);
    };
    let rect = |out: &mut Canvas<'_>, a: (f64, f64), b: (f64, f64), rgb| area(out, a, b, LIFT, rgb);
    let glass = [44, 52, 62];
    let lamp = if vehicle.facing { [250, 245, 200] } else { [210, 30, 30] };
    // Frações de pelo menos um pixel.
    let (fw, fh) = (|share: f64| share.max(1.0 / w.abs()), |share: f64| share.max(1.0 / h));
    let lamps = |out: &mut Canvas<'_>, height: f64| {
        let (lw, lh) = (fw(0.14), fh(0.12));
        area(out, (0.04, height + lh), (0.04 + lw, height), 2.0 * LIFT, lamp);
        area(out, (0.96 - lw, height + lh), (0.96, height), 2.0 * LIFT, lamp);
    };
    if vehicle.crossing != Crossing::No {
        // De lado: só as janelas laterais (e o piloto da moto).
        match (vehicle.class, part) {
            (Class::Car, Part::Cabin) => rect(out, (0.06, 0.85), (0.94, 0.12), glass),
            (Class::Bus, _) => rect(out, (0.04, 0.9), (0.96, 0.55), glass),
            (Class::Truck, Part::Cab) => rect(out, (0.15, 0.92), (0.85, 0.58), glass),
            (Class::Motorcycle, _) => rect(out, (0.35, 1.0), (0.65, 0.5), [30, 30, 34]),
            _ => {}
        }
        return;
    }
    match (vehicle.class, part) {
        (Class::Car, Part::Cabin) => rect(out, (0.08, 0.85), (0.92, 0.1), glass),
        (Class::Car, _) => lamps(out, 0.6),
        (Class::Bus, _) => {
            if vehicle.facing {
                rect(out, (0.05, 0.92), (0.95, 0.45), glass);
            } else {
                rect(out, (0.1, 0.9), (0.9, 0.62), glass);
            }
            lamps(out, 0.22);
        }
        (Class::Truck, Part::Cab) => {
            rect(out, (0.08, 0.92), (0.92, 0.58), glass);
            lamps(out, 0.25);
        }
        (Class::Truck, _) => {
            // Porta do baú: a linha do meio e as lanternas embaixo.
            rect(out, (0.49, 0.95), (0.51, 0.1), shade(vehicle.color, 0.6));
            lamps(out, 0.12);
        }
        (Class::Motorcycle, _) => {
            // Piloto: um bloco escuro estreito sobre a moto, e um farol ou lanterna no meio.
            rect(out, (0.2, 1.0), (0.8, 0.5), [30, 30, 34]);
            let (lw, lh) = (fw(0.3), fh(0.08));
            area(out, (0.5 - lw / 2.0, 0.3 + lh), (0.5 + lw / 2.0, 0.3), 2.0 * LIFT, lamp);
        }
    }
}

/// Glifos 5x7 do relógio e das placas: uma linha por byte, bit 4 à esquerda.
fn glyph(character: char) -> [u8; 7] {
    match character {
        '0' => [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
        '1' => [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
        '2' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1f],
        '3' => [0x1e, 0x01, 0x01, 0x0e, 0x01, 0x01, 0x1e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        '6' => [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
        '-' => [0, 0, 0, 0x1f, 0, 0, 0],
        ':' => [0, 0x0c, 0x0c, 0, 0x0c, 0x0c, 0],
        '.' => [0, 0, 0, 0, 0, 0x0c, 0x0c],
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1c, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1c],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0a],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x11, 0x0a, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        _ => [0; 7],
    }
}

/// O instante do quadro, em UTC com milissegundos, no canto de cima à esquerda (como o OSD de uma câmera).
fn draw_clock(out: &mut Frame, t: f64) {
    // Arredonda ao milissegundo: `n / fps` em ponto flutuante cai um tico abaixo da marca.
    let time = UNIX_EPOCH + Duration::from_millis((t.max(0.0) * 1000.0).round() as u64);
    let text = camazotz_sim::format_utc(time).replace('T', " ").replace('Z', " UTC");
    let scale = (out.height / 240).max(1);
    let (x0, y0) = (6 * scale, 4 * scale);
    let advance = 6 * scale;
    out.fill_luma(
        x0 - scale,
        y0 - scale,
        x0 + advance * text.len() + scale,
        y0 + 8 * scale,
        16,
    );
    for (index, character) in text.chars().enumerate() {
        for (row, bits) in glyph(character).iter().enumerate() {
            for column in 0..5 {
                if bits & (0x10 >> column) != 0 {
                    let (x, y) = (x0 + index * advance + column * scale, y0 + row * scale);
                    out.fill_luma(x, y, x + scale, y + scale, 235);
                }
            }
        }
    }
}

/// Um quadro codificado: número na grade (`index / fps` é o instante da cena), série do alimentador e NAL units.
pub struct Encoded {
    pub serial: u64,
    pub index: u64,
    pub idr: bool,
    pub nals: Vec<Vec<u8>>,
}

struct FeedState {
    frames: VecDeque<Arc<Encoded>>,
    subscribers: usize,
    want_idr: bool,
    running: bool,
}

/// O alimentador de uma instância: a thread que codifica e os quadros recentes que as sessões leem.
pub struct Feed {
    instance: usize,
    state: Mutex<FeedState>,
}

impl Feed {
    fn lock(&self) -> MutexGuard<'_, FeedState> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registra uma sessão: pede IDR e liga a thread se estava parada. Devolve a série do último quadro pronto (o IDR
    /// pedido vem depois dele).
    fn subscribe(self: &Arc<Self>) -> u64 {
        let mut state = self.lock();
        let latest = state.frames.back().map_or(0, |frame| frame.serial);
        state.subscribers += 1;
        state.want_idr = true;
        if !state.running {
            state.running = true;
            let feed = self.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("video-{}", self.instance))
                .spawn(move || feed.run());
            if let Err(failure) = spawned {
                eprintln!("video: cannot start the encoder thread: {failure}");
                state.running = false;
            }
        }
        latest
    }

    fn unsubscribe(&self) {
        let mut state = self.lock();
        state.subscribers = state.subscribers.saturating_sub(1);
    }

    fn run(self: Arc<Self>) {
        let settings = SceneSettings::get();
        let fps = f64::from(settings.fps);
        let scene = Scene::new(settings, self.instance);
        let base = background(&scene);
        let mut frame = base.clone();
        // Enquadramento do PTZ (`ptz.rs`): a cena e o fundo da posição do quadro. O fundo só é redesenhado quando a
        // posição muda (durante o movimento, um por quadro); na origem, volta o fundo guardado.
        let ptz = Ptz::global();
        let (width, height) = (scene.width, scene.height);
        let (mut framing, mut view, mut view_background) = (None, scene.clone(), base.clone());
        let mut encoder = match new_encoder(settings.fps) {
            Ok(encoder) => encoder,
            Err(failure) => {
                eprintln!("video: H.264 encoder unavailable: {failure}");
                self.lock().running = false;
                return;
            }
        };
        let keep = (VideoSettings::get().gop_frames as usize + settings.fps as usize).max(8);
        let (mut last, mut serial, mut idle_since) = (0u64, 0u64, None::<SystemTime>);
        loop {
            let now = epoch_seconds(SystemTime::now());
            // O próximo quadro da grade que ainda dá tempo de codificar antes da hora dele.
            let index = (((now + LEAD.as_secs_f64()) * fps).ceil() as u64).max(last + 1);
            let encode_at = index as f64 / fps - LEAD.as_secs_f64();
            if encode_at > now {
                std::thread::sleep(Duration::from_secs_f64(encode_at - now));
            }
            let force = {
                let mut state = self.lock();
                if state.subscribers == 0 {
                    let since = *idle_since.get_or_insert_with(SystemTime::now);
                    if since.elapsed().unwrap_or_default() >= IDLE_STOP {
                        state.running = false;
                        state.frames.clear();
                        return;
                    }
                } else {
                    idle_since = None;
                }
                std::mem::take(&mut state.want_idr)
            };
            let t = index as f64 / fps;
            let wanted = ptz.framing_at(self.instance, t);
            if wanted != framing {
                (view, view_background) = match wanted {
                    Some(position) => {
                        let view = ptz.view(&scene, position, width, height);
                        let painted = background(&view);
                        (view, painted)
                    }
                    None => (scene.clone(), base.clone()),
                };
                framing = wanted;
            }
            render(&view, &view_background, t, &mut frame);
            if force {
                encoder.force_intra_frame();
            }
            let (nals, idr) = match encode_nals(&mut encoder, &frame) {
                Ok(encoded) => encoded,
                Err(failure) => {
                    eprintln!("video: encoding frame {index} failed: {failure}");
                    last = index;
                    continue;
                }
            };
            last = index;
            serial += 1;
            if nals.is_empty() {
                continue;
            }
            let mut state = self.lock();
            state.frames.push_back(Arc::new(Encoded {
                serial,
                index,
                idr,
                nals,
            }));
            while state.frames.len() > keep {
                state.frames.pop_front();
            }
        }
    }
}

/// O alimentador da instância (criado na primeira sessão).
fn feed(instance: usize) -> Arc<Feed> {
    static FEEDS: OnceLock<Mutex<HashMap<usize, Arc<Feed>>>> = OnceLock::new();
    let feeds = FEEDS.get_or_init(Mutex::default);
    let mut feeds = feeds.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    feeds
        .entry(instance)
        .or_insert_with(|| {
            Arc::new(Feed {
                instance,
                state: Mutex::new(FeedState {
                    frames: VecDeque::new(),
                    subscribers: 0,
                    want_idr: false,
                    running: false,
                }),
            })
        })
        .clone()
}

/// Índice do próximo quadro que um alimentador codifica a partir de agora.
pub fn next_frame_index() -> u64 {
    let fps = f64::from(SceneSettings::get().fps);
    ((epoch_seconds(SystemTime::now()) + LEAD.as_secs_f64()) * fps).ceil() as u64
}

fn epoch_seconds(time: SystemTime) -> f64 {
    time.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

/// Estado RTP de uma sessão: canal intercalado, SSRC, sequência e os contadores do relatório do remetente.
#[derive(Debug, Clone)]
pub struct RtpState {
    pub channel: u8,
    pub ssrc: u32,
    pub sequence: u16,
    pub packets: u32,
    pub octets: u32,
}

/// Empacota as NAL units de um access unit em RTP H.264 (modo 1): uma NAL por pacote quando cabe, FU-A quando não; o
/// marcador vai no último pacote do access unit. Cada pacote sai num quadro `$` do canal da sessão.
pub fn packetize(nals: &[Vec<u8>], timestamp: u32, rtp: &mut RtpState, out: &mut Vec<u8>) {
    let count = nals.len();
    for (position, nal) in nals.iter().enumerate() {
        let last_nal = position + 1 == count;
        if nal.len() <= MAX_PAYLOAD {
            push_packet(rtp, timestamp, last_nal, &[nal], out);
            continue;
        }
        let indicator = (nal[0] & 0xe0) | 28;
        let kind = nal[0] & 0x1f;
        let chunks: Vec<&[u8]> = nal[1..].chunks(MAX_PAYLOAD - 2).collect();
        for (index, chunk) in chunks.iter().enumerate() {
            let (start, end) = (index == 0, index + 1 == chunks.len());
            let header = (u8::from(start) << 7) | (u8::from(end) << 6) | kind;
            push_packet(rtp, timestamp, last_nal && end, &[&[indicator, header], chunk], out);
        }
    }
}

fn push_packet(rtp: &mut RtpState, timestamp: u32, marker: bool, payload: &[&[u8]], out: &mut Vec<u8>) {
    let size: usize = payload.iter().map(|part| part.len()).sum();
    let length = 12 + size;
    out.push(INTERLEAVED);
    out.push(rtp.channel);
    out.extend_from_slice(&(length as u16).to_be_bytes());
    out.push(0x80);
    out.push((u8::from(marker) << 7) | 96);
    out.extend_from_slice(&rtp.sequence.to_be_bytes());
    out.extend_from_slice(&timestamp.to_be_bytes());
    out.extend_from_slice(&rtp.ssrc.to_be_bytes());
    for part in payload {
        out.extend_from_slice(part);
    }
    rtp.sequence = rtp.sequence.wrapping_add(1);
    rtp.packets = rtp.packets.wrapping_add(1);
    rtp.octets = rtp.octets.wrapping_add(size as u32);
}

/// RTCP composto (SR + SDES com CNAME) no canal ímpar da sessão: liga o timestamp RTP ao relógio de parede (NTP).
pub fn sender_report(rtp: &RtpState, seconds: f64, timestamp: u32, out: &mut Vec<u8>) {
    let whole = seconds.floor();
    let ntp_seconds = (whole as u64 + NTP_OFFSET) as u32;
    let ntp_fraction = ((seconds - whole) * 4_294_967_296.0) as u32;
    let mut packet = Vec::with_capacity(64);
    packet.extend_from_slice(&[0x80, 200, 0, 6]);
    packet.extend_from_slice(&rtp.ssrc.to_be_bytes());
    packet.extend_from_slice(&ntp_seconds.to_be_bytes());
    packet.extend_from_slice(&ntp_fraction.to_be_bytes());
    packet.extend_from_slice(&timestamp.to_be_bytes());
    packet.extend_from_slice(&rtp.packets.to_be_bytes());
    packet.extend_from_slice(&rtp.octets.to_be_bytes());
    let cname = b"camera@sim";
    let mut chunk = rtp.ssrc.to_be_bytes().to_vec();
    chunk.extend_from_slice(&[1, cname.len() as u8]);
    chunk.extend_from_slice(cname);
    chunk.push(0);
    while !chunk.len().is_multiple_of(4) {
        chunk.push(0);
    }
    packet.extend_from_slice(&[0x81, 202]);
    packet.extend_from_slice(&((chunk.len() / 4) as u16).to_be_bytes());
    packet.extend_from_slice(&chunk);
    out.push(INTERLEAVED);
    out.push(rtp.channel.wrapping_add(1));
    out.extend_from_slice(&(packet.len() as u16).to_be_bytes());
    out.extend_from_slice(&packet);
}

/// O vídeo ao vivo de uma sessão RTSP: lê os quadros do alimentador da instância e os manda na hora de cada um.
pub struct LiveRtp {
    feed: Arc<Feed>,
    rtp: RtpState,
    /// Base aleatória do timestamp RTP (somada a `index · 90000 / fps`).
    timestamp_base: u32,
    /// Série do próximo quadro a mandar; `None` até o primeiro IDR.
    next: Option<u64>,
    /// Só um IDR com série maior que esta abre a sessão (um quadro antigo atrasaria o vídeo).
    after: u64,
    last_report: Option<u64>,
    fps: u32,
}

impl LiveRtp {
    /// Liga a sessão ao alimentador de `instance`. `timestamp_base` é o `rtptime` do `RTP-Info`, que vale para o
    /// quadro de índice 0: o timestamp de cada quadro é a base mais o instante dele no relógio de 90 kHz.
    pub fn new(instance: usize, rtp: RtpState, timestamp_base: u32) -> Self {
        let feed = feed(instance);
        let after = feed.subscribe();
        Self {
            feed,
            rtp,
            timestamp_base,
            next: None,
            after,
            last_report: None,
            fps: SceneSettings::get().fps,
        }
    }

    /// Timestamp RTP do quadro `index`.
    pub fn timestamp(&self, index: u64) -> u32 {
        let ticks = u128::from(index) * 90_000 / u128::from(self.fps);
        self.timestamp_base.wrapping_add(ticks as u32)
    }

    /// O próximo quadro a mandar: o primeiro IDR codificado depois da entrada da sessão, depois cada quadro em ordem;
    /// se a sessão ficou para trás e perdeu quadros, pede outro IDR e espera por ele.
    fn pick(&mut self) -> Option<Arc<Encoded>> {
        let mut state = self.feed.lock();
        let found = match self.next {
            Some(serial) if state.frames.front().is_some_and(|front| front.serial <= serial) => {
                state.frames.iter().find(|frame| frame.serial >= serial).cloned()
            }
            Some(_) => {
                state.want_idr = true;
                self.next = None;
                self.after = state.frames.back().map_or(0, |frame| frame.serial);
                None
            }
            None => state
                .frames
                .iter()
                .find(|frame| frame.idr && frame.serial > self.after)
                .cloned(),
        };
        if let Some(frame) = &found {
            self.next = Some(frame.serial + 1);
        }
        found
    }
}

impl Drop for LiveRtp {
    fn drop(&mut self) {
        self.feed.unsubscribe();
    }
}

impl camazotz_sim::StreamSource for LiveRtp {
    fn next_item(&mut self) -> Option<camazotz_sim::StreamItem> {
        let Some(frame) = self.pick() else {
            return Some(camazotz_sim::StreamItem::new(POLL, Vec::new()));
        };
        let at = frame.index as f64 / f64::from(self.fps);
        let send_at = at + VideoSettings::get().latency;
        let wait = Duration::from_secs_f64((send_at - epoch_seconds(SystemTime::now())).max(0.0));
        let timestamp = self.timestamp(frame.index);
        let mut bytes = Vec::with_capacity(frame.nals.iter().map(|nal| nal.len() + 32).sum::<usize>() + 64);
        // Relatório do remetente no começo e a cada segundo, antes do quadro (com os contadores até ali).
        if self
            .last_report
            .is_none_or(|last| frame.index >= last + u64::from(self.fps))
        {
            sender_report(&self.rtp, at, timestamp, &mut bytes);
            self.last_report = Some(frame.index);
        }
        packetize(&frame.nals, timestamp, &mut self.rtp, &mut bytes);
        Some(camazotz_sim::StreamItem::new(wait, bytes))
    }
}

/// `profile-level-id` do SDP: os três bytes depois do cabeçalho do SPS.
pub fn profile_level_id(sps: &[u8]) -> String {
    sps.iter().skip(1).take(3).map(|byte| format!("{byte:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packets(bytes: &[u8]) -> Vec<(u8, &[u8])> {
        let mut out = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            assert_eq!(bytes[at], b'$');
            let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
            out.push((bytes[at + 1], &bytes[at + 4..at + 4 + length]));
            at += 4 + length;
        }
        out
    }

    #[test]
    fn large_nals_are_split_in_fu_a_and_the_marker_closes_the_access_unit() {
        let sps = vec![0x67, 1, 2, 3];
        let mut slice = vec![0x65];
        slice.extend((0..4000u32).map(|n| n as u8));
        let mut rtp = RtpState {
            channel: 2,
            ssrc: 0xdead_beef,
            sequence: 65_534,
            packets: 0,
            octets: 0,
        };
        let mut out = Vec::new();
        packetize(&[sps.clone(), slice.clone()], 1234, &mut rtp, &mut out);
        let parsed = packets(&out);
        assert_eq!(parsed.len(), 1 + 3);
        let mut rebuilt = vec![0x65];
        for (index, (channel, packet)) in parsed.iter().enumerate() {
            assert_eq!(*channel, 2);
            assert!(packet.len() <= 12 + MAX_PAYLOAD);
            assert_eq!(packet[0], 0x80);
            assert_eq!(packet[1] & 0x7f, 96);
            assert_eq!(
                packet[1] >> 7 == 1,
                index == parsed.len() - 1,
                "marker on packet {index}"
            );
            assert_eq!(
                u16::from_be_bytes([packet[2], packet[3]]),
                65_534u16.wrapping_add(index as u16)
            );
            assert_eq!(u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]), 1234);
            assert_eq!(&packet[8..12], &0xdead_beefu32.to_be_bytes());
            let payload = &packet[12..];
            if index == 0 {
                assert_eq!(payload, sps.as_slice());
                continue;
            }
            assert_eq!(payload[0], (0x65 & 0xe0) | 28);
            assert_eq!(payload[1] & 0x1f, 5);
            assert_eq!(payload[1] & 0x80 != 0, index == 1, "start bit");
            assert_eq!(payload[1] & 0x40 != 0, index == parsed.len() - 1, "end bit");
            rebuilt.extend_from_slice(&payload[2..]);
        }
        assert_eq!(rebuilt, slice);
        assert_eq!(rtp.packets, 4);
        assert_eq!(rtp.sequence, 65_534u16.wrapping_add(4));
    }

    #[test]
    fn the_sender_report_maps_the_rtp_timestamp_to_the_frame_wall_time() {
        let rtp = RtpState {
            channel: 0,
            ssrc: 7,
            sequence: 0,
            packets: 3,
            octets: 300,
        };
        let mut out = Vec::new();
        sender_report(&rtp, 1_797_000_000.5, 99, &mut out);
        let parsed = packets(&out);
        assert_eq!(parsed.len(), 1);
        let (channel, packet) = parsed[0];
        assert_eq!(channel, 1);
        assert_eq!(packet[1], 200);
        let ntp = u32::from_be_bytes([packet[8], packet[9], packet[10], packet[11]]);
        assert_eq!(u64::from(ntp), 1_797_000_000 + NTP_OFFSET);
        assert_eq!(
            u32::from_be_bytes([packet[12], packet[13], packet[14], packet[15]]),
            1 << 31
        );
        assert_eq!(u32::from_be_bytes([packet[16], packet[17], packet[18], packet[19]]), 99);
        assert_eq!(packet.len() % 4, 0);
    }

    #[test]
    fn a_frame_drawn_after_others_matches_one_drawn_from_scratch() {
        // A profundidade volta à do fundo só onde o quadro anterior pintou: um veículo que saiu não pode deixar
        // profundidade para trás e esconder o que vem depois.
        let settings = SceneSettings {
            preset_intersection: true,
            cross_at: Some(50.0),
            ..SceneSettings::default()
        };
        let scene = Scene::new(&settings, 3);
        let base = background(&scene);
        let mut reused = base.clone();
        for k in 0..120 {
            let t = 1_797_000_000.0 + f64::from(k) * 0.5;
            render(&scene, &base, t, &mut reused);
            let mut fresh = base.clone();
            fresh.dirty.clear();
            render(&scene, &base, t, &mut fresh);
            assert!(
                reused.yuv == fresh.yuv,
                "frame {k} differs from the one drawn from scratch"
            );
        }
    }

    #[test]
    fn the_encoder_emits_parameter_sets_and_decodable_frames() {
        let (sps, pps) = parameter_sets();
        assert_eq!(sps.first().map(|b| b & 0x1f), Some(7));
        assert_eq!(pps.first().map(|b| b & 0x1f), Some(8));
        let settings = SceneSettings::default();
        let scene = Scene::new(&settings, 1);
        let base = background(&scene);
        let mut frame = base.clone();
        render(&scene, &base, 1_797_000_000.0, &mut frame);
        assert_ne!(frame.yuv, base.yuv, "vehicles or the clock were not drawn");
        let mut encoder = new_encoder(settings.fps).unwrap();
        let (nals, idr) = encode_nals(&mut encoder, &frame).unwrap();
        assert!(idr);
        assert!(nals.iter().any(|nal| nal[0] & 0x1f == 5));
        assert!(nals.iter().any(|nal| nal == sps));
    }

    #[test]
    fn painted_vehicles_sit_inside_their_published_boxes() {
        let settings = SceneSettings::default();
        let scene = Scene::new(&settings, 2);
        let base = background(&scene);
        let mut frame = base.clone();
        let t = 1_797_000_123.0;
        let vehicles = scene.vehicles_at(t);
        assert!(!vehicles.is_empty());
        frame.yuv.clone_from(&base.yuv);
        for vehicle in &vehicles {
            draw_vehicle(&scene, vehicle, &mut frame);
        }
        let boxes: Vec<[f64; 4]> = vehicles.iter().filter_map(|vehicle| scene.pixel_box(vehicle)).collect();
        let width = frame.width;
        for (index, (painted, plain)) in frame.yuv.iter().zip(&base.yuv).take(width * frame.height).enumerate() {
            if painted == plain {
                continue;
            }
            let (x, y) = ((index % width) as f64 + 0.5, (index / width) as f64 + 0.5);
            let inside = boxes
                .iter()
                .any(|[bx, by, bw, bh]| x >= *bx && x <= bx + bw && y >= *by && y <= by + bh);
            assert!(inside, "pixel ({x}, {y}) painted outside every box");
        }
    }
}
