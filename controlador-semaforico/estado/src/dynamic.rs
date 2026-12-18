//! Leituras vivas que o motor de sinais não controla: detectores, módulos e amostras cruas.
//!
//! Tudo é calculado na leitura a partir do tempo desde o boot e do número da instância (sem tarefa por instância). Os
//! valores do dispositivo real vêm do tráfego que passa nos laços; aqui o tráfego é pseudoaleatório e determinístico:
//! a mesma instância no mesmo instante lê sempre o mesmo.

use std::fmt::Write as _;

use serde_json::{Value, json};

/// Detectores (`Defines.Detectors.Max`), 8 por slot.
pub const DETECTORS: usize = 48;
const PER_SLOT: usize = 8;
const SLOTS: usize = DETECTORS / PER_SLOT;
/// Ticks por segundo (`Defines.Detectors.UpdateFreq`).
const TICKS_PER_S: i64 = 10;
/// Antes disso os detectores ainda não subiram (r1: cerca de 5 s depois do boot).
pub const DETECTORS_UP_MS: i64 = 5000;
/// Janela de cada veículo, em ticks.
const WINDOW_TICKS: i64 = 40;
/// Amostras cruas guardadas no máximo (`RawSnapshot.Max`).
const RAW_MAX: i64 = 400;
/// A máscara de saúde é repetida a cada tantas amostras (`HealthSnapshot.UpdatesBetweenSamples`).
const HEALTH_EVERY: i64 = 50;

/// Mistura de 64 bits (splitmix64).
pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Canais configurados: `CFG.T != 0` em `/DetectorConfigs/Detectors` (os 14 com `LS 1` na r1).
pub fn configured(detectors: Option<&Value>) -> [bool; DETECTORS] {
    let mut out = [false; DETECTORS];
    if let Some(list) = detectors.and_then(Value::as_array) {
        for (slot, item) in out.iter_mut().zip(list) {
            *slot = item.pointer("/CFG/T").and_then(Value::as_i64).unwrap_or(0) != 0;
        }
    }
    out
}

/// Máscara de 48 bits, `1` nos canais configurados.
pub fn health_mask(configured: &[bool; DETECTORS]) -> String {
    configured.iter().map(|c| if *c { '1' } else { '0' }).collect()
}

/// Ocupação de um canal num tick: (ocupado, ticks de presença, ticks desde a última presença).
fn occupancy(seed: u64, channel: usize, tick: i64) -> (bool, i64, i64) {
    let window = tick.div_euclid(WINDOW_TICKS);
    let at = tick.rem_euclid(WINDOW_TICKS);
    let (start, len) = vehicle(seed, channel, window);
    if (start..start + len).contains(&at) {
        return (true, at - start + 1, 0);
    }
    if at >= start + len {
        return (false, 0, at - (start + len) + 1);
    }
    let (prev_start, prev_len) = vehicle(seed, channel, window - 1);
    (false, 0, WINDOW_TICKS - (prev_start + prev_len) + at + 1)
}

/// Início e duração (ticks) do veículo de uma janela.
fn vehicle(seed: u64, channel: usize, window: i64) -> (i64, i64) {
    let h = mix(seed ^ ((channel as u64) << 40) ^ (window as u64));
    let start = i64::try_from(h % 28).unwrap_or(0);
    let len = 1 + i64::try_from((h >> 8) % 12).unwrap_or(0);
    (start, len)
}

fn tick_of(elapsed_ms: i64) -> i64 {
    elapsed_ms.div_euclid(1000 / TICKS_PER_S)
}

/// `GET /DetectorStates`.
pub fn detector_states(seed: u64, elapsed_ms: i64, configured: &[bool; DETECTORS]) -> Value {
    let up = elapsed_ms >= DETECTORS_UP_MS;
    let tick = tick_of(elapsed_ms);
    let list: Vec<Value> = (0..DETECTORS)
        .map(|i| {
            let (s, c) = if up {
                (i / PER_SLOT + 1, i % PER_SLOT + 1)
            } else {
                (0, 0)
            };
            let (cs, ls, pt, nt) = if up && configured[i] {
                let (busy, pt, nt) = occupancy(seed, i, tick);
                (i64::from(busy), 1, pt, nt)
            } else {
                (0, 0, 0, 0)
            };
            json!({"S": s, "C": c, "ST": {"CS": cs, "LS": ls, "FS": 0, "PT": pt, "NT": nt}})
        })
        .collect();
    Value::Array(list)
}

/// Bits dos canais ocupados de um slot num tick.
fn slot_bits(seed: u64, slot: usize, tick: i64, configured: &[bool; DETECTORS]) -> u8 {
    (0..PER_SLOT).fold(0u8, |bits, c| {
        let i = slot * PER_SLOT + c;
        if configured[i] && occupancy(seed, i, tick).0 {
            bits | (1 << c)
        } else {
            bits
        }
    })
}

/// `GET /RealTime/Detectors`.
pub fn realtime_detectors(seed: u64, elapsed_ms: i64, configured: &[bool; DETECTORS]) -> Value {
    let up = elapsed_ms >= DETECTORS_UP_MS;
    let tick = tick_of(elapsed_ms);
    let list: Vec<Value> = (0..SLOTS)
        .map(|slot| {
            let used = configured[slot * PER_SLOT..(slot + 1) * PER_SLOT].iter().any(|c| *c);
            let connected = if up && used { 255 } else { 0 };
            let state = if connected == 255 {
                slot_bits(seed, slot, tick, configured)
            } else {
                0
            };
            json!({"Slot": slot + 1, "Connected": connected, "State": state})
        })
        .collect();
    Value::Array(list)
}

/// `GET /ModuleStates`: `Connected` alterna entre 0 e 255 (r1: 0 em 84 de 111 amostras), `InputsState` 0–10.
pub fn module_states(seed: u64, elapsed_ms: i64) -> Value {
    let window = elapsed_ms.div_euclid(2000) as u64;
    let list: Vec<Value> = (1..=SLOTS as u64)
        .map(|id| {
            let h = mix(seed ^ (id << 48) ^ window);
            let connected = if h.is_multiple_of(4) { 255 } else { 0 };
            json!({"Id": id, "Connected": connected, "InputsState": (h >> 16) % 11})
        })
        .collect();
    Value::Array(list)
}

/// `GET /DetectorRaw/latest`: as amostras a 10 Hz desde a leitura anterior (a leitura as consome; a semântica exata não
/// foi observada). `last_tick` guarda até onde a instância já leu.
pub fn detector_raw(
    seed: u64,
    elapsed_ms: i64,
    utc: i64,
    configured: &[bool; DETECTORS],
    last_tick: &mut Option<i64>,
) -> Value {
    let now = tick_of(elapsed_ms).max(0);
    let from = last_tick.map_or(0, |t| t + 1).max(now - RAW_MAX + 1).max(0);
    *last_tick = Some(now);
    let mask = health_mask(configured);
    let count = (now - from + 1).max(0);
    let mut text = String::with_capacity(32 + mask.len() * 2 + usize::try_from(count).unwrap_or(0) * 13);
    let _ = write!(text, "v=1;t={utc};n={count};h={mask};");
    for tick in from..=now {
        if tick != from && tick % HEALTH_EVERY == 0 {
            let _ = write!(text, "h={mask};");
        }
        let up = tick * (1000 / TICKS_PER_S) >= DETECTORS_UP_MS;
        for slot in 0..SLOTS {
            let bits = if up { slot_bits(seed, slot, tick, configured) } else { 0 };
            let _ = write!(text, "{bits:02x}");
        }
        text.push(';');
    }
    json!({"latest": text})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fourteen() -> [bool; DETECTORS] {
        // r2#11: 1111 0000 1111 0000 1110 0000 1110 0000 e o resto zero.
        let mut c = [false; DETECTORS];
        for i in [0, 1, 2, 3, 8, 9, 10, 11, 16, 17, 18, 24, 25, 26] {
            c[i] = true;
        }
        c
    }

    #[test]
    fn given_configured_channels_when_masking_then_matches_observed_mask() {
        assert_eq!(
            health_mask(&fourteen()),
            "111100001111000011100000111000000000000000000000"
        );
    }

    #[test]
    fn given_boot_when_reading_detectors_then_all_zero_until_five_seconds() {
        // BEHAVIOR.md §6: antes de cerca de 5 s os 48 leem S:0, C:0.
        let states = detector_states(7, 1000, &fourteen());
        assert!(states.as_array().unwrap().iter().all(|d| d["S"] == 0 && d["C"] == 0));
        let states = detector_states(7, 6000, &fourteen());
        assert_eq!(states[47]["S"], 6);
        assert_eq!(states[47]["C"], 8);
        assert_eq!(states[0]["ST"]["LS"], 1);
        assert_eq!(states[4]["ST"]["LS"], 0);
        let rt = realtime_detectors(7, 6000, &fourteen());
        assert_eq!(rt[0]["Connected"], 255);
        assert_eq!(rt[4]["Connected"], 0);
    }

    #[test]
    fn given_same_instant_when_reading_twice_then_values_are_equal_and_vary_over_time() {
        let a = detector_states(3, 12_345, &fourteen());
        assert_eq!(a, detector_states(3, 12_345, &fourteen()));
        let busy: usize = (0..600).filter(|k| occupancy(3, 0, 50 + k).0).count();
        assert!(busy > 30 && busy < 400, "occupancy {busy}");
    }

    #[test]
    fn given_two_reads_when_reading_raw_then_second_read_has_only_new_samples() {
        let mut last = None;
        let first = detector_raw(1, 1_800, 100, &fourteen(), &mut last);
        assert!(first["latest"].as_str().unwrap().starts_with("v=1;t=100;n=19;h=1111"));
        let second = detector_raw(1, 2_300, 101, &fourteen(), &mut last);
        let text = second["latest"].as_str().unwrap();
        assert!(text.starts_with("v=1;t=101;n=5;"), "{text}");
        assert_eq!(text.matches(';').count(), 4 + 5);
    }

    #[test]
    fn given_module_states_when_reading_then_six_modules_with_binary_connected() {
        let m = module_states(9, 10_000);
        let list = m.as_array().unwrap();
        assert_eq!(list.len(), 6);
        assert!(list.iter().all(|x| x["Connected"] == 0 || x["Connected"] == 255));
    }
}
