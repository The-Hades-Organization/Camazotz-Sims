//! App analítico embarcado da câmera: a API HTTP de configuração (com Digest) e o produtor de frames de detecção.
//!
//! A gravação ONVIF não tem nada disso. O canal HTTP entrega aqui, pelo gancho `answer_unknown`, todo pedido para
//! `/local/<app>/api/...` e `/axis-cgi/...`; o resto segue para o ONVIF.
//!
//! O que a câmera simulada faz, por instância da frota:
//!
//! - guarda a configuração (`/config`), as regiões (`/regions`) e o estado do produtor (`/producer`), como o app;
//! - publica, quando o produtor está ligado e a configuração tem broker, tópico e `source_id`, um frame JSON a cada
//!   `CAMERA_ANALYTIC_FRAME_MS` no Kafka configurado, com os veículos da cena de trânsito (`scene.rs`) que estão em
//!   cada região naquele instante: a mesma cena que o vídeo do RTSP mostra, então a caixa (em percentual do quadro)
//!   cobre o veículo do vídeo. O `frame_id` é o instante do quadro de vídeo (grade de `CAMERA_VIDEO_FPS`). Um veículo
//!   está na região quando o meio da base da caixa cai no polígono, como no consumidor; a região filtra por `classes`;
//!   - incidentes: o carro parado no acostamento sai com `stopped_flow` e o da contramão com `wrong_way`, quando a
//!     região habilita o tipo (ou não lista nenhum); além disso, `CAMERA_ANALYTIC_INCIDENT_EVERY_MS` marca um veículo
//!     presente por alguns segundos;
//! - com o PTZ (`ptz.rs`) fora do enquadramento de origem, o frame sai sem veículos: as caixas são desse enquadramento;
//! - serve o leitor de placas embarcado (`/capabilities`, `/captures`, `/captures/{id}` e `/captures/{id}/image`):
//!   um recorte por passagem de veículo pelas regiões, com a leitura da placa e a imagem (ver `alpr.rs`);
//! - com `CAMERA_ANALYTIC_STATE_DIR`, grava configuração, regiões e produtor de cada instância em
//!   `<dir>/analytic-<instância>.json` a cada escrita e os carrega na partida: o vínculo sobrevive a um reinício.
//!
//! Ajustes por variável de ambiente (todas opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_ANALYTIC` | `0` desliga a API e o produtor (a câmera fica sem app analítico) |
//! | `CAMERA_ANALYTIC_APP` | Nome do app, que dá o caminho `/local/<app>/api` (padrão `traffic_analytics`) |
//! | `CAMERA_ANALYTIC_PASSWORD` | Senha do Digest; sem ela vale `CAMERA_ONVIF_PASSWORD`; sem as duas, sem autenticação |
//! | `CAMERA_ANALYTIC_BROKER` | Broker inicial (`host:porta`), antes de o vínculo escrever o dele |
//! | `CAMERA_ANALYTIC_TOPIC` | Tópico inicial (padrão `traffic-motion-detection.detections`) |
//! | `CAMERA_ANALYTIC_SOURCE_ID` | `source_id` inicial; `{i}` vira o número da instância (padrão: vazio) |
//! | `CAMERA_ANALYTIC_PRODUCER` | `0`: o produtor começa desligado (padrão: ligado) |
//! | `CAMERA_ANALYTIC_FRAME_MS` | Intervalo entre frames (padrão: um quadro de vídeo, 100 a 10 fps) |
//! | `CAMERA_ANALYTIC_INCIDENT_EVERY_MS` | Um incidente por região a cada N ms (padrão: nenhum) |
//! | `CAMERA_ANALYTIC_INCIDENTS` | Tipos sorteados quando a região não habilita nenhum (padrão `stopped_flow`) |
//! | `CAMERA_ANALYTIC_CREATE_TOPIC` | `0`: não cria o tópico que falta no broker (padrão: cria, com 1 partição) |
//! | `CAMERA_ANALYTIC_STATE_DIR` | Diretório onde o estado de cada instância persiste (padrão: só em memória) |
//! | `CAMERA_ANALYTIC_DEBUG` | `1` liga `GET .../api/sim/frame?t=<época>` e `.../api/sim/scene?t=<época>` (frame e cena num instante) |

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use camazotz_sim::{Call, HookReply};
use md5::{Digest, Md5};
use rskafka::chrono::{TimeZone, Utc};
use rskafka::client::partition::{Compression, PartitionClient, UnknownTopicHandling};
use rskafka::client::{Client, ClientBuilder};
use rskafka::record::Record;
use serde_json::{Map, Value, json};

use crate::hooks::alpr::{self, AlprSettings, Captures};
use crate::hooks::ptz::Ptz;
use crate::hooks::scene::{Scene, SceneSettings, Vehicle};

const DEFAULT_APP: &str = "traffic_analytics";
const DEFAULT_TOPIC: &str = "traffic-motion-detection.detections";
const REALM: &str = "AXIS_ACCC8E000000";
/// Quanto tempo o objeto sorteado fica marcado com o incidente.
const INCIDENT_HOLD: Duration = Duration::from_secs(3);
/// Espera antes de tentar de novo um broker que falhou.
const BROKER_RETRY: Duration = Duration::from_secs(5);

/// Configuração lida do ambiente uma vez, na partida.
struct Settings {
    enabled: bool,
    app: String,
    password: Option<String>,
    broker: Option<(String, u16)>,
    topic: String,
    source_id: String,
    producer: bool,
    frame: Duration,
    incident_every: Option<Duration>,
    incidents: Vec<String>,
    create_topic: bool,
    state_dir: Option<PathBuf>,
    debug: bool,
}

impl Settings {
    fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        let millis = |name: &str, fallback: u64| {
            Duration::from_millis(
                var(name)
                    .and_then(|value| value.trim().parse().ok())
                    .unwrap_or(fallback),
            )
        };
        let list = |name: &str, fallback: &str| -> Vec<String> {
            var(name)
                .unwrap_or_else(|| fallback.to_owned())
                .split(',')
                .map(|item| item.trim().to_owned())
                .filter(|item| !item.is_empty())
                .collect()
        };
        Self {
            enabled: var("CAMERA_ANALYTIC").is_none_or(|value| value != "0"),
            app: var("CAMERA_ANALYTIC_APP").unwrap_or_else(|| DEFAULT_APP.to_owned()),
            password: var("CAMERA_ANALYTIC_PASSWORD").or_else(|| var("CAMERA_ONVIF_PASSWORD")),
            broker: var("CAMERA_ANALYTIC_BROKER").and_then(|text| split_broker(&text)),
            topic: var("CAMERA_ANALYTIC_TOPIC").unwrap_or_else(|| DEFAULT_TOPIC.to_owned()),
            source_id: var("CAMERA_ANALYTIC_SOURCE_ID").unwrap_or_default(),
            producer: var("CAMERA_ANALYTIC_PRODUCER").is_none_or(|value| value != "0"),
            // Um frame por quadro de vídeo: com menos, o player do cliente segura a última caixa de um veículo
            // que já saiu da região por até 5 intervalos, e ela parece andar atrás do carro.
            frame: millis(
                "CAMERA_ANALYTIC_FRAME_MS",
                u64::from(1000 / SceneSettings::get().fps.max(1)),
            )
            .max(Duration::from_millis(20)),
            incident_every: var("CAMERA_ANALYTIC_INCIDENT_EVERY_MS")
                .and_then(|value| value.trim().parse::<u64>().ok())
                .filter(|every| *every > 0)
                .map(Duration::from_millis),
            incidents: list("CAMERA_ANALYTIC_INCIDENTS", "stopped_flow"),
            create_topic: var("CAMERA_ANALYTIC_CREATE_TOPIC").is_none_or(|value| value != "0"),
            state_dir: var("CAMERA_ANALYTIC_STATE_DIR").map(PathBuf::from),
            debug: var("CAMERA_ANALYTIC_DEBUG").is_some_and(|value| value.trim() == "1"),
        }
    }
}

fn split_broker(text: &str) -> Option<(String, u16)> {
    let (host, port) = text.trim().rsplit_once(':')?;
    Some((host.to_owned(), port.parse().ok().filter(|port| *port > 0)?))
}

/// Para onde e com que identidade a câmera publica.
struct Destination {
    broker: String,
    topic: String,
    source: String,
    /// Chave da mensagem: o `analytic_id`, como o app.
    key: String,
}

/// O que o app guarda de uma câmera da frota.
struct Device {
    instance: usize,
    config: Map<String, Value>,
    regions: Vec<Value>,
    producer: bool,
    /// Número da próxima região sem id que chegar (`r<n>`).
    next_region: u64,
    /// Incidente injetado por veículo (id da cena): tipo e até quando vale.
    incidents: HashMap<u64, (String, Instant)>,
    next_incident: HashMap<String, Instant>,
    last_metric: Option<SystemTime>,
    rng: u64,
    /// Recortes do leitor de placas: sessão do processo, não persistem.
    captures: Captures,
}

impl Device {
    fn new(settings: &Settings, instance: usize) -> Self {
        let analytic_id = format!("{:016x}", seed(instance) ^ 0x5eed_cafe);
        let (broker_ip, broker_port) = settings.broker.clone().unwrap_or_default();
        let config = json!({
            "source_id": settings.source_id.replace("{i}", &instance.to_string()),
            "analytic_id": analytic_id,
            "publish_transport": "kafka",
            "kafka_broker_ip": broker_ip,
            "kafka_broker_port": broker_port,
            "kafka_topic": settings.topic,
            "central_url": "",
            "central_system_id": "",
            "central_api_key": "",
            "central_version": Value::Null,
            "vloop_enabled": false,
            "vloop_classes": ["car", "motorcycle", "bus", "truck"],
            "vloop_exit_grace_ms": 0,
            "acom_enabled": false,
            "acom_host": "",
            "acom_port": 0,
        });
        Self {
            instance,
            config: config.as_object().cloned().unwrap_or_default(),
            regions: Vec::new(),
            producer: settings.producer,
            next_region: 1,
            incidents: HashMap::new(),
            next_incident: HashMap::new(),
            last_metric: None,
            rng: seed(instance) | 1,
            captures: Captures::new(instance, epoch_now()),
        }
    }

    /// A câmera como o arquivo de estado a deixou, ou nova quando não há arquivo (ou ele não abre).
    fn restored(settings: &Settings, instance: usize) -> Self {
        let mut device = Self::new(settings, instance);
        if let Some(path) = state_path(settings, instance)
            && path.exists()
        {
            match std::fs::read_to_string(&path)
                .map_err(|failure| failure.to_string())
                .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|failure| failure.to_string()))
            {
                Ok(state) => device.load(&state),
                Err(failure) => eprintln!("analytic: state {} ignored: {failure}", path.display()),
            }
        }
        device
    }

    /// O estado que persiste: configuração, regiões, produtor e o contador de ids de região.
    fn state(&self) -> Value {
        json!({
            "config": self.config,
            "regions": self.regions,
            "producer": self.producer,
            "next_region": self.next_region,
        })
    }

    fn load(&mut self, state: &Value) {
        if let Some(config) = state.get("config").and_then(Value::as_object) {
            self.config = config.clone();
        }
        if let Some(regions) = state.get("regions").and_then(Value::as_array) {
            self.regions = regions.clone();
        }
        if let Some(producer) = state.get("producer").and_then(Value::as_bool) {
            self.producer = producer;
        }
        if let Some(next) = state.get("next_region").and_then(Value::as_u64) {
            self.next_region = next.max(1);
        }
    }

    /// Grava o estado sem deixar arquivo pela metade: escreve ao lado e renomeia por cima.
    fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("analytic.json");
        let temporary = path.with_file_name(format!(".{name}.tmp"));
        std::fs::write(&temporary, serde_json::to_vec_pretty(&self.state())?)?;
        std::fs::rename(&temporary, path)
    }

    /// O `/config` como o app devolve: a chave da API da central nunca volta em claro.
    fn config_view(&self) -> Value {
        let mut view = self.config.clone();
        if let Some(Value::String(key)) = view.get("central_api_key")
            && !key.is_empty()
        {
            view.insert("central_api_key".to_owned(), Value::String("********".to_owned()));
        }
        Value::Object(view)
    }

    /// Para onde publicar: broker, tópico, `source_id` e a chave da mensagem (o `analytic_id`).
    fn destination(&self) -> Option<Destination> {
        let text = |key: &str| {
            self.config
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
        };
        let host = text("kafka_broker_ip");
        let port = self.config.get("kafka_broker_port").and_then(|port| match port {
            Value::Number(number) => number.as_u64(),
            Value::String(text) => text.trim().parse().ok(),
            _ => None,
        })?;
        let (topic, source) = (text("kafka_topic"), text("source_id"));
        if host.is_empty() || port == 0 || topic.is_empty() || source.is_empty() {
            return None;
        }
        Some(Destination {
            broker: format!("{host}:{port}"),
            topic: topic.to_owned(),
            source: source.to_owned(),
            key: text("analytic_id").to_owned(),
        })
    }

    fn random(&mut self) -> f64 {
        // xorshift64: basta para espalhar objetos; não precisa de qualidade criptográfica.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Monta o frame no formato do app com a cena no instante do quadro de vídeo em que `wall` cai.
    fn frame(&mut self, settings: &Settings, source: &str, now: Instant, wall: SystemTime) -> Value {
        self.last_metric = Some(wall);
        let scene_settings = SceneSettings::get();
        let t = scene_settings.frame_time(wall.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64());
        let scene = Scene::new(scene_settings, self.instance);
        // As caixas são do enquadramento de origem: com o PTZ fora dele, o frame sai sem veículos (`ptz.rs`).
        let vehicles: Vec<(Vehicle, [f64; 4])> = if Ptz::global().analysis_view_at(self.instance, t) {
            scene
                .vehicles_at(t)
                .into_iter()
                .filter_map(|vehicle| scene.percent_box(&vehicle).map(|bbox| (vehicle, bbox)))
                .collect()
        } else {
            Vec::new()
        };
        self.incidents.retain(|_, (_, until)| *until > now);
        let regions = self.regions.clone();
        let (mut ids, mut labels, mut bboxes, mut speeds, mut stopped, mut obj_incidents, mut region_incidents) =
            (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        let mut present = vec![];
        for region in regions.iter().filter(|region| region_enabled(region)) {
            let Some(region_id) = region.get("region_id").and_then(Value::as_str).map(str::to_owned) else {
                continue;
            };
            let Some(polygon) = polygon(region) else {
                continue;
            };
            let classes = strings(region.get("classes"));
            // A regra de contato do consumidor lê a base da caixa: o veículo conta enquanto o meio da base está no
            // polígono.
            let inside: Vec<&(Vehicle, [f64; 4])> = vehicles
                .iter()
                .filter(|(vehicle, [x, y, w, h])| {
                    (classes.is_empty() || classes.iter().any(|class| class == vehicle.class.label()))
                        && contains(&polygon, x + w / 2.0, y + h)
                })
                .collect();
            let candidates: Vec<u64> = inside.iter().map(|(vehicle, _)| vehicle.id).collect();
            self.maybe_incident(settings, region, &region_id, &candidates, now);
            if inside.is_empty() {
                continue;
            }
            let enabled = strings(
                region
                    .get("incidents")
                    .and_then(|incidents| incidents.get("enabled_incidents")),
            );
            let natural =
                |kind: &str| enabled.is_empty() || enabled.iter().any(|known| known.eq_ignore_ascii_case(kind));
            present.push(Value::String(region_id));
            ids.push(inside.iter().map(|(vehicle, _)| json!(vehicle.id)).collect::<Vec<_>>());
            labels.push(
                inside
                    .iter()
                    .map(|(vehicle, _)| json!(vehicle.class.label()))
                    .collect::<Vec<_>>(),
            );
            bboxes.push(
                inside
                    .iter()
                    .map(|(_, [x, y, w, h])| json!([round(*x), round(*y), round(*w), round(*h)]))
                    .collect::<Vec<_>>(),
            );
            speeds.push(
                inside
                    .iter()
                    .map(|(vehicle, _)| json!(round(vehicle.speed_kmh)))
                    .collect::<Vec<_>>(),
            );
            stopped.push(
                inside
                    .iter()
                    .map(|(vehicle, _)| json!(round(vehicle.stopped_s)))
                    .collect::<Vec<_>>(),
            );
            obj_incidents.push(
                inside
                    .iter()
                    .map(|(vehicle, _)| {
                        if vehicle.stopped_s > 0.0 && natural("stopped_flow") {
                            json!("stopped_flow")
                        } else if vehicle.wrong_way && natural("wrong_way") {
                            json!("wrong_way")
                        } else {
                            self.incidents
                                .get(&vehicle.id)
                                .map_or(Value::Null, |(kind, _)| json!(kind))
                        }
                    })
                    .collect::<Vec<_>>(),
            );
            region_incidents.push(Value::Null);
        }
        // `source_id` primeiro: o consumidor lê o começo do buffer para descartar frames de outro dispositivo.
        let mut frame = Map::new();
        frame.insert("source_id".to_owned(), json!(source));
        frame.insert("frame_id".to_owned(), json!((t * 1000.0).round() / 1000.0));
        frame.insert("regions".to_owned(), Value::Array(present));
        frame.insert("ids".to_owned(), json!(ids));
        frame.insert("labels".to_owned(), json!(labels));
        frame.insert("bboxes".to_owned(), json!(bboxes));
        frame.insert("curr_speeds".to_owned(), json!(speeds));
        frame.insert("stopped_times".to_owned(), json!(stopped));
        frame.insert("obj_incidents".to_owned(), json!(obj_incidents));
        frame.insert("region_incidents".to_owned(), json!(region_incidents));
        Value::Object(frame)
    }

    /// Injeta o incidente da região quando vence o intervalo: marca um dos veículos presentes por `INCIDENT_HOLD`.
    fn maybe_incident(&mut self, settings: &Settings, region: &Value, region_id: &str, present: &[u64], now: Instant) {
        let Some(every) = settings.incident_every else {
            return;
        };
        let due = *self.next_incident.entry(region_id.to_owned()).or_insert(now + every);
        if now < due || present.is_empty() {
            // Sem veículo na região: tenta de novo no próximo frame, não espera outro ciclo inteiro.
            return;
        }
        let kinds = region_incident_types(region, &settings.incidents);
        let kind = kinds[(self.random() * kinds.len() as f64) as usize % kinds.len()].clone();
        let index = (self.random() * present.len() as f64) as usize % present.len();
        self.incidents.insert(present[index], (kind, now + INCIDENT_HOLD));
        self.next_incident.insert(region_id.to_owned(), now + every);
    }
}

/// Os veículos da cena no instante, com caixa e rótulo, para a rota de depuração.
fn scene_dump(instance: usize, t: f64) -> Value {
    let settings = SceneSettings::get();
    let scene = Scene::new(settings, instance);
    let vehicles: Vec<Value> = scene
        .vehicles_at(t)
        .iter()
        .filter_map(|vehicle| {
            let [x, y, w, h] = scene.percent_box(vehicle)?;
            Some(json!({
                "id": vehicle.id,
                "label": vehicle.class.label(),
                "bbox": [round(x), round(y), round(w), round(h)],
                "speed_kmh": round(vehicle.speed_kmh),
                "stopped_s": round(vehicle.stopped_s),
                "wrong_way": vehicle.wrong_way,
            }))
        })
        .collect();
    json!({"frame_id": (t * 1000.0).round() / 1000.0, "width": settings.width, "height": settings.height, "vehicles": vehicles})
}

fn epoch_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

fn source_of(device: &Device) -> String {
    device
        .config
        .get("source_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn state_path(settings: &Settings, instance: usize) -> Option<PathBuf> {
    Some(settings.state_dir.as_ref()?.join(format!("analytic-{instance}.json")))
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn seed(instance: usize) -> u64 {
    let mut hasher = DefaultHasher::new();
    instance.hash(&mut hasher);
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .hash(&mut hasher);
    hasher.finish()
}

pub(crate) fn region_enabled(region: &Value) -> bool {
    match region.get("enabled") {
        Some(Value::Bool(enabled)) => *enabled,
        Some(Value::Number(number)) => number.as_i64() != Some(0),
        _ => true,
    }
}

pub(crate) fn polygon(region: &Value) -> Option<Vec<(f64, f64)>> {
    let points: Vec<(f64, f64)> = region
        .get("percent_points")?
        .as_array()?
        .iter()
        .filter_map(|point| {
            let pair = point.as_array()?;
            Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?))
        })
        .collect();
    (points.len() >= 3).then_some(points)
}

/// Ponto dentro do polígono (paridade de cruzamentos).
pub(crate) fn contains(polygon: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut inside = false;
    let mut previous = polygon[polygon.len() - 1];
    for &current in polygon {
        let ((x1, y1), (x2, y2)) = (previous, current);
        if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

pub(crate) fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

fn region_incident_types(region: &Value, fallback: &[String]) -> Vec<String> {
    let own = strings(
        region
            .get("incidents")
            .and_then(|incidents| incidents.get("enabled_incidents")),
    );
    let own: Vec<String> = own.into_iter().map(|kind| kind.to_lowercase()).collect();
    if !own.is_empty() {
        return own;
    }
    if fallback.is_empty() {
        vec!["stopped_flow".to_owned()]
    } else {
        fallback.to_vec()
    }
}

/// O estado do app de toda a frota, chaveado pela instância.
pub struct Analytic {
    settings: Arc<Settings>,
    devices: Arc<Mutex<HashMap<usize, Device>>>,
}

impl Default for Analytic {
    fn default() -> Self {
        let settings = Arc::new(Settings::from_env());
        let devices = Arc::new(Mutex::new(preload(&settings)));
        if settings.enabled
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(publish(settings.clone(), devices.clone()));
        }
        Self { settings, devices }
    }
}

/// As câmeras que têm arquivo de estado: voltam a publicar logo na partida, sem esperar um pedido à API.
fn preload(settings: &Settings) -> HashMap<usize, Device> {
    let mut devices = HashMap::new();
    let Some(entries) = settings.state_dir.as_ref().and_then(|dir| std::fs::read_dir(dir).ok()) else {
        return devices;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(instance) = name.to_str().and_then(|name| {
            name.strip_prefix("analytic-")?
                .strip_suffix(".json")?
                .parse::<usize>()
                .ok()
        }) else {
            continue;
        };
        devices.insert(instance, Device::restored(settings, instance));
    }
    if !devices.is_empty() {
        eprintln!("analytic: restored the state of {} camera(s)", devices.len());
    }
    devices
}

impl Analytic {
    /// A resposta do app para o pedido, ou `None` quando o caminho não é dele (segue para o ONVIF).
    pub fn answer(&self, call: &Call<'_>) -> Option<HookReply> {
        if !self.settings.enabled {
            return None;
        }
        let request = Request::parse(call.request)?;
        let base = format!("/local/{}/api", self.settings.app);
        let owned = request.path.starts_with("/axis-cgi/") || request.path.starts_with("/local/");
        if !owned {
            return None;
        }
        if let Some(password) = &self.settings.password
            && !request.authorized(password)
        {
            return Some(reply("Unauthorized", unauthorized()));
        }
        let instance = call.instance.unwrap_or(0);
        if let Some(capture_id) = request
            .path
            .strip_prefix(base.as_str())
            .and_then(|route| route.strip_prefix("/captures/"))
            .and_then(|rest| rest.trim_end_matches('/').strip_suffix("/image"))
        {
            return Some(self.capture_image(instance, capture_id, &request));
        }
        let mut devices = lock(&self.devices);
        let device = devices
            .entry(instance)
            .or_insert_with(|| Device::restored(&self.settings, instance));
        let (name, bytes) = if let Some(route) = request.path.strip_prefix(base.as_str()) {
            let answered = self.app_route(device, &request, route);
            let wrote = matches!(
                answered.0,
                "AnalyticConfigWrite" | "AnalyticRegionsWrite" | "AnalyticRegionDelete" | "AnalyticProducerWrite"
            );
            if wrote
                && let Some(path) = state_path(&self.settings, instance)
                && let Err(failure) = device.save(&path)
            {
                eprintln!("analytic: cannot save {}: {failure}", path.display());
            }
            answered
        } else if request.path.starts_with("/axis-cgi/") {
            self.vendor_route(&request)
        } else {
            ("NotFound", respond(404, "Not Found", "text/plain", "Not Found"))
        };
        Some(reply(name, bytes))
    }

    /// `GET /captures/{id}/image`: copia o recorte sob o lock e desenha fora dele (o desenho leva dezenas de ms).
    fn capture_image(&self, instance: usize, capture_id: &str, request: &Request<'_>) -> HookReply {
        let found = {
            let mut devices = lock(&self.devices);
            let device = devices
                .entry(instance)
                .or_insert_with(|| Device::restored(&self.settings, instance));
            let session = device.captures.session.clone();
            let wanted = request.query("session").filter(|wanted| !wanted.is_empty());
            match device.captures.find(capture_id) {
                Some(capture) if wanted.is_none_or(|wanted| wanted == session) => Ok((session, capture.clone())),
                _ => Err(device.captures.not_found(capture_id)),
            }
        };
        match found {
            Ok((session, capture)) => match alpr::image(AlprSettings::get(), instance, &capture) {
                Ok(jpeg) => reply("AlprImage", alpr::image_reply(&session, capture.seq, &jpeg)),
                Err(failure) => reply(
                    "AlprImageError",
                    respond(
                        500,
                        "Internal Server Error",
                        "application/json",
                        &json!({"detail": failure}).to_string(),
                    ),
                ),
            },
            Err(bytes) => reply("AlprNotFound", bytes),
        }
    }

    fn app_route(&self, device: &mut Device, request: &Request<'_>, route: &str) -> (&'static str, Vec<u8>) {
        let route = route.trim_end_matches('/');
        let body = || serde_json::from_str::<Value>(request.body.trim()).ok();
        let alpr_settings = AlprSettings::get();
        // As passagens até agora valem com as regiões de antes: processa a cena antes de qualquer mudança nelas.
        if request.method != "GET" && route.starts_with("/regions") {
            device.captures.advance(alpr_settings, &device.regions, epoch_now());
        }
        match (request.method, route) {
            ("GET", "/capabilities") => ("AnalyticCapabilities", ok_json(&alpr::capabilities(alpr_settings))),
            ("GET", "/captures") => {
                device.captures.advance(alpr_settings, &device.regions, epoch_now());
                let source = source_of(device);
                device.captures.list(alpr_settings, request, &source)
            }
            ("GET", route) if route.starts_with("/captures/") => {
                device.captures.advance(alpr_settings, &device.regions, epoch_now());
                let capture_id = &route["/captures/".len()..];
                match device.captures.find(capture_id) {
                    Some(capture) => (
                        "AlprCapture",
                        ok_json(&device.captures.item(capture, &source_of(device))),
                    ),
                    None => ("AlprNotFound", device.captures.not_found(capture_id)),
                }
            }
            ("GET", "/config") => ("AnalyticConfig", ok_json(&device.config_view())),
            ("PUT" | "POST", "/config") => {
                let Some(Value::Object(changes)) = body() else {
                    return ("AnalyticBadRequest", bad_request("body must be a JSON object"));
                };
                let updated: Vec<String> = changes.keys().cloned().collect();
                for (key, value) in changes {
                    device.config.insert(key, value);
                }
                (
                    "AnalyticConfigWrite",
                    ok_json(&json!({"status": "ok", "updated": updated})),
                )
            }
            ("GET", "/regions") => ("AnalyticRegions", ok_json(&json!({"regions": device.regions}))),
            ("POST" | "PUT", "/regions") => {
                let Some(Value::Array(regions)) = body() else {
                    return ("AnalyticBadRequest", bad_request("body must be a JSON array"));
                };
                for mut region in regions {
                    let id = match region.get("region_id").and_then(Value::as_str) {
                        Some(id) if !id.is_empty() => id.to_owned(),
                        _ => {
                            let id = format!("r{}", device.next_region);
                            device.next_region += 1;
                            region["region_id"] = json!(id);
                            id
                        }
                    };
                    match device
                        .regions
                        .iter_mut()
                        .find(|known| known.get("region_id").and_then(Value::as_str) == Some(id.as_str()))
                    {
                        Some(known) => *known = region,
                        None => device.regions.push(region),
                    }
                }
                (
                    "AnalyticRegionsWrite",
                    ok_json(&json!({"status": "ok", "regions": device.regions})),
                )
            }
            ("DELETE", route) if route.starts_with("/regions/") => {
                let id = &route["/regions/".len()..];
                let before = device.regions.len();
                device
                    .regions
                    .retain(|region| region.get("region_id").and_then(Value::as_str) != Some(id));
                if device.regions.len() == before {
                    (
                        "AnalyticNotFound",
                        respond(404, "Not Found", "application/json", r#"{"error":"not found"}"#),
                    )
                } else {
                    ("AnalyticRegionDelete", ok_json(&json!({"status": "ok"})))
                }
            }
            ("GET", "/producer") => ("AnalyticProducer", ok_json(&json!({"enabled": device.producer}))),
            ("POST" | "PUT", "/producer") => {
                device.producer = request
                    .query("enable")
                    .is_none_or(|value| value != "false" && value != "0");
                ("AnalyticProducerWrite", ok_json(&json!({"enabled": device.producer})))
            }
            ("GET", "/status") => {
                device.captures.advance(alpr_settings, &device.regions, epoch_now());
                let last = device
                    .last_metric
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map(|since| json!(since.as_secs()))
                    .unwrap_or(Value::Null);
                let fps = SceneSettings::get().fps;
                // `status: ok` é o motor rodando para o coletor de placas; o relógio do simulador é o do host.
                let status = json!({
                    "status": "ok",
                    "reason": Value::Null,
                    "version": alpr::VERSION,
                    "problems": [],
                    "engine_running": true,
                    "clock_synced": true,
                    "clock_source": "ntp",
                    "analytic": {
                        "detection_ms": 40,
                        "detector_fps": fps,
                        "tracker_fps": fps,
                        "producer_connected": device.producer && device.destination().is_some(),
                        "controller_connected": Value::Null,
                        "plate_quality": Value::Null,
                    },
                    "hardware": {
                        "cpu_percent": 35,
                        "app_cpu_percent": 12,
                        "mem_available_mb": 420,
                        "mem_total_mb": 936,
                        "app_mem_mb": 241,
                        "flash_free_mb": 1272,
                        "sd_free_mb": 53717,
                    },
                    "capture": device.captures.status(alpr_settings),
                    "producer_enabled": device.producer,
                    "last_metric_time": last,
                });
                ("AnalyticStatus", ok_json(&status))
            }
            // O broker mora no `/config` nesta versão: a rota antiga responde 404, como no app.
            (_, "/infra") => (
                "AnalyticNotFound",
                respond(404, "Not Found", "application/json", r#"{"error":"not found"}"#),
            ),
            ("POST", "/metrics") => (
                "AnalyticMetrics",
                ok_json(&json!({"datetimes": [], "durations": [], "data": {}})),
            ),
            ("POST", "/incidents") => ("AnalyticIncidents", ok_json(&json!({"data": []}))),
            ("GET", "/sim/frame" | "/sim/scene") if self.settings.debug => {
                let t = request
                    .query("t")
                    .and_then(|value| value.parse::<f64>().ok())
                    .unwrap_or_else(|| {
                        SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs_f64()
                    });
                let t = SceneSettings::get().frame_time(t);
                if route == "/sim/scene" {
                    return ("AnalyticDebugScene", ok_json(&scene_dump(device.instance, t)));
                }
                let source = device
                    .config
                    .get("source_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let wall = UNIX_EPOCH + Duration::from_secs_f64(t.max(0.0));
                (
                    "AnalyticDebugFrame",
                    ok_json(&device.frame(&self.settings, &source, Instant::now(), wall)),
                )
            }
            _ => (
                "AnalyticNotFound",
                respond(404, "Not Found", "application/json", r#"{"error":"not found"}"#),
            ),
        }
    }

    fn vendor_route(&self, request: &Request<'_>) -> (&'static str, Vec<u8>) {
        let app = &self.settings.app;
        match request.path {
            "/axis-cgi/applications/list.cgi" => {
                let xml = format!(
                    "<reply result=\"ok\">\n <application Name=\"{app}\" NiceName=\"Traffic Analytics\" Vendor=\"Simulated\" Version=\"1.0.0\" ApplicationID=\"1\" License=\"None\" Status=\"Running\" ConfigurationPage=\"local/{app}/index.html\" VendorHomePage=\"\" LicenseName=\"\"/>\n</reply>\n"
                );
                ("VendorApplications", respond(200, "OK", "text/xml", &xml))
            }
            "/axis-cgi/applications/control.cgi" => {
                ("VendorApplicationControl", respond(200, "OK", "text/plain", "OK"))
            }
            "/axis-cgi/network_settings.cgi" | "/axis-cgi/time.cgi" | "/axis-cgi/ntp.cgi" => {
                let call: Value = serde_json::from_str(request.body.trim()).unwrap_or(Value::Null);
                let method = call.get("method").and_then(Value::as_str).unwrap_or("");
                let data = match method {
                    "getNetworkInfo" => json!({"system": {"resolver": {
                        "useDhcpResolverInfo": false, "staticNameServers": [], "staticSearchDomains": [], "staticDomainName": ""
                    }}}),
                    "getAll" => json!({"dateTime": camazotz_sim::format_utc(SystemTime::now())}),
                    "getNTPInfo" => {
                        json!({"client": {"enabled": false, "serversSource": "static", "staticServers": []}})
                    }
                    _ => json!({}),
                };
                (
                    "VendorJsonApi",
                    ok_json(&json!({"apiVersion": "1.0", "method": method, "data": data})),
                )
            }
            _ => ("NotFound", respond(404, "Not Found", "text/plain", "Not Found")),
        }
    }
}

fn lock(devices: &Mutex<HashMap<usize, Device>>) -> MutexGuard<'_, HashMap<usize, Device>> {
    devices.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn reply(name: &str, bytes: Vec<u8>) -> HookReply {
    HookReply::new(name, bytes)
}

pub(crate) fn respond(status: u16, reason: &str, content_type: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn ok_json(value: &Value) -> Vec<u8> {
    respond(200, "OK", "application/json", &value.to_string())
}

fn bad_request(message: &str) -> Vec<u8> {
    respond(
        400,
        "Bad Request",
        "application/json",
        &json!({"error": message}).to_string(),
    )
}

pub(crate) fn unauthorized() -> Vec<u8> {
    let nonce = format!("{:032x}", seed(0) as u128 * 0x9e37_79b9);
    format!(
        "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"{REALM}\", nonce=\"{nonce}\", algorithm=MD5, qop=\"auth\"\r\nContent-Type: text/plain\r\nContent-Length: 12\r\nConnection: keep-alive\r\n\r\nUnauthorized"
    )
    .into_bytes()
}

/// O pedido HTTP já separado pelo simulador.
pub(crate) struct Request<'a> {
    pub(crate) method: &'a str,
    pub(crate) path: &'a str,
    pub(crate) query: &'a str,
    head: &'a str,
    pub(crate) body: &'a str,
}

impl<'a> Request<'a> {
    pub(crate) fn parse(bytes: &'a [u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((text, ""));
        let mut start = head.lines().next()?.split(' ');
        let method = start.next()?;
        let target = start.next()?;
        let target = target
            .strip_prefix("http://")
            .and_then(|rest| rest.find('/').map(|slash| &rest[slash..]))
            .unwrap_or(target);
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        Some(Self {
            method,
            path,
            query,
            head,
            body,
        })
    }

    pub(crate) fn header(&self, name: &str) -> Option<&'a str> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    pub(crate) fn query(&self, name: &str) -> Option<&'a str> {
        self.query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == name).then_some(value)
        })
    }

    /// Digest MD5 (com ou sem `qop`) ou Basic, contra a senha configurada; o usuário é o que o cliente mandou.
    pub(crate) fn authorized(&self, password: &str) -> bool {
        let Some(header) = self.header("authorization") else {
            return false;
        };
        if let Some(encoded) = header.strip_prefix("Basic ") {
            use base64::Engine;
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(encoded.trim())
                .unwrap_or_default();
            let text = String::from_utf8_lossy(&decoded);
            return text.split_once(':').is_some_and(|(_, given)| given == password);
        }
        let Some(params) = header.strip_prefix("Digest ") else {
            return false;
        };
        let param = |name: &str| auth_param(params, name);
        let (Some(user), Some(realm), Some(nonce), Some(uri), Some(response)) = (
            param("username"),
            param("realm"),
            param("nonce"),
            param("uri"),
            param("response"),
        ) else {
            return false;
        };
        let ha1 = md5_hex(&format!("{user}:{realm}:{password}"));
        let ha2 = md5_hex(&format!("{}:{uri}", self.method));
        let expected = match (param("qop"), param("nc"), param("cnonce")) {
            (Some(qop), Some(nc), Some(cnonce)) => md5_hex(&format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}")),
            _ => md5_hex(&format!("{ha1}:{nonce}:{ha2}")),
        };
        expected.eq_ignore_ascii_case(response)
    }
}

/// Valor de um parâmetro do `Authorization: Digest`, com ou sem aspas.
fn auth_param<'h>(params: &'h str, name: &str) -> Option<&'h str> {
    let mut rest = params;
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let key = key.trim().trim_start_matches(',').trim();
        let (value, next) = if let Some(quoted) = after.trim_start().strip_prefix('"') {
            let end = quoted.find('"')?;
            (&quoted[..end], &quoted[end + 1..])
        } else {
            let end = after.find(',').unwrap_or(after.len());
            (after[..end].trim(), &after[end..])
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
        rest = next.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
    }
    None
}

fn md5_hex(text: &str) -> String {
    Md5::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Clientes abertos por broker e as partições de cada tópico.
#[derive(Default)]
struct Sinks {
    clients: HashMap<String, Arc<Client>>,
    partitions: HashMap<(String, String), Vec<Arc<PartitionClient>>>,
    failed: HashMap<String, Instant>,
}

impl Sinks {
    async fn partitions(
        &mut self,
        settings: &Settings,
        broker: &str,
        topic: &str,
    ) -> Option<Vec<Arc<PartitionClient>>> {
        let key = (broker.to_owned(), topic.to_owned());
        if let Some(found) = self.partitions.get(&key) {
            return Some(found.clone());
        }
        if self
            .failed
            .get(broker)
            .is_some_and(|when| when.elapsed() < BROKER_RETRY)
        {
            return None;
        }
        match self.open(settings, broker, topic).await {
            Ok(found) => {
                self.failed.remove(broker);
                self.partitions.insert(key, found.clone());
                Some(found)
            }
            Err(failure) => {
                eprintln!("analytic: broker {broker} topic {topic}: {failure}");
                self.clients.remove(broker);
                self.failed.insert(broker.to_owned(), Instant::now());
                None
            }
        }
    }

    async fn open(
        &mut self,
        settings: &Settings,
        broker: &str,
        topic: &str,
    ) -> Result<Vec<Arc<PartitionClient>>, String> {
        let client = match self.clients.get(broker) {
            Some(client) => client.clone(),
            None => {
                let built = tokio::time::timeout(
                    Duration::from_secs(10),
                    ClientBuilder::new(vec![broker.to_owned()])
                        .client_id("camera-analytic-sim")
                        .build(),
                )
                .await
                .map_err(|_| "connect timed out".to_owned())?
                .map_err(|failure| failure.to_string())?;
                let client = Arc::new(built);
                self.clients.insert(broker.to_owned(), client.clone());
                client
            }
        };
        let topics = client.list_topics().await.map_err(|failure| failure.to_string())?;
        let mut partitions: Vec<i32> = match topics.iter().find(|known| known.name == topic) {
            Some(known) => known.partitions.iter().copied().collect(),
            None if settings.create_topic => {
                let controller = client.controller_client().map_err(|failure| failure.to_string())?;
                controller
                    .create_topic(topic, 1, 1, 5_000)
                    .await
                    .map_err(|failure| format!("create topic: {failure}"))?;
                eprintln!("analytic: created topic {topic} on {broker}");
                vec![0]
            }
            None => return Err("topic does not exist".to_owned()),
        };
        partitions.sort_unstable();
        let mut opened = Vec::with_capacity(partitions.len());
        for partition in partitions {
            let partition_client = client
                .partition_client(topic.to_owned(), partition, UnknownTopicHandling::Retry)
                .await
                .map_err(|failure| failure.to_string())?;
            opened.push(Arc::new(partition_client));
        }
        if opened.is_empty() {
            return Err("topic has no partitions".to_owned());
        }
        eprintln!(
            "analytic: publishing to {broker} topic {topic} ({} partitions)",
            opened.len()
        );
        Ok(opened)
    }

    fn forget(&mut self, broker: &str, topic: &str) {
        self.partitions.remove(&(broker.to_owned(), topic.to_owned()));
        self.clients.remove(broker);
        self.failed.insert(broker.to_owned(), Instant::now());
    }
}

/// Frame pronto para publicar: a chave da mensagem e o JSON.
type Keyed = (String, Vec<u8>);

/// Laço do produtor: a cada intervalo, um frame de cada câmera que publica, agrupados por broker, tópico e partição.
async fn publish(settings: Arc<Settings>, devices: Arc<Mutex<HashMap<usize, Device>>>) {
    let mut ticker = tokio::time::interval(settings.frame);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut sinks = Sinks::default();
    loop {
        ticker.tick().await;
        let (now, wall) = (Instant::now(), SystemTime::now());
        let mut batches: BTreeMap<(String, String), Vec<Keyed>> = BTreeMap::new();
        {
            let mut devices = lock(&devices);
            for device in devices.values_mut() {
                if !device.producer {
                    continue;
                }
                let Some(Destination {
                    broker,
                    topic,
                    source,
                    key,
                }) = device.destination()
                else {
                    continue;
                };
                let frame = device.frame(&settings, &source, now, wall);
                batches
                    .entry((broker, topic))
                    .or_default()
                    .push((key, frame.to_string().into_bytes()));
            }
        }
        for ((broker, topic), frames) in batches {
            let Some(partitions) = sinks.partitions(&settings, &broker, &topic).await else {
                continue;
            };
            let mut by_partition: Vec<Vec<Record>> = vec![Vec::new(); partitions.len()];
            let timestamp =
                Utc.timestamp_millis_opt(wall.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64);
            let Some(timestamp) = timestamp.single() else {
                continue;
            };
            for (key, value) in frames {
                let mut hasher = DefaultHasher::new();
                key.hash(&mut hasher);
                let slot = (hasher.finish() % partitions.len() as u64) as usize;
                by_partition[slot].push(Record {
                    key: Some(key.into_bytes()),
                    value: Some(value),
                    headers: BTreeMap::new(),
                    timestamp,
                });
            }
            for (partition, records) in partitions.iter().zip(by_partition) {
                if records.is_empty() {
                    continue;
                }
                if let Err(failure) = partition.produce(records, Compression::NoCompression).await {
                    eprintln!("analytic: produce to {broker} topic {topic} failed: {failure}");
                    sinks.forget(&broker, &topic);
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            enabled: true,
            app: DEFAULT_APP.to_owned(),
            password: None,
            broker: Some(("kafka".to_owned(), 9092)),
            topic: DEFAULT_TOPIC.to_owned(),
            source_id: "cam-{i}".to_owned(),
            producer: true,
            frame: Duration::from_millis(300),
            incident_every: Some(Duration::from_millis(1)),
            incidents: vec!["stopped_flow".to_owned()],
            create_topic: true,
            state_dir: None,
            debug: false,
        }
    }

    fn at(seconds: f64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs_f64(seconds)
    }

    #[test]
    fn given_regions_when_framing_then_each_lists_the_scene_vehicles_whose_box_base_is_inside() {
        let settings = settings();
        let mut device = Device::new(&settings, 3);
        // Metade de baixo do quadro, e a mesma área só para ônibus e caminhões.
        device.regions.push(json!({
            "region_id": "low", "percent_points": [[0, 50], [100, 50], [100, 100], [0, 100]]
        }));
        device.regions.push(json!({
            "region_id": "heavy", "percent_points": [[0, 50], [100, 50], [100, 100], [0, 100]],
            "classes": ["bus", "truck"]
        }));
        assert_eq!(device.destination().map(|d| d.source), Some("cam-3".to_owned()));
        let scene = Scene::new(SceneSettings::get(), 3);
        let (mut seen, mut heavy, mut incidents) = (0, 0, 0);
        for step in 0..400u32 {
            let t = SceneSettings::get().frame_time(1_797_000_000.0 + f64::from(step) * 0.7);
            let frame = device.frame(&settings, "cam-3", Instant::now(), at(t));
            let text = frame.to_string();
            assert!(text.starts_with(r#"{"source_id":"cam-3""#), "{text}");
            assert_eq!(frame["frame_id"].as_f64(), Some((t * 1000.0).round() / 1000.0));
            let expected: Vec<(u64, [f64; 4], &str)> = scene
                .vehicles_at(t)
                .iter()
                .filter_map(|vehicle| Some((vehicle.id, scene.percent_box(vehicle)?, vehicle.class.label())))
                .filter(|(_, [_, y, _, h], _)| y + h > 50.0 && y + h < 100.0)
                .collect();
            for (position, region) in frame["regions"].as_array().unwrap().iter().enumerate() {
                let ids: Vec<u64> = frame["ids"][position]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|id| id.as_u64().unwrap())
                    .collect();
                let wanted: Vec<u64> = expected
                    .iter()
                    .filter(|(_, _, label)| region == "low" || *label == "bus" || *label == "truck")
                    .map(|(id, _, _)| *id)
                    .collect();
                assert_eq!(ids, wanted, "region {region} at {t}");
                for (index, bbox) in frame["bboxes"][position].as_array().unwrap().iter().enumerate() {
                    let b: Vec<f64> = bbox.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
                    let (_, real, _) = expected.iter().find(|(id, _, _)| *id == ids[index]).unwrap();
                    assert!(
                        b.iter().zip(real).all(|(a, r)| (a - r).abs() <= 0.006),
                        "{b:?} vs {real:?}"
                    );
                    assert!(b[0] + b[2] <= 100.01 && b[1] + b[3] <= 100.01, "{b:?}");
                }
                if region == "heavy" {
                    heavy += ids.len();
                } else {
                    seen += ids.len();
                }
                incidents += frame["obj_incidents"][position]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|entry| *entry == "stopped_flow")
                    .count();
            }
        }
        assert!(
            seen > 0 && heavy > 0 && incidents > 0,
            "seen {seen} heavy {heavy} incidents {incidents}"
        );
    }

    #[test]
    fn given_the_ptz_away_from_the_origin_when_framing_then_no_vehicle_is_published() {
        use crate::hooks::ptz::Command;
        let settings = settings();
        let mut device = Device::new(&settings, 41);
        device.regions.push(json!({
            "region_id": "low", "percent_points": [[0, 50], [100, 50], [100, 100], [0, 100]]
        }));
        let start = 1_797_000_000.0;
        let move_to = |pan: f64| Command::Absolute {
            target: [Some(pan), None, None],
            speed: [1.0; 3],
        };
        Ptz::global().command(41, start + 60.0, move_to(15.0));
        Ptz::global().command(41, start + 120.0, move_to(0.0));
        let count = |from: f64, to: f64, device: &mut Device| {
            (0..200u32)
                .map(|step| SceneSettings::get().frame_time(from + (to - from) * f64::from(step) / 200.0))
                .map(|t| device.frame(&settings, "cam-41", Instant::now(), at(t)))
                .map(|frame| frame["regions"].as_array().map_or(0, Vec::len))
                .sum::<usize>()
        };
        assert!(count(start, start + 59.0, &mut device) > 0);
        assert_eq!(count(start + 61.0, start + 119.0, &mut device), 0);
        assert!(count(start + 121.0, start + 180.0, &mut device) > 0);
    }

    #[test]
    fn given_a_state_dir_when_saving_and_restoring_then_config_regions_and_producer_survive() {
        let dir = std::env::temp_dir().join(format!("analytic-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = Settings {
            state_dir: Some(dir.clone()),
            ..settings()
        };
        let path = state_path(&settings, 7).unwrap();
        assert_eq!(path, dir.join("analytic-7.json"));
        let mut device = Device::new(&settings, 7);
        device.config.insert("kafka_broker_ip".to_owned(), json!("10.0.0.9"));
        device
            .regions
            .push(json!({"region_id": "r1", "percent_points": [[0, 0], [1, 0], [1, 1]]}));
        device.producer = false;
        device.next_region = 2;
        device.save(&path).unwrap();
        assert!(!dir.join(".analytic-7.json.tmp").exists());
        let restored = Device::restored(&settings, 7);
        assert_eq!(restored.state(), device.state());
        let preloaded = preload(&settings);
        assert_eq!(preloaded.keys().copied().collect::<Vec<_>>(), vec![7]);
        assert!(!preloaded[&7].producer);
        // Sem arquivo, a câmera nasce com a configuração do ambiente.
        assert!(Device::restored(&settings, 8).producer);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn given_a_digest_from_the_client_when_checking_then_the_right_password_passes() {
        let (user, realm, nonce, uri, cnonce) = ("root", REALM, "abc", "/local/x/api/config", "xyz");
        let ha1 = md5_hex(&format!("{user}:{realm}:sim"));
        let ha2 = md5_hex(&format!("GET:{uri}"));
        let response = md5_hex(&format!("{ha1}:{nonce}:00000001:{cnonce}:auth:{ha2}"));
        let raw = format!(
            "GET {uri} HTTP/1.1\r\nAuthorization: Digest username=\"{user}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", qop=auth, nc=00000001, cnonce=\"{cnonce}\", response=\"{response}\"\r\n\r\n"
        );
        let request = Request::parse(raw.as_bytes()).unwrap();
        assert!(request.authorized("sim"));
        assert!(!request.authorized("other"));
    }

    #[test]
    fn given_a_point_when_testing_the_polygon_then_inside_and_outside_differ() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert!(contains(&square, 5.0, 5.0));
        assert!(!contains(&square, 15.0, 5.0));
    }
}
