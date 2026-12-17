//! Execução de um plano semafórico no tempo: posição no ciclo, estágio e intervalo correntes e as cores de cada grupo.
//!
//! Todos os tempos do plano estão em décimos de segundo (`CycleTime`, `CycleOffset`, `Stages[].Duration`,
//! `Intervals[].Duration`), como no firmware. Um plano coordenado é executado contra o relógio: a posição no ciclo é
//! `(agora - CycleOffset) mod CycleTime`, com base em 1970, o que mantém controladores vizinhos sincronizados sem estado.

use serde_json::{Value, json};

/// Número de grupos semafóricos de um controlador (`Defines.Controller.SignalGroup`).
pub const GROUPS: usize = 8;
/// Número de estágios que o firmware reporta em `LastCycle`/`StageTimes`.
pub const MAX_STAGES: usize = 16;
/// Número de intervalos por estágio no plano completo.
const MAX_INTERVALS: usize = 8;
/// `GroupStatus` de um intervalo sem uso.
const ZERO_STATUS: [u32; GROUPS] = [0; GROUPS];

/// Cor de uma lâmpada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lamp {
    Off,
    On,
    Flashing,
}

impl Lamp {
    fn from_digit(digit: u32) -> Self {
        match digit {
            1 => Self::On,
            2 => Self::Flashing,
            _ => Self::Off,
        }
    }

    /// Acesa neste instante (as piscantes alternam a cada meio segundo).
    pub fn lit(self, now_ms: i64) -> bool {
        match self {
            Self::Off => false,
            Self::On => true,
            Self::Flashing => (now_ms / 500) % 2 == 0,
        }
    }
}

/// Lâmpadas de um grupo, na ordem do firmware: vermelho, amarelo, verde, vermelho de pedestre paralelo.
pub type Lamps = [Lamp; 4];

/// Tudo apagado.
pub const DARK: Lamps = [Lamp::Off; 4];
/// Amarelo piscante (modo seguro, piscante).
pub const FLASHING_YELLOW: Lamps = [Lamp::Off, Lamp::Flashing, Lamp::Off, Lamp::Off];
/// Vermelho firme.
pub const RED: Lamps = [Lamp::On, Lamp::Off, Lamp::Off, Lamp::Off];

/// Lâmpadas de um código de `GroupStatus`. `pedestrian` muda a troca para vermelho piscante.
pub fn lamps_of(status: u32, pedestrian: bool) -> Lamps {
    let red = [Lamp::On, Lamp::Off, Lamp::Off, Lamp::Off];
    let green = [Lamp::Off, Lamp::Off, Lamp::On, Lamp::Off];
    let change = if pedestrian {
        [Lamp::Flashing, Lamp::Off, Lamp::Off, Lamp::Off]
    } else {
        [Lamp::Off, Lamp::On, Lamp::Off, Lamp::Off]
    };
    match status {
        0 => FLASHING_YELLOW,
        1 | 4 | 66 | 76 => red,
        2 | 5 => change,
        3 | 65 | 75 => green,
        // Acionamento customizado: dígitos em base 3 de vermelho, amarelo, verde e pedestre paralelo.
        128..=255 => {
            let value = status - 128;
            [
                Lamp::from_digit(value % 3),
                Lamp::from_digit(value / 3 % 3),
                Lamp::from_digit(value / 9 % 3),
                Lamp::from_digit(value / 27 % 3),
            ]
        }
        _ => DARK,
    }
}

/// Um intervalo de um estágio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interval {
    pub duration: i64,
    pub group_status: [u32; GROUPS],
}

/// Um estágio: os intervalos em uso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    pub intervals: Vec<Interval>,
}

impl Stage {
    pub fn duration(&self) -> i64 {
        self.intervals.iter().map(|interval| interval.duration).sum()
    }
}

/// Um plano pronto para execução.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timing {
    pub id: i64,
    pub cycle: i64,
    pub offset: i64,
    pub coordinated: bool,
    pub stages: Vec<Stage>,
}

/// Onde o plano está num instante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    /// Ciclos completos desde 1970 (para `CycleCounter`).
    pub cycle_index: i64,
    /// Décimos de segundo desde o início do ciclo.
    pub in_cycle: i64,
    pub stage: usize,
    pub interval: usize,
    /// Décimos de segundo desde o início do estágio.
    pub in_stage: i64,
    /// Código de `GroupStatus` de cada grupo no intervalo corrente.
    pub group_status: [u32; GROUPS],
}

impl Timing {
    /// Lê o plano completo do firmware (`StageCount` estágios, `IntervalCount` intervalos cada). `None` se o plano não
    /// tem estágio com duração.
    pub fn from_plan(plan: &Value) -> Option<Self> {
        let count = usize::try_from(plan.get("StageCount")?.as_u64()?).ok()?.min(MAX_STAGES);
        let stages: Vec<Stage> = plan
            .get("Stages")?
            .as_array()?
            .iter()
            .take(count)
            .map(|stage| {
                let used = stage
                    .get("IntervalCount")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0)
                    .min(MAX_INTERVALS);
                let intervals = stage
                    .get("Intervals")
                    .and_then(Value::as_array)
                    .map(|list| list.iter().take(used).map(interval_of).collect())
                    .unwrap_or_default();
                Stage { intervals }
            })
            .collect();
        let cycle: i64 = stages.iter().map(Stage::duration).sum();
        if cycle <= 0 {
            return None;
        }
        Some(Self {
            id: plan.get("Id").and_then(Value::as_i64).unwrap_or(0),
            cycle,
            offset: plan.get("CycleOffset").and_then(Value::as_i64).unwrap_or(0),
            coordinated: plan.get("EnableCoordination").and_then(Value::as_bool).unwrap_or(false),
            stages,
        })
    }

    /// Posição no instante `now_ds` (décimos de segundo desde 1970). `start_ds` é quando o plano entrou: um plano sem
    /// coordenação conta o ciclo a partir dele.
    pub fn position(&self, now_ds: i64, start_ds: i64) -> Position {
        let base = if self.coordinated { self.offset } else { start_ds };
        let elapsed = now_ds - base;
        let cycle_index = elapsed.div_euclid(self.cycle);
        let in_cycle = elapsed.rem_euclid(self.cycle);
        let mut cursor = in_cycle;
        for (stage_index, stage) in self.stages.iter().enumerate() {
            let length = stage.duration();
            if cursor < length {
                let in_stage = cursor;
                for (interval_index, interval) in stage.intervals.iter().enumerate() {
                    if cursor < interval.duration {
                        return Position {
                            cycle_index,
                            in_cycle,
                            stage: stage_index,
                            interval: interval_index,
                            in_stage,
                            group_status: interval.group_status,
                        };
                    }
                    cursor -= interval.duration;
                }
            }
            cursor -= length;
        }
        // Inalcançável com ciclo > 0; devolve o fim do último estágio.
        let last = self.stages.len().saturating_sub(1);
        Position {
            cycle_index,
            in_cycle,
            stage: last,
            interval: 0,
            in_stage: 0,
            group_status: [1; GROUPS],
        }
    }

    /// Duração de cada estágio (16 posições, zeros depois do último), como `LastCycle`.
    pub fn stage_durations(&self) -> [i64; MAX_STAGES] {
        let mut out = [0; MAX_STAGES];
        for (slot, stage) in out.iter_mut().zip(&self.stages) {
            *slot = stage.duration();
        }
        out
    }

    /// Tempo já cumprido de cada estágio no ciclo corrente, como `StageTimes`.
    pub fn stage_times(&self, position: &Position) -> [i64; MAX_STAGES] {
        let mut out = [0; MAX_STAGES];
        for (index, (slot, stage)) in out.iter_mut().zip(&self.stages).enumerate() {
            *slot = match index.cmp(&position.stage) {
                std::cmp::Ordering::Less => stage.duration(),
                std::cmp::Ordering::Equal => position.in_stage,
                std::cmp::Ordering::Greater => 0,
            };
        }
        out
    }
}

fn interval_of(value: &Value) -> Interval {
    let mut group_status = [1; GROUPS];
    if let Some(list) = value.get("GroupStatus").and_then(Value::as_array) {
        for (slot, code) in group_status.iter_mut().zip(list) {
            *slot = code.as_u64().and_then(|c| u32::try_from(c).ok()).unwrap_or(1);
        }
    }
    Interval {
        duration: value.get("Duration").and_then(Value::as_i64).unwrap_or(0).max(0),
        group_status,
    }
}

/// Plano completo no formato do firmware, montado a partir do resumo da lista (`Id`, `Description`, `StageCount`,
/// `CycleTime`, ...): cada estágio abre um dos grupos do controlador virtual em rodízio, com verde, amarelo e vermelho
/// de limpeza (os entreverdes do plano de fábrica: 40 e 10 décimos) e o verde com o resto do ciclo.
pub fn full_plan_from_summary(summary: &Value, used_groups: &[usize], safety: &Value) -> Value {
    let stage_count = summary
        .get("StageCount")
        .and_then(Value::as_u64)
        .unwrap_or(2)
        .clamp(1, 16) as usize;
    let cycle = summary.get("CycleTime").and_then(Value::as_i64).unwrap_or(340).max(1);
    let yellow = 40;
    let clean_red = 10;
    let min_green = safety.get("SafetyGreen").and_then(Value::as_i64).unwrap_or(40);
    let per_stage = cycle / stage_count as i64;
    let groups: Vec<usize> = if used_groups.is_empty() {
        vec![0, 1]
    } else {
        used_groups.to_vec()
    };
    let mut stages = Vec::with_capacity(MAX_STAGES);
    for index in 0..MAX_STAGES {
        if index >= stage_count {
            stages.push(empty_stage());
            continue;
        }
        // O último estágio absorve o resto da divisão, para que a soma dê exatamente o ciclo.
        let length = if index + 1 == stage_count {
            cycle - per_stage * (stage_count as i64 - 1)
        } else {
            per_stage
        };
        let green = (length - yellow - clean_red).max(min_green);
        let open = groups[index % groups.len()];
        let status = |open_code: u32| {
            let mut codes = [4u32; GROUPS];
            codes[open] = open_code;
            codes
        };
        let intervals = [(green, status(3)), (yellow, status(5)), (clean_red, [4; GROUPS])];
        stages.push(stage_json(&intervals));
    }
    let mut plan = summary.clone();
    if let Some(object) = plan.as_object_mut() {
        let cycle: i64 = stages
            .iter()
            .map(|stage| stage.get("Duration").and_then(Value::as_i64).unwrap_or(0))
            .sum();
        object.insert("CycleTime".to_owned(), json!(cycle));
        object.insert("Stages".to_owned(), Value::Array(stages));
    }
    plan
}

/// Recalcula `Duration` de cada estágio e `CycleTime` do plano a partir dos intervalos, como o firmware faz ao gravar.
pub fn normalize_plan(plan: &mut Value) {
    let count = plan.get("StageCount").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut cycle = 0;
    if let Some(stages) = plan.get_mut("Stages").and_then(Value::as_array_mut) {
        for (index, stage) in stages.iter_mut().enumerate() {
            let used = stage.get("IntervalCount").and_then(Value::as_u64).unwrap_or(0) as usize;
            let duration: i64 = stage
                .get("Intervals")
                .and_then(Value::as_array)
                .map(|list| list.iter().take(used).filter_map(|i| i.get("Duration")?.as_i64()).sum())
                .unwrap_or(0);
            if let Some(object) = stage.as_object_mut() {
                object.insert("Duration".to_owned(), json!(duration));
            }
            if index < count {
                cycle += duration;
            }
        }
    }
    if let Some(object) = plan.as_object_mut()
        && cycle > 0
    {
        object.insert("CycleTime".to_owned(), json!(cycle));
    }
}

fn stage_json(intervals: &[(i64, [u32; GROUPS])]) -> Value {
    let mut list: Vec<Value> = intervals
        .iter()
        .map(|(duration, codes)| json!({"Duration": duration, "GroupStatus": codes}))
        .collect();
    while list.len() < MAX_INTERVALS {
        list.push(json!({"Duration": 0, "GroupStatus": ZERO_STATUS}));
    }
    let duration: i64 = intervals.iter().map(|(d, _)| d).sum();
    stage_body(intervals.len(), duration, list)
}

fn empty_stage() -> Value {
    let list = (0..MAX_INTERVALS)
        .map(|_| json!({"Duration": 0, "GroupStatus": ZERO_STATUS}))
        .collect();
    stage_body(0, 0, list)
}

/// Estágio com os blocos de demanda e extensão desligados, no formato do plano de fábrica.
fn stage_body(count: usize, duration: i64, intervals: Vec<Value>) -> Value {
    let trigger = json!({"LogicalDetectorId": 0, "Activation": 0, "PreTimedDuration": 0});
    json!({
        "IntervalCount": count,
        "MainIntervalId": if count > 0 { 1 } else { 0 },
        "Duration": duration,
        "Intervals": intervals,
        "EnableDemand": false,
        "Demand": {
            "TimeReceiver": 0, "DemandClearInstant": 0, "Triggers": vec![trigger; 8], "Fallback": 0,
            "MinDurationWhenDemanded": 0, "MaxMissedCycles": 0, "FallbackMaxMissedCycles": 0, "MinCooldownCycles": 0
        },
        "EnableExtension": false,
        "Extension": {
            "InitialGreen": 0, "MaxExtension": 0, "TimeReceiver": 0, "UseAverage": false,
            "QueueCount": {
                "Enable": false, "QueueDonationTarget": 0, "QueueCombinationRule": 0, "Increment": 0,
                "DetectorGroupsId": [0, 0]
            },
            "CrossingVehicleCount": {
                "Enable": false, "Increment": 0, "IncrementCombinationRule": 0, "DetectorGroupsId": [0, 0],
                "FirstDetectionIncrement": 0
            },
            "TimerCutoff": {
                "GapTimer": {"Enable": false, "Timer": 0},
                "WasteTimer": {"Enable": false, "Headway": 0, "WasteTimer": 0},
                "CutoffCombinationRule": 0, "DetectorGroupsId": [0, 0]
            },
            "Fallback": 0, "FallbackToMean": false, "DefaultExtension": 0
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_stage() -> Timing {
        let summary = json!({"Id": 1, "StageCount": 2, "CycleTime": 340, "CycleOffset": 0, "EnableCoordination": true});
        let plan = full_plan_from_summary(&summary, &[0, 1], &json!({"SafetyGreen": 40}));
        Timing::from_plan(&plan).unwrap()
    }

    #[test]
    fn full_plan_keeps_cycle() {
        let timing = two_stage();
        assert_eq!(timing.cycle, 340);
        assert_eq!(timing.stage_durations()[..3], [170, 170, 0]);
    }

    #[test]
    fn cycle_walks_through_stages_in_time() {
        let timing = two_stage();
        // Início do ciclo: estágio 1, verde do grupo 1, grupo 2 fechado.
        let start = timing.position(340 * 1000, 0);
        assert_eq!((start.stage, start.interval, start.in_cycle), (0, 0, 0));
        assert_eq!(lamps_of(start.group_status[0], false)[2], Lamp::On);
        assert_eq!(lamps_of(start.group_status[1], false)[0], Lamp::On);
        // 12,5 s depois: amarelo do grupo 1.
        let yellow = timing.position(340 * 1000 + 125, 0);
        assert_eq!((yellow.stage, yellow.interval), (0, 1));
        assert_eq!(lamps_of(yellow.group_status[0], false)[1], Lamp::On);
        // 17,5 s: estágio 2, verde do grupo 2.
        let second = timing.position(340 * 1000 + 175, 0);
        assert_eq!((second.stage, second.interval, second.in_stage), (1, 0, 5));
        assert_eq!(lamps_of(second.group_status[1], false)[2], Lamp::On);
        assert_eq!(timing.stage_times(&second)[..3], [170, 5, 0]);
        // Um ciclo depois, de volta ao começo, com o contador avançado.
        let next = timing.position(340 * 1001, 0);
        assert_eq!((next.stage, next.cycle_index), (0, start.cycle_index + 1));
    }

    #[test]
    fn offset_shifts_coordinated_cycle() {
        let summary =
            json!({"Id": 2, "StageCount": 2, "CycleTime": 340, "CycleOffset": 100, "EnableCoordination": true});
        let timing = Timing::from_plan(&full_plan_from_summary(&summary, &[0, 1], &json!({}))).unwrap();
        assert_eq!(timing.position(340 * 10 + 100, 0).in_cycle, 0);
    }

    #[test]
    fn custom_status_codes() {
        // 175 = vermelho piscante, amarelo apagado, verde piscante, pedestre paralelo aceso.
        assert_eq!(
            lamps_of(175, false),
            [Lamp::Flashing, Lamp::Off, Lamp::Flashing, Lamp::On]
        );
        assert_eq!(lamps_of(127, false), DARK);
    }
}
