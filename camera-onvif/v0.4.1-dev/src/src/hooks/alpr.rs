//! Leitor de placas embarcado do app analítico: recortes por passagem (`/captures`), leitura de placa e imagem JPEG.
//!
//! O app real guarda, por câmera, um recorte por veículo que passa pelas regiões cadastradas e o serve por
//! `GET /captures?after&limit&session`, `GET /captures/{id}` e `GET /captures/{id}/image`. Aqui tudo sai da cena
//! determinística (`scene.rs`), sem depender de alguém assistindo o RTSP:
//!
//! - **Passagem.** O veículo abre a passagem no primeiro quadro em que a base da caixa cai numa região (a mesma regra
//!   do produtor em `analytic.rs`) e a fecha quando fica `EXIT_GRACE` fora de todas elas (`exit` = o quadro em que
//!   saiu) ou quando some do quadro ainda dentro de uma (`exit` nulo, como o fim de track do app). `region.id` é a
//!   última região, `entry` o primeiro instante em qualquer uma. O `timestamp` é o melhor quadro: o de maior pixel
//!   por metro com a frente (ou a traseira) do veículo inteira no quadro. Sem região cadastrada, não sai recorte.
//! - **Cálculo preguiçoso.** A cena é amostrada na grade de quadros de vídeo só quando alguém consulta a câmera (ou
//!   muda as regiões), desde o último quadro processado. Um intervalo maior que `CAMERA_ALPR_CATCHUP_S` é pulado: o
//!   que passou antes disso não vira recorte. O resultado não depende de quando se consulta.
//! - **PTZ.** Os recortes são do enquadramento de origem: enquanto o PTZ (`ptz.rs`) está fora dele, nenhuma passagem
//!   abre, e as abertas fecham pela saída com o melhor quadro visto antes de sair.
//! - **Sessão e `seq`.** A sessão é a do processo, como no app (`<início UTC>-<6 hex>`): muda a cada reinício, e o
//!   `seq` recomeça em 1. Nada disto persiste em `CAMERA_ANALYTIC_STATE_DIR`: o app real também troca de sessão ao
//!   reiniciar, e o coletor trata a troca (cursor volta a 0). `seq` é a ordem de fechamento da passagem.
//! - **Buffer.** `CAMERA_ALPR_BUFFER` recortes por câmera; o mais antigo sai quando enche. `oldest` e `latest` são o
//!   menor e o maior `seq` servidos, `evicted` o maior `seq` descartado (0 se nenhum). Cada recorte guarda só os
//!   metadados; a imagem é desenhada de novo a cada pedido.
//! - **Confirmação.** `after` com a `session` corrente confirma até ali; sessão diferente só pagina. Com
//!   `CAMERA_ALPR_ACK_TOKEN`, a confirmação exige o mesmo `x-capture-ack-token` (sem ele, a lista sai igual e nada é
//!   confirmado). O simulador não tem cartão SD: a confirmação só aparece em `/status`, e o buffer descarta por
//!   tamanho, confirmado ou não.
//! - **Placa.** Fictícia por construção: prefixo `ZZ` (`scene::PLATE_PREFIX`), no Mercosul (`ZZA1B23`) e às vezes no
//!   formato antigo (`ZZA1234`), estável por veículo. Ela é desenhada no vídeo e no recorte, na traseira de quem se
//!   afasta e na frente de quem vem; moto só tem placa atrás, então moto vindo sai `NOT_DETECTED`. Caractere menor
//!   que `CAMERA_ALPR_MIN_CHAR_PX` no recorte sai `TOO_FAR`; placa fora do quadro, `OTHER`. Das demais, uma fração
//!   sai `NOT_DETECTED` e outra com confiança baixa e `accepted: false`.
//! - **Imagem.** O recorte é a caixa do veículo no melhor quadro com folga, desenhado pela mesma função do vídeo numa
//!   cena `CAMERA_ALPR_IMAGE_SCALE` vezes maior (o sensor de alta resolução do app); só a janela do recorte é
//!   desenhada. `object.bbox`, `plate.bbox`, `px_per_m` e `char_px` estão em pixel desse recorte.
//!
//! Ajustes por variável de ambiente (todas opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_ALPR` | `0` desliga o leitor: `/capabilities` anuncia `alpr: null` e os recortes saem sem bloco `plate` |
//! | `CAMERA_ALPR_MISS_RATE` | Fração das passagens legíveis que sai `NOT_DETECTED` (padrão 0.05) |
//! | `CAMERA_ALPR_LOW_CONFIDENCE_RATE` | Fração das leituras com confiança baixa e `accepted: false` (padrão 0.15) |
//! | `CAMERA_ALPR_BUFFER` | Recortes guardados por câmera (padrão 2000, de 10 a 100000) |
//! | `CAMERA_ALPR_IMAGE_SCALE` | Escala do sensor do recorte sobre o vídeo (padrão 8, de 1 a 12) |
//! | `CAMERA_ALPR_JPEG_QUALITY` | Qualidade do JPEG (padrão 85, de 30 a 100) |
//! | `CAMERA_ALPR_MIN_CHAR_PX` | Altura mínima do caractere no recorte para ler a placa (padrão 6) |
//! | `CAMERA_ALPR_ACK_TOKEN` | Token exigido em `x-capture-ack-token` para confirmar (padrão: nenhum, aceita sem) |
//! | `CAMERA_ALPR_CATCHUP_S` | Quanto da cena o cálculo preguiçoso recupera de uma vez (padrão 3600 s) |

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::hooks::analytic::{Request, contains, polygon, region_enabled, respond, strings};
use crate::hooks::ptz::Ptz;
use crate::hooks::scene::{Class, MIN_PLATE_VISIBLE, PlateView, Scene, SceneSettings, Vehicle, hash, unit};
use crate::hooks::video::{Frame, render_still};

/// Segundos fora de todas as regiões que fecham a passagem (a base da caixa oscila na borda do polígono).
const EXIT_GRACE: f64 = 1.0;
/// Folga do recorte em volta da caixa do veículo, em fração do maior lado.
const CROP_MARGIN: f64 = 0.08;
/// Maior lado do recorte, em pixels.
const MAX_CROP: f64 = 2048.0;
/// Versão anunciada em `/status`.
pub const VERSION: &str = "1.1.0-sim";
/// Teto do `limit` da lista, como no app.
const MAX_LIMIT: u64 = 500;
const DEFAULT_LIMIT: u64 = 50;

/// Configuração do leitor lida do ambiente uma vez.
#[derive(Debug, Clone)]
pub struct AlprSettings {
    pub enabled: bool,
    pub miss_rate: f64,
    pub low_confidence_rate: f64,
    pub buffer: usize,
    pub scale: f64,
    pub quality: u8,
    pub min_char_px: f64,
    pub ack_token: Option<String>,
    pub catchup_s: f64,
}

impl Default for AlprSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            miss_rate: 0.05,
            low_confidence_rate: 0.15,
            buffer: 2000,
            scale: 8.0,
            quality: 85,
            min_char_px: 6.0,
            ack_token: None,
            catchup_s: 3600.0,
        }
    }
}

impl AlprSettings {
    pub fn get() -> &'static AlprSettings {
        static SETTINGS: OnceLock<AlprSettings> = OnceLock::new();
        SETTINGS.get_or_init(AlprSettings::from_env)
    }

    fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        let number = |name: &str| var(name).and_then(|value| value.trim().parse::<f64>().ok());
        let defaults = Self::default();
        Self {
            enabled: var("CAMERA_ALPR").is_none_or(|value| value.trim() != "0"),
            miss_rate: number("CAMERA_ALPR_MISS_RATE").map_or(defaults.miss_rate, |rate| rate.clamp(0.0, 1.0)),
            low_confidence_rate: number("CAMERA_ALPR_LOW_CONFIDENCE_RATE")
                .map_or(defaults.low_confidence_rate, |rate| rate.clamp(0.0, 1.0)),
            buffer: number("CAMERA_ALPR_BUFFER").map_or(defaults.buffer, |size| size.clamp(10.0, 100_000.0) as usize),
            scale: number("CAMERA_ALPR_IMAGE_SCALE").map_or(defaults.scale, |scale| scale.clamp(1.0, 12.0)),
            quality: number("CAMERA_ALPR_JPEG_QUALITY")
                .map_or(defaults.quality, |quality| quality.clamp(30.0, 100.0) as u8),
            min_char_px: number("CAMERA_ALPR_MIN_CHAR_PX").map_or(defaults.min_char_px, |px| px.clamp(1.0, 100.0)),
            ack_token: var("CAMERA_ALPR_ACK_TOKEN"),
            catchup_s: number("CAMERA_ALPR_CATCHUP_S")
                .map_or(defaults.catchup_s, |seconds| seconds.clamp(10.0, 86_400.0)),
        }
    }
}

/// `GET /capabilities`: o que o app sabe fazer. Não muda enquanto o processo roda.
pub fn capabilities(settings: &AlprSettings) -> Value {
    json!({
        "chip": "artpec9",
        "virtual_loop": false,
        "capture": true,
        "atspm": {"metrics": ["volume", "speed", "stops", "stopped_time"]},
        "recording": false,
        "aid": {"incidents": ["wrong_way", "stopped_flow"], "evidence": []},
        "alpr": if settings.enabled { json!({"reader": true, "image_tuning": true}) } else { Value::Null },
        "ptz": true,
    })
}

/// Resultado do leitor para uma passagem.
#[derive(Debug, Clone, PartialEq)]
pub enum PlateOutcome {
    Read {
        bbox: [i64; 4],
        detector_confidence: f64,
        char_px: f64,
        text: String,
        text_confidence: f64,
        char_confidence: Vec<f64>,
        accepted: bool,
    },
    Miss(&'static str),
}

/// Um recorte no buffer: só metadados; a imagem é desenhada de novo a partir de `at` e `crop`.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    pub seq: u64,
    pub vehicle: u64,
    /// Instante do melhor quadro (segundos desde a época, na grade de quadros).
    pub at: f64,
    pub entry: f64,
    pub exit: Option<f64>,
    pub region: String,
    pub class: Class,
    pub confidence: f64,
    pub mean_speed: f64,
    pub direction: i64,
    pub stopped_time: f64,
    pub stops: u64,
    /// Janela do recorte na cena escalada: x, y, largura e altura em pixels.
    pub crop: [f64; 4],
    pub bbox: [i64; 4],
    pub px_per_m: f64,
    /// `None` com o leitor desligado (o recorte sai sem bloco `plate`).
    pub plate: Option<PlateOutcome>,
}

/// Passagem aberta de um veículo pelas regiões.
#[derive(Debug, Clone)]
struct Passage {
    entry: f64,
    region: String,
    /// Primeiro quadro fora de todas as regiões desde a última vez dentro.
    out_since: Option<f64>,
    /// Melhor quadro: frente inteira no quadro, pixel por metro e instante.
    best: (bool, f64, f64),
    speed_sum: f64,
    samples: u64,
    stopped_time: f64,
    stops: u64,
    was_stopped: bool,
}

impl Passage {
    fn new(t: f64, region: &str) -> Self {
        Self {
            entry: t,
            region: region.to_owned(),
            out_since: None,
            best: (false, f64::MIN, t),
            speed_sum: 0.0,
            samples: 0,
            stopped_time: 0.0,
            stops: 0,
            was_stopped: false,
        }
    }

    fn update(&mut self, scene: &Scene, vehicle: &Vehicle, region: &str, t: f64) {
        self.out_since = None;
        region.clone_into(&mut self.region);
        self.speed_sum += vehicle.speed_kmh;
        self.samples += 1;
        let stopped = vehicle.speed_kmh < 0.5;
        if stopped && !self.was_stopped {
            self.stops += 1;
        }
        self.was_stopped = stopped;
        self.stopped_time = self.stopped_time.max(vehicle.stopped_s);
        let candidate = (in_view(scene, vehicle), scene.focal / vehicle.near.max(0.1), t);
        let better = (candidate.0 && !self.best.0) || (candidate.0 == self.best.0 && candidate.1 > self.best.1);
        if better {
            self.best = candidate;
        }
    }
}

/// A ponta do veículo perto da câmera inteira no quadro, sem objeto da cena tapando a placa: a face com a placa
/// aparece de cima a baixo.
fn in_view(scene: &Scene, vehicle: &Vehicle) -> bool {
    vehicle.near >= scene.clip_distance()
        && scene.project(vehicle.u, vehicle.near, 0.0).1 <= scene.height
        && scene.plate_visibility(vehicle) >= MIN_PLATE_VISIBLE
}

/// Região cadastrada pronta para o teste de contato.
struct Zone {
    id: String,
    polygon: Vec<(f64, f64)>,
    classes: Vec<String>,
}

fn zones(regions: &[Value]) -> Vec<Zone> {
    regions
        .iter()
        .filter(|region| region_enabled(region))
        .filter_map(|region| {
            Some(Zone {
                id: region.get("region_id")?.as_str()?.to_owned(),
                polygon: polygon(region)?,
                classes: strings(region.get("classes")),
            })
        })
        .collect()
}

/// Os recortes de uma câmera: sessão, buffer limitado e as passagens em aberto.
pub struct Captures {
    instance: usize,
    pub session: String,
    next_seq: u64,
    buffer: VecDeque<Capture>,
    evicted: u64,
    confirmed: u64,
    open: BTreeMap<u64, Passage>,
    /// Último quadro da grade já processado.
    frame: i64,
}

impl Captures {
    /// Sessão nova a partir de `now` (segundos desde a época): a do processo, como no app.
    pub fn new(instance: usize, now: f64) -> Self {
        let start = UNIX_EPOCH + Duration::from_secs_f64(now.max(0.0));
        let stamp: String = camazotz_sim::format_utc(start)
            .chars()
            .take(19)
            .filter(|c| *c != '-' && *c != ':')
            .collect();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let suffix = hash(&[instance as u64, now.to_bits(), nanos]) & 0xff_ffff;
        let fps = f64::from(SceneSettings::get().fps);
        Self {
            instance,
            session: format!("{stamp}Z-{suffix:06x}"),
            next_seq: 1,
            buffer: VecDeque::new(),
            evicted: 0,
            confirmed: 0,
            open: BTreeMap::new(),
            frame: (now * fps + 1e-6).floor() as i64,
        }
    }

    pub fn oldest(&self) -> u64 {
        self.buffer.front().map_or(0, |capture| capture.seq)
    }

    pub fn latest(&self) -> u64 {
        self.next_seq - 1
    }

    /// Bloco `capture` de `/status`.
    pub fn status(&self, settings: &AlprSettings) -> Value {
        json!({
            "session": self.session,
            "oldest": self.oldest(),
            "latest": self.latest(),
            "evicted": self.evicted,
            "confirmed": self.confirmed,
            "buffered": self.buffer.len(),
            "capacity": settings.buffer,
            "open_passages": self.open.len(),
        })
    }

    pub fn find(&self, capture_id: &str) -> Option<&Capture> {
        let seq: u64 = capture_id.strip_prefix("cap-")?.parse().ok()?;
        self.buffer.iter().find(|capture| capture.seq == seq)
    }

    /// Processa a cena da grade de quadros até `now`: abre, atualiza e fecha passagens.
    pub fn advance(&mut self, settings: &AlprSettings, regions: &[Value], now: f64) {
        let scene_settings = SceneSettings::get();
        let fps = f64::from(scene_settings.fps);
        let target = (now * fps + 1e-6).floor() as i64;
        if target <= self.frame {
            return;
        }
        let zones = zones(regions);
        let cap = (settings.catchup_s * fps) as i64;
        if target - self.frame > cap {
            // Longe demais para recuperar: o que passou antes da janela não vira recorte.
            self.open.clear();
            self.frame = target - cap;
        }
        if zones.is_empty() && self.open.is_empty() {
            self.frame = target;
            return;
        }
        let scene = Scene::new(scene_settings, self.instance);
        let sensor = sensor_scene(self.instance, settings.scale);
        for index in self.frame + 1..=target {
            self.step(settings, &scene, &sensor, &zones, index as f64 / fps);
        }
        self.frame = target;
    }

    fn step(&mut self, settings: &AlprSettings, scene: &Scene, sensor: &Scene, zones: &[Zone], t: f64) {
        // Com o PTZ fora do enquadramento de origem, o leitor não vê as regiões: nenhuma passagem abre, e as abertas
        // fecham pela saída (o recorte é do último quadro visto na origem, o mesmo que o vídeo mostrou).
        let zones = if Ptz::global().analysis_view_at(self.instance, t) {
            zones
        } else {
            &[]
        };
        let mut seen = HashSet::new();
        let mut closing: Vec<(u64, Option<f64>)> = Vec::new();
        for vehicle in scene.vehicles_at(t) {
            let Some([x, y, w, h]) = scene.percent_box(&vehicle) else {
                continue;
            };
            seen.insert(vehicle.id);
            let zone = zones.iter().find(|zone| {
                (zone.classes.is_empty() || zone.classes.iter().any(|class| class == vehicle.class.label()))
                    && contains(&zone.polygon, x + w / 2.0, y + h)
            });
            match (zone, self.open.get_mut(&vehicle.id)) {
                (Some(zone), Some(passage)) => passage.update(scene, &vehicle, &zone.id, t),
                (Some(zone), None) => {
                    let mut passage = Passage::new(t, &zone.id);
                    passage.update(scene, &vehicle, &zone.id, t);
                    self.open.insert(vehicle.id, passage);
                }
                (None, Some(passage)) => {
                    let since = *passage.out_since.get_or_insert(t);
                    if t - since >= EXIT_GRACE - 1e-9 {
                        closing.push((vehicle.id, Some(since)));
                    }
                }
                (None, None) => {}
            }
        }
        // Sumiu do quadro: fecha com a saída que já tinha ou sem saída (fim de track dentro da região).
        for (id, passage) in &self.open {
            if !seen.contains(id) {
                closing.push((*id, passage.out_since));
            }
        }
        for (id, exit) in closing {
            if let Some(passage) = self.open.remove(&id) {
                self.release(settings, sensor, id, passage, exit);
            }
        }
    }

    fn release(&mut self, settings: &AlprSettings, sensor: &Scene, id: u64, passage: Passage, exit: Option<f64>) {
        let (_, _, at) = passage.best;
        let Some(vehicle) = sensor.vehicles_at(at).into_iter().find(|vehicle| vehicle.id == id) else {
            return;
        };
        let Some([bx, by, bw, bh]) = sensor.pixel_box(&vehicle) else {
            return;
        };
        let margin = CROP_MARGIN * bw.max(bh);
        let x0 = (bx - margin).max(0.0).floor();
        let y0 = (by - margin).max(0.0).floor();
        // Lados pares: o quadro I420 do desenho pede.
        let even = |size: f64| ((size / 2.0).floor() * 2.0).clamp(2.0, MAX_CROP);
        let width = even((bx + bw + margin).min(sensor.width).ceil() - x0);
        let height = even((by + bh + margin).min(sensor.height).ceil() - y0);
        let crop = [x0, y0, width, height];
        let local = |x: f64, y: f64| [(x - x0).round() as i64, (y - y0).round() as i64];
        let [ox0, oy0] = local(bx, by);
        let [ox1, oy1] = local(bx + bw, by + bh);
        let key = |n: u64| unit(hash(&[self.instance as u64, 60, id, n]));
        let plate = settings
            .enabled
            .then(|| plate_outcome(settings, sensor, &vehicle, passage.best.0, crop, &key));
        let seq = self.next_seq;
        self.next_seq += 1;
        self.buffer.push_back(Capture {
            seq,
            vehicle: id,
            at,
            entry: passage.entry,
            exit,
            region: passage.region,
            class: vehicle.class,
            confidence: round(0.86 + 0.11 * key(1), 3),
            mean_speed: round(passage.speed_sum / passage.samples.max(1) as f64, 1),
            direction: if vehicle.facing { -1 } else { 1 },
            stopped_time: round(passage.stopped_time, 1),
            stops: passage.stops,
            crop,
            bbox: [ox0.max(0), oy0.max(0), ox1.min(width as i64), oy1.min(height as i64)],
            px_per_m: round(sensor.focal / vehicle.near.max(0.1), 1),
            plate,
        });
        while self.buffer.len() > settings.buffer {
            if let Some(dropped) = self.buffer.pop_front() {
                self.evicted = dropped.seq;
            }
        }
    }

    /// Um item no formato do fio (o mesmo da lista e de `GET /captures/{id}`).
    pub fn item(&self, capture: &Capture, source_id: &str) -> Value {
        let mut item = json!({
            "v": 1,
            "source_id": source_id,
            "session": self.session,
            "capture_id": capture_id(capture.seq),
            "seq": capture.seq,
            "timestamp": iso(capture.at),
            "object": {
                "track_id": capture.vehicle,
                "class_name": capture.class.label(),
                "confidence": capture.confidence,
                "bbox": capture.bbox,
                "px_per_m": capture.px_per_m,
                "mean_speed": capture.mean_speed,
                "direction": capture.direction,
                "stopped_time": capture.stopped_time,
                "stops": capture.stops,
            },
            "region": {
                "id": capture.region,
                "entry": iso(capture.entry),
                "exit": capture.exit.map_or(Value::Null, |exit| json!(iso(exit))),
            },
            "image_width": capture.crop[2] as i64,
            "image_height": capture.crop[3] as i64,
        });
        if let Some(plate) = &capture.plate {
            item["plate"] = match plate {
                PlateOutcome::Miss(reason) => json!({"miss": reason}),
                PlateOutcome::Read {
                    bbox,
                    detector_confidence,
                    char_px,
                    text,
                    text_confidence,
                    char_confidence,
                    accepted,
                } => json!({
                    "bbox": bbox,
                    "detector_confidence": detector_confidence,
                    "char_px": char_px,
                    "text": text,
                    "text_confidence": text_confidence,
                    "char_confidence": char_confidence,
                    "accepted": accepted,
                }),
            };
        }
        item
    }

    /// `GET /captures`: depois de `after`, no máximo `limit`, em ordem de `seq`. Erro de parâmetro sai 422.
    pub fn list(&mut self, settings: &AlprSettings, request: &Request<'_>, source_id: &str) -> (&'static str, Vec<u8>) {
        let after = match request.query("after").map(decode) {
            None => 0,
            Some(text) => match text.parse::<i64>() {
                Ok(value) if value >= 0 => value as u64,
                Ok(_) => return ("AlprBadRequest", invalid("after", &text, "greater_than_equal", 0)),
                Err(_) => return ("AlprBadRequest", invalid("after", &text, "int_parsing", 0)),
            },
        };
        let limit = match request.query("limit").map(decode) {
            None => DEFAULT_LIMIT,
            Some(text) => match text.parse::<i64>() {
                Ok(value) if (1..=MAX_LIMIT as i64).contains(&value) => value as u64,
                Ok(value) if value < 1 => return ("AlprBadRequest", invalid("limit", &text, "greater_than_equal", 1)),
                Ok(_) => return ("AlprBadRequest", invalid("limit", &text, "less_than_equal", MAX_LIMIT)),
                Err(_) => return ("AlprBadRequest", invalid("limit", &text, "int_parsing", 1)),
            },
        };
        let session = request.query("session").map(decode);
        let token_ok = settings
            .ack_token
            .as_deref()
            .is_none_or(|token| request.header("x-capture-ack-token") == Some(token));
        if session.as_deref() == Some(self.session.as_str()) && token_ok {
            self.confirmed = self.confirmed.max(after.min(self.latest()));
        }
        let captures: Vec<Value> = self
            .buffer
            .iter()
            .filter(|capture| capture.seq > after)
            .take(limit as usize)
            .map(|capture| self.item(capture, source_id))
            .collect();
        let body = json!({
            "session": self.session,
            "source_id": source_id,
            "oldest": self.oldest(),
            "latest": self.latest(),
            "evicted": self.evicted,
            "captures": captures,
        });
        ("AlprCaptures", ok_json(&body))
    }

    /// Corpo do 404 de um recorte que não está no buffer, como o app.
    pub fn not_found(&self, capture_id: &str) -> Vec<u8> {
        let detail = json!({"detail": format!("{capture_id} not in the buffer (session {})", self.session)});
        respond(404, "Not Found", "application/json", &detail.to_string())
    }
}

/// A cena vista pelo sensor do recorte: a mesma geometria em `scale` vezes a resolução do vídeo.
fn sensor_scene(instance: usize, scale: f64) -> Scene {
    let mut settings = SceneSettings::get().clone();
    settings.width = (settings.width as f64 * scale).round() as usize;
    settings.height = (settings.height as f64 * scale).round() as usize;
    Scene::new(&settings, instance)
}

/// Decide o que o leitor devolve para o veículo no melhor quadro (já na cena do sensor).
fn plate_outcome(
    settings: &AlprSettings,
    sensor: &Scene,
    vehicle: &Vehicle,
    in_view: bool,
    crop: [f64; 4],
    key: &dyn Fn(u64) -> f64,
) -> PlateOutcome {
    let Some(PlateView { rect, char_height, .. }) = sensor.plate(vehicle) else {
        // Moto vindo na direção da câmera: placa só atrás.
        return PlateOutcome::Miss("NOT_DETECTED");
    };
    let [x0, y0, w, h] = crop;
    let inside = rect[0] >= x0 && rect[1] >= y0 && rect[2] <= x0 + w && rect[3] <= y0 + h;
    if !in_view || !inside {
        return PlateOutcome::Miss("OTHER");
    }
    // Poste, galho ou PMV na frente da placa no melhor quadro: o detector não acha a placa.
    if sensor.plate_visibility(vehicle) < MIN_PLATE_VISIBLE {
        return PlateOutcome::Miss("NOT_DETECTED");
    }
    if char_height < settings.min_char_px {
        return PlateOutcome::Miss("TOO_FAR");
    }
    if key(2) < settings.miss_rate {
        return PlateOutcome::Miss("NOT_DETECTED");
    }
    let text = sensor.plate_text(vehicle.id);
    let low = key(3) < settings.low_confidence_rate;
    let mut chars: Vec<f64> = (0..text.len() as u64)
        .map(|n| {
            let draw = key(10 + n);
            round(if low { 0.15 + 0.8 * draw } else { 0.78 + 0.22 * draw }, 3)
        })
        .collect();
    if low {
        // Confiança baixa de verdade: ao menos um caractere abaixo do corte de 0,40 do app.
        let weakest = (key(4) * chars.len() as f64) as usize % chars.len();
        chars[weakest] = round(0.1 + 0.28 * key(5), 3);
    }
    let worst = chars.iter().copied().fold(1.0, f64::min);
    let mean = chars.iter().sum::<f64>() / chars.len() as f64;
    PlateOutcome::Read {
        bbox: [
            (rect[0] - x0).round() as i64,
            (rect[1] - y0).round() as i64,
            (rect[2] - x0).round() as i64,
            (rect[3] - y0).round() as i64,
        ],
        detector_confidence: round(0.8 + 0.15 * key(6), 3),
        char_px: round(char_height, 1),
        text,
        text_confidence: round(if low { mean * 0.75 } else { mean }, 3),
        char_confidence: chars,
        // A marcação do app: pior caractere acima de 0,40 (o formato sempre vale aqui).
        accepted: worst > 0.40,
    }
}

/// Desenha o recorte e o codifica em JPEG.
pub fn image(settings: &AlprSettings, instance: usize, capture: &Capture) -> Result<Vec<u8>, String> {
    let sensor = sensor_scene(instance, settings.scale);
    let [x, y, width, height] = capture.crop;
    let window = sensor.window(x, y, width, height);
    let frame = render_still(&window, capture.at);
    jpeg(&frame, settings.quality)
}

/// I420 (BT.601, faixa limitada) para RGB e JPEG.
pub(crate) fn jpeg(frame: &Frame, quality: u8) -> Result<Vec<u8>, String> {
    let (width, height) = (frame.width, frame.height);
    let luma = width * height;
    let chroma_width = width / 2;
    let mut rgb = Vec::with_capacity(luma * 3);
    for row in 0..height {
        for column in 0..width {
            let chroma = (row / 2) * chroma_width + column / 2;
            let y = (f64::from(frame.yuv[row * width + column]) - 16.0) * 1.164;
            let u = f64::from(frame.yuv[luma + chroma]) - 128.0;
            let v = f64::from(frame.yuv[luma + luma / 4 + chroma]) - 128.0;
            for value in [y + 1.596 * v, y - 0.392 * u - 0.813 * v, y + 2.017 * u] {
                rgb.push(value.round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    let mut out = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut out, quality);
    let (w, h) = (
        u16::try_from(width).map_err(|_| "image too wide")?,
        u16::try_from(height).map_err(|_| "image too tall")?,
    );
    encoder
        .encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb)
        .map_err(|failure| failure.to_string())?;
    Ok(out)
}

/// Resposta da imagem com os cabeçalhos da sessão e do `seq`.
pub fn image_reply(session: &str, seq: u64, jpeg: &[u8]) -> Vec<u8> {
    let mut bytes = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nx-capture-session: {session}\r\nx-capture-seq: {seq}\r\nConnection: keep-alive\r\n\r\n",
        jpeg.len()
    )
    .into_bytes();
    bytes.extend_from_slice(jpeg);
    bytes
}

pub fn capture_id(seq: u64) -> String {
    format!("cap-{seq:06}")
}

fn iso(seconds: f64) -> String {
    camazotz_sim::format_utc(UNIX_EPOCH + Duration::from_millis((seconds.max(0.0) * 1000.0).round() as u64))
}

fn round(value: f64, digits: i32) -> f64 {
    let factor = 10f64.powi(digits);
    (value * factor).round() / factor
}

pub(crate) fn ok_json(value: &Value) -> Vec<u8> {
    respond(200, "OK", "application/json", &value.to_string())
}

/// 422 no formato de validação do app.
fn invalid(name: &str, input: &str, kind: &str, bound: u64) -> Vec<u8> {
    let (message, context) = match kind {
        "greater_than_equal" => (
            format!("Input should be greater than or equal to {bound}"),
            json!({"ge": bound}),
        ),
        "less_than_equal" => (
            format!("Input should be less than or equal to {bound}"),
            json!({"le": bound}),
        ),
        _ => ("Input should be a valid integer".to_owned(), Value::Null),
    };
    let mut detail = json!({"type": kind, "loc": ["query", name], "msg": message, "input": input});
    if !context.is_null() {
        detail["ctx"] = context;
    }
    respond(
        422,
        "Unprocessable Entity",
        "application/json",
        &json!({"detail": [detail]}).to_string(),
    )
}

/// Decodifica `%XX` e `+` de um valor de query.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Início fixo das provas (fim de 2026, longe da época dos ids).
    const START: f64 = 1_797_000_000.0;

    fn settings() -> AlprSettings {
        AlprSettings::default()
    }

    /// Faixa horizontal do quadro, de `top` a `bottom` em percentual.
    fn band(id: &str, top: f64, bottom: f64) -> Value {
        json!({"region_id": id, "percent_points": [[0, top], [100, top], [100, bottom], [0, bottom]]})
    }

    fn run(settings: &AlprSettings, regions: &[Value], seconds: f64) -> Captures {
        let mut captures = Captures::new(3, START);
        captures.advance(settings, regions, START + seconds);
        captures
    }

    fn get(path: &str) -> String {
        format!("GET {path} HTTP/1.1\r\nHost: cam\r\n\r\n")
    }

    fn list(captures: &mut Captures, settings: &AlprSettings, query: &str) -> (u16, Value) {
        let raw = get(&format!("/local/app/api/captures?{query}"));
        let request = Request::parse(raw.as_bytes()).unwrap();
        let (_, bytes) = captures.list(settings, &request, "src-1");
        let text = String::from_utf8(bytes).unwrap();
        let status: u16 = text[9..12].parse().unwrap();
        let body = text.split_once("\r\n\r\n").unwrap().1;
        (status, serde_json::from_str(body).unwrap())
    }

    /// Base da caixa do veículo dentro da faixa no instante `t` (a mesma regra do produtor).
    fn in_band(scene: &Scene, id: u64, t: f64, top: f64, bottom: f64) -> Option<bool> {
        let vehicle = scene.vehicles_at(t).into_iter().find(|vehicle| vehicle.id == id)?;
        let [x, y, w, h] = scene.percent_box(&vehicle)?;
        let polygon = [(0.0, top), (100.0, top), (100.0, bottom), (0.0, bottom)];
        Some(contains(&polygon, x + w / 2.0, y + h))
    }

    fn seconds(text: &str) -> f64 {
        // "AAAA-MM-DDTHH:MM:SS.mmmZ" volta para segundos pela mesma conta do `iso`, sem biblioteca de datas.
        let target = text.to_owned();
        let mut low = START - 10.0;
        let mut high = START + 4000.0;
        for _ in 0..80 {
            let middle = (low + high) / 2.0;
            if iso(middle) < target {
                low = middle;
            } else {
                high = middle;
            }
        }
        (high * 1000.0).round() / 1000.0
    }

    #[test]
    fn the_plate_is_fictitious_stable_per_vehicle_and_well_formed() {
        let scene = Scene::new(SceneSettings::get(), 3);
        let again = Scene::new(SceneSettings::get(), 3);
        let other = Scene::new(SceneSettings::get(), 4);
        let mut texts = HashSet::new();
        let (mut mercosul, mut old) = (0, 0);
        for id in 0..400u64 {
            let text = scene.plate_text(id);
            assert_eq!(text, again.plate_text(id));
            assert_eq!(text.len(), 7, "{text}");
            assert!(text.starts_with(crate::hooks::scene::PLATE_PREFIX), "{text}");
            let bytes = text.as_bytes();
            assert!(bytes[2].is_ascii_uppercase() && bytes[3].is_ascii_digit(), "{text}");
            assert!(bytes[5].is_ascii_digit() && bytes[6].is_ascii_digit(), "{text}");
            if bytes[4].is_ascii_uppercase() {
                mercosul += 1;
            } else {
                assert!(bytes[4].is_ascii_digit(), "{text}");
                old += 1;
            }
            texts.insert(text);
        }
        assert!(texts.len() > 390, "too many repeated plates");
        assert!(mercosul > old && old > 0, "mercosul {mercosul} old {old}");
        assert!((0..50u64).any(|id| scene.plate_text(id) != other.plate_text(id)));
    }

    #[test]
    fn no_capture_is_taken_while_the_ptz_is_away_from_the_analysis_framing() {
        use crate::hooks::ptz::Command;
        let settings = settings();
        let ptz = Ptz::global();
        let away = |target: f64| Command::Absolute {
            target: [Some(target), None, None],
            speed: [1.0; 3],
        };
        // Instância só deste teste: sai da origem em 60 s e volta em 120 s (90 graus/s, chega em décimos).
        ptz.command(42, START + 60.0, away(20.0));
        ptz.command(42, START + 120.0, away(0.0));
        let mut captures = Captures::new(42, START);
        captures.advance(&settings, &[band("low", 55.0, 95.0)], START + 240.0);
        let during: Vec<f64> = captures
            .buffer
            .iter()
            .map(|capture| capture.at)
            .filter(|at| *at > START + 60.0 && *at < START + 120.5)
            .collect();
        assert!(during.is_empty(), "captures while away: {during:?}");
        assert!(captures.buffer.iter().any(|capture| capture.at < START + 60.0));
        assert!(captures.buffer.iter().any(|capture| capture.at > START + 121.0));
    }

    #[test]
    fn one_capture_per_passage_with_entry_exit_and_the_last_region() {
        let settings = settings();
        let (top, bottom) = (55.0, 95.0);
        let captures = run(&settings, &[band("low", top, bottom)], 240.0);
        let scene = Scene::new(SceneSettings::get(), 3);
        let fps = f64::from(SceneSettings::get().fps);
        assert!(captures.buffer.len() > 20, "only {} captures", captures.buffer.len());
        let ids: HashSet<u64> = captures.buffer.iter().map(|capture| capture.vehicle).collect();
        assert_eq!(ids.len(), captures.buffer.len(), "a vehicle produced two captures");
        for (index, capture) in captures.buffer.iter().enumerate() {
            assert_eq!(capture.seq, index as u64 + 1);
            assert_eq!(capture.region, "low");
            let entry = capture.entry;
            assert_eq!(in_band(&scene, capture.vehicle, entry, top, bottom), Some(true));
            assert_ne!(
                in_band(&scene, capture.vehicle, entry - 1.0 / fps, top, bottom),
                Some(true)
            );
            assert!(capture.at >= entry && capture.exit.is_none_or(|exit| capture.at < exit));
            match capture.exit {
                Some(exit) => {
                    assert_eq!(in_band(&scene, capture.vehicle, exit, top, bottom), Some(false));
                    assert_eq!(
                        in_band(&scene, capture.vehicle, exit - 1.0 / fps, top, bottom),
                        Some(true)
                    );
                }
                None => assert_eq!(in_band(&scene, capture.vehicle, capture.at, top, bottom), Some(true)),
            }
        }
        // Os veículos que se afastam saem pela região de cima: com duas faixas, a última é a de cima.
        let two = run(&settings, &[band("near", 70.0, 95.0), band("far", 45.0, 70.0)], 240.0);
        let outbound: Vec<&Capture> = two.buffer.iter().filter(|capture| capture.direction == 1).collect();
        let inbound: Vec<&Capture> = two.buffer.iter().filter(|capture| capture.direction == -1).collect();
        assert!(!outbound.is_empty() && !inbound.is_empty());
        assert!(outbound.iter().all(|capture| capture.region == "far"));
        assert!(inbound.iter().all(|capture| capture.region == "near"));
        let ids: HashSet<u64> = two.buffer.iter().map(|capture| capture.vehicle).collect();
        assert_eq!(ids.len(), two.buffer.len());
        // Sem região, nada.
        assert!(run(&settings, &[], 240.0).buffer.is_empty());
    }

    #[test]
    fn the_result_does_not_depend_on_when_the_camera_is_polled() {
        let settings = settings();
        let regions = [band("low", 55.0, 95.0)];
        let once = run(&settings, &regions, 200.0);
        let mut stepped = Captures::new(3, START);
        for step in 1..=20 {
            stepped.advance(&settings, &regions, START + f64::from(step) * 10.0);
        }
        assert_eq!(once.buffer, stepped.buffer);
    }

    #[test]
    fn after_limit_and_session_page_and_confirm() {
        let settings = settings();
        let mut captures = run(&settings, &[band("low", 55.0, 95.0)], 240.0);
        let latest = captures.latest();
        assert!(latest > 10);
        let (status, body) = list(&mut captures, &settings, "after=0&limit=5");
        assert_eq!(status, 200);
        let seqs: Vec<u64> = body["captures"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["seq"].as_u64().unwrap())
            .collect();
        assert_eq!(seqs, vec![1, 2, 3, 4, 5]);
        assert_eq!(body["latest"], json!(latest));
        assert_eq!(body["oldest"], json!(1));
        assert_eq!(body["evicted"], json!(0));
        let (_, body) = list(&mut captures, &settings, "after=7");
        assert_eq!(body["captures"][0]["seq"], json!(8));
        assert_eq!(
            body["captures"].as_array().unwrap().len() as u64,
            (latest - 7).min(DEFAULT_LIMIT)
        );
        let (_, body) = list(&mut captures, &settings, &format!("after={latest}"));
        assert!(body["captures"].as_array().unwrap().is_empty());
        for bad in ["limit=0", "limit=501", "after=-1", "after=x"] {
            let (status, body) = list(&mut captures, &settings, bad);
            assert_eq!(status, 422, "{bad}");
            assert!(body["detail"][0]["loc"].is_array(), "{bad}");
        }
        // Sessão de outro processo: pagina e não confirma.
        let (_, body) = list(&mut captures, &settings, "after=3&session=20260101T000000Z-abcdef");
        assert_eq!(body["captures"][0]["seq"], json!(4));
        assert_ne!(body["session"], json!("20260101T000000Z-abcdef"));
        assert_eq!(captures.confirmed, 0);
        let session = captures.session.clone();
        list(&mut captures, &settings, &format!("after=4&session={session}"));
        assert_eq!(captures.confirmed, 4);
        // Com token exigido, só confirma quem manda o token certo.
        let guarded = AlprSettings {
            ack_token: Some("secret".to_owned()),
            ..settings.clone()
        };
        list(&mut captures, &guarded, &format!("after=6&session={session}"));
        assert_eq!(captures.confirmed, 4);
        let raw = format!("GET /x/captures?after=6&session={session} HTTP/1.1\r\nx-capture-ack-token: secret\r\n\r\n");
        captures.list(&guarded, &Request::parse(raw.as_bytes()).unwrap(), "src-1");
        assert_eq!(captures.confirmed, 6);
    }

    /// Tipo de um valor JSON, para comparar a forma do item com o contrato.
    fn kind(value: &Value) -> &'static str {
        match value {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Number(number) if number.is_i64() || number.is_u64() => "int",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    fn keys(value: &Value) -> Vec<&str> {
        value.as_object().unwrap().keys().map(String::as_str).collect()
    }

    #[test]
    fn the_item_has_the_keys_and_types_of_the_wire_contract() {
        let settings = settings();
        let mut captures = run(&settings, &[band("low", 55.0, 95.0)], 400.0);
        let (_, body) = list(&mut captures, &settings, "after=0&limit=500");
        assert_eq!(
            keys(&body),
            ["session", "source_id", "oldest", "latest", "evicted", "captures"]
        );
        let (mut reads, mut misses) = (0, 0);
        for item in body["captures"].as_array().unwrap() {
            assert_eq!(
                keys(item),
                [
                    "v",
                    "source_id",
                    "session",
                    "capture_id",
                    "seq",
                    "timestamp",
                    "object",
                    "region",
                    "image_width",
                    "image_height",
                    "plate"
                ]
            );
            assert_eq!(item["v"], json!(1));
            assert_eq!(item["capture_id"], json!(capture_id(item["seq"].as_u64().unwrap())));
            let timestamp = item["timestamp"].as_str().unwrap();
            assert!(timestamp.len() == 24 && timestamp.ends_with('Z') && timestamp.as_bytes()[10] == b'T');
            let object = &item["object"];
            assert_eq!(
                keys(object),
                [
                    "track_id",
                    "class_name",
                    "confidence",
                    "bbox",
                    "px_per_m",
                    "mean_speed",
                    "direction",
                    "stopped_time",
                    "stops"
                ]
            );
            assert_eq!(kind(&object["track_id"]), "int");
            assert!(["car", "truck", "motorcycle", "bus"].contains(&object["class_name"].as_str().unwrap()));
            assert_eq!(kind(&object["direction"]), "int");
            assert_eq!(kind(&object["stops"]), "int");
            assert!(object["confidence"].as_f64().unwrap() <= 1.0);
            let bbox: Vec<i64> = object["bbox"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            let (width, height) = (
                item["image_width"].as_i64().unwrap(),
                item["image_height"].as_i64().unwrap(),
            );
            assert!(bbox.len() == 4 && bbox[0] < bbox[2] && bbox[1] < bbox[3] && bbox[2] <= width && bbox[3] <= height);
            assert_eq!(keys(&item["region"]), ["id", "entry", "exit"]);
            assert!(seconds(item["region"]["entry"].as_str().unwrap()) <= seconds(timestamp));
            let plate = &item["plate"];
            if let Some(reason) = plate.get("miss") {
                assert_eq!(keys(plate), ["miss"]);
                assert!(["NOT_DETECTED", "TOO_FAR", "OTHER"].contains(&reason.as_str().unwrap()));
                misses += 1;
                continue;
            }
            reads += 1;
            assert_eq!(
                keys(plate),
                [
                    "bbox",
                    "detector_confidence",
                    "char_px",
                    "text",
                    "text_confidence",
                    "char_confidence",
                    "accepted"
                ]
            );
            let text = plate["text"].as_str().unwrap();
            assert_eq!(plate["char_confidence"].as_array().unwrap().len(), text.len());
            let confidence = plate["text_confidence"].as_f64().unwrap();
            assert!((0.0..=1.0).contains(&confidence));
            assert_eq!(kind(&plate["accepted"]), "bool");
            let pb: Vec<i64> = plate["bbox"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            assert!(pb[0] >= bbox[0] - 1 && pb[2] <= bbox[2] + 1 && pb[1] >= bbox[1] - 1 && pb[3] <= bbox[3] + 1);
        }
        assert!(reads > 0 && misses > 0, "reads {reads} misses {misses}");
        // O recorte sozinho tem a sessão e os mesmos campos.
        let first = captures.buffer.front().unwrap().clone();
        let single = captures.item(&first, "src-1");
        assert_eq!(single, body["captures"][0]);
        assert!(captures.find("cap-999999").is_none());
        let missing = String::from_utf8(captures.not_found("cap-999999")).unwrap();
        assert!(missing.starts_with("HTTP/1.1 404") && missing.contains("not in the buffer (session "));
    }

    #[test]
    fn misses_and_confidence_follow_the_rates() {
        let regions = [band("low", 55.0, 95.0)];
        let reads = |captures: &Captures| -> Vec<(bool, f64, f64)> {
            captures
                .buffer
                .iter()
                .filter_map(|capture| match &capture.plate {
                    Some(PlateOutcome::Read {
                        accepted,
                        text_confidence,
                        char_confidence,
                        ..
                    }) => Some((
                        *accepted,
                        *text_confidence,
                        char_confidence.iter().copied().fold(1.0, f64::min),
                    )),
                    _ => None,
                })
                .collect()
        };
        let reasons = |captures: &Captures| -> Vec<&'static str> {
            captures
                .buffer
                .iter()
                .filter_map(|capture| match capture.plate {
                    Some(PlateOutcome::Miss(reason)) => Some(reason),
                    _ => None,
                })
                .collect()
        };
        let all_miss = run(
            &AlprSettings {
                miss_rate: 1.0,
                ..settings()
            },
            &regions,
            300.0,
        );
        assert!(reads(&all_miss).is_empty());
        let all_low = run(
            &AlprSettings {
                miss_rate: 0.0,
                low_confidence_rate: 1.0,
                ..settings()
            },
            &regions,
            300.0,
        );
        let low = reads(&all_low);
        assert!(!low.is_empty() && low.iter().all(|(accepted, _, worst)| !accepted && *worst < 0.4));
        let clean = run(
            &AlprSettings {
                miss_rate: 0.0,
                low_confidence_rate: 0.0,
                ..settings()
            },
            &regions,
            300.0,
        );
        let good = reads(&clean);
        assert!(
            !good.is_empty()
                && good
                    .iter()
                    .all(|(accepted, confidence, _)| *accepted && *confidence > 0.75)
        );
        // Sem sorteio de falha, só a moto vindo (sem placa na frente) falha.
        for capture in &clean.buffer {
            if let Some(PlateOutcome::Miss(reason)) = capture.plate {
                assert_eq!(
                    (reason, capture.class, capture.direction),
                    ("NOT_DETECTED", Class::Motorcycle, -1)
                );
            }
        }
        // Região só perto do horizonte: o veículo nunca chega perto, a placa sai longe demais.
        let far = run(&settings(), &[band("far", 15.0, 30.0)], 300.0);
        let far_reasons = reasons(&far);
        assert!(
            far_reasons.contains(&"TOO_FAR") && reads(&far).is_empty(),
            "{far_reasons:?}"
        );
        // Leitor desligado: recorte sem bloco de placa.
        let off = run(
            &AlprSettings {
                enabled: false,
                ..settings()
            },
            &regions,
            120.0,
        );
        assert!(!off.buffer.is_empty() && off.buffer.iter().all(|capture| capture.plate.is_none()));
        assert!(
            capabilities(&AlprSettings {
                enabled: false,
                ..settings()
            })["alpr"]
                .is_null()
        );
        assert_eq!(
            capabilities(&settings())["alpr"],
            json!({"reader": true, "image_tuning": true})
        );
    }

    #[test]
    fn the_buffer_is_bounded_and_reports_what_it_dropped() {
        let settings = AlprSettings {
            buffer: 10,
            ..settings()
        };
        let mut captures = run(&settings, &[band("low", 55.0, 95.0)], 300.0);
        let latest = captures.latest();
        assert!(latest > 20);
        assert_eq!(captures.buffer.len(), 10);
        let (_, body) = list(&mut captures, &settings, "after=0&limit=500");
        assert_eq!(body["oldest"], json!(latest - 9));
        assert_eq!(body["evicted"], json!(latest - 10));
        assert_eq!(body["captures"].as_array().unwrap().len(), 10);
        // Uma câmera parada por mais que a janela de recuperação não processa o intervalo inteiro.
        let short = AlprSettings {
            catchup_s: 30.0,
            ..settings.clone()
        };
        let mut skipped = Captures::new(3, START);
        skipped.advance(&short, &[band("low", 55.0, 95.0)], START + 3600.0);
        assert!(
            skipped
                .buffer
                .iter()
                .all(|capture| capture.entry >= START + 3600.0 - 30.0)
        );
    }

    #[test]
    fn the_image_is_a_jpeg_with_the_session_and_seq_headers() {
        let settings = settings();
        let captures = run(&settings, &[band("low", 55.0, 95.0)], 120.0);
        let capture = captures
            .buffer
            .iter()
            .find(|capture| matches!(capture.plate, Some(PlateOutcome::Read { .. })))
            .unwrap();
        let jpeg = image(&settings, 3, capture).unwrap();
        assert_eq!(&jpeg[..3], &[0xff, 0xd8, 0xff]);
        assert_eq!(&jpeg[jpeg.len() - 2..], &[0xff, 0xd9]);
        assert!(jpeg.len() < 2 * 1024 * 1024, "{} bytes", jpeg.len());
        // As dimensões do SOF batem com `image_width` e `image_height`.
        let sof = jpeg.windows(2).position(|pair| pair == [0xff, 0xc0]).unwrap();
        let height = u16::from_be_bytes([jpeg[sof + 5], jpeg[sof + 6]]);
        let width = u16::from_be_bytes([jpeg[sof + 7], jpeg[sof + 8]]);
        assert_eq!(
            (f64::from(width), f64::from(height)),
            (capture.crop[2], capture.crop[3])
        );
        let reply = image_reply(&captures.session, capture.seq, &jpeg);
        let head = String::from_utf8_lossy(&reply[..reply.windows(4).position(|w| w == b"\r\n\r\n").unwrap()]);
        assert!(head.starts_with("HTTP/1.1 200 OK"));
        assert!(head.contains("Content-Type: image/jpeg"));
        assert!(head.contains(&format!("x-capture-session: {}", captures.session)));
        assert!(head.contains(&format!("x-capture-seq: {}", capture.seq)));
        assert!(head.contains(&format!("Content-Length: {}", jpeg.len())));
    }

    #[test]
    fn the_session_looks_like_the_app_one_and_changes_per_process() {
        let captures = Captures::new(3, START);
        let (stamp, suffix) = captures.session.split_once('-').unwrap();
        assert_eq!(stamp.len(), 16);
        assert!(stamp.ends_with('Z') && stamp.as_bytes()[8] == b'T');
        assert!(suffix.len() == 6 && suffix.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(
            captures
                .session
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c))
        );
        assert_ne!(Captures::new(3, START).session, captures.session);
    }
}
