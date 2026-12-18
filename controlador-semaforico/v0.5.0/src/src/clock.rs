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
///
/// O relógio principal é o do host e nenhuma escrita o move (BEHAVIOR.md §3: nem `PUT /Clock/State/Sources/1` nem
/// `PUT /Clock/State`). Uma escrita de fonte só mexe na contabilidade das fontes.
#[derive(Debug, Clone, Default)]
pub struct ClockState {
    adjusted: Option<Box<[Source; SOURCES]>>,
    /// Conta as escritas de fonte (marca de estado sujo para `--state-dir`).
    writes: u32,
}

/// Contabilidade de uma fonte: `LastUpdateUTCEpoch`, `SourceOk` e `DeviationFromMain` (s).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Source {
    last: i64,
    ok: bool,
    deviation: i64,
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

    fn initial(&self) -> [Source; SOURCES] {
        self.sources.map(|(last, ok)| Source { last, ok, deviation: 0 })
    }
}

/// Resultado de `PUT /Clock/State/Sources/{id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceWrite {
    /// A fonte não existe (só 1–4; r1 seq 2779 recusou o 0).
    Refused,
    /// Aceito; `moved` quando o valor enviado difere do relógio principal (o dispositivo registra 630 e 631).
    Accepted { moved: bool },
}

impl ClockState {
    /// UTC da instância em milissegundos: o relógio do host.
    pub fn utc_ms(&self, host_ms: i64) -> i64 {
        host_ms
    }

    /// UTC da instância em segundos (piso).
    pub fn utc(&self, host_ms: i64) -> i64 {
        self.utc_ms(host_ms).div_euclid(1000)
    }

    /// `PUT /Clock/State/Sources/{id}` (r3#12412/13045, r4#10768/11257): a fonte escrita fica com `LastUpdateUTCEpoch`
    /// = o valor enviado e desvio 0; as outras recebem o desvio `−(enviado − principal)` acumulado e têm
    /// `LastUpdateUTCEpoch` deslocado do mesmo tanto. O relógio principal não muda.
    pub fn set_source(&mut self, defaults: &SourceDefaults, id: i64, body: &Value, host_ms: i64) -> SourceWrite {
        let Some(index) = usize::try_from(id)
            .ok()
            .filter(|i| (1..=SOURCES).contains(i))
            .map(|i| i - 1)
        else {
            return SourceWrite::Refused;
        };
        let main = self.utc(host_ms);
        self.writes += 1;
        let sources = self.adjusted.get_or_insert_with(|| Box::new(defaults.initial()));
        let mut moved = false;
        if let Some(epoch) = body.get("CurrentUTCEpoch").and_then(Value::as_i64) {
            let delta = epoch - main;
            moved = delta != 0;
            for (i, source) in sources.iter_mut().enumerate() {
                if i == index {
                    source.last = epoch;
                    source.deviation = 0;
                } else {
                    source.last += delta;
                    source.deviation -= delta;
                }
            }
        }
        if let Some(ok) = body.get("SourceOk").and_then(Value::as_bool) {
            sources[index].ok = ok;
        }
        SourceWrite::Accepted { moved }
    }

    /// Quantas escritas de fonte a instância já fez.
    pub fn writes(&self) -> u32 {
        self.writes
    }

    /// Contabilidade das fontes para `--state-dir`: `[[LastUpdateUTCEpoch, SourceOk, DeviationFromMain]; 4]`, ou
    /// `null` se nunca foi escrita.
    pub fn snapshot(&self) -> Value {
        match &self.adjusted {
            Some(sources) => Value::Array(sources.iter().map(|s| json!([s.last, s.ok, s.deviation])).collect()),
            None => Value::Null,
        }
    }

    /// Retoma o que [`ClockState::snapshot`] gravou.
    pub fn restore(&mut self, value: &Value) {
        let Some(list) = value.as_array().filter(|l| l.len() == SOURCES) else {
            return;
        };
        let mut sources = [Source {
            last: 0,
            ok: false,
            deviation: 0,
        }; SOURCES];
        for (slot, item) in sources.iter_mut().zip(list) {
            slot.last = item.get(0).and_then(Value::as_i64).unwrap_or(0);
            slot.ok = item.get(1).and_then(Value::as_bool).unwrap_or(false);
            slot.deviation = item.get(2).and_then(Value::as_i64).unwrap_or(0);
        }
        self.adjusted = Some(Box::new(sources));
    }

    /// Corpo de `GET /Clock/State`.
    pub fn state(&self, defaults: &SourceDefaults, host_ms: i64, timezone_min: i64) -> Value {
        let utc = self.utc(host_ms);
        let sources = self.adjusted.as_deref().copied().unwrap_or_else(|| defaults.initial());
        let list: Vec<Value> = sources
            .iter()
            .enumerate()
            .map(|(i, source)| {
                json!({
                    "Id": i + 1,
                    "LastUpdateUTCEpoch": source.last,
                    "DeviationFromMain": source.deviation,
                    "CurrentUTCEpoch": utc + source.deviation,
                    "SourceOk": source.ok,
                })
            })
            .collect();
        let main = usize::try_from(defaults.main_source - 1).unwrap_or(0).min(SOURCES - 1);
        json!({
            "CurrentState": {
                "UTCEpoch": utc,
                "LocalEpoch": utc + timezone_min * 60,
                "ClockSourceId": defaults.main_source,
                "SourceOk": sources[main].ok,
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
    fn given_source_put_when_setting_then_only_source_bookkeeping_changes_and_id_zero_is_refused() {
        // BEHAVIOR.md §3 (r3#12412, r3#13045): +1 h na fonte 1, depois de volta; o relógio principal não muda.
        let defaults = SourceDefaults::from_state(None);
        let mut clock = ClockState::default();
        let host = 1_000_000_500;
        let main = host / 1000;
        assert_eq!(
            clock.set_source(&defaults, 0, &json!({"CurrentUTCEpoch": 5}), host),
            SourceWrite::Refused
        );
        let ahead = json!({"Id": 1, "CurrentUTCEpoch": main + 3600, "SourceOk": true});
        assert_eq!(
            clock.set_source(&defaults, 1, &ahead, host),
            SourceWrite::Accepted { moved: true }
        );
        assert_eq!(clock.utc(host), main);
        let state = clock.state(&defaults, host, 0);
        assert_eq!(state["CurrentState"]["SourceOk"], true);
        assert_eq!(state["Sources"][0]["LastUpdateUTCEpoch"], main + 3600);
        assert_eq!(state["Sources"][0]["DeviationFromMain"], 0);
        assert_eq!(state["Sources"][1]["DeviationFromMain"], -3600);
        assert_eq!(state["Sources"][1]["CurrentUTCEpoch"], main - 3600);
        assert_eq!(state["Sources"][2]["LastUpdateUTCEpoch"], 978_307_200 + 3600);
        let back = json!({"Id": 1, "CurrentUTCEpoch": main, "SourceOk": true});
        assert_eq!(
            clock.set_source(&defaults, 1, &back, host),
            SourceWrite::Accepted { moved: false }
        );
        let state = clock.state(&defaults, host, 0);
        assert_eq!(state["Sources"][0]["LastUpdateUTCEpoch"], main);
        assert_eq!(state["Sources"][1]["DeviationFromMain"], -3600);
    }
}
