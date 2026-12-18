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
//! | `CAMERA_SCENE_PRESET` | `intersection`: esquina pronta, com a transversal, prédios nas quatro esquinas, postes, galho, árvore, semáforo e o PMV de `CAMERA_SCENE_PMV_ID` (ver `props.rs`) |
//! | `CAMERA_SCENE_CROSS_AT` | Distância do meio da rua transversal, em metros (padrão: sem transversal; 50 com o preset) |
//! | `CAMERA_SCENE_CROSS_LANES` | Faixas da transversal (padrão 2, uma por sentido; de 1 a 4) |
//! | `CAMERA_SCENE_CROSS_SPEED_KMH` | Velocidade média na transversal (padrão 40) |
//! | `CAMERA_SCENE_CROSS_DENSITY` | Como `CAMERA_SCENE_DENSITY`, para a transversal (padrão: a mesma da via) |
//! | `CAMERA_SCENE_SIGNAL_S` | Verde da via e verde da transversal, em segundos, `via,transversal` (padrão `35,25`); cada troca tem 3 s de amarelo |
//! | `CAMERA_SCENE_PROPS` | Objetos fixos em JSON (prédios, postes, galhos, árvores, PMVs, semáforos), somados aos do preset (ver `props.rs`) |
//! | `CAMERA_SCENE_PMV_ID` | Id, no simulador de PMVs, do PMV que o preset põe na margem direita (sem ela, o preset fica sem PMV) |
//! | `CAMERA_SCENE_RECORDING` | Caminho de uma gravação do SUMO (`.camrec`, ver `recording.rs`): o tráfego da gravação toma o lugar do sintético |
//! | `CAMERA_SCENE_RECORDING_VIEW` | Ponto de câmera da gravação, por nome (`cam-03`) ou número a partir de 1 (padrão: o da instância) |
//!
//! Com a gravação, faixas, cruzamento e semáforo vêm do ponto de câmera dela e os veículos são os do SUMO no instante
//! `t mod duração`: param no vermelho, fazem fila e conversões, e o mesmo veículo, com a mesma placa, passa por todas
//! as câmeras que tocam o arquivo. A rede é de ruas retas: o veículo é desenhado ao longo da via ou atravessando,
//! conforme o rumo mais próximo (na conversão, ele vira de uma vez no meio da curva). Nada para no acostamento e
//! ninguém anda na contramão.
//!
//! Com a transversal, os veículos não param no vermelho: um veículo que cruzaria a interseção fora do verde da sua
//! rua simplesmente não entra na cena. O fluxo chega em pelotões, nunca há dois veículos no cruzamento ao mesmo
//! tempo e a cena continua sendo uma conta fechada sobre o relógio.
//!
//! Oclusão: o que fica na frente de um veículo (prédio, poste, galho, PMV) corta a caixa dele. A caixa publicada é a
//! da parte visível; abaixo de `MIN_VISIBLE` do veículo à vista, ele não é detectado. A placa coberta em mais de
//! `1 − MIN_PLATE_VISIBLE` não é lida (`plate_visibility`).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use crate::hooks::ground::{Ground, Spot};
use crate::hooks::props::{self, Prop, Road, Solid};
use crate::hooks::recording::{Kind, Recording, Sample, View};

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
/// Primeiro código de faixa da transversal nos ids (as da via usam de 0 a 5).
const CROSS_CODE: usize = 6;
/// Amarelo de cada troca do semáforo, em segundos.
const CLEARANCE_S: f64 = 3.0;
/// Folga em volta da área de conflito do cruzamento, em metros.
const CONFLICT_MARGIN: f64 = 1.0;
/// Fração mínima do veículo à vista para o analítico detectá-lo.
pub const MIN_VISIBLE: f64 = 0.4;
/// Fração mínima da placa à vista para o leitor tentar ler.
pub const MIN_PLATE_VISIBLE: f64 = 0.95;
/// Giro (radianos, cerca de 20°) acima do qual a placa de um veículo da gravação não é desenhada nem lida.
const MAX_PLATE_TILT: f64 = 0.35;
/// Teto de amostras por eixo no teste de oclusão da caixa.
const OCCLUSION_GRID: usize = 96;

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
    pub preset_intersection: bool,
    pub cross_at: Option<f64>,
    pub cross_lanes: usize,
    pub cross_speed_kmh: f64,
    pub cross_density: Option<f64>,
    /// Verde da via e da transversal, em segundos.
    pub signal_green: (f64, f64),
    pub props_json: Option<String>,
    pub pmv_id: Option<String>,
    pub recording: Option<String>,
    pub recording_view: Option<String>,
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
            preset_intersection: false,
            cross_at: None,
            cross_lanes: 2,
            cross_speed_kmh: 40.0,
            cross_density: None,
            signal_green: (35.0, 25.0),
            props_json: None,
            pmv_id: None,
            recording: None,
            recording_view: None,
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
        let preset_intersection = match var("CAMERA_SCENE_PRESET").map(|preset| preset.trim().to_ascii_lowercase()) {
            Some(preset) if preset == "intersection" => true,
            Some(other) => {
                eprintln!("scene: CAMERA_SCENE_PRESET={other} ignored (known: intersection)");
                false
            }
            None => false,
        };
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
            preset_intersection,
            cross_at: match number("CAMERA_SCENE_CROSS_AT") {
                Some(at) if at > 0.0 => Some(at.clamp(25.0, 150.0)),
                Some(_) => None,
                None => preset_intersection.then_some(50.0),
            },
            cross_lanes: number("CAMERA_SCENE_CROSS_LANES")
                .map_or(defaults.cross_lanes, |lanes| lanes.clamp(1.0, 4.0) as usize),
            cross_speed_kmh: number("CAMERA_SCENE_CROSS_SPEED_KMH")
                .map_or(defaults.cross_speed_kmh, |speed| speed.clamp(10.0, 80.0)),
            cross_density: number("CAMERA_SCENE_CROSS_DENSITY").map(|density| density.clamp(0.0, 1.0)),
            signal_green: var("CAMERA_SCENE_SIGNAL_S")
                .and_then(|text| {
                    let (main, cross) = text.trim().split_once(',')?;
                    Some((main.trim().parse::<f64>().ok()?, cross.trim().parse::<f64>().ok()?))
                })
                .map_or(defaults.signal_green, |(main, cross)| {
                    (main.clamp(5.0, 300.0), cross.clamp(5.0, 300.0))
                }),
            props_json: var("CAMERA_SCENE_PROPS"),
            pmv_id: var("CAMERA_SCENE_PMV_ID").map(|id| id.trim().to_owned()),
            recording: var("CAMERA_SCENE_RECORDING").map(|path| path.trim().to_owned()),
            recording_view: var("CAMERA_SCENE_RECORDING_VIEW").map(|view| view.trim().to_owned()),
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
    /// Atravessa o quadro pela rua transversal, de lado para a câmera.
    pub crossing: Crossing,
    /// Centro lateral, em metros a partir do eixo da câmera.
    pub u: f64,
    /// Distância da face mais próxima da câmera, em metros (a ponta, na via; a lateral, na transversal).
    pub near: f64,
    pub width: f64,
    pub length: f64,
    pub height: f64,
    /// Giro do veículo em torno do centro da pegada, em radianos (positivo: a frente vai para a direita do quadro),
    /// sobre o encaixe de `crossing` e `facing`. Só a gravação do SUMO usa: na via sintética é sempre 0.
    pub tilt: f64,
}

/// Sentido de quem anda na transversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crossing {
    /// Anda na via, ao longo do eixo da câmera.
    No,
    /// Atravessa para a direita do quadro.
    Rightward,
    /// Atravessa para a esquerda do quadro.
    Leftward,
}

/// Cor de um grupo focal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Green,
    Yellow,
    Red,
}

/// Rua de quem pede passagem no cruzamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Street {
    Main,
    Cross,
}

/// Ciclo do semáforo: verde da via, amarelo, verde da transversal, amarelo. `offset` desloca o ciclo por câmera.
#[derive(Debug, Clone)]
struct Signal {
    main: f64,
    cross: f64,
    offset: f64,
}

impl Signal {
    fn period(&self) -> f64 {
        self.main + self.cross + 2.0 * CLEARANCE_S
    }

    fn phase(&self, t: f64) -> f64 {
        (t + self.offset).rem_euclid(self.period())
    }

    /// Cor da via e da transversal no instante `t`.
    fn lights(&self, t: f64) -> (Light, Light) {
        let p = self.phase(t);
        if p < self.main {
            (Light::Green, Light::Red)
        } else if p < self.main + CLEARANCE_S {
            (Light::Yellow, Light::Red)
        } else if p < self.main + CLEARANCE_S + self.cross {
            (Light::Red, Light::Green)
        } else {
            (Light::Red, Light::Yellow)
        }
    }

    /// Se ocupar o cruzamento de `from` a `to` pela rua `street` cai fora do verde e do amarelo dela. As janelas das
    /// duas ruas não se cruzam, então quem passa nunca encontra o outro sentido no cruzamento.
    fn forbids(&self, street: Street, from: f64, to: f64) -> bool {
        let period = self.period();
        if to - from >= period {
            return true;
        }
        let (start, end) = match street {
            Street::Main => (self.main + CLEARANCE_S, period),
            Street::Cross => (0.0, self.main + CLEARANCE_S),
        };
        let begin = self.phase(from);
        let finish = begin + (to - from);
        (0..2).any(|k| {
            let shift = f64::from(k) * period;
            begin < end + shift && finish > start + shift
        })
    }
}

/// Faixa da transversal: o meio dela, o sentido (+1 para a direita), a velocidade constante e a chance de pesado.
#[derive(Debug, Clone)]
struct CrossLane {
    code: usize,
    d: f64,
    direction: f64,
    speed: f64,
    heavy: f64,
}

impl CrossLane {
    /// Fatia de tempo da transversal: no máximo um veículo por fatia mantém `MIN_SPACING` na faixa mais lenta.
    fn slot_for(slowest: f64) -> f64 {
        SLOT_S.max(MIN_SPACING / (slowest * (1.0 - SLOT_JITTER)))
    }
}

/// A rua transversal: faixa de distâncias que ela ocupa, faixas, fatia de tempo, densidade, até onde os veículos vão
/// para os lados (fora do quadro) e o semáforo.
#[derive(Debug, Clone)]
struct Cross {
    near: f64,
    far: f64,
    lanes: Vec<CrossLane>,
    slot: f64,
    density: f64,
    reach: f64,
    signal: Signal,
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
    cross: Option<Cross>,
    props: Arc<Vec<Prop>>,
    /// Faces dos objetos já projetadas e cortadas ao quadro, montadas na primeira consulta de oclusão.
    shades: Arc<OnceLock<Vec<Shade>>>,
    /// Gravação do SUMO tocada no lugar do tráfego sintético, com o ponto de câmera desta cena.
    replay: Option<Replay>,
}

#[derive(Debug, Clone)]
struct Replay {
    recording: Arc<Recording>,
    view: View,
    /// O chão da rede em volta da câmera; `None` quando a gravação não traz a rede (a via sintética fica).
    ground: Option<Arc<Ground>>,
    /// Seno e cosseno do rumo da câmera, contados uma vez para o chão pixel a pixel.
    turn: (f64, f64),
}

/// Os objetos fixos da gravação que a câmera do `replay` enxerga, no referencial dela.
fn recorded_props(replay: &Replay, clip: f64) -> Vec<Prop> {
    let view = &replay.view;
    let (sin, cos) = view.heading.to_radians().sin_cos();
    replay
        .recording
        .fixtures
        .iter()
        .enumerate()
        .filter_map(|(number, fixture)| {
            let (u, d) = view.to_camera(fixture.x, fixture.y);
            let half = fixture.size / 2.0;
            if d - half < clip || d > FAR + 20.0 || u.abs() > d * 1.5 + 20.0 {
                return None;
            }
            // A via fica à esquerda do rumo do trânsito; o lado dela no quadro é o sinal da lateral desse vetor.
            let (left_x, left_y) = {
                let (s, c) = fixture.heading.to_radians().sin_cos();
                (-c, s)
            };
            let toward_road = (left_x * cos - left_y * sin).signum();
            let turn = view.relative(fixture.heading).abs();
            let facing = !(45.0..=135.0).contains(&turn);
            let seed = hash(&[replay.recording.salt, 61, number as u64]);
            Some(props::fixture(
                fixture.kind,
                u,
                d,
                fixture.size,
                fixture.height,
                toward_road,
                facing,
                seed,
            ))
        })
        .collect()
}

/// Face de um objeto pronta para o teste de oclusão: o polígono no quadro, o plano, a distância de onde o sólido
/// começa e o retângulo que a envolve.
#[derive(Debug, Clone)]
struct Shade {
    shape: Vec<(f64, f64)>,
    plane: Plane,
    near: f64,
    bounds: [f64; 4],
}

/// Objetos fixos de uma câmera, montados uma vez por configuração (o aviso de item inválido sai uma vez só).
/// Objetos de cada (instância, configuração).
type PropCache = Mutex<HashMap<(usize, u64), Arc<Vec<Prop>>>>;

fn props_for(
    settings: &SceneSettings,
    instance: usize,
    seed: u64,
    road: Road,
    band: Option<(f64, f64)>,
) -> Arc<Vec<Prop>> {
    static CACHE: OnceLock<PropCache> = OnceLock::new();
    let mut hasher = DefaultHasher::new();
    (
        &settings.props_json,
        &settings.pmv_id,
        settings.preset_intersection,
        band.map(|(a, b)| (a.to_bits(), b.to_bits())),
        road.asphalt_left.to_bits(),
        road.asphalt_right.to_bits(),
    )
        .hash(&mut hasher);
    let key = (instance, hasher.finish());
    let mut cache = CACHE
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache
        .entry(key)
        .or_insert_with(|| {
            let mut list = Vec::new();
            if settings.preset_intersection {
                let (near, far) = band.unwrap_or((46.5, 53.5));
                list.extend(props::preset(road, near, far, settings.pmv_id.as_deref(), seed));
            }
            if let Some(text) = &settings.props_json {
                match props::parse(text, road, seed) {
                    Ok(parsed) => list.extend(parsed),
                    Err(failure) => {
                        // A mesma configuração falha igual em todas as instâncias: avisa uma vez.
                        static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                        if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                            eprintln!("scene: CAMERA_SCENE_PROPS ignored: {failure}");
                        }
                    }
                }
            }
            Arc::new(list)
        })
        .clone()
}

impl Scene {
    pub fn new(settings: &SceneSettings, instance: usize) -> Self {
        let seed = mix(0x7a3c_51d9 ^ instance as u64);
        let replay = settings
            .recording
            .as_deref()
            .and_then(Recording::load)
            .and_then(|recording| {
                let view = recording
                    .view_for(settings.recording_view.as_deref(), instance)?
                    .clone();
                let ground = Ground::around(&recording.network, view.x, view.y, FAR + 30.0).map(Arc::new);
                let turn = view.heading.to_radians().sin_cos();
                Some(Replay {
                    recording,
                    view,
                    ground,
                    turn,
                })
            });
        // Com a gravação, a via e o cruzamento são os do ponto de câmera: a câmera fica no eixo da rua.
        let adjusted;
        let settings = match &replay {
            Some(Replay { view, .. }) => {
                adjusted = SceneSettings {
                    lanes: (view.lanes_in + view.lanes_out).clamp(1, 6),
                    two_way: view.lanes_in > 0,
                    cross_at: view.cross_at,
                    cross_lanes: view.cross_lanes.clamp(1, 4),
                    ..settings.clone()
                };
                &adjusted
            }
            None => settings,
        };
        let (width, height) = (settings.width as f64, settings.height as f64);
        // Cada câmera da frota fica num lugar um pouco diferente: horizonte, zoom e desvio lateral da via.
        let horizon = height * (0.13 + 0.06 * unit(hash(&[seed, 1])));
        let focal = height * (0.95 + 0.15 * unit(hash(&[seed, 2])));
        let count = settings.lanes.max(1);
        let (offset, inbound_count) = match &replay {
            Some(Replay { view, .. }) => {
                let inbound = view.lanes_in.min(count);
                ((count as f64 / 2.0 - inbound as f64) * LANE_WIDTH, inbound)
            }
            None => (
                -1.5 + 3.0 * unit(hash(&[seed, 3])),
                if settings.two_way { count / 2 } else { 0 },
            ),
        };
        let lanes_left = offset - count as f64 * LANE_WIDTH / 2.0;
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
        let lanes_right = lanes_left + LANE_WIDTH * count as f64;
        let road = Road {
            asphalt_left: lanes_left - SHOULDER_WIDTH,
            asphalt_right: lanes_right + SHOULDER_WIDTH,
        };
        let cross = settings.cross_at.map(|at| {
            let count = settings.cross_lanes.clamp(1, 4);
            let near = at - LANE_WIDTH * count as f64 / 2.0;
            let base = settings.cross_speed_kmh / 3.6;
            let lanes: Vec<CrossLane> = (0..count)
                .map(|index| {
                    let lane_seed = hash(&[seed, 15, index as u64]);
                    CrossLane {
                        code: CROSS_CODE + index,
                        d: near + LANE_WIDTH * (index as f64 + 0.5),
                        // Mão pela direita: quem vai para a direita do quadro anda nas faixas mais perto da câmera.
                        direction: if index < count.div_ceil(2) { 1.0 } else { -1.0 },
                        speed: base * (0.9 + 0.2 * unit(hash(&[lane_seed, 1]))),
                        heavy: if index == 0 || index == count - 1 { 0.12 } else { 0.04 },
                    }
                })
                .collect();
            let slowest = lanes.iter().map(|lane| lane.speed).fold(f64::MAX, f64::min);
            let far = near + LANE_WIDTH * count as f64;
            Cross {
                near,
                far,
                slot: CrossLane::slot_for(slowest),
                density: settings.cross_density.unwrap_or(settings.density),
                // Meia largura do quadro na borda de lá da transversal (a razão largura/foco não depende da escala),
                // mais folga para o veículo entrar e sair inteiro fora do quadro.
                reach: width / 2.0 / focal * far + 20.0,
                lanes,
                signal: Signal {
                    main: settings.signal_green.0,
                    cross: settings.signal_green.1,
                    offset: 600.0 * unit(hash(&[seed, 16])),
                },
            }
        });
        // No chão da rede os objetos montados pela via sintética cairiam fora do lugar.
        let props = if let Some(replay) = replay.as_ref().filter(|replay| replay.ground.is_some()) {
            Arc::new(recorded_props(replay, clip))
        } else {
            props_for(
                settings,
                instance,
                seed,
                road,
                cross.as_ref().map(|cross| (cross.near, cross.far)),
            )
        };
        Self {
            seed,
            width,
            height,
            horizon,
            focal,
            center_x: width / 2.0,
            lanes_left,
            lanes_right,
            median,
            dividers,
            clip,
            lanes,
            slot,
            density: settings.density,
            stopped_every: settings.stopped_every,
            stopped_hold: settings.stopped_hold,
            wrong_way_every: settings.wrong_way_every,
            cross,
            props,
            shades: Arc::default(),
            replay,
        }
    }

    /// Objetos fixos da cena (prédios, postes, galhos, PMVs, semáforos).
    pub fn props(&self) -> &[Prop] {
        &self.props
    }

    /// Distâncias de início e fim da rua transversal, quando há.
    pub fn cross_band(&self) -> Option<(f64, f64)> {
        self.cross.as_ref().map(|cross| (cross.near, cross.far))
    }

    /// Cor do semáforo da via e da transversal no instante `t`, quando há transversal.
    pub fn lights_at(&self, t: f64) -> Option<(Light, Light)> {
        if let Some(Replay { recording, view, .. }) = &self.replay {
            let light = |signal: Option<usize>| signal.map_or(Light::Green, |signal| recording.light(signal, t));
            return self
                .cross
                .as_ref()
                .map(|_| (light(view.signal_main), light(view.signal_cross)));
        }
        self.cross.as_ref().map(|cross| cross.signal.lights(t))
    }

    /// O chão da rede gravada no ponto a `u` metros para o lado e `d` à frente, com as linhas na largura de um pixel
    /// de `pixel_m` metros; `None` fora da gravação ou sem a rede (vale a via sintética).
    /// O que distingue o fundo desta cena do de outra: a instância e o enquadramento (resolução, centro, horizonte e
    /// foco, que o PTZ e `window` mudam).
    pub fn framing_key(&self) -> u64 {
        hash(&[
            self.seed,
            self.width.to_bits(),
            self.height.to_bits(),
            self.center_x.to_bits(),
            self.horizon.to_bits(),
            self.focal.to_bits(),
        ])
    }

    pub fn ground_at(&self, u: f64, d: f64, pixel_m: f64) -> Option<Spot> {
        let replay = self.replay.as_ref()?;
        let ground = replay.ground.as_ref()?;
        let (sin, cos) = replay.turn;
        let (x, y) = (replay.view.x + u * cos + d * sin, replay.view.y - u * sin + d * cos);
        Some(ground.at(x, y, pixel_m))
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
            shades: Arc::default(),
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
            shades: Arc::default(),
            ..self.clone()
        }
    }

    /// Placa fictícia e estável do veículo: depende só da instância (pela semente) e do id.
    pub fn plate_text(&self, id: u64) -> String {
        // Na gravação a placa é do veículo, não da câmera: a mesma em todas as câmeras que tocam o arquivo.
        let seed = self.replay.as_ref().map_or(self.seed, |replay| replay.recording.salt);
        plate_text(hash(&[seed, 50, id]))
    }

    /// A placa na face mais próxima do veículo (traseira de quem se afasta, frente de quem vem), em pixels; `None`
    /// quando a face não está inteira à frente do corte ou quando o veículo não tem placa desse lado (moto vindo).
    pub fn plate(&self, vehicle: &Vehicle) -> Option<PlateView> {
        // Na transversal o veículo passa de lado: sem placa à vista. Girado demais, a placa fica oblíqua e ilegível.
        if vehicle.near < self.clip || vehicle.crossing != Crossing::No || vehicle.tilt.abs() > MAX_PLATE_TILT {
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
        let (left, right) = (
            vehicle.turned(vehicle.u - width / 2.0, vehicle.near),
            vehicle.turned(vehicle.u + width / 2.0, vehicle.near),
        );
        if left.1.min(right.1) < self.clip {
            return None;
        }
        let corners = [
            self.project(left.0, left.1, center + height / 2.0),
            self.project(right.0, right.1, center + height / 2.0),
            self.project(left.0, left.1, center - height / 2.0),
            self.project(right.0, right.1, center - height / 2.0),
        ];
        let [x0, y0, x1, y1] = bounds(&corners)?;
        let distance = (left.1 + right.1) / 2.0;
        let text = self.plate_text(vehicle.id);
        let lines = if vehicle.class == Class::Motorcycle {
            vec![text[..3].to_owned(), text[3..].to_owned()]
        } else {
            vec![text]
        };
        let char_m = if lines.len() > 1 { 0.055 } else { 0.065 };
        Some(PlateView {
            rect: [x0, y0, x1, y1],
            char_height: char_m * self.focal / distance,
            band: 0.18,
            lines,
        })
    }

    /// O plano da face onde está a placa (a de perto do veículo, girada com ele).
    pub fn plate_plane(&self, vehicle: &Vehicle) -> Plane {
        if vehicle.tilt == 0.0 {
            return Plane::Depth(vehicle.near);
        }
        let (left, right, near, _) = vehicle.footprint();
        Plane::through(vehicle.turned(left, near), vehicle.turned(right, near))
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
        if let Some(replay) = &self.replay {
            return self.replayed(replay, t);
        }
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
        if let Some(cross) = &self.cross {
            for lane in &cross.lanes {
                self.cross_vehicles(cross, lane, t, &mut found);
            }
        }
        found.retain(|vehicle| vehicle.near + vehicle.length > self.clip_distance() && vehicle.near < FAR);
        found.sort_by(|a, b| b.near.total_cmp(&a.near));
        found
    }

    /// Os veículos da gravação à vista no instante `t`, do mais longe para o mais perto: os da via e os da
    /// transversal (os das outras ruas ficam atrás dos prédios).
    fn replayed(&self, replay: &Replay, t: f64) -> Vec<Vehicle> {
        let band = self.cross_band();
        let mut found: Vec<Vehicle> = replay
            .recording
            .vehicles_at(t)
            .into_iter()
            .map(|(id, kind, sample)| placed(replay, id, kind, sample))
            .filter(|vehicle| {
                let (left, right, near, far) = vehicle.footprint();
                let on_road = right > self.asphalt_left() - 1.0 && left < self.asphalt_right() + 1.0;
                let on_cross = band.is_some_and(|(a, b)| far > a - 2.0 && near < b + 2.0);
                (replay.ground.is_some() || on_road || on_cross) && far > self.clip_distance() && near < FAR
            })
            .collect();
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
            if self.main_blocked(lane, entry, length) {
                continue;
            }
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
                crossing: Crossing::No,
                u: lane.u + drift,
                near,
                width,
                length,
                height,
                tilt: 0.0,
            });
        }
    }

    /// Se o veículo da faixa que entra em `entry` cruzaria a transversal fora do verde da via (aí ele não existe).
    fn main_blocked(&self, lane: &Lane, entry: f64, length: f64) -> bool {
        let Some(cross) = &self.cross else {
            return false;
        };
        let (zone_near, zone_far) = (cross.near - CONFLICT_MARGIN, cross.far + CONFLICT_MARGIN);
        // Metros andados até a frente entrar na área de conflito e até a traseira sair dela.
        let (enter, leave) = if lane.inbound {
            (FAR - zone_far, FAR - zone_near + length)
        } else {
            let start = self.clip_distance() - length;
            (zone_near - start - length, zone_far - start)
        };
        let horizon = (FAR + length) / lane.slowest() + 1.0;
        let moved = |at: f64| lane.travelled(entry, entry + at);
        let (from, to) = (
            entry + first_reaching(moved, enter.max(0.0), 0.0, horizon),
            entry + first_reaching(moved, leave.max(0.0), 0.0, horizon),
        );
        cross.signal.forbids(Street::Main, from, to)
    }

    /// Os veículos de uma faixa da transversal no instante `t`, de lado para a câmera, a velocidade constante.
    fn cross_vehicles(&self, cross: &Cross, lane: &CrossLane, t: f64, found: &mut Vec<Vehicle>) {
        let span = (2.0 * cross.reach + 15.0) / lane.speed;
        let last = (t / cross.slot).floor() as i64;
        let first = ((t - span) / cross.slot).floor() as i64;
        let epoch = (ID_EPOCH_S / cross.slot).floor() as i64;
        let (band_left, band_right) = (
            self.asphalt_left() - CONFLICT_MARGIN,
            self.asphalt_right() + CONFLICT_MARGIN,
        );
        for slot in first..=last {
            let slot_hash = hash(&[self.seed, 25, lane.code as u64, slot as u64]);
            if unit(slot_hash) >= cross.density {
                continue;
            }
            let entry = (slot as f64 + SLOT_JITTER * unit(hash(&[slot_hash, 1]))) * cross.slot;
            if entry > t {
                continue;
            }
            let pick = unit(hash(&[slot_hash, 2]));
            let class = if pick < lane.heavy {
                if pick < lane.heavy * 0.45 {
                    Class::Bus
                } else {
                    Class::Truck
                }
            } else if pick < lane.heavy + 0.08 {
                Class::Motorcycle
            } else {
                Class::Car
            };
            let (width, length, height) = class.size();
            // Centro a partir da entrada pela borda de cá (`-reach` para quem vai à direita).
            let start = -cross.reach - length / 2.0;
            let travelled = lane.speed * (t - entry);
            let u = lane.direction * (start + travelled);
            if travelled > 2.0 * cross.reach + length {
                continue;
            }
            // Tempo até a frente chegar à via principal e até a traseira sair dela (no referencial de quem anda).
            let (near_edge, far_edge) = if lane.direction > 0.0 {
                (band_left, band_right)
            } else {
                (-band_right, -band_left)
            };
            let enter = entry + (near_edge - length / 2.0 - start) / lane.speed;
            let leave = entry + (far_edge + length / 2.0 - start) / lane.speed;
            if cross.signal.forbids(Street::Cross, enter, leave) {
                continue;
            }
            found.push(Vehicle {
                id: ((slot - epoch).max(0) as u64) * 16 + lane.code as u64,
                class,
                color: class.color(unit(hash(&[slot_hash, 4]))),
                speed_kmh: lane.speed * 3.6,
                stopped_s: 0.0,
                wrong_way: false,
                facing: false,
                crossing: if lane.direction > 0.0 {
                    Crossing::Rightward
                } else {
                    Crossing::Leftward
                },
                u,
                near: lane.d - width / 2.0,
                width,
                length,
                height,
                tilt: 0.0,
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
            let total = phases.iter().sum::<f64>();
            if tau < 0.0 || tau > total {
                continue;
            }
            if let Some(cross) = &self.cross {
                let moved_at = |at: f64| stopper_motion(at, &phases, (cruise, brake, deceleration), accel).0;
                let (zone_near, zone_far) = (cross.near - CONFLICT_MARGIN, cross.far + CONFLICT_MARGIN);
                let enter = first_reaching(moved_at, zone_near - start_at - length, 0.0, total);
                let leave = first_reaching(moved_at, zone_far - start_at, 0.0, total);
                if cross.signal.forbids(Street::Main, begin + enter, begin + leave) {
                    continue;
                }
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
                crossing: Crossing::No,
                u: self.lanes_right + SHOULDER_WIDTH / 2.0,
                near: start_at + moved,
                width,
                length,
                height,
                tilt: 0.0,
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
                if let Some(cross) = &self.cross {
                    let length = Class::Car.size().1;
                    let enter = begin + (FAR - cross.far - CONFLICT_MARGIN) / WRONG_WAY_SPEED;
                    let leave = begin + (FAR - cross.near + CONFLICT_MARGIN + length) / WRONG_WAY_SPEED;
                    if cross.signal.forbids(Street::Main, enter, leave) {
                        return None;
                    }
                }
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
            crossing: Crossing::No,
            u: self.lanes[lane].u,
            near: FAR - WRONG_WAY_SPEED * (t - begin),
            width,
            length,
            height,
            tilt: 0.0,
        })
    }

    /// Os oito cantos visíveis de um bloco (a parte atrás do plano de corte não conta), em pixels.
    fn corners(&self, block: &Block) -> Option<[(f64, f64); 8]> {
        self.turned_corners(block, None)
    }

    /// Os cantos do bloco no quadro, com o giro do veículo quando há: na ordem (esquerda, direita) × (baixo, cima) ×
    /// (perto, longe) do referencial do encaixe. Um canto girado atrás do plano de corte fica no plano.
    fn turned_corners(&self, block: &Block, vehicle: Option<&Vehicle>) -> Option<[(f64, f64); 8]> {
        if let Some(vehicle) = vehicle.filter(|vehicle| vehicle.tilt != 0.0) {
            let clip = self.clip_distance();
            let ground = [
                vehicle.turned(block.left, block.near),
                vehicle.turned(block.right, block.near),
                vehicle.turned(block.left, block.far),
                vehicle.turned(block.right, block.far),
            ];
            if ground.iter().all(|&(_, d)| d <= clip) {
                return None;
            }
            let at = |index: usize, z: f64| {
                let (u, d) = ground[index];
                self.project(u, d.max(clip), z)
            };
            return Some([
                at(0, block.bottom),
                at(1, block.bottom),
                at(0, block.top),
                at(1, block.top),
                at(2, block.bottom),
                at(3, block.bottom),
                at(2, block.top),
                at(3, block.top),
            ]);
        }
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
    /// quadro antes (um canto fora do quadro não alarga a caixa), reduzida à parte que os objetos da frente deixam à
    /// vista; `None` se ficou fora, menor que um pixel ou com menos de `MIN_VISIBLE` à vista.
    pub fn pixel_box(&self, vehicle: &Vehicle) -> Option<[f64; 4]> {
        let clipped: Vec<(Vec<(f64, f64)>, Plane)> = self
            .faces(vehicle)
            .iter()
            .map(|face| (clip_to_frame(&face.quad, self.width, self.height), face.plane))
            .collect();
        let full = bounds(clipped.iter().flat_map(|(shape, _)| shape))?;
        if full[2] - full[0] < 1.0 || full[3] - full[1] < 1.0 {
            return None;
        }
        let whole = Some([full[0], full[1], full[2] - full[0], full[3] - full[1]]);
        let (_, far) = vehicle.reach();
        let covers = self.occluders(far, full);
        if covers.is_empty() {
            return whole;
        }
        let shapes: Vec<&(Vec<(f64, f64)>, Plane)> = clipped.iter().filter(|(shape, _)| shape.len() >= 3).collect();
        let (columns, rows) = (
            ((full[2] - full[0]).ceil() as usize).clamp(1, OCCLUSION_GRID),
            ((full[3] - full[1]).ceil() as usize).clamp(1, OCCLUSION_GRID),
        );
        let (step_x, step_y) = ((full[2] - full[0]) / columns as f64, (full[3] - full[1]) / rows as f64);
        let (mut total, mut seen) = (0usize, 0usize);
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for row in 0..rows {
            for column in 0..columns {
                let (cx, cy) = (
                    full[0] + (column as f64 + 0.5) * step_x,
                    full[1] + (row as f64 + 0.5) * step_y,
                );
                // A distância do veículo no pixel: a da face dele mais perto que cobre o ponto.
                let depth = shapes
                    .iter()
                    .filter(|(shape, _)| inside(shape, cx, cy))
                    .map(|(_, plane)| self.depth_at(*plane, cx, cy))
                    .fold(f64::MAX, f64::min);
                if depth == f64::MAX {
                    continue;
                }
                total += 1;
                if self.covered(&covers, cx, cy, depth) {
                    continue;
                }
                seen += 1;
                (x0, y0) = (x0.min(cx - step_x / 2.0), y0.min(cy - step_y / 2.0));
                (x1, y1) = (x1.max(cx + step_x / 2.0), y1.max(cy + step_y / 2.0));
            }
        }
        if total == 0 {
            return whole;
        }
        if (seen as f64) < MIN_VISIBLE * total as f64 {
            return None;
        }
        let (x0, y0) = (x0.max(full[0]), y0.max(full[1]));
        let (x1, y1) = (x1.min(full[2]), y1.min(full[3]));
        (x1 - x0 >= 1.0 && y1 - y0 >= 1.0).then_some([x0, y0, x1 - x0, y1 - y0])
    }

    /// Fração da placa do veículo que os objetos da frente deixam à vista (1 sem placa à vista ou sem nada na frente).
    pub fn plate_visibility(&self, vehicle: &Vehicle) -> f64 {
        let Some(PlateView { rect, .. }) = self.plate(vehicle) else {
            return 1.0;
        };
        let covers = self.occluders(vehicle.near, rect);
        if covers.is_empty() {
            return 1.0;
        }
        let plane = self.plate_plane(vehicle);
        let (columns, rows) = (16u32, 6u32);
        let mut seen = 0u32;
        for row in 0..rows {
            for column in 0..columns {
                let x = rect[0] + (rect[2] - rect[0]) * (f64::from(column) + 0.5) / f64::from(columns);
                let y = rect[1] + (rect[3] - rect[1]) * (f64::from(row) + 0.5) / f64::from(rows);
                if !self.covered(&covers, x, y, self.depth_at(plane, x, y)) {
                    seen += 1;
                }
            }
        }
        f64::from(seen) / f64::from(columns * rows)
    }

    /// Se alguma face de objeto cobre o pixel mais perto que `depth`.
    fn covered(&self, covers: &[(Vec<(f64, f64)>, Plane)], x: f64, y: f64, depth: f64) -> bool {
        covers
            .iter()
            .any(|(shape, plane)| inside(shape, x, y) && self.depth_at(*plane, x, y) < depth - 1e-6)
    }

    /// As faces (cortadas ao quadro) dos sólidos que começam antes de `before` e tocam o retângulo
    /// `[x0, y0, x1, y1]`: as que podem ficar na frente de algo ali.
    fn occluders(&self, before: f64, area: [f64; 4]) -> Vec<(Vec<(f64, f64)>, Plane)> {
        let shades = self.shades.get_or_init(|| {
            let mut shades = Vec::new();
            for solid in self.props.iter().flat_map(|prop| &prop.solids) {
                for face in self.solid_faces(solid) {
                    let shape = clip_to_frame(&face.quad, self.width, self.height);
                    if let Some(bounds) = bounds(shape.iter()).filter(|_| shape.len() >= 3) {
                        shades.push(Shade {
                            shape,
                            plane: face.plane,
                            near: solid.near,
                            bounds,
                        });
                    }
                }
            }
            shades
        });
        shades
            .iter()
            .filter(|shade| {
                let b = shade.bounds;
                shade.near < before && b[0] < area[2] && b[2] > area[0] && b[1] < area[3] && b[3] > area[1]
            })
            .map(|shade| (shade.shape.clone(), shade.plane))
            .collect()
    }

    /// Faces visíveis de um sólido da cena, como as de um bloco de veículo (sem a parte).
    pub fn solid_faces(&self, solid: &Solid) -> Vec<Face> {
        let block = Block {
            part: Part::Body,
            left: solid.left,
            right: solid.right,
            near: solid.near,
            far: solid.far,
            bottom: solid.bottom,
            top: solid.top,
        };
        let mut faces = Vec::new();
        self.box_faces(&block, None, &mut faces);
        faces
    }

    /// Lateral visível, teto (quando abaixo da câmera) e face mais próxima de um bloco, nessa ordem.
    fn box_faces(&self, block: &Block, vehicle: Option<&Vehicle>, faces: &mut Vec<Face>) {
        let detail = vehicle.is_some();
        if let Some(vehicle) = vehicle.filter(|vehicle| vehicle.tilt != 0.0) {
            self.turned_box_faces(block, vehicle, faces);
            return;
        }
        let Some(c) = self.corners(block) else { return };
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
                plane: Plane::Lateral(if block.left > 0.0 { block.left } else { block.right }),
            });
        }
        // Acima da câmera, o teto não aparece (só um prédio passa dela).
        if block.top < CAMERA_HEIGHT {
            faces.push(Face {
                quad: [c[2], c[3], c[7], c[6]],
                shade: 1.15,
                part: None,
                plane: Plane::Height(block.top),
            });
        }
        faces.push(Face {
            quad: [c[0], c[1], c[3], c[2]],
            shade: 0.9,
            part: (detail && block.near >= self.clip_distance()).then_some(block.part),
            plane: Plane::Depth(block.near.max(self.clip_distance())),
        });
    }

    /// Distância (metros à frente) do ponto do plano que cai no pixel (`x`, `y`); infinita se o plano não passa por
    /// ali à frente da câmera.
    /// As faces de um bloco de veículo girado: as laterais voltadas para a câmera, a de perto (com a parte, para o
    /// vídeo pôr vidro e lanterna) e o teto.
    fn turned_box_faces(&self, block: &Block, vehicle: &Vehicle, faces: &mut Vec<Face>) {
        let Some(c) = self.turned_corners(block, Some(vehicle)) else {
            return;
        };
        let ground = |u: f64, d: f64| vehicle.turned(u, d);
        let (ln, rn, lf, rf) = (
            ground(block.left, block.near),
            ground(block.right, block.near),
            ground(block.left, block.far),
            ground(block.right, block.far),
        );
        // A face aparece quando a câmera (0, 0) fica do lado de fora dela: o centro do bloco fica do outro lado.
        let center = ((ln.0 + rf.0) / 2.0, (ln.1 + rf.1) / 2.0);
        let facing = |p: (f64, f64), q: (f64, f64)| {
            let side = |point: (f64, f64)| (q.0 - p.0) * (point.1 - p.1) - (q.1 - p.1) * (point.0 - p.0);
            side((0.0, 0.0)) * side(center) < 0.0
        };
        let sides = [
            ([c[0], c[2], c[6], c[4]], ln, lf, 0.7),
            ([c[1], c[3], c[7], c[5]], rn, rf, 0.7),
            ([c[4], c[5], c[7], c[6]], lf, rf, 0.8),
        ];
        for (quad, p, q, shade) in sides {
            if facing(p, q) {
                faces.push(Face {
                    quad,
                    shade,
                    part: None,
                    plane: Plane::through(p, q),
                });
            }
        }
        if block.top < CAMERA_HEIGHT {
            faces.push(Face {
                quad: [c[2], c[3], c[7], c[6]],
                shade: 1.15,
                part: None,
                plane: Plane::Height(block.top),
            });
        }
        if facing(ln, rn) {
            let whole = ln.1.min(rn.1) >= self.clip_distance();
            faces.push(Face {
                quad: [c[0], c[1], c[3], c[2]],
                shade: 0.9,
                part: whole.then_some(block.part),
                plane: Plane::through(ln, rn),
            });
        }
    }

    pub fn depth_at(&self, plane: Plane, x: f64, y: f64) -> f64 {
        let depth = match plane {
            Plane::Depth(d) => d,
            Plane::Lateral(u) => self.focal * u / (x - self.center_x),
            Plane::Height(z) => self.focal * (CAMERA_HEIGHT - z) / (y - self.horizon),
            Plane::Vertical { a, b, c } => c / (a * (x - self.center_x) / self.focal + b),
        };
        if depth.is_finite() && depth > 0.0 {
            depth
        } else {
            f64::MAX
        }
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
        let (left, right, near, far) = vehicle.footprint();
        let footprint = Block {
            part: Part::Body,
            left,
            right,
            near,
            far,
            bottom: 0.0,
            top: 0.0,
        };
        if let Some(c) = self.turned_corners(&footprint, Some(vehicle)) {
            faces.push(Face {
                quad: [c[0], c[1], c[5], c[4]],
                shade: 0.0,
                part: None,
                plane: Plane::Height(0.0),
            });
        }
        for block in &blocks {
            self.box_faces(block, Some(vehicle), &mut faces);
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
    pub plane: Plane,
}

/// O plano em que uma face está, para saber a distância de cada pixel dela (o teste de profundidade do vídeo e da
/// oclusão): voltado para a câmera (`Depth`, distância fixa), lateral (`Lateral`, `u` fixo) ou horizontal
/// (`Height`, altura fixa; o chão é `Height(0)`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plane {
    Depth(f64),
    Lateral(f64),
    Height(f64),
    /// Plano vertical qualquer, `a·u + b·d = c`: a face de um veículo girado (`Vehicle::tilt`).
    Vertical {
        a: f64,
        b: f64,
        c: f64,
    },
}

impl Plane {
    /// O plano vertical que passa pelos pontos do chão `p` e `q` (lateral, distância).
    pub fn through((pu, pd): (f64, f64), (qu, qd): (f64, f64)) -> Plane {
        let (a, b) = (qd - pd, pu - qu);
        Plane::Vertical {
            a,
            b,
            c: a * pu + b * pd,
        }
    }
}

impl Vehicle {
    /// O ponto do chão (`u`, `d`) do referencial do encaixe levado pelo giro `tilt` em torno do centro da pegada.
    pub fn turned(&self, u: f64, d: f64) -> (f64, f64) {
        if self.tilt == 0.0 {
            return (u, d);
        }
        let (left, right, near, far) = self.footprint();
        let (pu, pd) = ((left + right) / 2.0, (near + far) / 2.0);
        let (sin, cos) = self.tilt.sin_cos();
        let (du, dd) = (u - pu, d - pd);
        (pu + du * cos + dd * sin, pd - du * sin + dd * cos)
    }

    /// Distância mais perto e mais longe da pegada girada.
    pub fn reach(&self) -> (f64, f64) {
        let (left, right, near, far) = self.footprint();
        [(left, near), (right, near), (left, far), (right, far)]
            .iter()
            .map(|&(u, d)| self.turned(u, d).1)
            .fold((f64::MAX, f64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)))
    }

    /// Pegada no chão: lateral esquerda e direita, distância de perto e de longe.
    pub fn footprint(&self) -> (f64, f64, f64, f64) {
        match self.crossing {
            Crossing::No => (
                self.u - self.width / 2.0,
                self.u + self.width / 2.0,
                self.near,
                self.near + self.length,
            ),
            _ => (
                self.u - self.length / 2.0,
                self.u + self.length / 2.0,
                self.near,
                self.near + self.width,
            ),
        }
    }

    /// Os blocos do veículo. As frações do comprimento contam a partir da ponta perto da câmera: a frente de quem vem
    /// para a câmera, a traseira de quem se afasta. Na transversal contam a partir da frente, no sentido em que anda.
    pub fn blocks(&self) -> Vec<Block> {
        let crossing = self.crossing;
        let front = match crossing {
            Crossing::Rightward => self.u + self.length / 2.0,
            _ => self.u - self.length / 2.0,
        };
        let back = if crossing == Crossing::Rightward { -1.0 } else { 1.0 };
        let block = |part, width: f64, from: f64, to: f64, bottom: f64, top: f64| match crossing {
            Crossing::No => Block {
                part,
                left: self.u - self.width * width / 2.0,
                right: self.u + self.width * width / 2.0,
                near: self.near + self.length * from,
                far: self.near + self.length * to,
                bottom: self.height * bottom,
                top: self.height * top,
            },
            _ => {
                let (a, b) = (front + back * self.length * from, front + back * self.length * to);
                Block {
                    part,
                    left: a.min(b),
                    right: a.max(b),
                    near: self.near + self.width * (1.0 - width) / 2.0,
                    far: self.near + self.width * (1.0 + width) / 2.0,
                    bottom: self.height * bottom,
                    top: self.height * top,
                }
            }
        };
        let facing = self.facing || crossing != Crossing::No;
        match (self.class, facing) {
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

/// Um veículo da gravação no referencial da câmera: encaixado ao longo da via ou atravessando, pelo rumo mais próximo,
/// e girado em torno do centro pelo que falta até o rumo gravado (a conversão e a rua que não é reta com a câmera).
fn placed(replay: &Replay, id: u64, kind: &Kind, sample: Sample) -> Vehicle {
    let view = &replay.view;
    // O ponto gravado é o meio do para-choque da frente; o giro é em torno do centro do veículo.
    let (sin, cos) = sample.angle.to_radians().sin_cos();
    let half = kind.length / 2.0;
    let (u, d) = view.to_camera(sample.x - sin * half, sample.y - cos * half);
    let turn = view.relative(sample.angle);
    let (crossing, facing, snapped) = match turn {
        t if t.abs() <= 45.0 => (Crossing::No, false, 0.0),
        t if t.abs() >= 135.0 => (Crossing::No, true, 180.0_f64.copysign(t)),
        t if t > 0.0 => (Crossing::Rightward, false, 90.0),
        _ => (Crossing::Leftward, false, -90.0),
    };
    let near = match crossing {
        Crossing::No => d - half,
        _ => d - kind.width / 2.0,
    };
    Vehicle {
        id,
        class: kind.class,
        color: kind
            .class
            .color(unit(hash(&[replay.recording.salt, 51, id % 10_000_000]))),
        speed_kmh: sample.speed * 3.6,
        stopped_s: 0.0,
        wrong_way: false,
        facing,
        crossing,
        u,
        near,
        width: kind.width,
        length: kind.length,
        height: kind.height,
        tilt: (turn - snapped).to_radians(),
    }
}

/// Retângulo `[x0, y0, x1, y1]` que envolve os pontos; `None` sem pontos.
fn bounds<'a>(points: impl IntoIterator<Item = &'a (f64, f64)>) -> Option<[f64; 4]> {
    let mut found = None::<[f64; 4]>;
    for &(x, y) in points {
        found = Some(match found {
            None => [x, y, x, y],
            Some([x0, y0, x1, y1]) => [x0.min(x), y0.min(y), x1.max(x), y1.max(y)],
        });
    }
    found
}

/// Se o ponto está dentro do polígono convexo (de qualquer orientação), borda incluída.
fn inside(polygon: &[(f64, f64)], x: f64, y: f64) -> bool {
    let (mut positive, mut negative) = (false, false);
    for index in 0..polygon.len() {
        let (a, b) = (polygon[index], polygon[(index + 1) % polygon.len()]);
        let cross = (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        positive |= cross > 1e-12;
        negative |= cross < -1e-12;
        if positive && negative {
            return false;
        }
    }
    true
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

/// O primeiro instante em [`from`, `to`] em que `moved` (não decrescente) chega a `target`, por bissecção; `to` se
/// não chega.
fn first_reaching(moved: impl Fn(f64) -> f64, target: f64, from: f64, to: f64) -> f64 {
    if moved(from) >= target {
        return from;
    }
    if moved(to) < target {
        return to;
    }
    let (mut lo, mut hi) = (from, to);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if moved(mid) >= target {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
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

    fn crossing() -> Scene {
        let settings = SceneSettings {
            preset_intersection: true,
            cross_at: Some(50.0),
            ..SceneSettings::default()
        };
        Scene::new(&settings, 5)
    }

    #[test]
    fn the_crossing_never_holds_both_streets_at_once() {
        let scene = crossing();
        let (near, far) = scene.cross_band().unwrap();
        let (mut main_seen, mut cross_seen) = (0, 0);
        for step in 0..4000 {
            let t = 1_797_000_000.0 + f64::from(step) * 0.25;
            let vehicles = scene.vehicles_at(t);
            let in_box = |vehicle: &&Vehicle| {
                let (left, right, a, b) = vehicle.footprint();
                a < far && b > near && right > scene.asphalt_left() && left < scene.asphalt_right()
            };
            let main = vehicles
                .iter()
                .filter(in_box)
                .filter(|v| v.crossing == Crossing::No)
                .count();
            let cross = vehicles
                .iter()
                .filter(in_box)
                .filter(|v| v.crossing != Crossing::No)
                .count();
            assert!(
                main == 0 || cross == 0,
                "conflict at {t}: {main} main, {cross} crossing"
            );
            main_seen += main;
            cross_seen += cross;
        }
        assert!(main_seen > 0 && cross_seen > 0, "both streets must flow");
    }

    #[test]
    fn crossing_vehicles_move_sideways_and_keep_their_lane_apart() {
        let scene = crossing();
        let t = 1_797_000_300.0;
        let mut checked = 0;
        for step in 0..200 {
            let now = t + f64::from(step) * 0.7;
            let crossing: Vec<Vehicle> = scene
                .vehicles_at(now)
                .into_iter()
                .filter(|v| v.crossing != Crossing::No)
                .collect();
            for vehicle in &crossing {
                assert!(scene.plate(vehicle).is_none());
                if let Some(later) = scene.vehicles_at(now + 0.1).into_iter().find(|v| v.id == vehicle.id) {
                    let step = later.u - vehicle.u;
                    let sign = if vehicle.crossing == Crossing::Rightward {
                        1.0
                    } else {
                        -1.0
                    };
                    assert!((step * sign - vehicle.speed_kmh / 3.6 * 0.1).abs() < 1e-3);
                    assert_eq!(later.near, vehicle.near);
                    checked += 1;
                }
                for other in &crossing {
                    if other.id != vehicle.id && other.id % 16 == vehicle.id % 16 {
                        let apart = (other.u - vehicle.u).abs() >= (other.length + vehicle.length) / 2.0;
                        assert!(apart, "{vehicle:?} overlaps {other:?}");
                    }
                }
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn the_preset_objects_get_in_the_way_of_some_detections_and_plates() {
        let scene = crossing();
        let bare = Scene::new(
            &SceneSettings {
                cross_at: Some(50.0),
                ..SceneSettings::default()
            },
            5,
        );
        let (mut compared, mut cut, mut lost, mut hidden_plates) = (0, 0, 0, 0);
        for step in 0..1500 {
            let t = 1_797_000_000.0 + f64::from(step) * 0.4;
            let vehicles = scene.vehicles_at(t);
            // Os objetos não mudam o tráfego, só o que se vê dele.
            assert_eq!(vehicles, bare.vehicles_at(t));
            for vehicle in &vehicles {
                let Some(full) = bare.pixel_box(vehicle) else { continue };
                compared += 1;
                match scene.pixel_box(vehicle) {
                    None => lost += 1,
                    Some(seen) if seen != full => cut += 1,
                    Some(_) => {}
                }
                if bare.plate(vehicle).is_some() && scene.plate_visibility(vehicle) < MIN_PLATE_VISIBLE {
                    hidden_plates += 1;
                }
            }
        }
        assert!(compared > 500, "{compared}");
        assert!(
            cut > 0 && lost > 0 && hidden_plates > 0,
            "cut {cut}, lost {lost}, plates {hidden_plates}"
        );
        // A maioria continua inteira: os objetos atrapalham, não apagam a cena.
        assert!(cut + lost < compared / 2, "cut {cut}, lost {lost} of {compared}");
    }

    #[test]
    fn a_post_in_front_cuts_the_box_and_hides_the_plate() {
        let settings = SceneSettings {
            props_json: Some(
                r#"[{"type": "pmv", "pmv": "x", "u": 0.6, "d": 25, "z": 0.1, "width": 3, "height": 8}]"#.into(),
            ),
            ..SceneSettings::default()
        };
        let scene = Scene::new(&settings, 3);
        let plain = Scene::new(&SceneSettings::default(), 3);
        let car = Vehicle {
            id: 1,
            class: Class::Car,
            color: [200, 200, 200],
            speed_kmh: 0.0,
            stopped_s: 0.0,
            wrong_way: false,
            facing: false,
            crossing: Crossing::No,
            u: 0.0,
            near: 40.0,
            width: 1.8,
            length: 4.5,
            height: 1.5,
            tilt: 0.0,
        };
        // Um painel de 3 m x 8 m a 25 m bem na frente do carro: some a caixa e a placa.
        assert!(plain.pixel_box(&car).is_some());
        assert_eq!(plain.plate_visibility(&car), 1.0);
        assert!(scene.pixel_box(&car).is_none());
        assert_eq!(scene.plate_visibility(&car), 0.0);
        // Mais perto que o painel, nada muda.
        let close = Vehicle {
            near: 15.0,
            ..car.clone()
        };
        assert_eq!(scene.pixel_box(&close), plain.pixel_box(&close));
        // Meio coberto: a caixa encolhe para a parte à vista.
        let half = Vehicle { u: -3.9, ..car };
        let [_, _, cut_w, _] = scene.pixel_box(&half).unwrap();
        let [_, _, full_w, _] = plain.pixel_box(&half).unwrap();
        assert!(cut_w < full_w * 0.9, "{cut_w} vs {full_w}");
        assert!(scene.plate_visibility(&half) < MIN_PLATE_VISIBLE);
    }

    fn replay(view: Option<&str>, instance: usize) -> Scene {
        let path = std::env::temp_dir().join(format!("camsim-scene-test-{}.camrec", std::process::id()));
        std::fs::write(&path, crate::hooks::recording::tests::sample_bytes()).unwrap();
        let settings = SceneSettings {
            recording: Some(path.to_string_lossy().into_owned()),
            recording_view: view.map(str::to_owned),
            ..SceneSettings::default()
        };
        Scene::new(&settings, instance)
    }

    #[test]
    fn a_recording_takes_the_place_of_the_synthetic_traffic() {
        let scene = replay(None, 1);
        assert_eq!(scene.median, Some(0.0));
        assert_eq!(scene.cross_band(), Some((57.0, 71.0)));
        let found = scene.vehicles_at(0.25);
        assert_eq!(found.len(), 2);
        let car = found.iter().find(|vehicle| vehicle.class == Class::Car).unwrap();
        assert_eq!((car.crossing, car.facing), (Crossing::No, false));
        assert!((car.u - 1.75).abs() < 1e-6 && (car.near - (32.5 - 4.6)).abs() < 1e-4);
        assert!(scene.pixel_box(car).is_some());
        let bike = found.iter().find(|vehicle| vehicle.class == Class::Motorcycle).unwrap();
        assert_eq!(bike.crossing, Crossing::Rightward);
        assert!((bike.near - (64.0 - 0.4)).abs() < 1e-4 && (bike.u - (-17.5 - 1.05)).abs() < 1e-4);
        assert_eq!(scene.lights_at(0.2), Some((Light::Red, Light::Green)));
        assert_eq!(scene.lights_at(0.7), Some((Light::Green, Light::Green)));
    }

    #[test]
    fn a_slanted_face_gives_each_pixel_the_distance_of_its_point() {
        let scene = scene();
        let plane = Plane::through((-2.0, 30.0), (3.0, 34.0));
        for k in 0..=4 {
            let f = f64::from(k) / 4.0;
            let (u, d) = (-2.0 + 5.0 * f, 30.0 + 4.0 * f);
            let (x, y) = scene.project(u, d, 1.2);
            assert!((scene.depth_at(plane, x, y) - d).abs() < 1e-6, "{f}");
        }
    }

    #[test]
    fn a_turned_vehicle_keeps_its_box_around_every_face_and_its_centre() {
        let scene = scene();
        let straight = Vehicle {
            id: 1,
            class: Class::Car,
            color: [200, 0, 0],
            speed_kmh: 30.0,
            stopped_s: 0.0,
            wrong_way: false,
            facing: false,
            crossing: Crossing::No,
            u: 2.0,
            near: 30.0,
            width: 1.8,
            length: 4.5,
            height: 1.5,
            tilt: 0.0,
        };
        let turned = Vehicle {
            tilt: 0.4,
            ..straight.clone()
        };
        // O giro é em torno do centro: o centro não sai do lugar e a pegada continua com o mesmo tamanho.
        let (left, right, near, far) = turned.footprint();
        let centre = ((left + right) / 2.0, (near + far) / 2.0);
        assert_eq!(turned.turned(centre.0, centre.1), centre);
        let (a, b) = (turned.turned(left, near), turned.turned(right, far));
        assert!(((b.0 - a.0).hypot(b.1 - a.1) - 1.8f64.hypot(4.5)).abs() < 1e-9);
        let faces = scene.faces(&turned);
        assert!(faces.iter().any(|face| matches!(face.plane, Plane::Vertical { .. })));
        let [x, y, w, h] = scene.pixel_box(&turned).unwrap();
        for face in &faces {
            for &(fx, fy) in &face.quad {
                assert!(fx >= x - 1e-6 && fx <= x + w + 1e-6 && fy >= y - 1e-6 && fy <= y + h + 1e-6);
            }
        }
        // Girado, ele ocupa mais largura no quadro; a placa segue legível até o limite do giro.
        let [_, _, straight_w, _] = scene.pixel_box(&straight).unwrap();
        assert!(w > straight_w);
        assert!(
            scene
                .plate(&Vehicle {
                    tilt: 0.2,
                    ..straight.clone()
                })
                .is_some()
        );
        assert!(scene.plate(&turned).is_none());
    }

    #[test]
    fn a_recorded_vehicle_has_the_same_plate_in_every_camera() {
        let (one, other) = (replay(None, 1), replay(Some("cam-01"), 7));
        let car = one
            .vehicles_at(0.25)
            .into_iter()
            .find(|vehicle| vehicle.class == Class::Car)
            .unwrap();
        assert_eq!(one.plate_text(car.id), other.plate_text(car.id));
        assert_eq!(other.vehicles_at(0.25)[0].id, one.vehicles_at(0.25)[0].id);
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
