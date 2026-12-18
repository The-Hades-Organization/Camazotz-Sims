//! Detectores sintéticos com passagens coerentes com as cores dos grupos (modelo de tráfego da v0.4.1-dev) e as
//! leituras no formato medido (BEHAVIOR.md §6).
//!
//! Cada detector configurado (`CFG.T != 0`) é ligado a um grupo semafórico: o N-ésimo grupo de detectores configurado
//! (`/DetectorGroups`) alimenta o N-ésimo grupo do VC1, em rodízio; um detector fora de grupo segue o slot. A presença
//! numa amostra de 100 ms é função pura do tempo, da instância e da cor do grupo naquele instante (a linha do tempo de
//! cores vem do motor, [`crate::engine::Timeline`]):
//!
//! - verde: fluxo livre, um veículo por janela de 2 s com probabilidade 0,55 × escala, ocupando o laço 0,4 s;
//! - vermelho: fila, o laço fica ocupado em blocos de 5 s com probabilidade 0,65 × escala;
//! - amarelo, piscante ou apagado: tráfego esparso (0,3 × escala por janela de 2 s);
//! - pedestre e botoeira (`T` 1 e 3): acionamentos curtos, 0,06 × escala por bloco de 5 s.
//!
//! A escala é `CTL_TRAFFIC_SCALE` (0 desliga as passagens). Um detector de `CTL_FAULTS=detector:<n>` não detecta e
//! aparece em falha.

use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::device::Cx;
use crate::dynamic::{DETECTORS, DETECTORS_UP_MS, PER_SLOT, SLOTS, configured, mix};
use crate::engine::plan::{self, OFF, ON};
use crate::engine::{SIGNAL_GROUPS, Timeline, used_groups};

/// Ticks por segundo (`Defines.Detectors.UpdateFreq`).
const TICK_MS: i64 = 100;
/// Quanto da linha do tempo de cores a leitura precisa: 60 s de histórico de presença, 400 amostras cruas e 12 blocos de
/// 5 s agregados, com folga.
const WINDOW_MS: i64 = 62_000;
/// `PT`/`NT` contam no máximo isto para trás (r4: `NT` chegou a 470).
const RUN_CAP: i64 = 600;
/// Amostras cruas guardadas no máximo (`RawSnapshot.Max`).
const RAW_MAX: i64 = 400;
/// A máscara de saúde é repetida a cada tantas amostras (`HealthSnapshot.UpdatesBetweenSamples`).
const HEALTH_EVERY: i64 = 50;
/// Amostras por instantâneo agregado (`AggregateSnapshot.Samples`) e quantos instantâneos (`Max`).
const BLOCK: i64 = 50;
const SNAPSHOTS: i64 = 12;

/// Um detector configurado.
#[derive(Debug, Clone, Copy)]
struct Detector {
    /// (slot − 1) × 8 + (canal − 1).
    position: usize,
    kind: i64,
    group: usize,
    faulty: bool,
}

/// Cor do grupo do ponto de vista do tráfego.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Green,
    Red,
    Other,
}

/// O modelo de tráfego de uma instância num pedido.
pub struct Traffic {
    detectors: Vec<Detector>,
    configured: [bool; DETECTORS],
    kinds: [i64; DETECTORS],
    timeline: Timeline,
    pedestrian: [bool; SIGNAL_GROUPS],
    seed: u64,
    scale: f64,
    boot_ms: i64,
    /// Tick corrente, contado do boot.
    now: i64,
}

impl Traffic {
    /// Lê a configuração dos detectores e as cores do último minuto da instância.
    pub fn new(cx: &mut Cx<'_>) -> Self {
        let shared = cx.shared;
        let from = cx.host_ms - WINDOW_MS;
        let timeline = shared.engine.timeline(cx, from);
        let doc = cx.doc("/DetectorConfigs/Detectors");
        let configured = configured(doc.as_ref().map(|d| &d.value));
        let mut kinds = [0; DETECTORS];
        if let Some(list) = doc.as_ref().and_then(|d| d.value.as_array()) {
            for (slot, item) in kinds.iter_mut().zip(list) {
                *slot = item.pointer("/CFG/T").and_then(Value::as_i64).unwrap_or(0);
            }
        }
        let vc1: Vec<usize> = {
            let used = used_groups(cx, 1);
            let list: Vec<usize> = (0..SIGNAL_GROUPS).filter(|g| used[*g]).collect();
            if list.is_empty() { vec![0] } else { list }
        };
        let assignment = group_assignment(cx, &vc1);
        let faults = &shared.config.faults;
        let detectors = (0..DETECTORS)
            .filter(|i| configured[*i])
            .map(|position| Detector {
                position,
                kind: kinds[position],
                group: assignment[position].unwrap_or(vc1[(position / PER_SLOT) % vc1.len()]),
                faulty: faults.detector(position),
            })
            .collect();
        let mut pedestrian = [false; SIGNAL_GROUPS];
        if let Some(groups) = cx.doc("/CriticalConfig/SignalGroups")
            && let Some(list) = groups.value.as_array()
        {
            for (slot, group) in pedestrian.iter_mut().zip(list) {
                *slot = group.get("GroupType").and_then(Value::as_i64) == Some(1);
            }
        }
        Self {
            detectors,
            configured,
            kinds,
            timeline,
            pedestrian,
            seed: cx.inst.seed,
            scale: shared.config.traffic_scale,
            boot_ms: shared.boot_ms,
            now: cx.elapsed_ms().div_euclid(TICK_MS),
        }
    }

    fn up(tick: i64) -> bool {
        tick * TICK_MS >= DETECTORS_UP_MS
    }

    fn flow(&self, group: usize, tick: i64) -> Flow {
        let code = self.timeline.code(group, self.boot_ms + tick * TICK_MS + TICK_MS / 2);
        let levels = plan::lamp_levels(code, self.pedestrian[group]);
        if levels[2] == ON {
            Flow::Green
        } else if levels[0] == ON && levels[1] == OFF && levels[2] == OFF {
            Flow::Red
        } else {
            Flow::Other
        }
    }

    fn hash(&self, position: usize, window: i64, salt: u64) -> u64 {
        mix(self.seed
            ^ (position as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (window as u64).rotate_left(21)
            ^ salt << 60)
    }

    /// O laço está ocupado na amostra `tick`?
    fn present(&self, d: &Detector, tick: i64) -> bool {
        if d.faulty || !Self::up(tick) {
            return false;
        }
        let threshold = |base: f64| (base * self.scale * 1000.0) as u64;
        if d.kind == 1 || d.kind == 3 {
            let block = tick.div_euclid(50);
            return self.hash(d.position, block, 3) % 1000 < threshold(0.06) && tick.rem_euclid(50) < 8;
        }
        match self.flow(d.group, tick) {
            Flow::Red => self.hash(d.position, tick.div_euclid(50), 2) % 1000 < threshold(0.65),
            flow => {
                let h = self.hash(d.position, tick.div_euclid(20), 1);
                let base = if flow == Flow::Green { 0.55 } else { 0.3 };
                let start = ((h >> 20) % 16) as i64;
                let at = tick.rem_euclid(20);
                h % 1000 < threshold(base) && at >= start && at < start + 4
            }
        }
    }

    fn detector(&self, position: usize) -> Option<&Detector> {
        self.detectors.iter().find(|d| d.position == position)
    }

    /// `GET /DetectorStates` (§6): `S`/`C` preenchidos depois de cerca de 5 s; nos configurados `LS 1`, `CS` ocupado,
    /// `PT` ticks de presença e `NT` ticks desde a última presença. Detector em falha injetada: `CS 4`, `FS 1`.
    pub fn states(&self) -> Value {
        let up = Self::up(self.now);
        let list: Vec<Value> = (0..DETECTORS)
            .map(|i| {
                let (s, c) = if up {
                    (i / PER_SLOT + 1, i % PER_SLOT + 1)
                } else {
                    (0, 0)
                };
                let st = match self.detector(i).filter(|_| up) {
                    Some(d) if d.faulty => json!({"CS": 4, "LS": 0, "FS": 1, "PT": 0, "NT": 0}),
                    Some(d) => {
                        let current = self.present(d, self.now);
                        let mut run = 1;
                        while run < RUN_CAP && self.present(d, self.now - run) == current {
                            run += 1;
                        }
                        let (pt, nt) = if current { (run, 0) } else { (0, run) };
                        json!({"CS": i64::from(current), "LS": 1, "FS": 0, "PT": pt, "NT": nt})
                    }
                    None => json!({"CS": 0, "LS": 0, "FS": 0, "PT": 0, "NT": 0}),
                };
                json!({"S": s, "C": c, "ST": st})
            })
            .collect();
        Value::Array(list)
    }

    /// Bits dos canais ocupados de um slot (bit 0 = canal 1).
    fn slot_bits(&self, slot: usize, tick: i64) -> u8 {
        self.detectors
            .iter()
            .filter(|d| d.position / PER_SLOT == slot && self.present(d, tick))
            .fold(0, |bits, d| bits | 1 << (d.position % PER_SLOT))
    }

    /// `GET /RealTime/Detectors` (§6): `Connected` 255 nos slots com canal configurado depois de cerca de 5 s, `State`
    /// a máscara dos canais ocupados.
    pub fn realtime(&self) -> Value {
        let up = Self::up(self.now);
        let list: Vec<Value> = (0..SLOTS)
            .map(|slot| {
                let used = self.configured[slot * PER_SLOT..(slot + 1) * PER_SLOT]
                    .iter()
                    .any(|c| *c);
                let connected = if up && used { 255 } else { 0 };
                let state = if connected == 255 {
                    self.slot_bits(slot, self.now)
                } else {
                    0
                };
                json!({"Slot": slot + 1, "Connected": connected, "State": state})
            })
            .collect();
        Value::Array(list)
    }

    /// Máscara de saúde: `1` nos configurados, `F` nos em falha injetada, `0` no resto (r2#11).
    fn health(&self) -> String {
        (0..DETECTORS)
            .map(|i| match self.detector(i) {
                Some(d) if d.faulty => 'F',
                Some(_) => '1',
                None => '0',
            })
            .collect()
    }

    /// `v=1;t=<utc>;n=<k>;h=<máscara>;` e as amostras `from..=to` (2 dígitos hexadecimais por slot), com a máscara
    /// repetida a cada [`HEALTH_EVERY`] amostras.
    fn raw_text(&self, utc: i64, from: i64, to: i64) -> String {
        let mask = self.health();
        let count = (to - from + 1).max(0);
        let mut text = String::with_capacity(32 + mask.len() * 2 + usize::try_from(count).unwrap_or(0) * 13);
        let _ = write!(text, "v=1;t={utc};n={count};h={mask};");
        for tick in from..=to {
            if tick != from && tick % HEALTH_EVERY == 0 {
                let _ = write!(text, "h={mask};");
            }
            for slot in 0..SLOTS {
                let _ = write!(text, "{:02x}", self.slot_bits(slot, tick));
            }
            text.push(';');
        }
        text
    }

    /// `GET /DetectorRaw/latest`: as amostras a 10 Hz desde a leitura anterior, no máximo 400 (a leitura as consome; a
    /// semântica exata não foi observada, §10 gap 11). `last` guarda até onde a instância já leu.
    pub fn raw_latest(&self, utc: i64, last: &mut Option<i64>) -> Value {
        let now = self.now.max(0);
        let from = last.map_or(0, |t| t + 1).max(now - RAW_MAX + 1).max(0);
        *last = Some(now);
        json!({"latest": self.raw_text(utc, from, now)})
    }

    /// `GET /DetectorRaw/{5s,10s,30s}` (`CTL_EXTRA_ROUTES`, v0.4.1-dev): a janela pedida, sem consumir.
    pub fn raw_window(&self, utc: i64, seconds: i64) -> String {
        let now = self.now.max(0);
        self.raw_text(utc, (now - (seconds * 10).min(RAW_MAX) + 1).max(0), now)
    }

    /// `GET /DetectorData` (`CTL_EXTRA_ROUTES`, v0.4.1-dev): 12 instantâneos de 5 s, do mais novo ao mais antigo, com a
    /// contagem de veículos (`VC`) e a ocupação em % (`OR`) de cada detector. O dispositivo de referência devolveu
    /// tudo zero (r2#10), que é o que sai sem a opção.
    pub fn data(&self) -> Value {
        let boot_s = self.boot_ms.div_euclid(1000);
        let newest = self.now.div_euclid(BLOCK) - 1;
        let snapshots: Vec<Value> = (0..SNAPSHOTS)
            .map(|back| {
                let block = newest - back;
                let first = block * BLOCK;
                let detail: Vec<Value> = (0..DETECTORS)
                    .map(|i| {
                        let Some(d) = self.detector(i) else {
                            return json!({"T": self.kinds[i], "VC": 0, "OR": 0});
                        };
                        let (mut count, mut occupied) = (0, 0);
                        let mut before = self.present(d, first - 1);
                        for tick in first..first + BLOCK {
                            let now = self.present(d, tick);
                            occupied += i64::from(now);
                            count += i64::from(now && !before);
                            before = now;
                        }
                        json!({"T": d.kind, "VC": count, "OR": occupied * 100 / BLOCK})
                    })
                    .collect();
                json!({"Id": block.max(0), "Ts": boot_s + (first + BLOCK) / 10, "TD": detail})
            })
            .collect();
        json!({"RP": 10, "S": SLOTS, "C": PER_SLOT, "TS": snapshots})
    }
}

/// Grupo semafórico de cada detector, pelos grupos de detectores configurados (`Id > 0`), em rodízio sobre `groups`.
fn group_assignment(cx: &Cx<'_>, groups: &[usize]) -> [Option<usize>; DETECTORS] {
    let mut out = [None; DETECTORS];
    let mut index = 0;
    for id in 1..=99 {
        let Some(doc) = cx.doc(&format!("/DetectorGroups/{id}")) else {
            continue;
        };
        if doc.value.get("Id").and_then(Value::as_i64).unwrap_or(0) <= 0 {
            continue;
        }
        let signal_group = groups[index % groups.len()];
        index += 1;
        for member in doc
            .value
            .get("Detectors")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let slot = member.get("S").and_then(Value::as_i64).unwrap_or(0);
            let channel = member.get("C").and_then(Value::as_i64).unwrap_or(0);
            if (1..=SLOTS as i64).contains(&slot) && (1..=PER_SLOT as i64).contains(&channel) {
                let position = usize::try_from((slot - 1) * PER_SLOT as i64 + channel - 1).unwrap_or(0);
                if out[position].is_none() {
                    out[position] = Some(signal_group);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::plan::{GREEN, RED, YELLOW};

    const BOOT: i64 = 1_800_000_000_000;

    /// Grupo 1 num ciclo de 34 s (verde 12, amarelo 4, vermelho 18) por 10 minutos.
    fn cycling() -> Timeline {
        let mut segments = Vec::new();
        let mut t = BOOT;
        while t < BOOT + 600_000 {
            let mut codes = [RED; SIGNAL_GROUPS];
            codes[0] = GREEN;
            segments.push((t, codes));
            codes[0] = YELLOW;
            segments.push((t + 12_000, codes));
            codes[0] = RED;
            segments.push((t + 16_000, codes));
            t += 34_000;
        }
        let mut owner = [None; SIGNAL_GROUPS];
        owner[0] = Some(0);
        Timeline {
            owner,
            vcs: vec![segments],
        }
    }

    fn traffic(scale: f64, faulty: bool) -> Traffic {
        let mut configured = [false; DETECTORS];
        configured[0] = true;
        Traffic {
            detectors: vec![Detector {
                position: 0,
                kind: 2,
                group: 0,
                faulty,
            }],
            configured,
            kinds: [2; DETECTORS],
            timeline: cycling(),
            pedestrian: [false; SIGNAL_GROUPS],
            seed: 7,
            scale,
            boot_ms: BOOT,
            now: 5_000,
        }
    }

    #[test]
    fn given_cycling_group_when_sampling_then_green_flows_and_red_queues() {
        // v0.4.1-dev: a fila no vermelho ocupa o laço bem mais que o fluxo livre no verde.
        let model = traffic(1.0, false);
        let d = model.detectors[0];
        let (mut green, mut red, mut green_on, mut red_on) = (0, 0, 0, 0);
        for tick in 100..5_000 {
            match model.flow(0, tick) {
                Flow::Green => {
                    green += 1;
                    green_on += i32::from(model.present(&d, tick));
                }
                Flow::Red => {
                    red += 1;
                    red_on += i32::from(model.present(&d, tick));
                }
                Flow::Other => {}
            }
        }
        assert!(green > 0 && red > 0);
        assert!(
            red_on * green > green_on * red,
            "red {red_on}/{red} green {green_on}/{green}"
        );
        assert!(green_on > 0);
    }

    #[test]
    fn given_scale_zero_or_fault_when_sampling_then_nothing_is_detected() {
        for model in [traffic(0.0, false), traffic(1.0, true)] {
            let d = model.detectors[0];
            assert!((0..5_000).all(|tick| !model.present(&d, tick)));
        }
        let faulty = traffic(1.0, true);
        assert_eq!(faulty.states()[0]["ST"]["CS"], 4);
        assert!(faulty.raw_window(0, 5).contains("h=F000"));
    }

    #[test]
    fn given_boot_when_reading_then_all_zero_until_five_seconds() {
        // BEHAVIOR.md §6: antes de cerca de 5 s os 48 leem S:0, C:0, e os slots ficam desconectados.
        let mut model = traffic(1.0, false);
        model.now = 10;
        assert!(
            model
                .states()
                .as_array()
                .unwrap()
                .iter()
                .all(|d| d["S"] == 0 && d["C"] == 0)
        );
        assert_eq!(model.realtime()[0]["Connected"], 0);
        model.now = 60;
        let states = model.states();
        assert_eq!(states[47]["S"], 6);
        assert_eq!(states[47]["C"], 8);
        assert_eq!(states[0]["ST"]["LS"], 1);
        assert_eq!(states[4]["ST"]["LS"], 0);
        assert_eq!(model.realtime()[0]["Connected"], 255);
        assert_eq!(model.realtime()[1]["Connected"], 0);
    }

    #[test]
    fn given_two_reads_when_reading_raw_then_second_read_has_only_new_samples() {
        let mut model = traffic(1.0, false);
        model.now = 18;
        let mut last = None;
        let first = model.raw_latest(100, &mut last);
        assert!(first["latest"].as_str().unwrap().starts_with("v=1;t=100;n=19;h=1000"));
        model.now = 23;
        let second = model.raw_latest(101, &mut last);
        let text = second["latest"].as_str().unwrap();
        assert!(text.starts_with("v=1;t=101;n=5;"), "{text}");
        assert_eq!(text.matches(';').count(), 4 + 5);
    }

    #[test]
    fn given_aggregates_when_reading_then_twelve_blocks_count_vehicles() {
        let model = traffic(1.0, false);
        let data = model.data();
        let blocks = data["TS"].as_array().unwrap();
        assert_eq!(blocks.len(), 12);
        assert_eq!(blocks[0]["TD"].as_array().unwrap().len(), 48);
        let vehicles: i64 = blocks.iter().map(|b| b["TD"][0]["VC"].as_i64().unwrap()).sum();
        assert!(vehicles > 0);
        assert!(blocks.iter().all(|b| b["TD"][1]["VC"] == 0));
    }
}
