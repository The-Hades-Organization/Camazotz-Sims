//! Cena de trânsito simulada: uma via vista de uma câmera no poste, função pura de (instância, instante).
//!
//! O vídeo do RTSP (`video.rs`) desenha esta cena e o app analítico (`analytic.rs`) a amostra para montar as detecções.
//! Os dois chamam as mesmas funções com o mesmo instante, então a caixa que o analítico publica cobre o veículo que o
//! vídeo mostra naquele quadro. Nada é guardado entre chamadas: cada veículo nasce de um hash de (instância, faixa,
//! fatia de tempo), e a posição dele é uma conta fechada sobre o relógio de parede (segundos desde a época).
//!
//! Geometria: câmera a 10 m de altura olhando ao longo da via, eixo óptico horizontal com o horizonte perto do topo do
//! quadro (projeção pinhole). Um ponto do chão a `d` metros e deslocamento lateral `u` cai em
//! `x = cx + f·u/d`, `y = horizonte + f·(altura − z)/d`. Faixas de 3,5 m, acostamento de 2,5 m dos dois lados; com mão
//! dupla, as faixas da esquerda vêm na direção da câmera e as da direita se afastam (mão de direção pela direita).
//!
//! Ajustes por variável de ambiente (todas opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_VIDEO_SIZE` | Resolução do vídeo, `LARGURAxALTURA` em pixels pares (padrão `640x360`) |
//! | `CAMERA_VIDEO_FPS` | Quadros por segundo do vídeo e grade de tempo das detecções (padrão 10, de 1 a 30) |
//! | `CAMERA_SCENE_LANES` | Número de faixas (padrão 4, de 1 a 6) |
//! | `CAMERA_SCENE_TWO_WAY` | `0`: todas as faixas no mesmo sentido, afastando-se da câmera (padrão: mão dupla) |
//! | `CAMERA_SCENE_DENSITY` | Chance de um veículo entrar em cada fatia de tempo de cada faixa (2,5 s na velocidade padrão; padrão 0.45, de 0 a 1) |
//! | `CAMERA_SCENE_SPEED_KMH` | Velocidade média das faixas (padrão 60); cada faixa varia em torno dela |
//! | `CAMERA_SCENE_STOPPED_EVERY_S` | A cada N s um carro para no acostamento por `CAMERA_SCENE_STOPPED_HOLD_S` (padrão 120; `0` desliga) |
//! | `CAMERA_SCENE_STOPPED_HOLD_S` | Quanto tempo o carro fica parado no acostamento (padrão 30) |
//! | `CAMERA_SCENE_WRONG_WAY_EVERY_S` | A cada N s um carro na contramão numa faixa que se afasta (padrão 0: desligado) |

use std::sync::OnceLock;

/// Altura da câmera, em metros.
const CAMERA_HEIGHT: f64 = 10.0;
const LANE_WIDTH: f64 = 3.5;
const SHOULDER_WIDTH: f64 = 2.5;
/// Fatia de tempo mínima de cada faixa: no máximo um veículo entra por fatia.
const SLOT_S: f64 = 2.5;
/// Distância mínima entre as pontas de dois veículos seguidos na mesma faixa (cabe um ônibus e sobra folga).
const MIN_SPACING: f64 = 19.0;
/// Fração da fatia em que a entrada pode cair; o resto garante distância mínima entre veículos da mesma faixa.
const SLOT_JITTER: f64 = 0.3;
/// Amplitude da variação lenta da velocidade de cada faixa.
const SPEED_SWING: f64 = 0.12;
/// Distância em que o veículo some no horizonte (e onde nasce quem vem na direção da câmera).
const FAR: f64 = 230.0;
/// Fatias contadas a partir de 2026-01-01, para os ids ficarem curtos.
const ID_EPOCH_S: f64 = 1_767_225_600.0;
/// Código de faixa nos ids dos veículos especiais.
const SHOULDER_CODE: u64 = 14;
const WRONG_WAY_CODE: u64 = 15;
/// Velocidade do carro que para no acostamento antes de frear e depois de arrancar (m/s) e as acelerações (m/s²).
const STOPPER_SPEED: f64 = 40.0 / 3.6;
const STOPPER_BRAKE: f64 = 2.0;
const STOPPER_ACCEL: f64 = 1.5;
const WRONG_WAY_SPEED: f64 = 50.0 / 3.6;

/// Configuração da cena lida do ambiente uma vez.
#[derive(Debug, Clone)]
pub struct SceneSettings {
    pub width: usize,
    pub height: usize,
    pub fps: u32,
    pub lanes: usize,
    pub two_way: bool,
    pub density: f64,
    pub speed_kmh: f64,
    pub stopped_every: Option<f64>,
    pub stopped_hold: f64,
    pub wrong_way_every: Option<f64>,
}

impl Default for SceneSettings {
    fn default() -> Self {
        Self {
            width: 640,
            height: 360,
            fps: 10,
            lanes: 4,
            two_way: true,
            density: 0.45,
            speed_kmh: 60.0,
            stopped_every: Some(120.0),
            stopped_hold: 30.0,
            wrong_way_every: None,
        }
    }
}

impl SceneSettings {
    pub fn get() -> &'static SceneSettings {
        static SETTINGS: OnceLock<SceneSettings> = OnceLock::new();
        SETTINGS.get_or_init(SceneSettings::from_env)
    }

    fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        let number = |name: &str| var(name).and_then(|value| value.trim().parse::<f64>().ok());
        let defaults = Self::default();
        let (width, height) = var("CAMERA_VIDEO_SIZE")
            .and_then(|text| {
                let (w, h) = text.trim().split_once(['x', 'X'])?;
                Some((w.trim().parse::<usize>().ok()?, h.trim().parse::<usize>().ok()?))
            })
            // O I420 pede dimensões pares; o codificador não passa de 1920x1080 aqui.
            .map(|(w, h)| (w.clamp(64, 1920) & !1, h.clamp(64, 1080) & !1))
            .unwrap_or((defaults.width, defaults.height));
        let every = |name: &str, fallback: Option<f64>| match number(name) {
            Some(seconds) if seconds > 0.0 => Some(seconds.max(10.0)),
            Some(_) => None,
            None => fallback,
        };
        Self {
            width,
            height,
            fps: number("CAMERA_VIDEO_FPS").map_or(defaults.fps, |fps| fps.clamp(1.0, 30.0) as u32),
            lanes: number("CAMERA_SCENE_LANES").map_or(defaults.lanes, |lanes| lanes.clamp(1.0, 6.0) as usize),
            two_way: var("CAMERA_SCENE_TWO_WAY").is_none_or(|value| value.trim() != "0"),
            density: number("CAMERA_SCENE_DENSITY").map_or(defaults.density, |density| density.clamp(0.0, 1.0)),
            speed_kmh: number("CAMERA_SCENE_SPEED_KMH").map_or(defaults.speed_kmh, |speed| speed.clamp(10.0, 130.0)),
            stopped_every: every("CAMERA_SCENE_STOPPED_EVERY_S", defaults.stopped_every),
            stopped_hold: number("CAMERA_SCENE_STOPPED_HOLD_S")
                .map_or(defaults.stopped_hold, |hold| hold.clamp(1.0, 600.0)),
            wrong_way_every: every("CAMERA_SCENE_WRONG_WAY_EVERY_S", defaults.wrong_way_every),
        }
    }

    /// O instante da grade de quadros em que `seconds` (época) cai: o quadro de vídeo mostrado nesse momento.
    pub fn frame_time(&self, seconds: f64) -> f64 {
        // A folga absorve o arredondamento de um instante que já está na grade (`n / fps` lido de volta).
        (seconds * f64::from(self.fps) + 1e-6).floor() / f64::from(self.fps)
    }
}

/// Classe do veículo, com o rótulo que o analítico publica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Car,
    Motorcycle,
    Bus,
    Truck,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Class::Car => "car",
            Class::Motorcycle => "motorcycle",
            Class::Bus => "bus",
            Class::Truck => "truck",
        }
    }

    /// Largura, comprimento e altura em metros.
    fn size(self) -> (f64, f64, f64) {
        match self {
            Class::Car => (1.8, 4.5, 1.5),
            Class::Motorcycle => (0.8, 2.1, 1.4),
            Class::Bus => (2.55, 12.0, 3.2),
            Class::Truck => (2.5, 9.0, 3.6),
        }
    }

    fn color(self, pick: f64) -> [u8; 3] {
        const CARS: [[u8; 3]; 8] = [
            [235, 235, 235],
            [190, 192, 196],
            [40, 40, 44],
            [150, 28, 30],
            [32, 64, 140],
            [110, 112, 116],
            [225, 225, 228],
            [70, 90, 70],
        ];
        const BUSES: [[u8; 3]; 3] = [[230, 190, 40], [235, 235, 235], [40, 110, 170]];
        const TRUCKS: [[u8; 3]; 3] = [[240, 240, 240], [200, 60, 40], [60, 80, 120]];
        const BIKES: [[u8; 3]; 3] = [[30, 30, 30], [170, 20, 20], [20, 20, 120]];
        let from = |palette: &[[u8; 3]]| palette[(pick * palette.len() as f64) as usize % palette.len()];
        match self {
            Class::Car => from(&CARS),
            Class::Bus => from(&BUSES),
            Class::Truck => from(&TRUCKS),
            Class::Motorcycle => from(&BIKES),
        }
    }
}

/// Um veículo na cena num instante: o que o vídeo desenha e o analítico publica.
#[derive(Debug, Clone, PartialEq)]
pub struct Vehicle {
    /// Id estável enquanto o veículo está na cena.
    pub id: u64,
    pub class: Class,
    pub color: [u8; 3],
    pub speed_kmh: f64,
    /// Segundos parado (0 em movimento).
    pub stopped_s: f64,
    /// Na contramão.
    pub wrong_way: bool,
    /// Vem na direção da câmera (mostra a frente).
    pub facing: bool,
    /// Centro lateral, em metros a partir do eixo da câmera.
    pub u: f64,
    /// Distância da ponta mais próxima da câmera, em metros.
    pub near: f64,
    pub width: f64,
    pub length: f64,
    pub height: f64,
}

/// Faixa: posição lateral, sentido e a velocidade que varia devagar com o tempo.
#[derive(Debug, Clone)]
struct Lane {
    index: usize,
    u: f64,
    /// Vem na direção da câmera.
    inbound: bool,
    /// Velocidade média (m/s), período e fase da variação.
    base: f64,
    period: f64,
    phase: f64,
    /// Chance de ônibus ou caminhão (a faixa da direita de cada sentido leva os pesados).
    heavy: f64,
}

impl Lane {
    fn omega(&self) -> f64 {
        std::f64::consts::TAU / self.period
    }

    fn speed(&self, t: f64) -> f64 {
        self.base * (1.0 + SPEED_SWING * (self.omega() * t + self.phase).sin())
    }

    /// Metros andados entre `from` e `to` (integral fechada da velocidade).
    fn travelled(&self, from: f64, to: f64) -> f64 {
        let w = self.omega();
        let integral = |t: f64| t - SPEED_SWING / w * (w * t + self.phase).cos();
        self.base * (integral(to) - integral(from))
    }

    fn slowest(&self) -> f64 {
        self.base * (1.0 - SPEED_SWING)
    }
}

/// A cena de uma instância: câmera, via e faixas. Barata de montar; não guarda veículos.
#[derive(Debug, Clone)]
pub struct Scene {
    seed: u64,
    pub width: f64,
    pub height: f64,
    /// Linha do horizonte e distância focal, em pixels.
    pub horizon: f64,
    pub focal: f64,
    pub center_x: f64,
    /// Bordas da pista de rolamento (sem acostamento) e do asfalto (com acostamento), em metros.
    pub lanes_left: f64,
    pub lanes_right: f64,
    /// Divisa entre os sentidos, quando a via tem mão dupla.
    pub median: Option<f64>,
    /// Divisas entre faixas do mesmo sentido (tracejadas).
    pub dividers: Vec<f64>,
    /// Plano de corte, em metros: fixado na montagem para que a janela do recorte (`window`) corte igual ao quadro.
    clip: f64,
    lanes: Vec<Lane>,
    /// Fatia de tempo das faixas: longa o bastante para a faixa mais lenta manter `MIN_SPACING`.
    slot: f64,
    density: f64,
    stopped_every: Option<f64>,
    stopped_hold: f64,
    wrong_way_every: Option<f64>,
}

impl Scene {
    pub fn new(settings: &SceneSettings, instance: usize) -> Self {
        let seed = mix(0x7a3c_51d9 ^ instance as u64);
        let (width, height) = (settings.width as f64, settings.height as f64);
        // Cada câmera da frota fica num lugar um pouco diferente: horizonte, zoom e desvio lateral da via.
        let horizon = height * (0.13 + 0.06 * unit(hash(&[seed, 1])));
        let focal = height * (0.95 + 0.15 * unit(hash(&[seed, 2])));
        let offset = -1.5 + 3.0 * unit(hash(&[seed, 3]));
        let count = settings.lanes.max(1);
        let lanes_left = offset - count as f64 * LANE_WIDTH / 2.0;
        let inbound_count = if settings.two_way { count / 2 } else { 0 };
        let base = settings.speed_kmh / 3.6;
        let lanes: Vec<Lane> = (0..count)
            .map(|index| {
                let inbound = index < inbound_count;
                // Faixa da direita de quem dirige: a última para quem se afasta, a primeira para quem vem.
                let rightmost = if inbound { index == 0 } else { index == count - 1 };
                let lane_seed = hash(&[seed, 10, index as u64]);
                Lane {
                    index,
                    u: lanes_left + LANE_WIDTH * (index as f64 + 0.5),
                    inbound,
                    base: base * (0.9 + 0.2 * unit(hash(&[lane_seed, 1]))) * if rightmost { 0.85 } else { 1.0 },
                    period: 35.0 + 40.0 * unit(hash(&[lane_seed, 2])),
                    phase: std::f64::consts::TAU * unit(hash(&[lane_seed, 3])),
                    heavy: if rightmost { 0.25 } else { 0.05 },
                }
            })
            .collect();
        let dividers = (1..count)
            .filter(|&index| index != inbound_count)
            .map(|index| lanes_left + LANE_WIDTH * index as f64)
            .collect();
        let slowest = lanes.iter().map(Lane::slowest).fold(f64::MAX, f64::min);
        let slot = SLOT_S.max(MIN_SPACING / (slowest * (1.0 - SLOT_JITTER)));
        // Metade da distância do chão que cai na base do quadro. A razão foco/(altura − horizonte) não depende da
        // resolução, então o corte é o mesmo em qualquer escala.
        let clip = focal * CAMERA_HEIGHT / (height - horizon) * 0.5;
        let median = (inbound_count > 0).then_some(lanes_left + LANE_WIDTH * inbound_count as f64);
        Self {
            seed,
            width,
            height,
            horizon,
            focal,
            center_x: width / 2.0,
            lanes_left,
            lanes_right: lanes_left + LANE_WIDTH * count as f64,
            median,
            dividers,
            clip,
            lanes,
            slot,
            density: settings.density,
            stopped_every: settings.stopped_every,
            stopped_hold: settings.stopped_hold,
            wrong_way_every: settings.wrong_way_every,
        }
    }

    pub fn asphalt_left(&self) -> f64 {
        self.lanes_left - SHOULDER_WIDTH
    }

    pub fn asphalt_right(&self) -> f64 {
        self.lanes_right + SHOULDER_WIDTH
    }

    /// Plano de corte: o que está mais perto que isto já saiu por baixo do quadro (até o teto de um caminhão).
    pub fn clip_distance(&self) -> f64 {
        self.clip
    }

    /// A mesma cena vista por uma janela do quadro: a origem vai para (`x`, `y`) e o quadro passa a ter `width` x
    /// `height` pixels. Veículos, corte e projeção não mudam; serve para desenhar só o recorte de um veículo.
    pub fn window(&self, x: f64, y: f64, width: f64, height: f64) -> Scene {
        Scene {
            center_x: self.center_x - x,
            horizon: self.horizon - y,
            width,
            height,
            ..self.clone()
        }
    }

    /// A mesma cena num sensor `factor` vezes maior: horizonte, foco e centro acompanham a resolução, e o corte (em
    /// metros) não muda. Com `window`, dá o enquadramento do PTZ digital (`ptz.rs`).
    pub fn scaled(&self, factor: f64) -> Scene {
        Scene {
            width: self.width * factor,
            height: self.height * factor,
            horizon: self.horizon * factor,
            focal: self.focal * factor,
            center_x: self.center_x * factor,
            ..self.clone()
        }
    }

    /// Placa fictícia e estável do veículo: depende só da instância (pela semente) e do id.
    pub fn plate_text(&self, id: u64) -> String {
        plate_text(hash(&[self.seed, 50, id]))
    }

    /// A placa na face mais próxima do veículo (traseira de quem se afasta, frente de quem vem), em pixels; `None`
    /// quando a face não está inteira à frente do corte ou quando o veículo não tem placa desse lado (moto vindo).
    pub fn plate(&self, vehicle: &Vehicle) -> Option<PlateView> {
        if vehicle.near < self.clip {
            return None;
        }
        // Largura, altura e altura do centro em metros; a moto tem a placa menor, em duas linhas, só atrás.
        let (width, height, center) = match (vehicle.class, vehicle.facing) {
            (Class::Motorcycle, true) => return None,
            (Class::Motorcycle, false) => (0.20, 0.17, 0.75),
            (Class::Car, _) => (0.40, 0.13, 0.5),
            (Class::Bus, _) => (0.40, 0.13, 0.7),
            (Class::Truck, _) => (0.40, 0.13, 0.6),
        };
        let (x0, y0) = self.project(vehicle.u - width / 2.0, vehicle.near, center + height / 2.0);
        let (x1, y1) = self.project(vehicle.u + width / 2.0, vehicle.near, center - height / 2.0);
        let text = self.plate_text(vehicle.id);
        let lines = if vehicle.class == Class::Motorcycle {
            vec![text[..3].to_owned(), text[3..].to_owned()]
        } else {
            vec![text]
        };
        let char_m = if lines.len() > 1 { 0.055 } else { 0.065 };
        Some(PlateView {
            rect: [x0, y0, x1, y1],
            char_height: char_m * self.focal / vehicle.near,
            band: 0.18,
            lines,
        })
    }

    pub fn camera_height(&self) -> f64 {
        CAMERA_HEIGHT
    }

    /// Ponto (lateral, distância, altura) em pixels do quadro.
    pub fn project(&self, u: f64, d: f64, z: f64) -> (f64, f64) {
        (
            self.center_x + self.focal * u / d,
            self.horizon + self.focal * (CAMERA_HEIGHT - z) / d,
        )
    }

    /// Os veículos visíveis no instante `t` (segundos desde a época), do mais longe para o mais perto.
    pub fn vehicles_at(&self, t: f64) -> Vec<Vehicle> {
        let mut found = Vec::new();
        let wrong_way = self.wrong_way_at(t);
        for lane in &self.lanes {
            self.lane_vehicles(lane, t, &mut found);
        }
        if let Some(intruder) = &wrong_way {
            // A faixa da contramão fica vazia enquanto ela dura (ninguém atravessa ninguém).
            let (lane, start, end) = (intruder.0, intruder.1, intruder.2);
            let span = self.lane_span(&self.lanes[lane]);
            found
                .retain(|vehicle| vehicle.id % 16 != lane as u64 || !self.slot_overlaps(vehicle.id, start - span, end));
        }
        if let Some(vehicle) = self.stopper_at(t) {
            found.push(vehicle);
        }
        if let Some((lane, start, _)) = wrong_way
            && let Some(vehicle) = self.intruder_at(lane, start, t)
        {
            found.push(vehicle);
        }
        found.retain(|vehicle| vehicle.near + vehicle.length > self.clip_distance() && vehicle.near < FAR);
        found.sort_by(|a, b| b.near.total_cmp(&a.near));
        found
    }

    /// Segundos para um veículo da faixa atravessar do ponto de entrada ao de saída, no ritmo mais lento.
    fn lane_span(&self, lane: &Lane) -> f64 {
        (FAR - self.clip_distance() + 15.0) / lane.slowest()
    }

    fn slot_overlaps(&self, id: u64, from: f64, to: f64) -> bool {
        let slot = (id / 16) as f64 + (ID_EPOCH_S / self.slot).floor();
        let entry = slot * self.slot;
        entry + self.slot >= from && entry <= to
    }

    fn lane_vehicles(&self, lane: &Lane, t: f64, found: &mut Vec<Vehicle>) {
        let span = self.lane_span(lane);
        let last = (t / self.slot).floor() as i64;
        let first = ((t - span) / self.slot).floor() as i64;
        let epoch = (ID_EPOCH_S / self.slot).floor() as i64;
        for slot in first..=last {
            let slot_hash = hash(&[self.seed, 20, lane.index as u64, slot as u64]);
            if unit(slot_hash) >= self.density {
                continue;
            }
            let entry = (slot as f64 + SLOT_JITTER * unit(hash(&[slot_hash, 1]))) * self.slot;
            if entry > t {
                continue;
            }
            let class = {
                let pick = unit(hash(&[slot_hash, 2]));
                if pick < lane.heavy {
                    if pick < lane.heavy * 0.45 {
                        Class::Bus
                    } else {
                        Class::Truck
                    }
                } else if pick < lane.heavy + 0.08 {
                    Class::Motorcycle
                } else {
                    Class::Car
                }
            };
            let (width, length, height) = class.size();
            let moved = lane.travelled(entry, t);
            let near = if lane.inbound {
                FAR - moved
            } else {
                self.clip_distance() - length + moved
            };
            // Moto anda perto da divisa; os demais um pouco soltos no centro da faixa.
            let drift = (unit(hash(&[slot_hash, 3])) - 0.5) * if class == Class::Motorcycle { 1.6 } else { 0.5 };
            found.push(Vehicle {
                id: ((slot - epoch).max(0) as u64) * 16 + lane.index as u64,
                class,
                color: class.color(unit(hash(&[slot_hash, 4]))),
                speed_kmh: lane.speed(t) * 3.6,
                stopped_s: 0.0,
                wrong_way: false,
                facing: lane.inbound,
                u: lane.u + drift,
                near,
                width,
                length,
                height,
            });
        }
    }

    /// O carro que para no acostamento: anda, freia, fica parado, arranca e some no horizonte.
    fn stopper_at(&self, t: f64) -> Option<Vehicle> {
        let every = self.stopped_every?;
        let (width, length, height) = Class::Car.size();
        let start_at = self.clip_distance() - length;
        let accel = STOPPER_SPEED * STOPPER_SPEED / (2.0 * STOPPER_ACCEL);
        for event in [(t / every).floor() as i64, (t / every).floor() as i64 - 1] {
            let event_hash = hash(&[self.seed, 30, event as u64]);
            let begin = (event as f64 + 0.3 * unit(hash(&[event_hash, 1]))) * every;
            // Para perto da câmera (18 a 35 m), onde o carro aparece grande; freia mais forte se a distância pede.
            let stop_at = 18.0 + 17.0 * unit(hash(&[event_hash, 2]));
            let deceleration = STOPPER_BRAKE.max(STOPPER_SPEED * STOPPER_SPEED / (2.0 * (stop_at - start_at)));
            let brake = STOPPER_SPEED * STOPPER_SPEED / (2.0 * deceleration);
            let cruise = (stop_at - brake - start_at).max(0.0);
            let phases = [
                cruise / STOPPER_SPEED,
                STOPPER_SPEED / deceleration,
                self.stopped_hold,
                STOPPER_SPEED / STOPPER_ACCEL,
                (FAR - stop_at - accel).max(0.0) / STOPPER_SPEED,
            ];
            let tau = t - begin;
            if tau < 0.0 || tau > phases.iter().sum::<f64>() {
                continue;
            }
            let (moved, speed, stopped) = stopper_motion(tau, &phases, (cruise, brake, deceleration), accel);
            let color = Class::Car.color(unit(hash(&[event_hash, 3])));
            return Some(Vehicle {
                id: (event.max(0) as u64) * 16 + SHOULDER_CODE,
                class: Class::Car,
                color,
                speed_kmh: speed * 3.6,
                stopped_s: stopped,
                wrong_way: false,
                facing: false,
                u: self.lanes_right + SHOULDER_WIDTH / 2.0,
                near: start_at + moved,
                width,
                length,
                height,
            });
        }
        None
    }

    /// A contramão ativa em `t`: faixa (a que se afasta mais perto do centro), início e fim.
    fn wrong_way_at(&self, t: f64) -> Option<(usize, f64, f64)> {
        let every = self.wrong_way_every?;
        let lane = self.lanes.iter().find(|lane| !lane.inbound)?.index;
        let duration = (FAR - self.clip_distance() + 5.0) / WRONG_WAY_SPEED;
        for event in [(t / every).floor() as i64, (t / every).floor() as i64 - 1] {
            let begin = (event as f64 + 0.3 * unit(hash(&[self.seed, 40, event as u64]))) * every;
            if t >= begin && t <= begin + duration {
                return Some((lane, begin, begin + duration));
            }
        }
        None
    }

    fn intruder_at(&self, lane: usize, begin: f64, t: f64) -> Option<Vehicle> {
        let (width, length, height) = Class::Car.size();
        let event = (begin / self.wrong_way_every?).floor() as i64;
        Some(Vehicle {
            id: (event.max(0) as u64) * 16 + WRONG_WAY_CODE,
            class: Class::Car,
            color: [200, 30, 30],
            speed_kmh: WRONG_WAY_SPEED * 3.6,
            stopped_s: 0.0,
            wrong_way: true,
            facing: true,
            u: self.lanes[lane].u,
            near: FAR - WRONG_WAY_SPEED * (t - begin),
            width,
            length,
            height,
        })
    }

    /// Os oito cantos visíveis de um bloco (a parte atrás do plano de corte não conta), em pixels.
    fn corners(&self, block: &Block) -> Option<[(f64, f64); 8]> {
        let near = block.near.max(self.clip_distance());
        if block.far <= near {
            return None;
        }
        let (left, right, far) = (block.left, block.right, block.far);
        let (bottom, top) = (block.bottom, block.top);
        Some([
            self.project(left, near, bottom),
            self.project(right, near, bottom),
            self.project(left, near, top),
            self.project(right, near, top),
            self.project(left, far, bottom),
            self.project(right, far, bottom),
            self.project(left, far, top),
            self.project(right, far, top),
        ])
    }

    /// Caixa do veículo em pixels `[x, y, largura, altura]`: a que envolve as faces desenhadas, cada uma cortada ao
    /// quadro antes (um canto fora do quadro não alarga a caixa); `None` se ficou fora ou menor que um pixel.
    pub fn pixel_box(&self, vehicle: &Vehicle) -> Option<[f64; 4]> {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for face in self.faces(vehicle) {
            for (x, y) in clip_to_frame(&face.quad, self.width, self.height) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
        (x1 - x0 >= 1.0 && y1 - y0 >= 1.0).then_some([x0, y0, x1 - x0, y1 - y0])
    }

    /// A mesma caixa em percentual do quadro (0..100), como o analítico publica.
    pub fn percent_box(&self, vehicle: &Vehicle) -> Option<[f64; 4]> {
        let [x, y, w, h] = self.pixel_box(vehicle)?;
        let (sx, sy) = (100.0 / self.width, 100.0 / self.height);
        Some([x * sx, y * sy, w * sx, h * sy])
    }

    /// Faces que o vídeo pinta, do fundo para a frente: a sombra e, bloco a bloco (os de baixo e os mais longe
    /// primeiro), a lateral visível, o teto e a face mais próxima. Cada face é um quadrilátero convexo em pixels.
    pub fn faces(&self, vehicle: &Vehicle) -> Vec<Face> {
        let mut blocks = vehicle.blocks();
        blocks.sort_by(|a, b| a.bottom.total_cmp(&b.bottom).then(b.near.total_cmp(&a.near)));
        let mut faces = Vec::new();
        let footprint = Block {
            part: Part::Body,
            left: vehicle.u - vehicle.width / 2.0,
            right: vehicle.u + vehicle.width / 2.0,
            near: vehicle.near,
            far: vehicle.near + vehicle.length,
            bottom: 0.0,
            top: 0.0,
        };
        if let Some(c) = self.corners(&footprint) {
            faces.push(Face {
                quad: [c[0], c[1], c[5], c[4]],
                shade: 0.0,
                part: None,
            });
        }
        for block in &blocks {
            let Some(c) = self.corners(block) else { continue };
            // A lateral do lado do eixo da câmera aparece quando o bloco inteiro está para o outro lado.
            let side = if block.left > 0.0 {
                Some([c[0], c[2], c[6], c[4]])
            } else if block.right < 0.0 {
                Some([c[1], c[3], c[7], c[5]])
            } else {
                None
            };
            if let Some(quad) = side {
                faces.push(Face {
                    quad,
                    shade: 0.7,
                    part: None,
                });
            }
            faces.push(Face {
                quad: [c[2], c[3], c[7], c[6]],
                shade: 1.15,
                part: None,
            });
            faces.push(Face {
                quad: [c[0], c[1], c[3], c[2]],
                shade: 0.9,
                part: (block.near >= self.clip_distance()).then_some(block.part),
            });
        }
        faces
    }
}

/// Placa vista no quadro: retângulo em pixels (`x0`, `y0`, `x1`, `y1`), as linhas de texto, a altura do caractere em
/// pixels e a fração de cima ocupada pela faixa azul.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateView {
    pub rect: [f64; 4],
    pub lines: Vec<String>,
    pub char_height: f64,
    pub band: f64,
}

/// Prefixo de toda placa simulada: fora das séries emitidas até onde se sabe, deixa claro que a placa é fictícia.
pub const PLATE_PREFIX: &str = "ZZ";
/// Fração das placas no formato antigo (`ZZA1234`); o resto sai no Mercosul (`ZZA1B23`).
const OLD_FORMAT_SHARE: f64 = 0.1;
/// Letras usadas depois do prefixo: sem I, O e Q, que se confundem com 1 e 0 na leitura.
const PLATE_LETTERS: &[u8] = b"ABCDEFGHJKLMNPRSTUVWXYZ";

/// Texto de placa a partir de um hash: `ZZ` + letra + algarismo + letra + dois algarismos (Mercosul) ou `ZZ` + letra
/// + quatro algarismos (antigo).
fn plate_text(key: u64) -> String {
    let letter = |n: u64| PLATE_LETTERS[(hash(&[key, n]) % PLATE_LETTERS.len() as u64) as usize] as char;
    let digit = |n: u64| char::from(b'0' + (hash(&[key, n]) % 10) as u8);
    let mut text = String::from(PLATE_PREFIX);
    text.push(letter(1));
    if unit(hash(&[key, 9])) < OLD_FORMAT_SHARE {
        (2..6).for_each(|n| text.push(digit(n)));
    } else {
        text.push(digit(2));
        text.push(letter(3));
        text.push(digit(4));
        text.push(digit(5));
    }
    text
}

/// Parte de um veículo, para o vídeo saber onde vai vidro e lanterna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Carroceria inteira (ônibus, moto) ou a parte de baixo do carro.
    Body,
    /// Habitáculo do carro, sobre a carroceria.
    Cabin,
    /// Cabine do caminhão.
    Cab,
    /// Baú do caminhão.
    Cargo,
}

/// Um bloco do veículo, em metros: lateral, distância e altura.
#[derive(Debug, Clone, Copy)]
pub struct Block {
    pub part: Part,
    left: f64,
    right: f64,
    near: f64,
    far: f64,
    bottom: f64,
    top: f64,
}

/// Face pintada: quadrilátero em pixels, brilho sobre a cor do veículo (0 é a sombra) e, na face mais próxima de um
/// bloco inteiro na frente do corte, a parte do bloco.
#[derive(Debug, Clone, Copy)]
pub struct Face {
    pub quad: [(f64, f64); 4],
    pub shade: f64,
    pub part: Option<Part>,
}

impl Vehicle {
    /// Os blocos do veículo. As frações do comprimento contam a partir da ponta perto da câmera: a frente de quem vem
    /// para a câmera, a traseira de quem se afasta.
    pub fn blocks(&self) -> Vec<Block> {
        let block = |part, width: f64, from: f64, to: f64, bottom: f64, top: f64| Block {
            part,
            left: self.u - self.width * width / 2.0,
            right: self.u + self.width * width / 2.0,
            near: self.near + self.length * from,
            far: self.near + self.length * to,
            bottom: self.height * bottom,
            top: self.height * top,
        };
        match (self.class, self.facing) {
            (Class::Car, facing) => {
                let (from, to) = if facing { (0.32, 0.82) } else { (0.2, 0.68) };
                vec![
                    block(Part::Body, 1.0, 0.0, 1.0, 0.0, 0.55),
                    block(Part::Cabin, 0.86, from, to, 0.55, 1.0),
                ]
            }
            (Class::Truck, true) => vec![
                block(Part::Cab, 1.0, 0.0, 0.2, 0.0, 0.78),
                block(Part::Cargo, 1.0, 0.22, 1.0, 0.0, 1.0),
            ],
            (Class::Truck, false) => vec![
                block(Part::Cargo, 1.0, 0.0, 0.78, 0.0, 1.0),
                block(Part::Cab, 1.0, 0.8, 1.0, 0.0, 0.78),
            ],
            _ => vec![block(Part::Body, 1.0, 0.0, 1.0, 0.0, 1.0)],
        }
    }
}

/// Corta um polígono convexo ao retângulo do quadro (Sutherland-Hodgman, uma borda por vez).
fn clip_to_frame(polygon: &[(f64, f64)], width: f64, height: f64) -> Vec<(f64, f64)> {
    let mut points = polygon.to_vec();
    // Cada borda: o eixo (0 = x, 1 = y), o limite e se o lado de dentro fica acima dele.
    for (axis, limit, above) in [(0, 0.0, true), (0, width, false), (1, 0.0, true), (1, height, false)] {
        let value = |point: (f64, f64)| if axis == 0 { point.0 } else { point.1 };
        let inside = |point: (f64, f64)| {
            if above {
                value(point) >= limit
            } else {
                value(point) <= limit
            }
        };
        let mut kept = Vec::with_capacity(points.len() + 2);
        for index in 0..points.len() {
            let (a, b) = (points[index], points[(index + 1) % points.len()]);
            if inside(a) {
                kept.push(a);
            }
            if inside(a) != inside(b) {
                let share = (limit - value(a)) / (value(b) - value(a));
                kept.push((a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share));
            }
        }
        points = kept;
        if points.is_empty() {
            break;
        }
    }
    points
}

/// Distância andada, velocidade e segundos parado do carro do acostamento, `tau` segundos depois de entrar; `braking`
/// traz a distância em cruzeiro, a de frenagem e a desaceleração.
fn stopper_motion(tau: f64, phases: &[f64; 5], braking: (f64, f64, f64), accel: f64) -> (f64, f64, f64) {
    let (cruise, brake, deceleration) = braking;
    let v = STOPPER_SPEED;
    let mut at = tau;
    if at <= phases[0] {
        return (v * at, v, 0.0);
    }
    at -= phases[0];
    if at <= phases[1] {
        return (
            cruise + v * at - deceleration * at * at / 2.0,
            v - deceleration * at,
            0.0,
        );
    }
    at -= phases[1];
    let stopped = cruise + brake;
    if at <= phases[2] {
        return (stopped, 0.0, at);
    }
    at -= phases[2];
    if at <= phases[3] {
        return (stopped + STOPPER_ACCEL * at * at / 2.0, STOPPER_ACCEL * at, 0.0);
    }
    at -= phases[3];
    (stopped + accel + v * at, v, 0.0)
}

/// splitmix64: espalha os bits de uma chave.
pub fn mix(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Hash estável de uma sequência de números (não muda entre execuções nem entre canais).
pub fn hash(parts: &[u64]) -> u64 {
    parts.iter().fold(0x51_7cc1_b727_220a, |acc, part| mix(acc ^ part))
}

/// Número em [0, 1) a partir de um hash.
pub fn unit(value: u64) -> f64 {
    (value >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        Scene::new(&SceneSettings::default(), 3)
    }

    #[test]
    fn the_scene_is_a_pure_function_of_instance_and_time() {
        let t = 1_797_000_000.3;
        let (a, b) = (scene(), scene());
        assert_eq!(a.vehicles_at(t), b.vehicles_at(t));
        let other = Scene::new(&SceneSettings::default(), 4);
        let busy = (0..200).map(|step| t + f64::from(step) * 1.7);
        assert!(busy.clone().any(|at| a.vehicles_at(at) != other.vehicles_at(at)));
        assert!(
            busy.map(|at| a.vehicles_at(at).len()).sum::<usize>() > 200,
            "too few vehicles"
        );
    }

    #[test]
    fn a_vehicle_keeps_its_id_and_moves_smoothly_in_its_direction() {
        let scene = scene();
        let t = 1_797_000_100.0;
        for vehicle in scene.vehicles_at(t) {
            let Some(later) = scene
                .vehicles_at(t + 0.1)
                .into_iter()
                .find(|other| other.id == vehicle.id)
            else {
                continue;
            };
            let step = later.near - vehicle.near;
            let expected = vehicle.speed_kmh / 3.6 * 0.1;
            let signed = if vehicle.facing { -step } else { step };
            assert!((signed - expected).abs() < 0.2, "{vehicle:?} moved {step}");
            assert_eq!(later.class, vehicle.class);
        }
    }

    #[test]
    fn vehicles_in_the_same_lane_never_overlap() {
        let scene = scene();
        for step in 0..300 {
            let vehicles = scene.vehicles_at(1_797_000_000.0 + f64::from(step) * 0.9);
            for a in &vehicles {
                for b in &vehicles {
                    if a.id != b.id && a.id % 16 == b.id % 16 && a.id % 16 < SHOULDER_CODE {
                        let apart = a.near + a.length <= b.near || b.near + b.length <= a.near;
                        assert!(apart, "{a:?} overlaps {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_stopped_car_stops_on_the_shoulder_and_counts_the_stop() {
        let scene = scene();
        let every = 120.0;
        let base = (1_797_000_000.0f64 / every).floor() * every;
        let samples: Vec<Vehicle> = (0..1200)
            .filter_map(|step| scene.stopper_at(base + f64::from(step) * 0.25))
            .collect();
        let stopped: Vec<&Vehicle> = samples.iter().filter(|vehicle| vehicle.stopped_s > 0.0).collect();
        assert!(!stopped.is_empty());
        assert!(
            stopped
                .iter()
                .all(|vehicle| vehicle.speed_kmh == 0.0 && vehicle.u > scene.lanes_right)
        );
        assert!(
            stopped
                .windows(2)
                .all(|pair| pair[0].id != pair[1].id || pair[0].near == pair[1].near)
        );
    }

    #[test]
    fn clipping_keeps_only_the_part_inside_the_frame() {
        let clipped = clip_to_frame(&[(-10.0, 5.0), (20.0, 5.0), (20.0, 50.0), (-10.0, 50.0)], 100.0, 40.0);
        let (min_x, max_y) = clipped
            .iter()
            .fold((f64::MAX, f64::MIN), |(x, y), p| (x.min(p.0), y.max(p.1)));
        assert_eq!((min_x, max_y), (0.0, 40.0));
        assert!(clip_to_frame(&[(200.0, 5.0), (210.0, 5.0), (210.0, 9.0)], 100.0, 40.0).is_empty());
    }

    #[test]
    fn boxes_contain_every_painted_face_and_stay_inside_the_frame() {
        let scene = scene();
        for step in 0..100 {
            for vehicle in scene.vehicles_at(1_797_000_000.0 + f64::from(step) * 1.3) {
                let Some([x, y, w, h]) = scene.pixel_box(&vehicle) else {
                    continue;
                };
                assert!(x >= 0.0 && y >= 0.0 && x + w <= scene.width + 1e-9 && y + h <= scene.height + 1e-9);
                for face in scene.faces(&vehicle) {
                    for (px, py) in clip_to_frame(&face.quad, scene.width, scene.height) {
                        assert!(px >= x - 1e-6 && px <= x + w + 1e-6 && py >= y - 1e-6 && py <= y + h + 1e-6);
                    }
                }
            }
        }
    }
}
