//! Tráfego gravado no SUMO (`tools/sumo/gravar.py`) tocado em laço no lugar da via sintética da cena.
//!
//! O arquivo `.camrec` traz a posição de cada veículo a cada `step` segundos, o tipo dele, a linha do tempo dos
//! semáforos e os pontos de câmera. A cena (`scene.rs`) lê a gravação no instante `t mod duração`: a mesma gravação e o
//! mesmo instante dão sempre os mesmos veículos, então vídeo, caixas e placas continuam casados como na via sintética,
//! e o mesmo veículo (com a mesma placa) passa por todas as câmeras que tocam o arquivo.
//!
//! Formato: `CAMREC1\n`, o tamanho do cabeçalho JSON (u32), o cabeçalho, o número de quadros (u32) e, por quadro, o
//! número de posições (u32) e cada posição como índice do veículo (u32), x, y, rumo e velocidade (f32). Tudo little
//! endian. x e y em metros na rede do SUMO, o ponto é o meio do para-choque da frente; o rumo em graus de navegação
//! (0 é o norte, cresce no sentido horário); a velocidade em m/s.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;

use crate::hooks::ground::{NetLane, Network};
use crate::hooks::props::Kind as FixtureKind;
use crate::hooks::scene::{Class, Light};

const MAGIC: &[u8] = b"CAMREC1\n";

/// Laço de uma gravação no id do veículo: id = volta × `LAP_IDS` + índice. Uma gravação não chega perto de dez
/// milhões de veículos.
const LAP_IDS: u64 = 10_000_000;

/// Tipo de veículo da gravação: a classe que o analítico publica e o tamanho, em metros.
#[derive(Debug, Clone, PartialEq)]
pub struct Kind {
    pub class: Class,
    pub length: f64,
    pub width: f64,
    pub height: f64,
}

/// Uma posição gravada: índice do veículo, ponto da frente, rumo (graus de navegação) e velocidade (m/s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub index: u32,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub speed: f64,
}

/// Ponto de câmera da gravação, com o que a cena precisa para desenhar a via no lugar da rede: faixas de cada
/// sentido, o meio do cruzamento à frente e as faixas da transversal, e o semáforo de cada rua.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub name: String,
    pub x: f64,
    pub y: f64,
    /// Rumo do eixo da câmera, em graus de navegação.
    pub heading: f64,
    pub lanes_out: usize,
    pub lanes_in: usize,
    /// Distância do meio do cruzamento, em metros; `None` sem transversal.
    pub cross_at: Option<f64>,
    pub cross_lanes: usize,
    pub signal_main: Option<usize>,
    pub signal_cross: Option<usize>,
}

impl View {
    /// O ponto (`x`, `y`) da rede no referencial da câmera: lateral (positiva à direita) e distância à frente.
    pub fn to_camera(&self, x: f64, y: f64) -> (f64, f64) {
        let (sin, cos) = self.heading.to_radians().sin_cos();
        let (dx, dy) = (x - self.x, y - self.y);
        (dx * cos - dy * sin, dx * sin + dy * cos)
    }

    /// Rumo `angle` em relação ao eixo da câmera, de -180 a 180 (positivo: para a direita do quadro).
    pub fn relative(&self, angle: f64) -> f64 {
        (angle - self.heading + 180.0).rem_euclid(360.0) - 180.0
    }
}

/// Um objeto fixo da gravação, em metros da rede: `heading` é o rumo do trânsito da rua ao lado (o objeto fica à
/// direita dele).
#[derive(Debug, Clone)]
pub struct Fixture {
    pub kind: FixtureKind,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub height: f64,
    pub heading: f64,
}

#[derive(Debug)]
pub struct Recording {
    step: f64,
    duration: f64,
    pub salt: u64,
    kinds: Vec<Kind>,
    /// Tipo de cada veículo (índice em `kinds`).
    vehicles: Vec<usize>,
    /// Posições de cada quadro, ordenadas pelo índice do veículo, na precisão do arquivo (metade da memória).
    frames: Vec<Vec<Stored>>,
    /// Mudanças de cada semáforo: (segundos desde o início, cor), em ordem.
    signals: Vec<Vec<(f64, Light)>>,
    pub views: Vec<View>,
    /// Faixas e cruzamentos da rede gravada, para o chão da cena (`ground.rs`).
    pub network: Network,
    /// Prédios, casas, postes, árvores e placas que o gravador espalhou na beira das ruas.
    pub fixtures: Vec<Fixture>,
}

impl Recording {
    /// A gravação do arquivo `path`, lida uma vez por processo; `None` (com o motivo no log, uma vez) se não abrir.
    pub fn load(path: &str) -> Option<Arc<Recording>> {
        type Cache = Mutex<HashMap<String, Option<Arc<Recording>>>>;
        static CACHE: OnceLock<Cache> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(Cache::default)
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        cache
            .entry(path.to_owned())
            .or_insert_with(|| {
                let read = std::fs::read(path).map_err(|failure| failure.to_string());
                match read.and_then(|bytes| Recording::parse(&bytes)) {
                    Ok(recording) => {
                        eprintln!(
                            "scene: recording {path}: {:.0} s, {} vehicles, {} views",
                            recording.duration,
                            recording.vehicles.len(),
                            recording.views.len()
                        );
                        Some(Arc::new(recording))
                    }
                    Err(failure) => {
                        eprintln!("scene: CAMERA_SCENE_RECORDING={path} ignored: {failure}");
                        None
                    }
                }
            })
            .clone()
    }

    pub fn parse(bytes: &[u8]) -> Result<Recording, String> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(MAGIC.len())? != MAGIC {
            return Err("not a .camrec file".into());
        }
        let size = reader.u32()? as usize;
        let header: Value =
            serde_json::from_slice(reader.take(size)?).map_err(|failure| format!("invalid header: {failure}"))?;
        let number = |value: &Value, name: &str| value.get(name).and_then(Value::as_f64);
        let count = |value: &Value, name: &str| number(value, name).map_or(0, |n| n.max(0.0) as usize);
        let index = |value: &Value, name: &str| value.get(name).and_then(Value::as_u64).map(|n| n as usize);
        let list = |name: &str| {
            header
                .get(name)
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
        };
        let step = number(&header, "step")
            .filter(|step| *step > 0.0)
            .ok_or("header without step")?;
        let kinds = list("types")
            .iter()
            .map(|kind| Kind {
                class: match kind.get("label").and_then(Value::as_str) {
                    Some("motorcycle") => Class::Motorcycle,
                    Some("bus") => Class::Bus,
                    Some("truck") => Class::Truck,
                    _ => Class::Car,
                },
                length: number(kind, "length").unwrap_or(4.5),
                width: number(kind, "width").unwrap_or(1.8),
                height: number(kind, "height").unwrap_or(1.5),
            })
            .collect::<Vec<_>>();
        if kinds.is_empty() {
            return Err("header without vehicle types".into());
        }
        let vehicles = list("vehicles")
            .iter()
            .map(|kind| kind.as_u64().map_or(0, |kind| kind as usize).min(kinds.len() - 1))
            .collect::<Vec<_>>();
        let signals = list("signals")
            .iter()
            .map(|signal| {
                let changes = signal
                    .get("changes")
                    .and_then(Value::as_array)
                    .map_or(&[][..], Vec::as_slice);
                changes
                    .iter()
                    .filter_map(|change| {
                        let time = change.get(0)?.as_f64()?;
                        let light = match change.get(1)?.as_str()? {
                            "G" | "g" => Light::Green,
                            "y" | "Y" => Light::Yellow,
                            _ => Light::Red,
                        };
                        Some((time, light))
                    })
                    .collect()
            })
            .collect::<Vec<Vec<_>>>();
        let signal = |view: &Value, name: &str| index(view, name).filter(|&at| at < signals.len());
        let views = list("views")
            .iter()
            .enumerate()
            .map(|(number_of, view)| {
                let cross_lanes = count(view, "cross_lanes");
                let cross_at = match (number(view, "cross_near"), number(view, "cross_far")) {
                    (Some(near), Some(far)) if cross_lanes > 0 => Some((near + far) / 2.0),
                    _ => None,
                };
                View {
                    name: view
                        .get("name")
                        .and_then(Value::as_str)
                        .map_or_else(|| format!("cam-{:02}", number_of + 1), str::to_owned),
                    x: number(view, "x").unwrap_or(0.0),
                    y: number(view, "y").unwrap_or(0.0),
                    heading: number(view, "heading").unwrap_or(0.0),
                    lanes_out: count(view, "lanes_out").max(1),
                    lanes_in: count(view, "lanes_in"),
                    cross_at,
                    cross_lanes,
                    signal_main: signal(view, "signal_main"),
                    signal_cross: signal(view, "signal_cross"),
                }
            })
            .collect::<Vec<_>>();
        let point = |value: &Value| Some((value.get(0)?.as_f64()?, value.get(1)?.as_f64()?));
        let polyline = |value: Option<&Value>| {
            value
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |points| points.iter().filter_map(point).collect::<Vec<_>>())
        };
        let flag = |value: &Value, name: &str| value.get(name).and_then(Value::as_bool).unwrap_or(false);
        let network = Network {
            lanes: list("lanes")
                .iter()
                .map(|lane| NetLane {
                    shape: polyline(lane.get("shape")),
                    width: number(lane, "width").filter(|width| *width > 0.0).unwrap_or(3.2),
                    index: count(lane, "index"),
                    count: count(lane, "count").max(1),
                    opposite: flag(lane, "opposite"),
                    signal: flag(lane, "signal"),
                })
                .filter(|lane| lane.shape.len() >= 2)
                .collect(),
            junctions: list("junctions")
                .iter()
                .map(|polygon| polyline(Some(polygon)))
                .filter(|polygon| polygon.len() >= 3)
                .collect(),
        };
        let fixtures = list("props")
            .iter()
            .filter_map(|item| {
                let kind = match item.get("k")?.as_str()? {
                    "b" => FixtureKind::Building,
                    "h" => FixtureKind::House,
                    "p" => FixtureKind::Light,
                    "t" => FixtureKind::Tree,
                    "s" => FixtureKind::Sign,
                    _ => return None,
                };
                Some(Fixture {
                    kind,
                    x: number(item, "x")?,
                    y: number(item, "y")?,
                    size: number(item, "s").unwrap_or(1.0).max(0.2),
                    height: number(item, "h").unwrap_or(3.0).max(0.5),
                    heading: number(item, "f").unwrap_or(0.0),
                })
            })
            .collect();
        let frame_count = reader.u32()? as usize;
        let mut frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            let samples = reader.u32()? as usize;
            let mut frame = Vec::with_capacity(samples);
            for _ in 0..samples {
                let index = reader.u32()?;
                let [x, y, angle, speed] = [reader.f32()?, reader.f32()?, reader.f32()?, reader.f32()?];
                if (index as usize) < vehicles.len() {
                    frame.push(Stored {
                        index,
                        x,
                        y,
                        angle,
                        speed,
                    });
                }
            }
            frame.sort_by_key(|sample| sample.index);
            frames.push(frame);
        }
        if frames.is_empty() {
            return Err("no frames".into());
        }
        Ok(Recording {
            step,
            duration: frames.len() as f64 * step,
            salt: header.get("salt").and_then(Value::as_u64).unwrap_or(0),
            kinds,
            vehicles,
            frames,
            signals,
            views,
            network,
            fixtures,
        })
    }

    /// O ponto de câmera pedido por nome (`cam-03`) ou número (`3`, a partir de 1); sem pedido, o da instância.
    pub fn view_for(&self, wanted: Option<&str>, instance: usize) -> Option<&View> {
        if self.views.is_empty() {
            return None;
        }
        match wanted.map(str::trim) {
            Some(wanted) => self
                .views
                .iter()
                .find(|view| view.name.eq_ignore_ascii_case(wanted))
                .or_else(|| {
                    let number = wanted.parse::<usize>().ok()?;
                    self.views.get(number.checked_sub(1)?)
                }),
            None => self.views.get(instance.saturating_sub(1) % self.views.len()),
        }
    }

    /// Volta e instante dentro da gravação para `t` (segundos desde a época).
    fn lap(&self, t: f64) -> (u64, f64) {
        let lap = (t / self.duration).floor();
        (lap.max(0.0) as u64, t - lap * self.duration)
    }

    /// Os veículos da gravação no instante `t`: id estável (o mesmo em toda câmera), tipo e posição, interpolada
    /// entre os dois quadros gravados em volta de `t`.
    pub fn vehicles_at(&self, t: f64) -> Vec<(u64, &Kind, Sample)> {
        let (lap, time) = self.lap(t);
        let at = ((time / self.step).floor() as usize).min(self.frames.len() - 1);
        let fraction = ((time - at as f64 * self.step) / self.step).clamp(0.0, 1.0);
        let next = self.frames.get(at + 1);
        self.frames[at]
            .iter()
            .map(|stored| {
                let sample = stored.sample();
                let later = next.and_then(|frame| {
                    frame
                        .binary_search_by_key(&stored.index, |other| other.index)
                        .ok()
                        .map(|found| frame[found].sample())
                });
                let position = match later {
                    Some(later) => Sample {
                        index: sample.index,
                        x: sample.x + (later.x - sample.x) * fraction,
                        y: sample.y + (later.y - sample.y) * fraction,
                        angle: sample.angle
                            + ((later.angle - sample.angle + 180.0).rem_euclid(360.0) - 180.0) * fraction,
                        speed: sample.speed + (later.speed - sample.speed) * fraction,
                    },
                    // Sai da rede no próximo quadro: segue em frente no rumo e na velocidade que tinha.
                    None => {
                        let (sin, cos) = sample.angle.to_radians().sin_cos();
                        let moved = sample.speed * fraction * self.step;
                        Sample {
                            x: sample.x + sin * moved,
                            y: sample.y + cos * moved,
                            ..sample
                        }
                    }
                };
                let kind = &self.kinds[self.vehicles[sample.index as usize]];
                (lap * LAP_IDS + u64::from(sample.index), kind, position)
            })
            .collect()
    }

    /// Cor do semáforo `signal` no instante `t`.
    pub fn light(&self, signal: usize, t: f64) -> Light {
        let (_, time) = self.lap(t);
        let changes = &self.signals[signal];
        let after = changes.partition_point(|(at, _)| *at <= time);
        match after {
            0 => changes.last().map_or(Light::Green, |(_, light)| *light),
            n => changes[n - 1].1,
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(size)
            .filter(|end| *end <= self.bytes.len())
            .ok_or("file cut short")?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "file cut short")?,
        ))
    }

    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "file cut short")?,
        ))
    }
}

/// Uma posição como vem do arquivo: 20 bytes em vez dos 40 de `Sample`.
#[derive(Debug, Clone, Copy)]
struct Stored {
    index: u32,
    x: f32,
    y: f32,
    angle: f32,
    speed: f32,
}

impl Stored {
    fn sample(self) -> Sample {
        Sample {
            index: self.index,
            x: f64::from(self.x),
            y: f64::from(self.y),
            angle: f64::from(self.angle),
            speed: f64::from(self.speed),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Gravação mínima: uma câmera em (0, 0) olhando para o norte, um carro que se afasta pela faixa da direita e
    /// uma moto que cruza para a direita, dois quadros de 0,5 s e um semáforo que abre aos 0,5 s.
    pub fn sample_bytes() -> Vec<u8> {
        let header = serde_json::json!({
            "version": 1, "step": 0.5, "duration": 1.0, "salt": 7,
            "types": [
                {"name": "sedan", "label": "car", "length": 4.6, "width": 1.78, "height": 1.45},
                {"name": "moto", "label": "motorcycle", "length": 2.1, "width": 0.8, "height": 1.4},
            ],
            "vehicles": [0, 1],
            "signals": [{"changes": [[0.0, "r"], [0.5, "G"]]}],
            "views": [{"name": "cam-01", "x": 0.0, "y": 0.0, "heading": 0.0, "lanes_out": 2, "lanes_in": 2,
                       "cross_near": 53.0, "cross_far": 75.0, "cross_lanes": 4, "signal_main": 0}],
        });
        let encoded = serde_json::to_vec(&header).unwrap();
        let mut bytes = MAGIC.to_vec();
        bytes.extend((encoded.len() as u32).to_le_bytes());
        bytes.extend(encoded);
        let frames: [&[(u32, [f32; 4])]; 2] = [
            &[(1, [-20.0, 64.0, 90.0, 10.0]), (0, [1.75, 30.0, 0.0, 10.0])],
            &[(0, [1.75, 35.0, 0.0, 10.0]), (1, [-15.0, 64.0, 90.0, 10.0])],
        ];
        bytes.extend((frames.len() as u32).to_le_bytes());
        for frame in frames {
            bytes.extend((frame.len() as u32).to_le_bytes());
            for (index, values) in frame {
                bytes.extend(index.to_le_bytes());
                for value in values {
                    bytes.extend(value.to_le_bytes());
                }
            }
        }
        bytes
    }

    #[test]
    fn reads_the_file_and_interpolates_between_frames() {
        let recording = Recording::parse(&sample_bytes()).unwrap();
        assert_eq!(recording.duration, 1.0);
        let view = recording.view_for(None, 1).unwrap();
        assert_eq!(view.cross_at, Some(64.0));
        assert_eq!(recording.view_for(Some("1"), 5), Some(view));
        assert_eq!(recording.view_for(Some("CAM-01"), 5), Some(view));
        let found = recording.vehicles_at(0.25);
        let car = found.iter().find(|(_, kind, _)| kind.class == Class::Car).unwrap();
        assert!((car.2.y - 32.5).abs() < 1e-6);
        // A segunda volta repete as posições com outros ids.
        let again = recording.vehicles_at(1.25);
        assert_eq!(again.len(), found.len());
        assert_eq!(again[0].0, found[0].0 + LAP_IDS);
        assert_eq!(again[0].2, found[0].2);
    }

    #[test]
    fn a_vehicle_leaving_keeps_going_and_the_signal_follows_its_timeline() {
        let recording = Recording::parse(&sample_bytes()).unwrap();
        let last = recording.vehicles_at(0.75);
        let car = last.iter().find(|(_, kind, _)| kind.class == Class::Car).unwrap();
        assert!((car.2.y - 37.5).abs() < 1e-4);
        assert_eq!(recording.light(0, 0.2), Light::Red);
        assert_eq!(recording.light(0, 0.7), Light::Green);
        assert_eq!(recording.light(0, 1.2), Light::Red);
    }

    #[test]
    fn camera_frame_puts_the_right_side_positive() {
        let view = View {
            name: "east".into(),
            x: 10.0,
            y: 0.0,
            heading: 90.0,
            lanes_out: 1,
            lanes_in: 1,
            cross_at: None,
            cross_lanes: 0,
            signal_main: None,
            signal_cross: None,
        };
        let (u, d) = view.to_camera(30.0, -2.0);
        assert!((u - 2.0).abs() < 1e-9 && (d - 20.0).abs() < 1e-9);
        assert!((view.relative(180.0) - 90.0).abs() < 1e-9);
        assert!((view.relative(0.0) + 90.0).abs() < 1e-9);
    }

    #[test]
    fn rejects_files_that_are_not_recordings() {
        assert!(Recording::parse(b"hello").is_err());
        let mut cut = sample_bytes();
        cut.truncate(cut.len() - 3);
        assert!(Recording::parse(&cut).is_err());
    }
}
