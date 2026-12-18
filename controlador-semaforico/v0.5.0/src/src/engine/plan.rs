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
/// Eventos agendados por VC (`Defines.Scheduling.ScheduledEvent`).
const MAX_SCHEDULED: u32 = 99;

/// Códigos de `GroupStatus` medidos (§2.1): 3 verde, 4 vermelho, 5 amarelo.
pub const GREEN: u8 = 3;
pub const RED: u8 = 4;
pub const YELLOW: u8 = 5;
/// Amarelo piscante: o código 0 de um plano, e o que o motor usa no modo seguro, no boot e na partida.
pub const FLASHING: u8 = 0;
/// Apagado: um código sem lâmpada (6–64, 67–74, 77–127); o motor usa este para "sem cor".
pub const DARK: u8 = 127;

/// Nível de uma lâmpada: apagada, piscando ou acesa (a codificação de `/Histories/Commands`).
pub const OFF: u8 = 0;
pub const BLINK: u8 = 1;
pub const ON: u8 = 2;

/// Lâmpadas de um código na ordem `[Red, Yellow, Green, PedestrianRed]`, como níveis [`OFF`]/[`BLINK`]/[`ON`].
///
/// Os códigos 3, 4 e 5 são os medidos. Os demais vêm da v0.4.1-dev (não observados no dispositivo): 1, 66 e 76
/// vermelho; 2 troca (amarelo, ou vermelho piscante num grupo de pedestre); 65 e 75 verde; 0 amarelo piscante; 128–255
/// acionamento livre, um dígito em base 3 por lâmpada (0 apagada, 1 acesa, 2 piscando), do vermelho ao pedestre
/// paralelo.
pub fn lamp_levels(code: u8, pedestrian: bool) -> [u8; 4] {
    match code {
        FLASHING => [OFF, BLINK, OFF, OFF],
        1 | RED | 66 | 76 => [ON, OFF, OFF, OFF],
        2 | YELLOW if pedestrian => [BLINK, OFF, OFF, OFF],
        2 | YELLOW => [OFF, ON, OFF, OFF],
        GREEN | 65 | 75 => [OFF, OFF, ON, OFF],
        128..=255 => {
            let value = code - 128;
            let digit = |d: u8| match d % 3 {
                1 => ON,
                2 => BLINK,
                _ => OFF,
            };
            [digit(value), digit(value / 3), digit(value / 9), digit(value / 27)]
        }
        _ => [OFF; 4],
    }
}

/// `DesiredState` de um código no instante em que o pisca está aceso (`flash`) ou apagado.
pub fn desired(code: u8, pedestrian: bool, flash: bool) -> [bool; 4] {
    lamp_levels(code, pedestrian).map(|level| level == ON || (level == BLINK && flash))
}

/// Verde aceso (fluxo livre para os detectores, e "verdes do estágio" nas regras de troca).
pub fn is_green(code: u8) -> bool {
    matches!(code, GREEN | 65 | 75)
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
        self.main.status.map(is_green)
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

/// Um evento agendado (`ScheduleEvents`): o plano vale de `start` até `end` (UTC, s).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scheduled {
    pub start: i64,
    pub end: i64,
    pub plan: u8,
}

/// Agenda de um VC: `Strategy.PlanSelection`, os eventos periódicos e os agendados habilitados.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Schedule {
    pub periodic: Vec<Periodic>,
    pub default_plan: u8,
    /// `EnableManualPlan` com `ManualPlanId`: vale sobre a agenda (v0.4.1-dev; não observado).
    pub manual_plan: u8,
    /// Eventos agendados (`EnableScheduledEvent`); valem sobre os periódicos (v0.4.1-dev; a lista medida é vazia).
    pub scheduled: Vec<Scheduled>,
    /// Hora local − UTC (s), para os eventos agendados, que são em UTC.
    pub tz_s: i64,
}

impl Schedule {
    /// Lê a agenda do VC. Sem `EnablePeriodicEvent`, só o plano padrão vale.
    pub fn load(cx: &Cx<'_>, vc: usize) -> Self {
        let mut schedule = Self::load_periodic(cx, vc);
        let strategy = cx.doc(&format!("/VirtualControllers/{vc}/Strategy"));
        let selection = strategy.as_ref().and_then(|s| s.value.get("PlanSelection").cloned());
        let flag = |key: &str| selection.as_ref().and_then(|s| s.get(key)).and_then(Value::as_bool);
        let plan_of = |v: Option<&Value>| {
            v.and_then(Value::as_u64)
                .and_then(|p| u8::try_from(p).ok())
                .unwrap_or(0)
        };
        if flag("EnableManualPlan").unwrap_or(false) {
            schedule.manual_plan = plan_of(selection.as_ref().and_then(|s| s.get("ManualPlanId")));
        }
        if flag("EnableScheduledEvent").unwrap_or(false) {
            for id in 1..=MAX_SCHEDULED {
                let Some(doc) = cx.doc(&format!("/VirtualControllers/{vc}/ScheduleEvents/{id}")) else {
                    continue;
                };
                let value = &doc.value;
                if !value.get("Enabled").and_then(Value::as_bool).unwrap_or(true) {
                    continue;
                }
                let int = |key: &str| value.get(key).and_then(Value::as_i64);
                if let (Some(start), Some(end)) = (int("Start"), int("End")) {
                    schedule.scheduled.push(Scheduled {
                        start,
                        end,
                        plan: plan_of(value.get("TrafficPlanId")),
                    });
                }
            }
        }
        schedule.tz_s = cx.timezone_min() * 60;
        schedule
    }

    fn load_periodic(cx: &Cx<'_>, vc: usize) -> Self {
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
        Self {
            periodic,
            default_plan,
            ..Self::default()
        }
    }

    /// Plano da agenda no instante local `local_s`: o plano manual, senão o evento agendado em curso (o que começou por
    /// último), senão o periódico ([`Schedule::periodic_at`]).
    pub fn plan_at(&self, local_s: i64) -> u8 {
        if self.manual_plan > 0 {
            return self.manual_plan;
        }
        let utc = local_s - self.tz_s;
        if let Some(event) = self
            .scheduled
            .iter()
            .filter(|e| e.start <= utc && utc < e.end)
            .max_by_key(|e| e.start)
        {
            return event.plan;
        }
        self.periodic_at(local_s)
    }

    /// O último evento periódico habilitado em ou antes da hora do dia, num dia da semana marcado (domingo = 0),
    /// procurando para trás até uma semana. Sem evento, o plano padrão.
    pub fn periodic_at(&self, local_s: i64) -> u8 {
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
        for event in &self.scheduled {
            for at in [event.start + self.tz_s, event.end + self.tz_s] {
                if at > local_s {
                    best = best.min(at);
                }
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
        assert_eq!(desired(GREEN, false, false), [false, false, true, false]);
        assert_eq!(desired(77, false, true), [false; 4]);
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
            ..Schedule::default()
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

#[cfg(test)]
mod codes {
    use super::*;

    #[test]
    fn given_lamp_codes_when_mapping_then_measured_and_extended_codes_light_the_right_lamps() {
        // Medidos (§2.1): 3 verde, 4 vermelho, 5 amarelo, na ordem [R, Y, G, PR].
        assert_eq!(desired(GREEN, false, false), [false, false, true, false]);
        assert_eq!(desired(RED, false, false), [true, false, false, false]);
        assert_eq!(desired(YELLOW, false, false), [false, true, false, false]);
        // Pedestre: a troca é vermelho piscante.
        assert_eq!(desired(YELLOW, true, true), [true, false, false, false]);
        assert_eq!(desired(YELLOW, true, false), [false; 4]);
        // Código 0: amarelo piscante, aceso só com o pisca.
        assert_eq!(desired(FLASHING, false, true), [false, true, false, false]);
        assert_eq!(desired(FLASHING, false, false), [false; 4]);
        // v0.4.1-dev: 175 = vermelho piscante, amarelo apagado, verde piscante, pedestre paralelo aceso.
        assert_eq!(lamp_levels(175, false), [BLINK, OFF, BLINK, ON]);
        assert_eq!(lamp_levels(DARK, false), [OFF; 4]);
        assert!(is_green(65) && is_green(75) && !is_green(RED));
    }

    #[test]
    fn given_manual_and_scheduled_events_when_selecting_then_they_take_precedence_over_periodic() {
        let schedule = Schedule {
            periodic: vec![Periodic {
                second_of_day: 0,
                weekdays: [true; 7],
                plan: 1,
            }],
            default_plan: 0,
            manual_plan: 0,
            scheduled: vec![Scheduled {
                start: 1_000_000,
                end: 2_000_000,
                plan: 3,
            }],
            tz_s: -10_800,
        };
        let local = |utc: i64| utc - 10_800;
        assert_eq!(schedule.plan_at(local(999_999)), 1);
        assert_eq!(schedule.plan_at(local(1_000_000)), 3);
        assert_eq!(schedule.plan_at(local(2_000_000)), 1);
        // A próxima mudança é a meia-noite local (evento periódico) antes do fim do agendado.
        assert_eq!(schedule.next_change(local(1_500_000)), 18 * 86_400);
        // Entre a última meia-noite e o fim do agendado, a próxima mudança é o fim (em hora local).
        assert_eq!(schedule.next_change(local(1_998_500)), local(2_000_000));
        let manual = Schedule {
            manual_plan: 4,
            ..schedule
        };
        assert_eq!(manual.plan_at(local(1_500_000)), 4);
    }
}
