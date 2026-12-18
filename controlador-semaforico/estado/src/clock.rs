//! Relógio por instância: UTC = relógio do host + deslocamento da instância; local = UTC + fuso configurado.
//!
//! Nada aqui roda sozinho: cada leitura calcula a partir do instante do pedido (sem tarefa nem timer por instância).

use serde_json::{Value, json};

/// Número de fontes de relógio (`/Clock/State/Sources/{1..4}`).
pub const SOURCES: usize = 4;

/// Data e hora civis (calendário gregoriano proléptico).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Civil {
    /// Data e hora de um epoch em segundos.
    pub fn from_epoch(epoch: i64) -> Self {
        let days = epoch.div_euclid(86_400);
        let secs = epoch.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        Self {
            year,
            month,
            day,
            hour: u32::try_from(secs / 3600).unwrap_or(0),
            minute: u32::try_from(secs / 60 % 60).unwrap_or(0),
            second: u32::try_from(secs % 60).unwrap_or(0),
        }
    }

    /// Dia da semana, 0 = domingo.
    pub fn weekday_from_epoch(epoch: i64) -> u32 {
        // 1970-01-01 foi quinta-feira (4).
        u32::try_from((epoch.div_euclid(86_400) + 4).rem_euclid(7)).unwrap_or(0)
    }
}

/// Algoritmo de Howard Hinnant: dias desde 1970-01-01 para (ano, mês, dia).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, u32::try_from(m).unwrap_or(1), u32::try_from(d).unwrap_or(1))
}

/// Estado do relógio que difere do padrão. Fica `None` até a primeira escrita: a maioria das instâncias nunca ajusta o
/// relógio, e assim não paga nada por isso.
#[derive(Debug, Clone, Default)]
pub struct ClockState {
    adjusted: Option<Box<Adjusted>>,
}

#[derive(Debug, Clone)]
struct Adjusted {
    /// Somado ao relógio do host para dar o UTC da instância.
    offset_ms: i64,
    /// `LastUpdateUTCEpoch` e `SourceOk` por fonte.
    sources: [(i64, bool); SOURCES],
}

/// Valores iniciais das fontes, lidos da linha de base (`/Clock/State`).
#[derive(Debug, Clone, Copy)]
pub struct SourceDefaults {
    pub sources: [(i64, bool); SOURCES],
    pub main_source: i64,
}

impl SourceDefaults {
    /// Lê `Sources[].LastUpdateUTCEpoch`/`SourceOk` e `CurrentState.ClockSourceId` de um `/Clock/State` gravado.
    pub fn from_state(state: Option<&Value>) -> Self {
        let mut sources = [(978_307_200, false); SOURCES];
        let mut main_source = 1;
        if let Some(state) = state {
            if let Some(list) = state.get("Sources").and_then(Value::as_array) {
                for (slot, source) in sources.iter_mut().zip(list) {
                    slot.0 = source
                        .get("LastUpdateUTCEpoch")
                        .and_then(Value::as_i64)
                        .unwrap_or(slot.0);
                    slot.1 = source.get("SourceOk").and_then(Value::as_bool).unwrap_or(false);
                }
            }
            main_source = state
                .pointer("/CurrentState/ClockSourceId")
                .and_then(Value::as_i64)
                .unwrap_or(1);
        }
        Self { sources, main_source }
    }
}

impl ClockState {
    /// UTC da instância em milissegundos, a partir do relógio do host.
    pub fn utc_ms(&self, host_ms: i64) -> i64 {
        host_ms + self.adjusted.as_ref().map_or(0, |a| a.offset_ms)
    }

    /// UTC da instância em segundos (piso).
    pub fn utc(&self, host_ms: i64) -> i64 {
        self.utc_ms(host_ms).div_euclid(1000)
    }

    /// `PUT /Clock/State/Sources/{id}`: acerta o relógio para `CurrentUTCEpoch` e guarda a fonte. `false` quando o id
    /// não existe (só 1–4 existem; r1 seq 2779 recusou o 0).
    pub fn set_source(&mut self, defaults: &SourceDefaults, id: i64, body: &Value, host_ms: i64) -> bool {
        let Some(index) = usize::try_from(id)
            .ok()
            .filter(|i| (1..=SOURCES).contains(i))
            .map(|i| i - 1)
        else {
            return false;
        };
        let adjusted = self.adjusted.get_or_insert_with(|| {
            Box::new(Adjusted {
                offset_ms: 0,
                sources: defaults.sources,
            })
        });
        if let Some(epoch) = body.get("CurrentUTCEpoch").and_then(Value::as_i64) {
            // O segundo novo começa agora: a fração do host não conta.
            adjusted.offset_ms = epoch * 1000 - host_ms;
            adjusted.sources[index].0 = epoch;
        }
        if let Some(ok) = body.get("SourceOk").and_then(Value::as_bool) {
            adjusted.sources[index].1 = ok;
        }
        true
    }

    /// Corpo de `GET /Clock/State`.
    pub fn state(&self, defaults: &SourceDefaults, host_ms: i64, timezone_min: i64) -> Value {
        let utc = self.utc(host_ms);
        let sources = self.adjusted.as_ref().map_or(defaults.sources, |a| a.sources);
        let list: Vec<Value> = sources
            .iter()
            .enumerate()
            .map(|(i, (last, ok))| {
                json!({
                    "Id": i + 1,
                    "LastUpdateUTCEpoch": last,
                    "DeviationFromMain": 0,
                    "CurrentUTCEpoch": utc,
                    "SourceOk": ok,
                })
            })
            .collect();
        let main = usize::try_from(defaults.main_source - 1).unwrap_or(0).min(SOURCES - 1);
        json!({
            "CurrentState": {
                "UTCEpoch": utc,
                "LocalEpoch": utc + timezone_min * 60,
                "ClockSourceId": defaults.main_source,
                "SourceOk": sources[main].1,
            },
            "Sources": list,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_epoch_when_converting_then_civil_matches_known_dates() {
        // 2026-12-18 12:47:35Z, início da r1.
        let c = Civil::from_epoch(1_797_598_055);
        assert_eq!(
            (c.year, c.month, c.day, c.hour, c.minute, c.second),
            (2026, 12, 18, 12, 47, 35)
        );
        assert_eq!(
            Civil::from_epoch(0),
            Civil {
                year: 1970,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0
            }
        );
        let leap = Civil::from_epoch(951_782_400); // 2000-02-29
        assert_eq!((leap.year, leap.month, leap.day), (2000, 2, 29));
        assert_eq!(Civil::weekday_from_epoch(0), 4);
    }

    #[test]
    fn given_default_clock_when_reading_state_then_local_is_utc_plus_offset() {
        // BEHAVIOR.md §3: LocalEpoch = UTCEpoch − 10800 com TimezoneOffset −180 (558/558 amostras).
        let defaults = SourceDefaults {
            sources: [
                (1_792_981_264, false),
                (978_307_200, false),
                (978_307_200, false),
                (1_792_981_264, false),
            ],
            main_source: 1,
        };
        let clock = ClockState::default();
        let state = clock.state(&defaults, 1_797_598_055_900, -180);
        assert_eq!(state["CurrentState"]["UTCEpoch"], 1_797_598_055);
        assert_eq!(state["CurrentState"]["LocalEpoch"], 1_797_598_055 - 10_800);
        assert_eq!(state["Sources"][3]["LastUpdateUTCEpoch"], 1_792_981_264);
        assert_eq!(state["Sources"][1]["CurrentUTCEpoch"], 1_797_598_055);
    }

    #[test]
    fn given_source_put_when_setting_then_clock_moves_and_id_zero_is_refused() {
        let defaults = SourceDefaults::from_state(None);
        let mut clock = ClockState::default();
        let host = 1_000_000_500;
        assert!(!clock.set_source(&defaults, 0, &json!({"CurrentUTCEpoch": 5}), host));
        assert!(clock.set_source(
            &defaults,
            1,
            &json!({"Id": 1, "CurrentUTCEpoch": 2_000_000, "SourceOk": true}),
            host
        ));
        assert_eq!(clock.utc(host), 2_000_000);
        assert_eq!(clock.utc(host + 1500), 2_000_001);
        let state = clock.state(&defaults, host, 0);
        assert_eq!(state["Sources"][0]["SourceOk"], true);
        assert_eq!(state["Sources"][0]["LastUpdateUTCEpoch"], 2_000_000);
    }
}
