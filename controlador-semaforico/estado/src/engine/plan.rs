//! Planos de tráfego e seleção pela agenda, lidos do armazenamento da instância (BEHAVIOR.md §2.6 e §2.7).
//!
//! Um plano é convertido num formato compacto só com o que o motor usa: estágios até `StageCount`, intervalos até
//! `IntervalCount` e o intervalo principal. Os estágios e intervalos além das contagens carregam memória não
//! inicializada no dispositivo e são ignorados aqui.

use serde_json::Value;

use super::SIGNAL_GROUPS;
use crate::clock::Civil;
use crate::device::Cx;

/// Estágios por plano (`Defines.TrafficPlans.Stage.Max`).
pub const MAX_STAGES: usize = 16;
/// Intervalos por estágio (`Defines.TrafficPlans.Stage.Intervals`).
const MAX_INTERVALS: usize = 8;
/// Eventos periódicos por VC (`Defines.Scheduling.PeriodicEvent`).
const MAX_PERIODIC: u32 = 99;

/// Códigos de `GroupStatus` (§2.1): 3 verde, 4 vermelho, 5 amarelo.
pub const GREEN: u8 = 3;
pub const RED: u8 = 4;
pub const YELLOW: u8 = 5;
/// Sem cor: o grupo fica apagado (códigos desconhecidos e grupos não usados).
pub const DARK: u8 = 0;

/// `DesiredState` de um código, na ordem `[Red, Yellow, Green, PedestrianRed]`.
pub fn desired(code: u8) -> [bool; 4] {
    match code {
        GREEN => [false, false, true, false],
        RED => [true, false, false, false],
        YELLOW => [false, true, false, false],
        _ => [false; 4],
    }
}

/// Um intervalo: duração em decissegundos e o código de cada grupo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interval {
    pub duration: i64,
    pub status: [u8; SIGNAL_GROUPS],
}

/// Um estágio: intervalos antes do principal, o principal e os de limpeza (amarelo, vermelho geral).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    pub pre: Vec<Interval>,
    pub main: Interval,
    pub post: Vec<Interval>,
}

impl Stage {
    pub fn pre_ds(&self) -> i64 {
        self.pre.iter().map(|i| i.duration).sum()
    }

    pub fn post_ds(&self) -> i64 {
        self.post.iter().map(|i| i.duration).sum()
    }

    /// Grupos verdes no intervalo principal.
    pub fn greens(&self) -> [bool; SIGNAL_GROUPS] {
        self.main.status.map(|c| c == GREEN)
    }

    /// Código de cada grupo no primeiro intervalo do estágio (o que aparece quando ele começa).
    pub fn first(&self) -> &[u8; SIGNAL_GROUPS] {
        self.pre.first().map_or(&self.main.status, |i| &i.status)
    }

    /// Código dos grupos `offset` ds depois do início de uma lista de intervalos (o último cobre o resto).
    pub fn status_in(list: &[Interval], offset: i64) -> Option<&[u8; SIGNAL_GROUPS]> {
        let mut acc = 0;
        for interval in list {
            acc += interval.duration;
            if offset < acc {
                return Some(&interval.status);
            }
        }
        list.last().map(|i| &i.status)
    }
}

/// Um plano pronto para o motor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub id: u8,
    /// `CycleTime` (ds).
    pub cycle_ds: i64,
    /// `CycleOffset` (ds).
    pub offset_ds: i64,
    pub coordination: bool,
    pub stages: Vec<Stage>,
}

impl Plan {
    /// Converte o documento de um plano. `None` quando o plano não pode rodar (sem estágios, durações negativas).
    pub fn parse(value: &Value) -> Option<Self> {
        let int = |v: &Value, key: &str| v.get(key).and_then(Value::as_i64).unwrap_or(0);
        let id = u8::try_from(int(value, "Id")).ok()?;
        let count = usize::try_from(int(value, "StageCount")).ok()?;
        if !(1..=MAX_STAGES).contains(&count) {
            return None;
        }
        let raw = value.get("Stages")?.as_array()?;
        let mut stages = Vec::with_capacity(count);
        for stage in raw.iter().take(count) {
            stages.push(parse_stage(stage)?);
        }
        if stages.len() != count {
            return None;
        }
        let cycle_ds = int(value, "CycleTime");
        if cycle_ds < 10 {
            return None;
        }
        Some(Self {
            id,
            cycle_ds,
            offset_ds: int(value, "CycleOffset"),
            coordination: value
                .get("EnableCoordination")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            stages,
        })
    }

    /// Índice do primeiro estágio cujos verdes são exatamente `greens` (regra A: entrar onde os verdes coincidem).
    pub fn stage_with_greens(&self, greens: &[bool; SIGNAL_GROUPS], used: &[bool; SIGNAL_GROUPS]) -> Option<usize> {
        self.stages.iter().position(|s| {
            let own = s.greens();
            (0..SIGNAL_GROUPS).all(|g| !used[g] || own[g] == greens[g])
        })
    }
}

fn parse_stage(value: &Value) -> Option<Stage> {
    let int = |key: &str| value.get(key).and_then(Value::as_i64).unwrap_or(0);
    let count = usize::try_from(int("IntervalCount")).ok()?;
    if !(1..=MAX_INTERVALS).contains(&count) {
        return None;
    }
    let main = usize::try_from(int("MainIntervalId")).ok()?.clamp(1, count) - 1;
    let raw = value.get("Intervals")?.as_array()?;
    let mut intervals = Vec::with_capacity(count);
    for interval in raw.iter().take(count) {
        let duration = interval.get("Duration").and_then(Value::as_i64)?;
        if duration < 0 {
            return None;
        }
        let mut status = [DARK; SIGNAL_GROUPS];
        if let Some(list) = interval.get("GroupStatus").and_then(Value::as_array) {
            for (slot, code) in status.iter_mut().zip(list) {
                *slot = code.as_u64().and_then(|c| u8::try_from(c).ok()).unwrap_or(DARK);
            }
        }
        intervals.push(Interval { duration, status });
    }
    if intervals.len() != count {
        return None;
    }
    let post = intervals.split_off(main + 1);
    let main_interval = intervals.pop()?;
    Some(Stage {
        pre: intervals,
        main: main_interval,
        post,
    })
}

/// Documento de um plano do VC.
pub fn load(cx: &Cx<'_>, vc: usize, id: u8) -> Option<Plan> {
    if id == 0 {
        return None;
    }
    let doc = cx.doc(&format!("/VirtualControllers/{vc}/TrafficPlans/{id}"))?;
    Plan::parse(&doc.value)
}

/// Um evento periódico habilitado: segundo do dia (local), dias da semana (0 = domingo) e plano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Periodic {
    pub second_of_day: i64,
    pub weekdays: [bool; 7],
    pub plan: u8,
}

/// Agenda de um VC: `Strategy.PlanSelection` e os eventos periódicos habilitados.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Schedule {
    pub periodic: Vec<Periodic>,
    pub default_plan: u8,
}

impl Schedule {
    /// Lê a agenda do VC. Sem `EnablePeriodicEvent`, só o plano padrão vale.
    pub fn load(cx: &Cx<'_>, vc: usize) -> Self {
        let strategy = cx.doc(&format!("/VirtualControllers/{vc}/Strategy"));
        let selection = strategy.as_ref().and_then(|s| s.value.get("PlanSelection").cloned());
        let flag = |key: &str| selection.as_ref().and_then(|s| s.get(key)).and_then(Value::as_bool);
        let default_plan = selection
            .as_ref()
            .and_then(|s| s.get("DefaultPlanId"))
            .and_then(Value::as_u64)
            .and_then(|p| u8::try_from(p).ok())
            .unwrap_or(0);
        let mut periodic = Vec::new();
        if flag("EnablePeriodicEvent").unwrap_or(false) {
            for id in 1..=MAX_PERIODIC {
                let Some(doc) = cx.doc(&format!("/VirtualControllers/{vc}/PeriodicEvents/{id}")) else {
                    continue;
                };
                if let Some(event) = parse_periodic(&doc.value) {
                    periodic.push(event);
                }
            }
        }
        Self { periodic, default_plan }
    }

    /// Plano da agenda no instante local `local_s`: o último evento habilitado em ou antes da hora do dia, num dia da
    /// semana marcado (domingo = 0), procurando para trás até uma semana. Sem evento, o plano padrão.
    pub fn plan_at(&self, local_s: i64) -> u8 {
        let day = local_s.div_euclid(86_400);
        let second = local_s.rem_euclid(86_400);
        for back in 0..=7 {
            let weekday = usize::try_from(Civil::weekday_from_epoch((day - back) * 86_400)).unwrap_or(0);
            let limit = if back == 0 { second } else { 86_399 };
            let best = self
                .periodic
                .iter()
                .filter(|e| e.weekdays[weekday] && e.second_of_day <= limit)
                .max_by_key(|e| e.second_of_day);
            if let Some(event) = best {
                return event.plan;
            }
        }
        self.default_plan
    }

    /// Próximo instante local (s) depois de `local_s` em que algum evento dispara. `i64::MAX` sem eventos.
    pub fn next_change(&self, local_s: i64) -> i64 {
        let day = local_s.div_euclid(86_400);
        let mut best = i64::MAX;
        for ahead in 0..=7 {
            let start = (day + ahead) * 86_400;
            let weekday = usize::try_from(Civil::weekday_from_epoch(start)).unwrap_or(0);
            for event in &self.periodic {
                let at = start + event.second_of_day;
                if event.weekdays[weekday] && at > local_s {
                    best = best.min(at);
                }
            }
            if best != i64::MAX {
                break;
            }
        }
        best
    }
}

fn parse_periodic(value: &Value) -> Option<Periodic> {
    if !value.get("Enabled").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let int = |key: &str| value.get(key).and_then(Value::as_i64).unwrap_or(0);
    let plan = u8::try_from(int("TrafficPlanId")).ok()?;
    let mut weekdays = [false; 7];
    for (slot, day) in weekdays
        .iter_mut()
        .zip(value.get("WeekDays").and_then(Value::as_array)?)
    {
        *slot = day.as_bool().unwrap_or(false);
    }
    Some(Periodic {
        second_of_day: int("hour") * 3600 + int("minute") * 60 + int("second"),
        weekdays,
        plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stage(main: [u8; 8], yellow: [u8; 8]) -> Value {
        json!({"IntervalCount": 3, "MainIntervalId": 1, "Duration": 170, "Intervals": [
            {"Duration": 120, "GroupStatus": main},
            {"Duration": 40, "GroupStatus": yellow},
            {"Duration": 10, "GroupStatus": [4, 4, 4, 4, 4, 4, 4, 4]},
            {"Duration": -25548, "GroupStatus": [188, 159, 76, 127, 0, 0, 0, 0]},
        ]})
    }

    #[test]
    fn given_plan_with_garbage_slots_when_parsing_then_only_counted_stages_and_intervals_are_kept() {
        let g1 = [3, 4, 4, 4, 4, 4, 4, 4];
        let g2 = [4, 3, 4, 4, 4, 4, 4, 4];
        let value = json!({"Id": 2, "StageCount": 3, "CycleTime": 510, "CycleOffset": 0, "EnableCoordination": true,
            "Stages": [stage(g1, [5, 4, 4, 4, 4, 4, 4, 4]), stage(g2, [4, 5, 4, 4, 4, 4, 4, 4]),
                       stage(g1, [5, 4, 4, 4, 4, 4, 4, 4]), {"IntervalCount": 192, "Intervals": []}]});
        let plan = Plan::parse(&value).expect("plan");
        assert_eq!(plan.stages.len(), 3);
        assert_eq!(plan.stages[0].main.duration, 120);
        assert_eq!(plan.stages[0].post_ds(), 50);
        assert!(plan.stages[0].pre.is_empty());
        let used = [true, true, false, false, false, false, false, false];
        let only_g2 = [false, true, false, false, false, false, false, false];
        assert_eq!(plan.stage_with_greens(&only_g2, &used), Some(1));
        assert_eq!(desired(GREEN), [false, false, true, false]);
        assert_eq!(desired(77), [false; 4]);
    }

    #[test]
    fn given_stored_periodic_events_when_selecting_then_sunday_is_index_zero() {
        // BEHAVIOR.md §2.7: sexta 2026-12-18 10:10 local → plano 1 (índice 5 falso para os eventos dos planos 2 e 3).
        let ev = |h: i64, m: i64, days: [bool; 7], plan: u8| Periodic {
            second_of_day: h * 3600 + m * 60,
            weekdays: days,
            plan,
        };
        let all = [true; 7];
        let mut schedule = Schedule {
            periodic: vec![
                ev(0, 8, all, 1),
                ev(9, 15, [true, true, true, true, false, false, false], 2),
                ev(6, 30, [true, true, true, true, true, false, false], 3),
                ev(17, 0, [true, true, true, true, true, false, false], 4),
                ev(22, 0, all, 5),
            ],
            default_plan: 0,
        };
        let friday_1010 = 1_797_599_400 - 10_800; // 13:10Z = 10:10 local
        assert_eq!(Civil::weekday_from_epoch(friday_1010), 5);
        assert_eq!(schedule.plan_at(friday_1010), 1);
        schedule.periodic[2].weekdays[5] = true;
        assert_eq!(schedule.plan_at(friday_1010), 3);
        // Antes das 00:08 vale o último evento do dia anterior (22:00, plano 5).
        let day = friday_1010.div_euclid(86_400) * 86_400;
        assert_eq!(schedule.plan_at(day + 60), 5);
        assert_eq!(schedule.next_change(day + 60), day + 8 * 60);
    }
}
