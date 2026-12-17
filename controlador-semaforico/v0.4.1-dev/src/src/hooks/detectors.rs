//! Detectores sintéticos: passagens coerentes com o estado dos grupos semafóricos.
//!
//! Cada detector configurado (`DetectorConfigs/Detectors`, `CFG.T` diferente de 0) é ligado a um grupo semafórico:
//! o N-ésimo grupo de detectores (`DetectorGroups`) alimenta o N-ésimo grupo do controlador virtual 1, em rodízio; um
//! detector fora de grupo segue o slot. A presença numa amostra de 100 ms é função pura do tempo e da cor do grupo:
//!
//! - verde: fluxo livre, um veículo a cada janela de 2 s com probabilidade 0,55 × escala, ocupando o laço 0,4 s;
//! - vermelho: fila, o laço fica ocupado em blocos de 5 s com probabilidade 0,65 × escala;
//! - amarelo, piscante ou apagado: tráfego esparso (0,3 × escala por janela de 2 s);
//! - pedestre e botoeira (`T` 1 e 3): acionamentos curtos, 0,06 × escala por bloco de 5 s.
//!
//! Por não guardar estado, qualquer janela passada pode ser recalculada (o `DetectorRaw/latest` entrega as amostras
//! desde a última leitura, até 400).

use serde_json::{Value, json};

use super::device::Device;
use super::plan::Lamp;

/// Slots e canais por slot do controlador (`DetectorData.S` e `C`).
pub const SLOTS: usize = 6;
pub const CHANNELS: usize = 8;
/// Detectores no total.
pub const DETECTORS: usize = SLOTS * CHANNELS;
/// Amostras guardadas no anel do firmware (40 s a 10 Hz).
const RING: i64 = 400;
/// Amostras por bloco de saúde e por instantâneo agregado.
const BLOCK: i64 = 50;
/// Instantâneos agregados em `DetectorData`.
const SNAPSHOTS: i64 = 12;

/// Um detector configurado.
#[derive(Debug, Clone, Copy)]
struct Detector {
    /// Posição (slot - 1) * 8 + (canal - 1).
    position: usize,
    kind: i64,
    group: usize,
    faulty: bool,
}

/// Cor relevante do grupo para o fluxo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Green,
    Red,
    Other,
}

/// Modelo dos detectores de um controlador num instante (as cores vêm do estado atual dos planos).
pub struct Model<'a> {
    device: &'a Device,
    detectors: Vec<Detector>,
    scale: f64,
    system_ms: i64,
}

impl<'a> Model<'a> {
    pub fn new(device: &'a Device, system_ms: i64) -> Self {
        let mut detectors = Vec::new();
        let vc1_groups = {
            let groups = device.groups_of(1);
            if groups.is_empty() { vec![0] } else { groups }
        };
        let group_of = group_assignment(device, &vc1_groups);
        if let Some(Value::Array(list)) = device.tree.get_doc("/DetectorConfigs/Detectors") {
            for entry in list {
                let slot = entry.get("S").and_then(Value::as_i64).unwrap_or(0);
                let channel = entry.get("C").and_then(Value::as_i64).unwrap_or(0);
                let kind = entry.pointer("/CFG/T").and_then(Value::as_i64).unwrap_or(0);
                let Some(position) = position(slot, channel) else {
                    continue;
                };
                if kind == 0 {
                    continue;
                }
                let group = group_of[position].unwrap_or(vc1_groups[(position / CHANNELS) % vc1_groups.len()]);
                let faulty = device
                    .config
                    .faults
                    .iter()
                    .any(|f| f == &format!("detector:{}", position + 1));
                detectors.push(Detector {
                    position,
                    kind,
                    group,
                    faulty,
                });
            }
        }
        Self {
            device,
            detectors,
            scale: device.config.traffic_scale,
            system_ms,
        }
    }

    /// Número da amostra corrente (100 ms) no relógio do controlador.
    pub fn sample_now(&self) -> i64 {
        self.device.now_ms_at(self.system_ms).div_euclid(100)
    }

    fn flow(&self, group: usize, sample: i64) -> Flow {
        let lamps = self.device.group_lamps(group, sample * 100 + 50, self.system_ms);
        match lamps {
            [_, _, Lamp::On, _] => Flow::Green,
            [Lamp::On, Lamp::Off, Lamp::Off, _] => Flow::Red,
            _ => Flow::Other,
        }
    }

    fn present(&self, detector: &Detector, sample: i64) -> bool {
        if detector.faulty {
            return false;
        }
        let threshold = |base: f64| (base * self.scale * 1000.0) as u64;
        let pos = detector.position as u64;
        if detector.kind == 1 || detector.kind == 3 {
            let block = sample.div_euclid(50);
            return hash(pos, block, 3) % 1000 < threshold(0.06) && sample.rem_euclid(50) < 8;
        }
        match self.flow(detector.group, sample) {
            Flow::Red => hash(pos, sample.div_euclid(50), 2) % 1000 < threshold(0.65),
            flow => {
                let window = sample.div_euclid(20);
                let h = hash(pos, window, 1);
                let base = if flow == Flow::Green { 0.55 } else { 0.3 };
                let start = ((h >> 20) % 16) as i64;
                let at = sample.rem_euclid(20);
                h % 1000 < threshold(base) && at >= start && at < start + 4
            }
        }
    }

    /// Bloco de saúde: um nibble por detector (0 não programado, 1 funcionando, F em falha).
    fn health(&self) -> String {
        let mut out = vec!['0'; DETECTORS];
        for detector in &self.detectors {
            out[detector.position] = if detector.faulty { 'F' } else { '1' };
        }
        format!("h={}", out.into_iter().collect::<String>())
    }

    /// Uma amostra: 2 caracteres hexadecimais por slot, LSB = canal mais baixo.
    fn sample_column(&self, sample: i64) -> String {
        let mut bits = [0u8; DETECTORS];
        for detector in &self.detectors {
            if self.present(detector, sample) {
                bits[detector.position] = 1;
            }
        }
        let mut out = String::with_capacity(SLOTS * 2);
        for slot in 0..SLOTS {
            for half in 0..2 {
                let base = slot * CHANNELS + half * 4;
                let nibble = (0..4).fold(0u8, |acc, bit| acc | (bits[base + bit] << bit));
                out.push(
                    char::from_digit(u32::from(nibble), 16)
                        .unwrap_or('0')
                        .to_ascii_uppercase(),
                );
            }
        }
        out
    }

    /// Texto `v=1;t=..;n=..;h=..;<amostras do mais novo ao mais antigo>;` das amostras `first..=last`.
    pub fn raw_window(&self, first: i64, last: i64) -> String {
        let t = self.device.now_ms_at(self.system_ms).div_euclid(1000);
        let n = last.rem_euclid(1 << 31);
        let mut out = format!("v=1;t={t};n={n};");
        let health = self.health();
        let mut count = 0;
        out.push_str(&health);
        out.push(';');
        let mut sample = last;
        while sample >= first {
            if count > 0 && count % BLOCK == 0 {
                out.push_str(&health);
                out.push(';');
            }
            out.push_str(&self.sample_column(sample));
            out.push(';');
            count += 1;
            sample -= 1;
        }
        out
    }

    /// `DetectorRaw/latest`: as amostras desde a última leitura (no máximo o anel), que esta leitura consome.
    pub fn latest(&self, cursor: i64) -> (String, i64) {
        let last = self.sample_now();
        let first = (cursor + 1).max(last - RING + 1);
        (self.raw_window(first, last), last)
    }

    /// `DetectorRaw/5s|10s|30s`: a janela pedida, sem consumir.
    pub fn window(&self, seconds: i64) -> String {
        let last = self.sample_now();
        self.raw_window(last - (seconds * 10).min(RING) + 1, last)
    }

    /// `DetectorData`: 12 instantâneos de 5 s (contagem de veículos e taxa de ocupação em %), do mais novo ao
    /// mais antigo.
    pub fn data(&self) -> Value {
        let now = self.sample_now();
        let newest_block = now.div_euclid(BLOCK) - 1;
        let kinds: Vec<i64> = (0..DETECTORS)
            .map(|position| {
                self.detectors
                    .iter()
                    .find(|d| d.position == position)
                    .map_or(0, |d| d.kind)
            })
            .collect();
        let snapshots: Vec<Value> = (0..SNAPSHOTS)
            .map(|back| {
                let block = newest_block - back;
                let first = block * BLOCK;
                let detail: Vec<Value> = (0..DETECTORS)
                    .map(|position| {
                        let Some(detector) = self.detectors.iter().find(|d| d.position == position) else {
                            return json!({"T": kinds[position], "VC": 0, "OR": 0});
                        };
                        let mut count = 0;
                        let mut occupied = 0;
                        let mut before = self.present(detector, first - 1);
                        for sample in first..first + BLOCK {
                            let now = self.present(detector, sample);
                            if now {
                                occupied += 1;
                            }
                            if now && !before {
                                count += 1;
                            }
                            before = now;
                        }
                        json!({"T": detector.kind, "VC": count, "OR": occupied * 100 / BLOCK})
                    })
                    .collect();
                json!({"Id": block.rem_euclid(1 << 31), "Ts": (first + BLOCK) / 10, "TD": detail})
            })
            .collect();
        json!({"RP": 10, "S": SLOTS, "C": CHANNELS, "TS": snapshots})
    }

    /// `DetectorStates`: estado corrente e anterior, e há quanto tempo (décimos) está ocupado ou livre.
    pub fn states(&self) -> Value {
        let now = self.sample_now();
        let list: Vec<Value> = (0..DETECTORS)
            .map(|position| {
                let slot = position / CHANNELS + 1;
                let channel = position % CHANNELS + 1;
                let Some(detector) = self.detectors.iter().find(|d| d.position == position) else {
                    return json!({"S": slot, "C": channel, "ST": {"CS": 0, "LS": 0, "FS": 0, "PT": 0, "NT": 0}});
                };
                if detector.faulty {
                    return json!({"S": slot, "C": channel, "ST": {"CS": 4, "LS": 0, "FS": 1, "PT": 0, "NT": 0}});
                }
                let current = self.present(detector, now);
                let mut run = 0;
                while run < 600 && self.present(detector, now - run) == current {
                    run += 1;
                }
                let (present_time, absent_time) = if current { (run, 0) } else { (0, run) };
                json!({"S": slot, "C": channel, "ST": {
                    "CS": i32::from(current), "LS": i32::from(!current), "FS": 0, "PT": present_time, "NT": absent_time
                }})
            })
            .collect();
        Value::Array(list)
    }

    /// `RealTime/Detectors`: por slot, máscaras de conectados e acionados (bit 0 = canal 8).
    pub fn realtime(&self) -> Value {
        let now = self.sample_now();
        let list: Vec<Value> = (0..SLOTS)
            .map(|slot| {
                let mut connected = 0u32;
                let mut state = 0u32;
                for detector in self.detectors.iter().filter(|d| d.position / CHANNELS == slot) {
                    let bit = 1 << (CHANNELS - 1 - detector.position % CHANNELS);
                    if !detector.faulty {
                        connected |= bit;
                    }
                    if self.present(detector, now) {
                        state |= bit;
                    }
                }
                json!({"Slot": slot + 1, "Connected": connected, "State": state})
            })
            .collect();
        Value::Array(list)
    }
}

fn position(slot: i64, channel: i64) -> Option<usize> {
    let slot = usize::try_from(slot).ok()?.checked_sub(1)?;
    let channel = usize::try_from(channel).ok()?.checked_sub(1)?;
    (slot < SLOTS && channel < CHANNELS).then_some(slot * CHANNELS + channel)
}

/// Grupo semafórico de cada posição, pelos grupos de detectores.
fn group_assignment(device: &Device, groups: &[usize]) -> [Option<usize>; DETECTORS] {
    let mut out = [None; DETECTORS];
    let Some(Value::Array(list)) = device.tree.get_doc("/DetectorGroups") else {
        return out;
    };
    let configured = list
        .iter()
        .filter(|g| g.get("Id").and_then(Value::as_i64).unwrap_or(0) > 0);
    for (index, group) in configured.enumerate() {
        let signal_group = groups[index % groups.len()];
        for member in group.get("Detectors").and_then(Value::as_array).into_iter().flatten() {
            let slot = member.get("S").and_then(Value::as_i64).unwrap_or(0);
            let channel = member.get("C").and_then(Value::as_i64).unwrap_or(0);
            if let Some(position) = position(slot, channel)
                && out[position].is_none()
            {
                out[position] = Some(signal_group);
            }
        }
    }
    out
}

/// Espalhamento determinístico (splitmix64) de (detector, janela, canal do sorteio).
fn hash(position: u64, window: i64, salt: u64) -> u64 {
    let mut z = position
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(window as u64)
        .wrapping_add(salt.wrapping_mul(0xbf58_476d_1ce4_e5b9));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::config::Config;
    use crate::hooks::device::tests::device_with;

    #[test]
    fn raw_format_and_delta() {
        let mut device = device_with(Config::default());
        let now = 1_800_000_000_000 + 60_000;
        device.tick(now);
        let model = Model::new(&device, now);
        let (text, cursor) = model.latest(0);
        let columns: Vec<&str> = text.split(';').filter(|c| !c.is_empty()).collect();
        assert_eq!(columns[0], "v=1");
        assert_eq!(columns[1], format!("t={}", now / 1000));
        assert_eq!(columns[2], format!("n={}", cursor.rem_euclid(1 << 31)));
        // Saúde: 48 nibbles, os detectores configurados da gravação em 1.
        assert_eq!(columns[3], "h=111100001111000011100000111000000000000000000000");
        // 400 amostras (o anel), com um bloco de saúde a cada 50.
        let samples: Vec<&&str> = columns[4..].iter().filter(|c| !c.starts_with('h')).collect();
        assert_eq!(samples.len(), 400);
        assert!(
            samples
                .iter()
                .all(|s| s.len() == 12 && s.chars().all(|c| c.is_ascii_hexdigit()))
        );
        assert_eq!(columns.iter().filter(|c| c.starts_with("h=")).count(), 8);
        // Uma segunda leitura 1 s depois entrega só as 10 amostras novas.
        let later = Model::new(&device, now + 1000);
        let (text, _) = later.latest(cursor);
        let fresh = text.split(';').filter(|c| !c.is_empty() && !c.contains('=')).count();
        assert_eq!(fresh, 10);
    }

    #[test]
    fn green_flows_and_red_queues() {
        let mut device = device_with(Config::default());
        let now = 1_800_000_000_000 + 60_000;
        device.tick(now);
        let model = Model::new(&device, now);
        let detector = model.detectors[0];
        let (mut green, mut red, mut green_on, mut red_on) = (0, 0, 0, 0);
        let start = model.sample_now() - 3000;
        for sample in start..start + 3000 {
            match model.flow(detector.group, sample) {
                Flow::Green => {
                    green += 1;
                    green_on += i32::from(model.present(&detector, sample));
                }
                Flow::Red => {
                    red += 1;
                    red_on += i32::from(model.present(&detector, sample));
                }
                Flow::Other => {}
            }
        }
        assert!(green > 0 && red > 0);
        // Fila no vermelho ocupa o laço bem mais que o fluxo livre no verde.
        assert!(
            red_on * green > green_on * red,
            "red {red_on}/{red} green {green_on}/{green}"
        );
        assert!(green_on > 0);
    }
}
