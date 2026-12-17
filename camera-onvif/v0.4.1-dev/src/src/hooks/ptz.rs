//! PTZ da câmera simulada: um PTZ digital sobre a cena de trânsito, com estado por instância da frota.
//!
//! A posição é a de uma câmera de verdade, em unidades nativas: pan e tilt em graus e zoom de 1 a 9999 (as unidades
//! do `ptz.cgi` do fabricante, que os presets guardam). O ONVIF fala no espaço genérico (pan e tilt de -1 a 1, zoom de
//! 0 a 1), convertido linearmente sobre os limites. Os dois caminhos mexem no mesmo estado.
//!
//! - **Movimento no tempo.** Cada comando abre um trecho na linha do tempo da câmera, a partir da posição daquele
//!   instante; cada eixo segue o próprio movimento: parado, indo a um alvo (absoluto, relativo, preset) a uma
//!   velocidade, ou contínuo (velocidade até o `stop` ou o fim do timeout), preso aos limites. A posição em qualquer
//!   instante é calculada do trecho, então o vídeo, a foto e as respostas leem a mesma posição. Um comando que não
//!   toca um eixo deixa o movimento dele seguir (zoom contínuo não para um pan em andamento).
//! - **Enquadramento.** O zoom amplia a cena desenhada (`magnification`, de 1 a `CAMERA_PTZ_MAX_ZOOM`); pan e tilt
//!   deslocam a janela pela distância focal do campo de visão `CAMERA_PTZ_HFOV_DEG` (`view`). A cena é procedural,
//!   então a janela é desenhada direto na escala do zoom, sem perder nitidez, e pode sair do quadro de origem.
//! - **Analítico e leitor de placas.** As detecções e os recortes usam o enquadramento de origem (a posição inicial,
//!   pan 0, tilt 0, zoom 1). Só saem enquanto o PTZ está nela (`analysis_view_at`): fora dela, o frame do analítico
//!   sai sem veículos e nenhuma passagem abre (as abertas fecham pela saída). Um preset na posição inicial volta a
//!   publicar. As caixas e os recortes nunca descrevem um quadro diferente do que o vídeo mostra.
//! - **Presets.** Guardados por id (o `PresetToken` do ONVIF e o `presetposno` do fabricante) e por nome; com
//!   `CAMERA_ANALYTIC_STATE_DIR`, gravados em `<dir>/ptz-<instância>.json` a cada mudança e lidos no primeiro uso. A
//!   posição não persiste: a câmera reinicia na posição inicial.
//! - **`ptz.cgi`.** `query=position|limits|speed|presetposall|presetposcam`; `pan`, `tilt`, `zoom` (absoluto, só os
//!   eixos dados), `rpan`, `rtilt`, `rzoom` (relativo), `speed` (1 a 100), `continuouspantiltmove=x,y` e
//!   `continuouszoommove=z` (de -100 a 100; 0 para o eixo), `move=home|stop|up|down|left|right|upleft|...` (um passo
//!   de 25% do campo de visão), `setserverpresetname`, `setserverpresetno`, `gotoserverpresetname`,
//!   `gotoserverpresetno`, `removeserverpresetname`, `removeserverpresetno`. Comando aceito responde `204`, como o
//!   AxisOS 11; parâmetro desconhecido é ignorado (`camera`, foco, íris); nada reconhecido responde `400`. Pan não dá
//!   a volta: para nos limites.
//!
//! Ajustes por variável de ambiente (todas opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_PTZ` | `0` desliga o PTZ: `ptz.cgi` some, o ONVIF volta à gravação e o vídeo fica no enquadramento fixo |
//! | `CAMERA_PTZ_VAPIX` | `0` deixa só o PTZ ONVIF (o `ptz.cgi` responde 404, como numa câmera ONVIF pura) |
//! | `CAMERA_PTZ_PAN_MIN` / `CAMERA_PTZ_PAN_MAX` | Limites do pan em graus (padrão -180 e 180) |
//! | `CAMERA_PTZ_TILT_MIN` / `CAMERA_PTZ_TILT_MAX` | Limites do tilt em graus (padrão -90 e 90; positivo olha para cima) |
//! | `CAMERA_PTZ_MAX_ZOOM` | Ampliação no zoom 9999 (padrão 10, de 1 a 40) |
//! | `CAMERA_PTZ_HFOV_DEG` | Campo de visão horizontal no zoom 1 (padrão 60, de 10 a 120) |
//! | `CAMERA_PTZ_PAN_SPEED_DPS` | Velocidade de pan e tilt na velocidade máxima, em graus/s (padrão 90) |
//! | `CAMERA_PTZ_ZOOM_TIME_S` | Segundos para cruzar o zoom inteiro na velocidade máxima (padrão 2) |
//! | `CAMERA_PTZ_CONTINUOUS_TIMEOUT_S` | Fim do movimento contínuo sem `Timeout` (ONVIF) ou do `ptz.cgi` (padrão 30) |
//! | `CAMERA_ANALYTIC_STATE_DIR` | Diretório onde os presets de cada instância persistem (padrão: só em memória) |
//!
//! A senha do Digest do `ptz.cgi` é a do app analítico: `CAMERA_ANALYTIC_PASSWORD`, senão `CAMERA_ONVIF_PASSWORD`;
//! sem as duas, sem autenticação.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::hooks::analytic::{Request, respond};
use crate::hooks::scene::Scene;

/// Zoom nativo: a escala do `ptz.cgi`.
pub const ZOOM_MIN: f64 = 1.0;
pub const ZOOM_MAX: f64 = 9999.0;
/// Velocidade (1 a 100) de quem não mandou `speed`.
const DEFAULT_SPEED: u32 = 100;
/// Quanto da linha do tempo fica guardado: o leitor de placas recalcula até uma hora atrás (`CAMERA_ALPR_CATCHUP_S`).
const HISTORY_S: f64 = 3700.0;
/// Teto de trechos por câmera, contra uma rajada de comandos.
const MAX_SEGMENTS: usize = 4096;
/// Diferença abaixo da qual a posição conta como a de origem (graus e unidades de zoom).
const HOME_TOLERANCE: f64 = 1e-6;
/// Passo do `move=<direção>`, em fração do campo de visão.
const MOVE_STEP: f64 = 0.25;

/// Configuração lida do ambiente uma vez.
#[derive(Clone, Debug)]
pub struct PtzSettings {
    pub enabled: bool,
    pub vapix: bool,
    pub pan: (f64, f64),
    pub tilt: (f64, f64),
    pub max_zoom: f64,
    pub hfov: f64,
    pub pan_speed: f64,
    pub zoom_time: f64,
    pub continuous_timeout: f64,
    pub state_dir: Option<PathBuf>,
    pub password: Option<String>,
}

impl Default for PtzSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            vapix: true,
            pan: (-180.0, 180.0),
            tilt: (-90.0, 90.0),
            max_zoom: 10.0,
            hfov: 60.0,
            pan_speed: 90.0,
            zoom_time: 2.0,
            continuous_timeout: 30.0,
            state_dir: None,
            password: None,
        }
    }
}

impl PtzSettings {
    pub fn get() -> &'static PtzSettings {
        static SETTINGS: OnceLock<PtzSettings> = OnceLock::new();
        SETTINGS.get_or_init(PtzSettings::from_env)
    }

    fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        let number = |name: &str| var(name).and_then(|value| value.trim().parse::<f64>().ok());
        let defaults = Self::default();
        let range = |min: &str, max: &str, fallback: (f64, f64)| {
            let (lo, hi) = (number(min).unwrap_or(fallback.0), number(max).unwrap_or(fallback.1));
            // Faixa invertida ou vazia não serve: fica a padrão.
            if lo < hi { (lo, hi) } else { fallback }
        };
        Self {
            enabled: var("CAMERA_PTZ").is_none_or(|value| value.trim() != "0"),
            vapix: var("CAMERA_PTZ_VAPIX").is_none_or(|value| value.trim() != "0"),
            pan: range("CAMERA_PTZ_PAN_MIN", "CAMERA_PTZ_PAN_MAX", defaults.pan),
            tilt: range("CAMERA_PTZ_TILT_MIN", "CAMERA_PTZ_TILT_MAX", defaults.tilt),
            max_zoom: number("CAMERA_PTZ_MAX_ZOOM").map_or(defaults.max_zoom, |zoom| zoom.clamp(1.0, 40.0)),
            hfov: number("CAMERA_PTZ_HFOV_DEG").map_or(defaults.hfov, |fov| fov.clamp(10.0, 120.0)),
            pan_speed: number("CAMERA_PTZ_PAN_SPEED_DPS").map_or(defaults.pan_speed, |speed| speed.clamp(1.0, 1000.0)),
            zoom_time: number("CAMERA_PTZ_ZOOM_TIME_S").map_or(defaults.zoom_time, |time| time.clamp(0.1, 60.0)),
            continuous_timeout: number("CAMERA_PTZ_CONTINUOUS_TIMEOUT_S")
                .map_or(defaults.continuous_timeout, |timeout| timeout.clamp(0.1, 3600.0)),
            state_dir: var("CAMERA_ANALYTIC_STATE_DIR").map(PathBuf::from),
            password: var("CAMERA_ANALYTIC_PASSWORD").or_else(|| var("CAMERA_ONVIF_PASSWORD")),
        }
    }

    /// Limites do eixo (0 pan, 1 tilt, 2 zoom).
    pub fn limits(&self, axis: usize) -> (f64, f64) {
        match axis {
            0 => self.pan,
            1 => self.tilt,
            _ => (ZOOM_MIN, ZOOM_MAX),
        }
    }

    /// A posição inicial (pan 0, tilt 0, zoom 1), dentro dos limites.
    pub fn home(&self) -> Position {
        Position {
            pan: 0.0_f64.clamp(self.pan.0, self.pan.1),
            tilt: 0.0_f64.clamp(self.tilt.0, self.tilt.1),
            zoom: ZOOM_MIN,
        }
    }

    /// Ampliação do zoom nativo, linear de 1 (zoom 1) a `max_zoom` (zoom 9999).
    pub fn magnification(&self, zoom: f64) -> f64 {
        1.0 + (zoom.clamp(ZOOM_MIN, ZOOM_MAX) - ZOOM_MIN) / (ZOOM_MAX - ZOOM_MIN) * (self.max_zoom - 1.0)
    }

    /// Zoom nativo que dá a ampliação `magnification` (o inverso de [`Self::magnification`]).
    pub fn zoom_for(&self, magnification: f64) -> f64 {
        if self.max_zoom <= 1.0 {
            return ZOOM_MIN;
        }
        (ZOOM_MIN + (magnification - 1.0) / (self.max_zoom - 1.0) * (ZOOM_MAX - ZOOM_MIN)).clamp(ZOOM_MIN, ZOOM_MAX)
    }

    /// Campo de visão (horizontal, vertical) em graus no zoom dado, para um quadro de `aspect` = altura / largura.
    pub fn fov(&self, zoom: f64, aspect: f64) -> (f64, f64) {
        let magnification = self.magnification(zoom);
        let half = (self.hfov / 2.0).to_radians().tan();
        let vertical = 2.0 * (half * aspect).atan().to_degrees();
        (self.hfov / magnification, vertical / magnification)
    }

    /// Velocidade máxima do eixo em unidades por segundo (graus/s ou zoom/s).
    fn max_rate(&self, axis: usize) -> f64 {
        if axis == 2 {
            (ZOOM_MAX - ZOOM_MIN) / self.zoom_time
        } else {
            self.pan_speed
        }
    }

    /// Posição no espaço genérico do ONVIF: pan e tilt de -1 a 1 sobre os limites, zoom de 0 a 1.
    pub fn to_generic(&self, position: Position) -> [f64; 3] {
        let normal = |value: f64, (lo, hi): (f64, f64)| (2.0 * (value - lo) / (hi - lo) - 1.0).clamp(-1.0, 1.0);
        [
            normal(position.pan, self.pan),
            normal(position.tilt, self.tilt),
            ((position.zoom - ZOOM_MIN) / (ZOOM_MAX - ZOOM_MIN)).clamp(0.0, 1.0),
        ]
    }

    /// Valor nativo do eixo a partir do espaço genérico.
    pub fn generic_to_native(&self, axis: usize, value: f64) -> f64 {
        if axis == 2 {
            return ZOOM_MIN + value.clamp(0.0, 1.0) * (ZOOM_MAX - ZOOM_MIN);
        }
        let (lo, hi) = self.limits(axis);
        lo + (value.clamp(-1.0, 1.0) + 1.0) / 2.0 * (hi - lo)
    }
}

/// Posição em unidades nativas: graus e zoom de 1 a 9999.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}

impl Position {
    fn axes(self) -> [f64; 3] {
        [self.pan, self.tilt, self.zoom]
    }

    fn from_axes([pan, tilt, zoom]: [f64; 3]) -> Self {
        Self { pan, tilt, zoom }
    }

    fn near(self, other: Position) -> bool {
        self.axes()
            .iter()
            .zip(other.axes())
            .all(|(a, b)| (a - b).abs() <= HOME_TOLERANCE)
    }
}

/// O que um eixo faz a partir do começo do trecho.
#[derive(Clone, Copy, Debug, PartialEq)]
enum AxisMotion {
    Hold,
    /// Vai ao alvo a `rate` unidades por segundo e para nele.
    Toward {
        target: f64,
        rate: f64,
    },
    /// Anda a `rate` unidades por segundo (com sinal) até o instante `until`, preso aos limites.
    Velocity {
        rate: f64,
        until: f64,
    },
}

/// Valor do eixo no instante `t` e se ainda está andando.
fn axis_at(origin: f64, motion: AxisMotion, start: f64, t: f64, (lo, hi): (f64, f64)) -> (f64, bool) {
    let elapsed = (t - start).max(0.0);
    match motion {
        AxisMotion::Hold => (origin, false),
        AxisMotion::Toward { target, rate } => {
            let distance = target - origin;
            let step = rate * elapsed;
            if rate <= 0.0 || step >= distance.abs() {
                (target, false)
            } else {
                (origin + step * distance.signum(), true)
            }
        }
        AxisMotion::Velocity { rate, until } => {
            let running = (until.min(t) - start).max(0.0);
            let free = origin + rate * running;
            let value = free.clamp(lo, hi);
            let blocked = (rate > 0.0 && value >= hi) || (rate < 0.0 && value <= lo);
            (value, t < until && rate != 0.0 && !blocked)
        }
    }
}

#[derive(Clone, Debug)]
struct Segment {
    start: f64,
    origin: [f64; 3],
    motion: [AxisMotion; 3],
}

impl Segment {
    fn at(&self, settings: &PtzSettings, t: f64) -> ([f64; 3], [bool; 3]) {
        let mut value = [0.0; 3];
        let mut moving = [false; 3];
        for axis in 0..3 {
            (value[axis], moving[axis]) = axis_at(
                self.origin[axis],
                self.motion[axis],
                self.start,
                t,
                settings.limits(axis),
            );
        }
        (value, moving)
    }
}

/// Um preset: nome e posição.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub position: Position,
}

/// Um comando de movimento. Velocidades em fração da máxima (0 ou menos vale a máxima); `None` não toca o eixo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Vai às posições dadas (nativas).
    Absolute { target: [Option<f64>; 3], speed: [f64; 3] },
    /// Anda com as velocidades dadas (fração de -1 a 1; 0 para o eixo) até `timeout` segundos.
    Continuous {
        velocity: [Option<f64>; 3],
        timeout: Option<f64>,
    },
    /// Para os eixos marcados.
    Stop { axes: [bool; 3] },
}

/// O estado PTZ de uma câmera.
#[derive(Debug)]
struct Head {
    instance: usize,
    segments: VecDeque<Segment>,
    presets: BTreeMap<u32, Preset>,
    speed: u32,
}

impl Head {
    fn new(settings: &PtzSettings, instance: usize) -> Self {
        let mut head = Self {
            instance,
            segments: VecDeque::new(),
            presets: BTreeMap::new(),
            speed: DEFAULT_SPEED,
        };
        if let Some(path) = state_path(settings, instance)
            && path.exists()
        {
            match std::fs::read_to_string(&path)
                .map_err(|failure| failure.to_string())
                .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|failure| failure.to_string()))
            {
                Ok(state) => head.load(&state),
                Err(failure) => eprintln!("ptz: state {} ignored: {failure}", path.display()),
            }
        }
        head
    }

    /// O trecho que vale no instante `t`; antes do primeiro, nenhum.
    fn segment_at(&self, t: f64) -> Option<&Segment> {
        let index = self.segments.partition_point(|segment| segment.start <= t);
        index.checked_sub(1).and_then(|index| self.segments.get(index))
    }

    fn at(&self, settings: &PtzSettings, t: f64) -> ([f64; 3], [bool; 3]) {
        match (self.segment_at(t), self.segments.front()) {
            (Some(segment), _) => segment.at(settings, t),
            // Antes do primeiro trecho guardado, a câmera estava parada onde ele começa.
            (None, Some(first)) => (first.origin, [false; 3]),
            (None, None) => (settings.home().axes(), [false; 3]),
        }
    }

    fn apply(&mut self, settings: &PtzSettings, now: f64, command: Command) {
        let (origin, moving) = self.at(settings, now);
        // O eixo que o comando não toca segue o movimento que tinha, recontado a partir de agora.
        let mut motion = self
            .segment_at(now)
            .map_or([AxisMotion::Hold; 3], |segment| segment.motion);
        for (axis, slot) in motion.iter_mut().enumerate() {
            if !moving[axis] {
                *slot = AxisMotion::Hold;
            }
        }
        match command {
            Command::Absolute { target, speed } => {
                for axis in 0..3 {
                    if let Some(value) = target[axis] {
                        let (lo, hi) = settings.limits(axis);
                        let fraction = if speed[axis] > 0.0 { speed[axis].min(1.0) } else { 1.0 };
                        motion[axis] = AxisMotion::Toward {
                            target: value.clamp(lo, hi),
                            rate: settings.max_rate(axis) * fraction,
                        };
                    }
                }
            }
            Command::Continuous { velocity, timeout } => {
                let until = now + timeout.unwrap_or(settings.continuous_timeout).max(0.0);
                for axis in 0..3 {
                    if let Some(fraction) = velocity[axis] {
                        let rate = settings.max_rate(axis) * fraction.clamp(-1.0, 1.0);
                        motion[axis] = if rate == 0.0 {
                            AxisMotion::Hold
                        } else {
                            AxisMotion::Velocity { rate, until }
                        };
                    }
                }
            }
            Command::Stop { axes } => {
                for axis in 0..3 {
                    if axes[axis] {
                        motion[axis] = AxisMotion::Hold;
                    }
                }
            }
        }
        // Comando no mesmo instante de outro troca o trecho em vez de empilhar.
        while self.segments.back().is_some_and(|segment| segment.start >= now) {
            self.segments.pop_back();
        }
        self.segments.push_back(Segment {
            start: now,
            origin,
            motion,
        });
        while self.segments.len() > MAX_SEGMENTS
            || (self.segments.len() > 1 && self.segments[1].start < now - HISTORY_S)
        {
            self.segments.pop_front();
        }
    }

    fn state(&self) -> Value {
        let presets: Vec<Value> = self
            .presets
            .iter()
            .map(|(id, preset)| {
                json!({
                    "id": id,
                    "name": preset.name,
                    "pan": preset.position.pan,
                    "tilt": preset.position.tilt,
                    "zoom": preset.position.zoom,
                })
            })
            .collect();
        json!({"presets": presets, "speed": self.speed})
    }

    fn load(&mut self, state: &Value) {
        if let Some(presets) = state.get("presets").and_then(Value::as_array) {
            for preset in presets {
                let number = |key: &str| preset.get(key).and_then(Value::as_f64);
                let (Some(id), Some(pan), Some(tilt), Some(zoom)) = (
                    preset
                        .get("id")
                        .and_then(Value::as_u64)
                        .and_then(|id| u32::try_from(id).ok()),
                    number("pan"),
                    number("tilt"),
                    number("zoom"),
                ) else {
                    continue;
                };
                let name = preset
                    .get("name")
                    .and_then(Value::as_str)
                    .map_or_else(|| format!("Preset{id}"), str::to_owned);
                self.presets.insert(
                    id,
                    Preset {
                        name,
                        position: Position { pan, tilt, zoom },
                    },
                );
            }
        }
        if let Some(speed) = state.get("speed").and_then(Value::as_u64) {
            self.speed = (speed as u32).clamp(1, 100);
        }
    }

    /// Grava o estado sem deixar arquivo pela metade: escreve ao lado e renomeia por cima (como `analytic.rs`).
    fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("ptz.json");
        let temporary = path.with_file_name(format!(".{name}.tmp"));
        std::fs::write(&temporary, serde_json::to_vec_pretty(&self.state())?)?;
        std::fs::rename(&temporary, path)
    }

    fn persist(&self, settings: &PtzSettings) {
        if let Some(path) = state_path(settings, self.instance)
            && let Err(failure) = self.save(&path)
        {
            eprintln!("ptz: cannot save {}: {failure}", path.display());
        }
    }
}

fn state_path(settings: &PtzSettings, instance: usize) -> Option<PathBuf> {
    Some(settings.state_dir.as_ref()?.join(format!("ptz-{instance}.json")))
}

/// O PTZ de toda a frota, chaveado pela instância. Cada `Ptz` lê suas configurações; o do processo usa o ambiente.
pub struct Ptz {
    settings: PtzSettings,
    heads: Mutex<HashMap<usize, Head>>,
}

impl Ptz {
    pub fn new(settings: PtzSettings) -> Self {
        Self {
            settings,
            heads: Mutex::new(HashMap::new()),
        }
    }

    /// O PTZ do processo (configurado pelo ambiente), que o vídeo, a foto, o analítico e os ganchos compartilham.
    pub fn global() -> &'static Ptz {
        static PTZ: OnceLock<Ptz> = OnceLock::new();
        PTZ.get_or_init(|| Ptz::new(PtzSettings::get().clone()))
    }

    pub fn settings(&self) -> &PtzSettings {
        &self.settings
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<usize, Head>> {
        self.heads.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn with<R>(&self, instance: usize, work: impl FnOnce(&PtzSettings, &mut Head) -> R) -> R {
        let mut heads = self.lock();
        let head = heads
            .entry(instance)
            .or_insert_with(|| Head::new(&self.settings, instance));
        work(&self.settings, head)
    }

    /// Posição e eixos em movimento no instante `t`; câmera que nunca recebeu comando está na posição inicial.
    pub fn status(&self, instance: usize, t: f64) -> (Position, [bool; 3]) {
        match self.lock().get(&instance) {
            Some(head) => {
                let (axes, moving) = head.at(&self.settings, t);
                (Position::from_axes(axes), moving)
            }
            None => (self.settings.home(), [false; 3]),
        }
    }

    pub fn position_at(&self, instance: usize, t: f64) -> Position {
        self.status(instance, t).0
    }

    /// O enquadramento do vídeo no instante `t`: `None` no enquadramento de origem (ou com o PTZ desligado).
    pub fn framing_at(&self, instance: usize, t: f64) -> Option<Position> {
        if !self.settings.enabled {
            return None;
        }
        let position = self.position_at(instance, t);
        (!position.near(self.settings.home())).then_some(position)
    }

    /// Se o analítico e o leitor de placas publicam no instante `t`: só no enquadramento de origem.
    pub fn analysis_view_at(&self, instance: usize, t: f64) -> bool {
        self.framing_at(instance, t).is_none()
    }

    pub fn command(&self, instance: usize, now: f64, command: Command) {
        self.with(instance, |settings, head| head.apply(settings, now, command));
    }

    /// Velocidade padrão do `ptz.cgi` (1 a 100).
    pub fn speed(&self, instance: usize) -> u32 {
        self.with(instance, |_, head| head.speed)
    }

    pub fn set_speed(&self, instance: usize, speed: u32) {
        self.with(instance, |settings, head| {
            head.speed = speed.clamp(1, 100);
            head.persist(settings);
        });
    }

    pub fn presets(&self, instance: usize) -> Vec<(u32, Preset)> {
        self.with(instance, |_, head| {
            head.presets.iter().map(|(id, preset)| (*id, preset.clone())).collect()
        })
    }

    /// Guarda a posição de `now` num preset: o do `id` dado, senão o de mesmo nome, senão um novo. Devolve o id.
    pub fn set_preset(&self, instance: usize, now: f64, id: Option<u32>, name: Option<&str>) -> u32 {
        self.with(instance, |settings, head| {
            let (axes, _) = head.at(settings, now);
            let id = id
                .or_else(|| {
                    let name = name?;
                    head.presets
                        .iter()
                        .find(|(_, preset)| preset.name == name)
                        .map(|(id, _)| *id)
                })
                .unwrap_or_else(|| (1..).find(|id| !head.presets.contains_key(id)).unwrap_or(1));
            let name = name
                .map(str::to_owned)
                .or_else(|| head.presets.get(&id).map(|preset| preset.name.clone()))
                .unwrap_or_else(|| format!("Preset{id}"));
            head.presets.insert(
                id,
                Preset {
                    name,
                    position: Position::from_axes(axes),
                },
            );
            head.persist(settings);
            id
        })
    }

    pub fn find_preset(&self, instance: usize, name: &str) -> Option<u32> {
        self.with(instance, |_, head| {
            head.presets
                .iter()
                .find(|(_, preset)| preset.name == name)
                .map(|(id, _)| *id)
        })
    }

    /// Vai ao preset; `false` se ele não existe.
    pub fn goto_preset(&self, instance: usize, now: f64, id: u32, speed: [f64; 3]) -> bool {
        self.with(instance, |settings, head| {
            let Some(preset) = head.presets.get(&id) else {
                return false;
            };
            let target = preset.position.axes().map(Some);
            head.apply(settings, now, Command::Absolute { target, speed });
            true
        })
    }

    pub fn remove_preset(&self, instance: usize, id: u32) -> bool {
        self.with(instance, |settings, head| {
            let removed = head.presets.remove(&id).is_some();
            if removed {
                head.persist(settings);
            }
            removed
        })
    }

    /// A cena que a câmera mostra na posição `position`, num quadro `width` x `height`: a cena de origem `base` (o
    /// vídeo) ampliada pelo zoom e pela resolução pedida e vista pela janela que pan e tilt deslocam. Na posição de
    /// origem e no tamanho do vídeo, é a própria `base`. Resolução de outra proporção corta (não estica).
    pub fn view(&self, base: &Scene, position: Position, width: f64, height: f64) -> Scene {
        let settings = &self.settings;
        let resolution = (width / base.width).max(height / base.height);
        let scale = settings.magnification(position.zoom) * resolution;
        let sensor = base.scaled(scale);
        // Distância focal (pixels do quadro de origem) do campo de visão declarado: um grau de pan anda o mesmo que
        // um grau de ângulo no centro do quadro.
        let focal = base.width / 2.0 / (settings.hfov / 2.0).to_radians().tan();
        let home = settings.home();
        let center_x = sensor.width / 2.0 + (position.pan - home.pan).to_radians() * focal * scale;
        let center_y = sensor.height / 2.0 - (position.tilt - home.tilt).to_radians() * focal * scale;
        sensor.window(center_x - width / 2.0, center_y - height / 2.0, width, height)
    }

    /// Resposta do `ptz.cgi` do fabricante.
    pub fn vapix(&self, instance: usize, request: &Request<'_>, now: f64) -> (&'static str, Vec<u8>) {
        let mut text = request.query.to_owned();
        if request.method.eq_ignore_ascii_case("POST") && !request.body.trim().is_empty() {
            if !text.is_empty() {
                text.push('&');
            }
            text.push_str(request.body.trim());
        }
        let params = pairs(&text);
        let get = |name: &str| {
            params
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.as_str())
        };
        let number = |name: &str| get(name).and_then(|value| value.trim().parse::<f64>().ok());
        if let Some(query) = get("query") {
            return self.vapix_query(instance, query, now);
        }
        let mut handled = false;
        if let Some(speed) = number("speed") {
            // Sozinho, muda a velocidade padrão; junto de um movimento, vale para ele.
            if !["pan", "tilt", "zoom", "rpan", "rtilt", "rzoom", "move"]
                .iter()
                .any(|name| get(name).is_some())
            {
                self.set_speed(instance, speed.round().clamp(1.0, 100.0) as u32);
            }
            handled = true;
        }
        let fraction = f64::from(
            number("speed").map_or_else(|| self.speed(instance), |speed| speed.round().clamp(1.0, 100.0) as u32),
        ) / 100.0;
        let speed = [fraction; 3];
        // Presets do servidor.
        if let Some(name) = get("setserverpresetname") {
            self.set_preset(instance, now, None, Some(name));
            handled = true;
        }
        if let Some(id) = get("setserverpresetno").and_then(|id| id.trim().parse::<u32>().ok()) {
            self.set_preset(instance, now, Some(id.max(1)), None);
            handled = true;
        }
        let goto = get("gotoserverpresetname")
            .map(|name| self.find_preset(instance, name))
            .or_else(|| get("gotoserverpresetno").map(|id| id.trim().parse::<u32>().ok()));
        if let Some(found) = goto {
            match found {
                Some(id) if self.goto_preset(instance, now, id, speed) => handled = true,
                _ => return ("PtzError", text_reply(400, "Bad Request", "Error: preset not found\n")),
            }
        }
        let remove = get("removeserverpresetname")
            .map(|name| self.find_preset(instance, name))
            .or_else(|| get("removeserverpresetno").map(|id| id.trim().parse::<u32>().ok()));
        if let Some(found) = remove {
            match found {
                Some(id) if self.remove_preset(instance, id) => handled = true,
                _ => return ("PtzError", text_reply(400, "Bad Request", "Error: preset not found\n")),
            }
        }
        let current = self.position_at(instance, now);
        // Absoluto e relativo: só os eixos dados.
        let absolute = [number("pan"), number("tilt"), number("zoom")];
        let relative = [number("rpan"), number("rtilt"), number("rzoom")];
        if absolute.iter().chain(&relative).any(Option::is_some) {
            let base = current.axes();
            let mut target = absolute;
            for axis in 0..3 {
                if let Some(delta) = relative[axis] {
                    target[axis] = Some(target[axis].unwrap_or(base[axis]) + delta);
                }
            }
            self.command(instance, now, Command::Absolute { target, speed });
            handled = true;
        }
        if let Some(direction) = get("move") {
            let Some(command) = self.vapix_move(current, direction, speed) else {
                return ("PtzError", text_reply(400, "Bad Request", "Error: unknown move\n"));
            };
            self.command(instance, now, command);
            handled = true;
        }
        let velocity_of = |text: &str| {
            text.trim()
                .parse::<f64>()
                .ok()
                .map(|speed| speed.clamp(-100.0, 100.0) / 100.0)
        };
        if let Some(pair) = get("continuouspantiltmove") {
            let mut parts = pair.split(',');
            let (Some(pan), Some(tilt)) = (parts.next().and_then(velocity_of), parts.next().and_then(velocity_of))
            else {
                return (
                    "PtzError",
                    text_reply(400, "Bad Request", "Error: continuouspantiltmove=<pan>,<tilt>\n"),
                );
            };
            let velocity = [Some(pan), Some(tilt), None];
            self.command(
                instance,
                now,
                Command::Continuous {
                    velocity,
                    timeout: None,
                },
            );
            handled = true;
        }
        if let Some(zoom) = get("continuouszoommove") {
            let Some(zoom) = velocity_of(zoom) else {
                return (
                    "PtzError",
                    text_reply(400, "Bad Request", "Error: continuouszoommove=<speed>\n"),
                );
            };
            let velocity = [None, None, Some(zoom)];
            self.command(
                instance,
                now,
                Command::Continuous {
                    velocity,
                    timeout: None,
                },
            );
            handled = true;
        }
        if handled {
            ("PtzCommand", respond(204, "No Content", "text/plain", ""))
        } else {
            (
                "PtzError",
                text_reply(400, "Bad Request", "Error: no PTZ command in the request\n"),
            )
        }
    }

    fn vapix_move(&self, current: Position, direction: &str, speed: [f64; 3]) -> Option<Command> {
        let settings = &self.settings;
        let (horizontal, vertical) = settings.fov(current.zoom, 9.0 / 16.0);
        let (step_x, step_y) = (horizontal * MOVE_STEP, vertical * MOVE_STEP);
        let (dx, dy) = match direction.to_ascii_lowercase().as_str() {
            "home" => {
                let target = settings.home().axes().map(Some);
                return Some(Command::Absolute { target, speed });
            }
            "stop" => return Some(Command::Stop { axes: [true; 3] }),
            "up" => (0.0, 1.0),
            "down" => (0.0, -1.0),
            "left" => (-1.0, 0.0),
            "right" => (1.0, 0.0),
            "upleft" => (-1.0, 1.0),
            "upright" => (1.0, 1.0),
            "downleft" => (-1.0, -1.0),
            "downright" => (1.0, -1.0),
            _ => return None,
        };
        let target = [
            (dx != 0.0).then_some(current.pan + dx * step_x),
            (dy != 0.0).then_some(current.tilt + dy * step_y),
            None,
        ];
        Some(Command::Absolute { target, speed })
    }

    fn vapix_query(&self, instance: usize, query: &str, now: f64) -> (&'static str, Vec<u8>) {
        let settings = &self.settings;
        let body = match query.to_ascii_lowercase().as_str() {
            "position" => position_text(self.position_at(instance, now)),
            "limits" => format!(
                "MinPan={}\nMaxPan={}\nMinTilt={}\nMaxTilt={}\nMinZoom={}\nMaxZoom={}\n",
                settings.pan.0, settings.pan.1, settings.tilt.0, settings.tilt.1, ZOOM_MIN, ZOOM_MAX
            ),
            "speed" => format!("speed={}\n", self.speed(instance)),
            "presetposall" | "presetposcam" | "presetposcamdata" => {
                let mut text = "Preset Positions for camera 1\n".to_owned();
                for (id, preset) in self.presets(instance) {
                    text.push_str(&format!("presetposno{id}={}\n", preset.name));
                }
                text
            }
            _ => return ("PtzError", text_reply(400, "Bad Request", "Error: unsupported query\n")),
        };
        ("PtzQuery", text_reply(200, "OK", &body))
    }
}

/// O corpo do `query=position`, no formato `chave=valor` do fabricante.
pub fn position_text(position: Position) -> String {
    format!(
        "pan={:.4}\ntilt={:.4}\nzoom={}\niris=1\nfocus=1\nautofocus=on\nautoiris=on\n",
        position.pan,
        position.tilt,
        position.zoom.round() as i64
    )
}

fn text_reply(status: u16, reason: &str, body: &str) -> Vec<u8> {
    respond(status, reason, "text/plain", body)
}

/// Pares `chave=valor` de uma query, decodificados.
fn pairs(text: &str) -> Vec<(String, String)> {
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(key), decode(value))
        })
        .collect()
}

/// Decodifica `%XX` e `+`.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let hex = bytes
                    .get(index + 1..index + 3)
                    .and_then(|pair| std::str::from_utf8(pair).ok())
                    .and_then(|pair| u8::from_str_radix(pair, 16).ok());
                if let Some(byte) = hex {
                    out.push(byte);
                    index += 3;
                    continue;
                }
                out.push(b'%');
            }
            b'+' => out.push(b' '),
            byte => out.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Segundos desde a época, agora.
pub fn epoch_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::scene::SceneSettings;

    const T0: f64 = 1_797_000_000.0;

    fn ptz() -> Ptz {
        Ptz::new(PtzSettings::default())
    }

    fn get(ptz: &Ptz, query: &str, now: f64) -> (u16, String) {
        let raw = format!("GET /axis-cgi/com/ptz.cgi?{query} HTTP/1.1\r\nHost: cam\r\n\r\n");
        let request = Request::parse(raw.as_bytes()).unwrap();
        let (_, bytes) = ptz.vapix(1, &request, now);
        let text = String::from_utf8(bytes).unwrap();
        let status = text[9..12].parse().unwrap();
        (status, text.split_once("\r\n\r\n").unwrap().1.to_owned())
    }

    /// Lê `pan`, `tilt` e `zoom` como o leitor de posição do cliente: `chave=([-\d.]+)`.
    fn parse_position(body: &str) -> (f64, f64, f64) {
        let value = |key: &str| {
            let start = body.find(&format!("{key}=")).unwrap() + key.len() + 1;
            let digits: String = body[start..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '.')
                .collect();
            digits.parse::<f64>().unwrap()
        };
        (value("pan"), value("tilt"), value("zoom"))
    }

    #[test]
    fn given_native_positions_when_converting_to_the_generic_space_and_back_then_they_round_trip() {
        let settings = PtzSettings::default();
        let position = Position {
            pan: 45.0,
            tilt: -30.0,
            zoom: 5000.0,
        };
        let generic = settings.to_generic(position);
        assert!((generic[0] - 0.25).abs() < 1e-9);
        assert!((generic[1] + 1.0 / 3.0).abs() < 1e-9);
        assert!((generic[2] - 4999.0 / 9998.0).abs() < 1e-9);
        assert!((settings.generic_to_native(0, generic[0]) - 45.0).abs() < 1e-9);
        assert!((settings.generic_to_native(1, generic[1]) + 30.0).abs() < 1e-9);
        assert!((settings.generic_to_native(2, generic[2]) - 5000.0).abs() < 1e-9);
        assert_eq!(settings.to_generic(settings.home()), [0.0, 0.0, 0.0]);
        // Zoom: 1 é a ampliação 1 e 9999 a máxima; o inverso fecha.
        assert_eq!(settings.magnification(1.0), 1.0);
        assert_eq!(settings.magnification(9999.0), 10.0);
        assert!((settings.zoom_for(settings.magnification(1234.0)) - 1234.0).abs() < 1e-6);
        // O mesmo zoom do cliente (percentual para nativo): 50% vira 5000.
        assert!((settings.generic_to_native(2, 0.5) - 5000.0).abs() < 1e-9);
    }

    #[test]
    fn given_an_absolute_move_when_time_passes_then_the_position_ramps_at_the_speed_and_stops_on_target() {
        let ptz = ptz();
        // 90 graus/s na velocidade máxima; metade: 45 graus/s.
        ptz.command(
            1,
            T0,
            Command::Absolute {
                target: [Some(90.0), None, Some(9999.0)],
                speed: [0.5; 3],
            },
        );
        let (position, moving) = ptz.status(1, T0 + 1.0);
        assert!((position.pan - 45.0).abs() < 1e-9, "{position:?}");
        assert_eq!(position.tilt, 0.0);
        assert!(moving[0] && !moving[1] && moving[2]);
        let (position, moving) = ptz.status(1, T0 + 10.0);
        assert_eq!((position.pan, position.zoom), (90.0, 9999.0));
        assert_eq!(moving, [false; 3]);
        // Fora dos limites: para no limite.
        ptz.command(
            1,
            T0 + 20.0,
            Command::Absolute {
                target: [Some(500.0), Some(-500.0), Some(0.0)],
                speed: [1.0; 3],
            },
        );
        let position = ptz.position_at(1, T0 + 40.0);
        assert_eq!((position.pan, position.tilt, position.zoom), (180.0, -90.0, 1.0));
    }

    #[test]
    fn given_a_continuous_move_when_integrated_then_it_stops_on_stop_on_timeout_and_at_the_limits() {
        let ptz = ptz();
        ptz.command(
            2,
            T0,
            Command::Continuous {
                velocity: [Some(0.5), None, None],
                timeout: Some(10.0),
            },
        );
        assert!((ptz.position_at(2, T0 + 2.0).pan - 90.0).abs() < 1e-9);
        ptz.command(
            2,
            T0 + 1.0,
            Command::Stop {
                axes: [true, true, false],
            },
        );
        let (position, moving) = ptz.status(2, T0 + 5.0);
        assert!((position.pan - 45.0).abs() < 1e-9);
        assert_eq!(moving, [false; 3]);
        // Timeout: anda 0,5 s e para.
        ptz.command(
            2,
            T0 + 10.0,
            Command::Continuous {
                velocity: [None, Some(-1.0), None],
                timeout: Some(0.5),
            },
        );
        assert!((ptz.position_at(2, T0 + 30.0).tilt + 45.0).abs() < 1e-9);
        // Limite: zoom para em 9999 e deixa de contar como movimento.
        ptz.command(
            2,
            T0 + 40.0,
            Command::Continuous {
                velocity: [None, None, Some(1.0)],
                timeout: None,
            },
        );
        let (position, moving) = ptz.status(2, T0 + 45.0);
        assert_eq!(position.zoom, 9999.0);
        assert!(!moving[2]);
    }

    #[test]
    fn given_a_pan_in_progress_when_a_zoom_only_command_arrives_then_the_pan_keeps_going() {
        let ptz = ptz();
        ptz.command(
            3,
            T0,
            Command::Continuous {
                velocity: [Some(1.0), Some(0.0), None],
                timeout: Some(10.0),
            },
        );
        ptz.command(
            3,
            T0 + 1.0,
            Command::Continuous {
                velocity: [None, None, Some(1.0)],
                timeout: Some(10.0),
            },
        );
        let position = ptz.position_at(3, T0 + 1.5);
        assert!((position.pan - 135.0).abs() < 1e-9, "{position:?}");
        assert!(position.zoom > 1.0);
        // O passado não muda: a linha do tempo responde pelo instante pedido.
        assert!((ptz.position_at(3, T0 + 0.5).pan - 45.0).abs() < 1e-9);
        assert_eq!(ptz.position_at(3, T0 - 5.0), ptz.settings().home());
    }

    #[test]
    fn given_presets_when_set_goto_and_remove_then_names_and_ids_resolve_and_the_camera_moves() {
        let ptz = ptz();
        ptz.command(
            4,
            T0,
            Command::Absolute {
                target: [Some(10.0), Some(-5.0), Some(2000.0)],
                speed: [1.0; 3],
            },
        );
        let gate = ptz.set_preset(4, T0 + 5.0, None, Some("Gate"));
        assert_eq!(gate, 1);
        let home = ptz.set_preset(4, T0 + 5.0, Some(7), None);
        assert_eq!(home, 7);
        assert_eq!(ptz.find_preset(4, "Preset7"), Some(7));
        // Mesmo nome sobrescreve, não duplica.
        assert_eq!(ptz.set_preset(4, T0 + 5.0, None, Some("Gate")), 1);
        assert_eq!(ptz.presets(4).len(), 2);
        ptz.command(
            4,
            T0 + 6.0,
            Command::Absolute {
                target: [Some(0.0), Some(0.0), Some(1.0)],
                speed: [1.0; 3],
            },
        );
        assert!(ptz.goto_preset(4, T0 + 10.0, gate, [1.0; 3]));
        let position = ptz.position_at(4, T0 + 20.0);
        assert_eq!((position.pan, position.tilt, position.zoom), (10.0, -5.0, 2000.0));
        assert!(ptz.remove_preset(4, gate));
        assert!(!ptz.goto_preset(4, T0 + 30.0, gate, [1.0; 3]));
        assert!(!ptz.remove_preset(4, gate));
    }

    #[test]
    fn given_the_vendor_cgi_when_moving_and_querying_then_the_answers_parse_like_the_client_reads_them() {
        let ptz = ptz();
        let (status, body) = get(&ptz, "query=position&camera=1", T0);
        assert_eq!(status, 200);
        assert_eq!(parse_position(&body), (0.0, 0.0, 1.0));
        assert!(body.starts_with("pan=0.0000\ntilt=0.0000\nzoom=1\n"), "{body}");
        // O absoluto do cliente: `pan` e `tilt` com três casas, `zoom` inteiro, `speed`, `camera`.
        let (status, body) = get(&ptz, "pan=-12.500&tilt=3.250&zoom=4000&speed=100&camera=1", T0);
        assert_eq!((status, body.as_str()), (204, ""));
        let (_, body) = get(&ptz, "query=position", T0 + 10.0);
        assert_eq!(parse_position(&body), (-12.5, 3.25, 4000.0));
        // Zoom sozinho não mexe em pan e tilt.
        get(&ptz, "zoom=1&camera=1", T0 + 10.0);
        let (_, body) = get(&ptz, "query=position", T0 + 20.0);
        assert_eq!(parse_position(&body), (-12.5, 3.25, 1.0));
        // Relativo e contínuo de zoom (o `continuouszoommove=0` do stop).
        get(&ptz, "rpan=2.5&rtilt=-1.25", T0 + 20.0);
        get(&ptz, "continuouszoommove=50&camera=1", T0 + 30.0);
        get(&ptz, "continuouszoommove=0&camera=1", T0 + 31.0);
        let (_, body) = get(&ptz, "query=position", T0 + 40.0);
        let (pan, tilt, zoom) = parse_position(&body);
        assert_eq!((pan, tilt), (-10.0, 2.0));
        assert!((zoom - 2500.0).abs() <= 1.0, "{zoom}");
        // Contínuo de pan e tilt, com vírgula codificada como o `URLSearchParams` manda.
        get(&ptz, "continuouspantiltmove=10%2C0", T0 + 40.0);
        get(&ptz, "move=stop", T0 + 41.0);
        let (_, body) = get(&ptz, "query=position", T0 + 50.0);
        assert!((parse_position(&body).0 - -1.0).abs() < 1e-3, "{body}");
        // Presets por nome e por número, listagem e remoção.
        assert_eq!(get(&ptz, "setserverpresetname=Entrada%20Norte", T0 + 50.0).0, 204);
        get(&ptz, "move=home", T0 + 51.0);
        assert_eq!(get(&ptz, "gotoserverpresetname=Entrada+Norte", T0 + 60.0).0, 204);
        let (_, body) = get(&ptz, "query=position", T0 + 70.0);
        assert!((parse_position(&body).0 - -1.0).abs() < 1e-3);
        let (_, list) = get(&ptz, "query=presetposall", T0 + 70.0);
        assert_eq!(list, "Preset Positions for camera 1\npresetposno1=Entrada Norte\n");
        assert_eq!(get(&ptz, "removeserverpresetno=1", T0 + 70.0).0, 204);
        assert_eq!(get(&ptz, "gotoserverpresetno=1", T0 + 70.0).0, 400);
        assert_eq!(get(&ptz, "camera=1", T0 + 70.0).0, 400);
        assert_eq!(get(&ptz, "query=nothing", T0 + 70.0).0, 400);
        let (_, limits) = get(&ptz, "query=limits", T0);
        assert!(limits.contains("MinPan=-180\nMaxPan=180\n") && limits.contains("MaxZoom=9999\n"));
    }

    #[test]
    fn given_a_state_dir_when_presets_change_then_they_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("ptz-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = PtzSettings {
            state_dir: Some(dir.clone()),
            ..PtzSettings::default()
        };
        let first = Ptz::new(settings.clone());
        first.command(
            5,
            T0,
            Command::Absolute {
                target: [Some(30.0), Some(10.0), Some(3000.0)],
                speed: [1.0; 3],
            },
        );
        first.set_preset(5, T0 + 10.0, None, Some("Ponte"));
        first.set_speed(5, 40);
        assert!(dir.join("ptz-5.json").exists());
        assert!(!dir.join(".ptz-5.json.tmp").exists());
        let second = Ptz::new(settings);
        let presets = second.presets(5);
        assert_eq!(presets.len(), 1);
        assert_eq!(presets[0].1.name, "Ponte");
        assert_eq!(
            presets[0].1.position,
            Position {
                pan: 30.0,
                tilt: 10.0,
                zoom: 3000.0
            }
        );
        assert_eq!(second.speed(5), 40);
        // A posição não persiste: reinicia na origem.
        assert_eq!(second.position_at(5, T0 + 20.0), second.settings().home());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn given_positions_when_framing_then_home_is_the_video_scene_and_zoom_and_pan_move_the_window() {
        let ptz = ptz();
        let settings = SceneSettings::default();
        let base = Scene::new(&settings, 1);
        let (width, height) = (base.width, base.height);
        let home = ptz.view(&base, ptz.settings().home(), width, height);
        assert_eq!(
            (home.width, home.height, home.center_x, home.horizon),
            (width, height, base.center_x, base.horizon)
        );
        assert_eq!(home.focal, base.focal);
        // Zoom 2x no centro: foco dobra e o centro do quadro continua no centro.
        let zoom = ptz.settings().zoom_for(2.0);
        let zoomed = ptz.view(
            &base,
            Position {
                pan: 0.0,
                tilt: 0.0,
                zoom,
            },
            width,
            height,
        );
        assert!((zoomed.focal - 2.0 * base.focal).abs() < 1e-6);
        assert!((zoomed.center_x - base.center_x).abs() < 1e-6);
        assert!((zoomed.horizon - (height / 2.0 + 2.0 * (base.horizon - height / 2.0))).abs() < 1e-6);
        // Pan à direita: a cena anda para a esquerda; tilt para cima: o horizonte desce.
        let panned = ptz.view(
            &base,
            Position {
                pan: 10.0,
                tilt: 5.0,
                zoom: 1.0,
            },
            width,
            height,
        );
        assert!(panned.center_x < base.center_x && panned.horizon > base.horizon);
        // Foto em resolução dobrada: a mesma vista, com o dobro de pixels.
        let big = ptz.view(&base, ptz.settings().home(), width * 2.0, height * 2.0);
        assert!((big.center_x - 2.0 * base.center_x).abs() < 1e-6 && (big.focal - 2.0 * base.focal).abs() < 1e-6);
        // Enquadramento de origem: o analítico publica; fora dele, não.
        assert!(ptz.analysis_view_at(9, T0));
        ptz.command(
            9,
            T0,
            Command::Absolute {
                target: [Some(5.0), None, None],
                speed: [1.0; 3],
            },
        );
        assert!(ptz.analysis_view_at(9, T0 - 1.0));
        assert!(!ptz.analysis_view_at(9, T0 + 1.0));
        ptz.command(
            9,
            T0 + 2.0,
            Command::Absolute {
                target: [Some(0.0), None, None],
                speed: [1.0; 3],
            },
        );
        assert!(ptz.analysis_view_at(9, T0 + 3.0));
        assert!(!ptz.analysis_view_at(9, T0 + 1.5));
    }
}
