//! Leituras vivas que o motor de sinais não controla: módulos, e o que os detectores têm de fixo (canais configurados,
//! máscara de saúde). As passagens nos detectores, coerentes com as cores, estão em [`crate::traffic`].
//!
//! Tudo é calculado na leitura a partir do tempo desde o boot e do número da instância (sem tarefa por instância): a
//! mesma instância no mesmo instante lê sempre o mesmo.

use serde_json::{Value, json};

/// Detectores (`Defines.Detectors.Max`), 8 por slot.
pub const DETECTORS: usize = 48;
pub const PER_SLOT: usize = 8;
pub const SLOTS: usize = DETECTORS / PER_SLOT;
/// Antes disso os detectores ainda não subiram (r1: cerca de 5 s depois do boot).
pub const DETECTORS_UP_MS: i64 = 5000;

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
    fn given_module_states_when_reading_then_six_modules_with_binary_connected() {
        let m = module_states(9, 10_000);
        let list = m.as_array().unwrap();
        assert_eq!(list.len(), 6);
        assert!(list.iter().all(|x| x["Connected"] == 0 || x["Connected"] == 255));
    }
}
