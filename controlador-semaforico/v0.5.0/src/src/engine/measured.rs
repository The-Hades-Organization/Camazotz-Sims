//! O motor medido. O estado de cada VC é o último evento (plano, estágio, início do estágio, fim do intervalo principal,
//! forçamento, emergência); a cada pedido, [`run`] avança esse estado do último instante avaliado até agora, evento a
//! evento, em ordem de tempo. Não há tarefa nem timer por instância.
//!
//! Referências: BEHAVIOR.md §2 (motor, coordenação, planos), §4 (comandos) e §11 (lista de implementação).

use std::borrow::Cow;
use std::rc::Rc;

use serde_json::{Value, json};

use super::plan::{self, DARK, MAX_STAGES, Plan, RED, Schedule, Stage};
use super::{Engine, LAMPS_UP_MS, SIGNAL_GROUPS, Timeline, VIRTUAL_CONTROLLERS, conflict_table_empty, used_groups};
use crate::device::{Cx, DeviceError};
use crate::dynamic::mix;
use crate::events;

/// Período do pisca (modo seguro, boot e partida).
const FLASH_PERIOD_MS: i64 = 1000;
/// Parte acesa do período (50% assumido; BEHAVIOR.md §2.5 limita entre 40% e 55%).
const FLASH_ON_MS: i64 = 500;
/// `Mode 4` (inicialização) dura até cerca de boot + 5,5 s (r3: +5,2 s; r4: +5,9 s).
const BOOT_INIT_MS: i64 = 5500;
/// Do PUT de forçamento ao registro (774). O dispositivo leva 1,6–3,5 s (§6); §11 item 8 pede a troca em até 1 s
/// quando o estágio já passou do verde de segurança, e a emergência trocou 1,1–1,3 s depois do PUT.
const REGISTER_MS: i64 = 1000;
/// 775 com P = 0 chega 2 s depois do PUT que desliga o forçamento (r4 Id 451).
const UNFORCE_END_MS: i64 = 2000;
/// Os episódios de demanda de emergência caem numa grade de 5 s.
const EPISODE_GRID_MS: i64 = 5000;
/// Primeiro episódio: 10 s (r3 e r4).
const FIRST_EPISODE_MS: i64 = 10_000;
/// Proteção contra laço sem fim (configuração degenerada).
const MAX_STEPS: u32 = 200_000;
/// Estágios terminados que cada VC lembra, para reconstruir as cores do último minuto (detectores e histórico de
/// comandos). Com estágios de 9 s (o mínimo da correção), 16 cobrem mais de 2 minutos.
const MAX_SPANS: usize = 16;

/// Valores de fábrica quando o documento não existe.
const SAFETY_GREEN_DS: i64 = 40;
const MAX_GREEN_DS: i64 = 1800;
const BLINK_DS: i64 = 40;
const ALL_RED_DS: i64 = 50;

/// `/VirtualControllers/{vc}/State.Mode` (§2.1).
const MODE_DISABLED: u8 = 1;
const MODE_SAFE: u8 = 2;
const MODE_BOOT: u8 = 4;
const MODE_STARTUP: u8 = 5;
const MODE_RUNNING: u8 = 6;

/// O que o motor guarda por instância. Fica pequeno (2000 instâncias por processo) e é criado no primeiro pedido.
#[derive(Debug, Default, Clone)]
pub struct EngineState {
    core: Option<Box<Core>>,
}

#[derive(Debug, Clone)]
struct Core {
    /// Último instante avaliado (ms).
    at: i64,
    /// Modo seguro do controlador (o efetivo: uma saída recusada deixa `true`).
    safe: bool,
    /// Início do `Mode 5` depois da última saída do modo seguro.
    start: i64,
    /// A sequência de partida terminou.
    started: bool,
    vcs: [Vc; VIRTUAL_CONTROLLERS],
}

#[derive(Debug, Clone, Default)]
struct Vc {
    /// Um plano está rodando (`Mode 6`).
    running: bool,
    plan: u8,
    stage: usize,
    /// Início do estágio (base de `StageTimes`).
    stage_start: i64,
    main_start: i64,
    /// Fim do intervalo principal: nominal enquanto `!main_done`, o efetivo depois.
    main_end: i64,
    main_done: bool,
    /// Desde quando o verde atual está aceso sem interrupção (para `MaxGreen`, através de trocas de plano).
    green_since: i64,
    /// Ajuste do intervalo principal de cada estágio no ciclo corrente (ds): correção de coordenação.
    adj: [i16; MAX_STAGES],
    stage_times: [u16; MAX_STAGES],
    last_cycle: [u16; MAX_STAGES],
    cycle_counter: u32,
    offset_error: i32,
    cycle_time: i32,
    offset: i32,
    /// O ciclo corrente é coordenado (plano e estratégia com coordenação).
    coordinated_plan: bool,
    forcing: Option<Forcing>,
    /// Instante do 775 com P = 0 que segue um PUT de desforçamento.
    unforce_end: Option<i64>,
    emergency: Option<Emergency>,
    /// Últimos estágios terminados, do mais antigo para o mais novo (até [`MAX_SPANS`]).
    spans: Vec<Span>,
}

/// Um estágio terminado: o bastante para recalcular a cor de cada grupo em qualquer instante dele.
#[derive(Debug, Clone, Copy)]
struct Span {
    plan: u8,
    stage: u8,
    /// Grupos que seguiram verdes no estágio seguinte (sem limpeza para eles, §2.4).
    keep: [bool; SIGNAL_GROUPS],
    start: i64,
    main_start: i64,
    main_end: i64,
    end: i64,
}

#[derive(Debug, Clone, Copy)]
struct Forcing {
    /// PUT que ligou o forçamento (`ForcedPlanRunningTime` conta daqui).
    put: i64,
    plan: u8,
    duration_ms: i64,
    /// Registro (774); a expiração conta daqui (r3: 775 = 774 + duração).
    registered: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
struct Emergency {
    enabled: i64,
    plan: u8,
    episode: u32,
    /// Próxima fronteira de episódio (início ou fim).
    next: i64,
    on: bool,
}

/// Parâmetros lidos uma vez por pedido.
struct Env<'c, 'a> {
    cx: &'c mut Cx<'a>,
    safety_green: i64,
    max_green: i64,
    blink_ms: i64,
    all_red_ms: i64,
    tz_s: i64,
    used: [[bool; SIGNAL_GROUPS]; VIRTUAL_CONTROLLERS],
    held: [bool; VIRTUAL_CONTROLLERS],
    coordination: [bool; VIRTUAL_CONTROLLERS],
    plans: Vec<(usize, u8, Option<Rc<Plan>>)>,
    schedules: [Option<Rc<Schedule>>; VIRTUAL_CONTROLLERS],
}

impl<'c, 'a> Env<'c, 'a> {
    fn new(cx: &'c mut Cx<'a>) -> Self {
        let gsp = cx.doc("/CriticalConfig/GlobalSafetyParameters");
        let startup = cx.doc("/CriticalConfig/StartupSequence");
        let read = |doc: &Option<std::sync::Arc<crate::store::Doc>>, key: &str, default: i64| {
            doc.as_ref()
                .and_then(|d| d.value.get(key))
                .and_then(Value::as_i64)
                .unwrap_or(default)
        };
        let safety_green = read(&gsp, "SafetyGreen", SAFETY_GREEN_DS).max(0);
        let max_green = read(&gsp, "MaxGreen", MAX_GREEN_DS).max(1);
        let blink_ms = read(&startup, "BlinkingYellowTime", BLINK_DS).max(0) * 100;
        let all_red_ms = read(&startup, "AllRedTime", ALL_RED_DS).max(0) * 100;
        let mut used = [[false; SIGNAL_GROUPS]; VIRTUAL_CONTROLLERS];
        let mut held = [false; VIRTUAL_CONTROLLERS];
        let mut coordination = [false; VIRTUAL_CONTROLLERS];
        for vc in 0..VIRTUAL_CONTROLLERS {
            used[vc] = used_groups(cx, vc + 1);
            if used[vc].iter().any(|u| *u)
                && let Some(strategy) = cx.doc(&format!("/VirtualControllers/{}/Strategy", vc + 1))
            {
                let flag = |key: &str| strategy.value.get(key).and_then(Value::as_bool).unwrap_or(false);
                held[vc] = flag("EnableManualControl");
                coordination[vc] = flag("EnableCoordination");
            }
        }
        let tz_s = cx.timezone_min() * 60;
        Self {
            cx,
            safety_green,
            max_green,
            blink_ms,
            all_red_ms,
            tz_s,
            used,
            held,
            coordination,
            plans: Vec::new(),
            schedules: Default::default(),
        }
    }

    fn plan(&mut self, vc: usize, id: u8) -> Option<Rc<Plan>> {
        if let Some((_, _, plan)) = self.plans.iter().find(|(v, i, _)| *v == vc && *i == id) {
            return plan.clone();
        }
        let plan = plan::load(self.cx, vc + 1, id).map(Rc::new);
        self.plans.push((vc, id, plan.clone()));
        plan
    }

    fn schedule(&mut self, vc: usize) -> Rc<Schedule> {
        if let Some(schedule) = &self.schedules[vc] {
            return schedule.clone();
        }
        let schedule = Rc::new(Schedule::load(self.cx, vc + 1));
        self.schedules[vc] = Some(schedule.clone());
        schedule
    }

    /// Hora local (s) de um instante do motor (ms).
    fn local_s(&self, t: i64) -> i64 {
        t.div_euclid(1000) + self.tz_s
    }

    /// Registra um evento no instante `t` (o avanço é em ordem de tempo, então os Ids continuam monotônicos).
    fn log(&mut self, t: i64, code: u16, message: Cow<'static, str>) {
        let elapsed = t - self.cx.shared.boot_ms;
        self.cx.inst.events.append(elapsed, t.div_euclid(1000), code, message);
    }

    fn is_used(&self, vc: usize) -> bool {
        self.used[vc].iter().any(|u| *u)
    }
}

/// Decissegundos de uma duração em ms, para os contadores.
fn ds(ms: i64) -> u16 {
    u16::try_from(ms.div_euclid(100).max(0)).unwrap_or(u16::MAX)
}

fn forced_message(plan: u8, vc: usize, what: &str) -> Cow<'static, str> {
    Cow::Owned(format!("Plano forçado {plan}, virtual {}: {what}.", vc + 1))
}

fn emergency_message(plan: u8, vc: usize, what: &str) -> Cow<'static, str> {
    Cow::Owned(format!("Plano de emergência {plan}, virtual {}: {what}.", vc + 1))
}

/// Duração (ms) do episódio `n` de demanda, ligado (`on`) ou desligado, numa sequência determinística por instância e
/// por ativação: 5 ou 10 s ligado, 5 a 25 s desligado, sempre múltiplos da grade de 5 s (§6, 894/895).
fn episode_ms(seed: u64, enabled: i64, n: u32, on: bool) -> i64 {
    if on && n == 0 {
        return FIRST_EPISODE_MS;
    }
    let h = mix(seed ^ (enabled as u64).rotate_left(17) ^ (u64::from(n) << 1 | u64::from(on)));
    let steps = if on { 1 + h % 2 } else { 1 + h % 5 };
    i64::try_from(steps).unwrap_or(1) * EPISODE_GRID_MS
}

// ------------------------------------------------------------------------------------------------------ avanço

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Startup,
    Register(usize),
    Expire(usize),
    UnforceEnd(usize),
    Episode(usize),
    SwitchA(usize),
    MainEnd(usize),
    StageEnd(usize),
}

impl Core {
    fn boot(cx: &Cx<'_>) -> Self {
        let stored_safe = cx
            .doc("/BaseController")
            .and_then(|d| d.value.pointer("/Config/ForceSafeMode").and_then(Value::as_bool))
            .unwrap_or(true);
        let boot = cx.shared.boot_ms;
        let mut vcs: [Vc; VIRTUAL_CONTROLLERS] = Default::default();
        // Estado retomado de `--state-dir`: um forçamento ou uma emergência que estavam ligados voltam a valer desde o
        // boot (não observado; o dispositivo guarda os dois registros em `virtctr/{vc}/info.DAT`, §8).
        for (n, vc) in vcs.iter_mut().enumerate() {
            let read = |part: &str| {
                cx.doc(&format!("/VirtualControllers/{}/{part}", n + 1))
                    .map(|d| d.value.clone())
            };
            let plan_of = |v: &Value, key: &str| {
                v.get(key)
                    .and_then(Value::as_u64)
                    .and_then(|p| u8::try_from(p).ok())
                    .unwrap_or(0)
            };
            if let Some(forcing) = read("PlanForcing")
                && forcing.get("ForcingActive").and_then(Value::as_bool) == Some(true)
            {
                vc.forcing = Some(Forcing {
                    put: boot,
                    plan: plan_of(&forcing, "ForcedPlanId"),
                    duration_ms: forcing
                        .get("ForcedPlanDuration")
                        .and_then(Value::as_i64)
                        .unwrap_or(0)
                        .max(0)
                        .saturating_mul(1000),
                    registered: None,
                });
            }
            if let Some(emergency) = read("EmergencyPlan")
                && emergency.get("Enable").and_then(Value::as_bool) == Some(true)
            {
                vc.emergency = Some(Emergency {
                    enabled: boot,
                    plan: plan_of(&emergency, "TrafficPlanId"),
                    episode: 0,
                    next: (boot.div_euclid(1000) + 1) * 1000,
                    on: false,
                });
            }
        }
        Self {
            at: boot,
            safe: stored_safe || conflict_table_empty(cx),
            start: boot + BOOT_INIT_MS,
            started: false,
            vcs,
        }
    }
}

/// Plano das regras A: emergência com demanda ativa, senão forçamento registrado.
fn a_target(vc: &Vc, env: &mut Env<'_, '_>, n: usize) -> Option<Rc<Plan>> {
    if let Some(e) = vc.emergency
        && e.on
        && let Some(plan) = env.plan(n, e.plan)
    {
        return Some(plan);
    }
    let f = vc.forcing?;
    f.registered?;
    env.plan(n, f.plan)
}

/// Plano que o VC deve rodar em `t`: o das regras A, senão o da agenda.
fn desired(vc: &Vc, env: &mut Env<'_, '_>, n: usize, t: i64) -> Option<Rc<Plan>> {
    if let Some(plan) = a_target(vc, env, n) {
        return Some(plan);
    }
    let id = env.schedule(n).plan_at(env.local_s(t));
    env.plan(n, id)
}

/// Fim efetivo do intervalo principal ainda em curso: o nominal, ou, com retenção manual, `MaxGreen` contado desde
/// que o verde acendeu.
fn main_end_now(vc: &Vc, env: &Env<'_, '_>, n: usize) -> i64 {
    if env.held[n] {
        (vc.green_since + env.max_green * 100).max(vc.main_start)
    } else {
        vc.main_end
    }
}

/// Próximo evento do VC `n` depois de `at`.
fn next_step(vc: &Vc, env: &mut Env<'_, '_>, n: usize, core_start: i64, at: i64) -> Option<(i64, Step)> {
    let mut best: Option<(i64, Step)> = None;
    let mut offer = |t: i64, s: Step| {
        if best.is_none_or(|b| (t, s) < b) {
            best = Some((t, s));
        }
    };
    if let Some(f) = vc.forcing {
        match f.registered {
            None => offer((f.put + REGISTER_MS).max(core_start), Step::Register(n)),
            Some(r) => offer(r + f.duration_ms, Step::Expire(n)),
        }
    }
    if let Some(t) = vc.unforce_end {
        offer(t, Step::UnforceEnd(n));
    }
    if let Some(e) = vc.emergency {
        offer(e.next, Step::Episode(n));
    }
    if vc.running {
        if vc.main_done {
            if let Some(plan) = env.plan(n, vc.plan) {
                let post = plan.stages.get(vc.stage).map_or(0, |s| s.post_ds());
                offer(vc.main_end + post * 100, Step::StageEnd(n));
            }
        } else {
            let end = main_end_now(vc, env, n);
            if let Some(target) = a_target(vc, env, n)
                && target.id != vc.plan
                && let Some(plan) = env.plan(n, vc.plan)
                && let Some(stage) = plan.stages.get(vc.stage)
                && target.stage_with_greens(&stage.greens(), &env.used[n]).is_some()
            {
                // Regra A: troca assim que o verde do estágio tiver rodado o verde de segurança (40 ds).
                let at_switch = (vc.main_start + env.safety_green * 100).max(at);
                if at_switch < end {
                    offer(at_switch, Step::SwitchA(n));
                }
            }
            offer(end, Step::MainEnd(n));
        }
    }
    best
}

/// Avança o estado até `now`.
fn run(core: &mut Core, env: &mut Env<'_, '_>, now: i64) {
    if now <= core.at {
        return;
    }
    // Plano em execução apagado: o VC volta a piscar.
    for n in 0..VIRTUAL_CONTROLLERS {
        if core.vcs[n].running && env.plan(n, core.vcs[n].plan).is_none() {
            core.vcs[n].running = false;
        }
    }
    let mut steps = 0;
    while !core.safe && steps < MAX_STEPS {
        steps += 1;
        let mut best: Option<(i64, Step)> = None;
        if !core.started {
            best = Some((core.start + env.blink_ms + env.all_red_ms, Step::Startup));
        }
        for n in 0..VIRTUAL_CONTROLLERS {
            if !env.is_used(n) {
                continue;
            }
            if let Some(step) = next_step(&core.vcs[n], env, n, core.start, core.at)
                && best.is_none_or(|b| step < b)
            {
                best = Some(step);
            }
        }
        let Some((t, step)) = best.filter(|(t, _)| *t <= now) else {
            break;
        };
        let t = t.max(core.at);
        core.at = t;
        apply(core, env, step, t, now);
    }
    core.at = now;
}

fn apply(core: &mut Core, env: &mut Env<'_, '_>, step: Step, t: i64, now: i64) {
    match step {
        Step::Startup => {
            core.started = true;
            for n in 0..VIRTUAL_CONTROLLERS {
                if env.is_used(n) {
                    let vc = &mut core.vcs[n];
                    match desired(vc, env, n, t) {
                        Some(plan) => {
                            vc.running = true;
                            start_cycle(vc, env, n, t, &plan, [false; SIGNAL_GROUPS]);
                        }
                        None => vc.running = false,
                    }
                }
            }
        }
        Step::Register(n) => {
            let vc = &mut core.vcs[n];
            if let Some(f) = vc.forcing.as_mut() {
                f.registered = Some(t);
                let plan = f.plan;
                env.log(t, 774, forced_message(plan, n, "Iniciado"));
            }
        }
        Step::Expire(n) => {
            let vc = &mut core.vcs[n];
            if let Some(f) = vc.forcing.take() {
                env.log(t, 775, forced_message(f.plan, n, "Encerrado"));
                // r3#5220: lido depois da expiração, `{false, plano mantido, duração, 0}`.
                let path = format!("/VirtualControllers/{}/PlanForcing", n + 1);
                if let Some(doc) = env.cx.doc(&path) {
                    let mut value = doc.value.clone();
                    if let Some(object) = value.as_object_mut() {
                        object.insert("ForcingActive".to_owned(), Value::Bool(false));
                        object.insert("ForcedPlanRunningTime".to_owned(), Value::from(0));
                    }
                    env.cx.put(&path, value);
                }
            }
        }
        Step::UnforceEnd(n) => {
            core.vcs[n].unforce_end = None;
            env.log(t, 775, forced_message(0, n, "Encerrado"));
        }
        Step::Episode(n) => {
            let seed = env.cx.inst.seed;
            let vc = &mut core.vcs[n];
            if let Some(e) = vc.emergency.as_mut() {
                let plan = e.plan;
                if e.on {
                    e.on = false;
                    e.next = t + episode_ms(seed, e.enabled, e.episode, false);
                    e.episode += 1;
                    env.log(t, 895, emergency_message(plan, n, "Encerrado"));
                } else {
                    e.on = true;
                    e.next = t + episode_ms(seed, e.enabled, e.episode, true);
                    env.log(t, 894, emergency_message(plan, n, "Iniciado"));
                }
            }
        }
        Step::SwitchA(n) => switch_a(&mut core.vcs[n], env, n, t),
        Step::MainEnd(n) => {
            let vc = &mut core.vcs[n];
            vc.main_end = t;
            vc.main_done = true;
        }
        Step::StageEnd(n) => stage_end(&mut core.vcs[n], env, n, t, now),
    }
}

/// Começo de ciclo (partida, volta do ciclo, regra B): `LastCycle`, `CycleCounter`, coordenação e correção (§2.3).
fn start_cycle(vc: &mut Vc, env: &mut Env<'_, '_>, n: usize, t: i64, plan: &Plan, prev_greens: [bool; SIGNAL_GROUPS]) {
    vc.last_cycle = vc.stage_times;
    vc.stage_times = [0; MAX_STAGES];
    vc.cycle_counter += 1;
    set_plan(vc, plan);
    vc.adj = [0; MAX_STAGES];
    vc.coordinated_plan = env.coordination[n] && plan.coordination;
    vc.offset_error = 0;
    // Com retenção manual o dispositivo não corrige (r3#14142: partida fora do sincronismo com OffsetError 0).
    if vc.coordinated_plan && !env.held[n] {
        let c = (plan.cycle_ds / 10).max(1);
        let d = (t.div_euclid(1000) - plan.offset_ds / 10).rem_euclid(c);
        if d != 0 && 2 * d <= c {
            // Atrasado: este ciclo encurta d s, estágio a estágio, cada um até o verde de segurança. O empate
            // d = C/2 (um caso, r4 c17) informa o valor negativo mas encurta.
            vc.offset_error = i32::try_from(if 2 * d == c { -10 * d } else { 10 * d }).unwrap_or(0);
            let mut rest = 10 * d;
            for (k, stage) in plan.stages.iter().enumerate() {
                let cut = rest.min(stage.main.duration - env.safety_green).max(0);
                vc.adj[k] = -i16::try_from(cut).unwrap_or(0);
                rest -= cut;
                if rest == 0 {
                    break;
                }
            }
        } else if d != 0 {
            // Adiantado: o estágio 1 deste ciclo alonga C − d s.
            vc.offset_error = i32::try_from(10 * (d - c)).unwrap_or(0);
            vc.adj[0] = i16::try_from(10 * (c - d)).unwrap_or(0);
        }
    }
    enter_stage(vc, plan, 0, t, None, prev_greens);
}

fn set_plan(vc: &mut Vc, plan: &Plan) {
    vc.plan = plan.id;
    vc.cycle_time = i32::try_from(plan.cycle_ds).unwrap_or(0);
    vc.offset = i32::try_from(plan.offset_ds).unwrap_or(0);
}

/// Entra no estágio `k`. `elapsed_ms` = verde já rodado no estágio de onde se veio (regra A): o estágio novo roda só
/// o resto (§4 regra A: Duration − decorrido, mais um tique), sem intervalos anteriores ao principal.
fn enter_stage(
    vc: &mut Vc,
    plan: &Plan,
    k: usize,
    t: i64,
    elapsed_ms: Option<i64>,
    prev_greens: [bool; SIGNAL_GROUPS],
) {
    let Some(stage) = plan.stages.get(k) else {
        return;
    };
    vc.stage = k;
    vc.stage_start = t;
    match elapsed_ms {
        None => {
            vc.main_start = t + stage.pre_ds() * 100;
            let main = (stage.main.duration + i64::from(vc.adj[k])).max(0);
            vc.main_end = vc.main_start + main * 100;
        }
        Some(elapsed) => {
            // O resto conta em ds inteiros e o dispositivo gasta um tique a mais na troca: r4 cortou em 41/95/40 e o
            // estágio novo rodou 130/76/131 ds (Duration − corte + 1), ou seja, 17,1 s no total do estágio.
            vc.main_start = t;
            let rest = stage.main.duration - elapsed.div_euclid(100) + 1;
            vc.main_end = t + rest.max(0) * 100;
        }
    }
    vc.main_done = false;
    let first = stage.first();
    let kept = (0..SIGNAL_GROUPS).any(|g| prev_greens[g] && plan::is_green(first[g]));
    if !kept {
        vc.green_since = vc.main_start;
    }
}

/// Fim de estágio: próximo estágio, volta do ciclo (regra B) ou entrada de um plano A sem estágio equivalente.
fn stage_end(vc: &mut Vc, env: &mut Env<'_, '_>, n: usize, t: i64, now: i64) {
    let Some(plan) = env.plan(n, vc.plan) else {
        vc.running = false;
        return;
    };
    let k = vc.stage;
    vc.stage_times[k] = ds(t - vc.stage_start);
    let greens = plan.stages[k].greens();
    let finished = span_of(vc, t, vc.main_end);
    let next = k + 1;
    let count = plan.stages.len();
    if let Some(target) = a_target(vc, env, n).filter(|p| p.id != plan.id) {
        let matches = next < count
            && target
                .stage_with_greens(&plan.stages[next].greens(), &env.used[n])
                .is_some();
        if !matches {
            // Entrada com verdes diferentes nunca foi observada (§10 gap 5): o plano novo começa no estágio 1, depois da
            // limpeza do estágio corrente, como um começo de ciclo.
            start_cycle(vc, env, n, t, &target, greens);
            push_span(vc, finished, greens, target.stages[0].first());
            return;
        }
    }
    if next < count {
        enter_stage(vc, &plan, next, t, None, greens);
        push_span(vc, finished, greens, plan.stages[next].first());
        return;
    }
    // Regra B: só no fim do ciclo o plano desejado (agenda, ou A) assume.
    let plan = desired(vc, env, n, t).unwrap_or(plan);
    start_cycle(vc, env, n, t, &plan, greens);
    push_span(vc, finished, greens, plan.stages[0].first());
    fast_forward(vc, env, n, t, now, &plan);
}

/// O estágio corrente como [`Span`] terminado em `end`, com o fim efetivo do principal `main_end`.
fn span_of(vc: &Vc, end: i64, main_end: i64) -> Span {
    Span {
        plan: vc.plan,
        stage: u8::try_from(vc.stage).unwrap_or(u8::MAX),
        keep: [false; SIGNAL_GROUPS],
        start: vc.stage_start,
        main_start: vc.main_start,
        main_end: main_end.min(end),
        end,
    }
}

/// Guarda um estágio terminado; `greens` são os verdes dele e `next` o primeiro intervalo do estágio que entrou.
fn push_span(vc: &mut Vc, mut span: Span, greens: [bool; SIGNAL_GROUPS], next: &[u8; SIGNAL_GROUPS]) {
    for g in 0..SIGNAL_GROUPS {
        span.keep[g] = greens[g] && plan::is_green(next[g]);
    }
    if vc.spans.len() >= MAX_SPANS {
        vc.spans.remove(0);
    }
    vc.spans.push(span);
}

/// Pula ciclos nominais inteiros quando nada pode acontecer até `now` (instância sem pedidos por muito tempo).
fn fast_forward(vc: &mut Vc, env: &mut Env<'_, '_>, n: usize, t: i64, now: i64, plan: &Plan) {
    if env.held[n]
        || vc.offset_error != 0
        || vc.adj.iter().any(|a| *a != 0)
        || vc.forcing.is_some()
        || vc.unforce_end.is_some()
        || vc.emergency.is_some()
    {
        return;
    }
    let totals: Vec<i64> = plan
        .stages
        .iter()
        .map(|s| s.pre_ds() + s.main.duration + s.post_ds())
        .collect();
    let cycle_ms = totals.iter().sum::<i64>() * 100;
    if cycle_ms <= 0 || (vc.coordinated_plan && cycle_ms != plan.cycle_ds * 100) {
        return;
    }
    let change = env.schedule(n).next_change(env.local_s(t));
    let change_ms = if change == i64::MAX {
        i64::MAX
    } else {
        (change - env.tz_s).saturating_mul(1000)
    };
    let skip = (now.min(change_ms) - t) / cycle_ms - 1;
    if skip < 1 {
        return;
    }
    let skip_u32 = u32::try_from(skip).unwrap_or(u32::MAX);
    vc.cycle_counter = vc.cycle_counter.saturating_add(skip_u32);
    let mut last = [0; MAX_STAGES];
    for (slot, total) in last.iter_mut().zip(&totals) {
        *slot = u16::try_from(*total).unwrap_or(u16::MAX);
    }
    vc.last_cycle = last;
    vc.stage_times = [0; MAX_STAGES];
    let start = t + skip * cycle_ms;
    let tail = plan.stages.last().map_or([false; SIGNAL_GROUPS], |s| s.greens());
    enter_stage(vc, plan, 0, start, None, tail);
    if let Some(stage) = plan.stages.last()
        && (0..SIGNAL_GROUPS).any(|g| tail[g] && plan::is_green(plan.stages[0].first()[g]))
    {
        vc.green_since = start - (stage.main.duration + stage.post_ds()) * 100;
    }
}

/// Regra A: troca para o plano forçado ou de emergência no estágio com os mesmos verdes, sem limpeza (§4).
fn switch_a(vc: &mut Vc, env: &mut Env<'_, '_>, n: usize, t: i64) {
    let (Some(plan), Some(target)) = (env.plan(n, vc.plan), a_target(vc, env, n)) else {
        return;
    };
    let Some(stage) = plan.stages.get(vc.stage) else {
        return;
    };
    let greens = stage.greens();
    let Some(k) = target.stage_with_greens(&greens, &env.used[n]) else {
        return;
    };
    // O estágio cortado não tem limpeza: o principal acaba no corte.
    let cut = span_of(vc, t, t);
    push_span(vc, cut, [false; SIGNAL_GROUPS], &[DARK; SIGNAL_GROUPS]);
    vc.stage_times[vc.stage] = ds(t - vc.stage_start);
    vc.last_cycle = vc.stage_times;
    vc.stage_times = [0; MAX_STAGES];
    vc.cycle_counter += 1;
    set_plan(vc, &target);
    vc.adj = [0; MAX_STAGES];
    // `OffsetError` e `Coordinated` são mantidos (r4#2008, #9466).
    let elapsed = t - vc.main_start;
    enter_stage(vc, &target, k, t, Some(elapsed), greens);
}

// --------------------------------------------------------------------------------------------------- leitura

/// Grupos de pedestre (`GroupType` 1 em `/CriticalConfig/SignalGroups`; v0.4.1-dev): a troca é vermelho piscante.
fn pedestrian_groups(cx: &Cx<'_>) -> [bool; SIGNAL_GROUPS] {
    let mut out = [false; SIGNAL_GROUPS];
    if let Some(doc) = cx.doc("/CriticalConfig/SignalGroups")
        && let Some(list) = doc.value.as_array()
    {
        for (slot, group) in out.iter_mut().zip(list) {
            *slot = group.get("GroupType").and_then(Value::as_i64) == Some(1);
        }
    }
    out
}

/// Amarelo do pisca aceso agora? Oscilador livre de 500 ms desde o boot, com fase própria por instância.
pub fn flash_on(cx: &Cx<'_>) -> bool {
    let phase = cx.shared.boot_ms + i64::try_from(mix(cx.inst.seed) % 1000).unwrap_or(0);
    (cx.host_ms - phase).rem_euclid(FLASH_PERIOD_MS) < FLASH_ON_MS
}

fn mode(core: &Core, env: &Env<'_, '_>, n: usize, t: i64) -> u8 {
    if !env.is_used(n) {
        MODE_DISABLED
    } else if core.safe {
        MODE_SAFE
    } else if t < core.start {
        MODE_BOOT
    } else if !core.started {
        MODE_STARTUP
    } else if core.vcs[n].running {
        MODE_RUNNING
    } else {
        MODE_SAFE
    }
}

/// Primeiro intervalo do estágio que vem depois do corrente (para saber quem continua verde na limpeza).
fn next_first(vc: &Vc, env: &mut Env<'_, '_>, n: usize, t: i64, plan: &Plan) -> [u8; SIGNAL_GROUPS] {
    let next = vc.stage + 1;
    let count = plan.stages.len();
    if let Some(target) = a_target(vc, env, n).filter(|p| p.id != plan.id) {
        let matches = next < count
            && target
                .stage_with_greens(&plan.stages[next].greens(), &env.used[n])
                .is_some();
        if !matches {
            return *target.stages[0].first();
        }
    }
    if next < count {
        return *plan.stages[next].first();
    }
    let following = desired(vc, env, n, t).unwrap_or_else(|| Rc::new(plan.clone()));
    *following.stages[0].first()
}

/// Códigos dos grupos de um VC rodando plano.
fn running_codes(vc: &Vc, env: &mut Env<'_, '_>, n: usize, t: i64) -> [u8; SIGNAL_GROUPS] {
    let Some(plan) = env.plan(n, vc.plan) else {
        return [DARK; SIGNAL_GROUPS];
    };
    let Some(stage) = plan.stages.get(vc.stage) else {
        return [DARK; SIGNAL_GROUPS];
    };
    let main_end = if vc.main_done { Some(vc.main_end) } else { None };
    // Sem limpeza para quem continua verde no estágio seguinte (§2.4).
    let mut keep = [false; SIGNAL_GROUPS];
    if main_end.is_some() {
        let following = next_first(vc, env, n, t, &plan);
        for g in 0..SIGNAL_GROUPS {
            keep[g] = plan::is_green(stage.main.status[g]) && plan::is_green(following[g]);
        }
    }
    stage_codes(stage, vc.stage_start, vc.main_start, main_end, keep, t)
}

/// Códigos de um estágio no instante `t`: intervalos anteriores ao principal, o principal e, depois de `main_end`
/// (quando já acabou), a limpeza, menos para os grupos de `keep`.
fn stage_codes(
    stage: &Stage,
    stage_start: i64,
    main_start: i64,
    main_end: Option<i64>,
    keep: [bool; SIGNAL_GROUPS],
    t: i64,
) -> [u8; SIGNAL_GROUPS] {
    if t < main_start {
        return Stage::status_in(&stage.pre, (t - stage_start) / 100).map_or(stage.main.status, |s| *s);
    }
    let Some(main_end) = main_end.filter(|end| t >= *end) else {
        return stage.main.status;
    };
    let mut codes = Stage::status_in(&stage.post, (t - main_end) / 100).map_or(stage.main.status, |s| *s);
    for g in 0..SIGNAL_GROUPS {
        if keep[g] {
            codes[g] = stage.main.status[g];
        }
    }
    codes
}

/// Instantes em que as cores de um estágio mudam entre `start` e `end` (o começo, cada intervalo).
fn stage_boundaries(stage: &Stage, start: i64, main_start: i64, main_end: Option<i64>, end: i64) -> Vec<i64> {
    let mut out = vec![start];
    let mut at = start;
    for interval in &stage.pre {
        at += interval.duration * 100;
        out.push(at);
    }
    out.push(main_start);
    if let Some(main_end) = main_end {
        out.push(main_end);
        let mut at = main_end;
        for interval in &stage.post {
            at += interval.duration * 100;
            out.push(at);
        }
    }
    out.retain(|t| (start..end).contains(t));
    out.sort_unstable();
    out.dedup();
    out
}

/// Cores de um VC de `from` até `now`: trechos `(início, códigos)` em ordem de tempo. Fora dos estágios lembrados o VC
/// estava piscando ([`plan::FLASHING`]), exceto no vermelho geral da partida.
fn vc_segments(core: &Core, env: &mut Env<'_, '_>, n: usize, from: i64, now: i64) -> Vec<(i64, [u8; SIGNAL_GROUPS])> {
    let mut out: Vec<(i64, [u8; SIGNAL_GROUPS])> = Vec::new();
    let all_red_from = core.start + env.blink_ms;
    let all_red_to = all_red_from + env.all_red_ms;
    let idle = |t: i64| {
        if (all_red_from..all_red_to).contains(&t) {
            [RED; SIGNAL_GROUPS]
        } else {
            [plan::FLASHING; SIGNAL_GROUPS]
        }
    };
    // Base: piscando desde `from` (ordenado antes de tudo), com o vermelho geral da última partida.
    out.push((i64::MIN, idle(from)));
    if all_red_from > from && all_red_from < now {
        out.push((all_red_from, [RED; SIGNAL_GROUPS]));
    }
    if all_red_to > from && all_red_to < now {
        out.push((all_red_to, idle(all_red_to)));
    }
    let vc = &core.vcs[n];
    for span in &vc.spans {
        if span.end <= from {
            continue;
        }
        let Some(plan) = env.plan(n, span.plan) else {
            continue;
        };
        let Some(stage) = plan.stages.get(usize::from(span.stage)) else {
            continue;
        };
        let main_end = (span.main_end < span.end).then_some(span.main_end);
        for t in stage_boundaries(stage, span.start, span.main_start, main_end, span.end) {
            out.push((
                t,
                stage_codes(stage, span.start, span.main_start, main_end, span.keep, t),
            ));
        }
        // Depois do estágio: piscando até o próximo trecho conhecido (modo seguro, plano apagado).
        out.push((span.end, idle(span.end)));
    }
    if mode(core, env, n, now) == MODE_RUNNING
        && let Some(plan) = env.plan(n, vc.plan)
        && let Some(stage) = plan.stages.get(vc.stage)
    {
        let main_end = vc.main_done.then_some(vc.main_end);
        for t in stage_boundaries(stage, vc.stage_start, vc.main_start, main_end, now + 1) {
            out.push((t, running_codes(vc, env, n, t)));
        }
    }
    // Um trecho mais novo vale sobre o mais antigo a partir do seu início.
    out.sort_by_key(|(t, _)| *t);
    let mut merged: Vec<(i64, [u8; SIGNAL_GROUPS])> = Vec::with_capacity(out.len());
    for (t, codes) in out {
        let t = t.max(from);
        match merged.last_mut() {
            Some(last) if last.0 == t => last.1 = codes,
            Some(last) if last.1 == codes => {}
            _ => merged.push((t, codes)),
        }
    }
    merged
}

/// `MeasuredEngine`: o motor medido, compartilhado por todas as instâncias.
#[derive(Debug, Default, Clone, Copy)]
pub struct MeasuredEngine;

impl MeasuredEngine {
    /// Avança a instância até agora e roda `f` com o estado e os parâmetros.
    fn with<'a, R>(&self, cx: &mut Cx<'a>, f: impl FnOnce(&mut Core, &mut Env<'_, 'a>) -> R) -> R {
        let mut core = match cx.inst.engine.core.take() {
            Some(core) => core,
            None => Box::new(Core::boot(cx)),
        };
        let now = cx.host_ms;
        let out = {
            let mut env = Env::new(cx);
            run(&mut core, &mut env, now);
            f(&mut core, &mut env)
        };
        cx.inst.engine.core = Some(core);
        out
    }
}

impl Engine for MeasuredEngine {
    fn advance(&self, cx: &mut Cx<'_>) {
        self.with(cx, |_, _| ());
    }

    fn in_safe_mode(&self, cx: &mut Cx<'_>) -> bool {
        self.with(cx, |core, _| core.safe)
    }

    fn signal_groups_states(&self, cx: &mut Cx<'_>) -> Value {
        self.with(cx, |core, env| {
            let t = env.cx.host_ms;
            let up = env.cx.elapsed_ms() >= LAMPS_UP_MS;
            let flash = flash_on(env.cx);
            let mut codes = [DARK; SIGNAL_GROUPS];
            for n in 0..VIRTUAL_CONTROLLERS {
                let used = env.used[n];
                let vc_codes = match mode(core, env, n, t) {
                    MODE_DISABLED => continue,
                    MODE_RUNNING => running_codes(&core.vcs[n], env, n, t),
                    MODE_STARTUP if t >= core.start + env.blink_ms => [RED; SIGNAL_GROUPS],
                    _ => [plan::FLASHING; SIGNAL_GROUPS],
                };
                for g in 0..SIGNAL_GROUPS {
                    if used[g] {
                        codes[g] = vc_codes[g];
                    }
                }
            }
            let pedestrian = pedestrian_groups(env.cx);
            let faults = &env.cx.shared.config.faults;
            let list: Vec<Value> = (0..SIGNAL_GROUPS)
                .map(|g| {
                    let state = if up {
                        plan::desired(codes[g], pedestrian[g], flash)
                    } else {
                        [false; 4]
                    };
                    // Realimentação: todas as lâmpadas acesas (§2.1); com `CTL_FAULTS=lamp:<g>`, o verde sem corrente.
                    let green_fed = up && !faults.lamp(g);
                    json!({
                        "Id": g + 1,
                        "DesiredState": state,
                        "CurrentState": [up, up, green_fed, up],
                        "AnalogRead": [0, 0, 0, 0],
                        "IsConnected": up,
                        "AnalogSignalHeadType": 0,
                    })
                })
                .collect();
            Value::Array(list)
        })
    }

    fn real_time(&self, cx: &mut Cx<'_>, vc: usize) -> Value {
        let n = vc - 1;
        self.with(cx, |core, env| {
            let t = env.cx.host_ms;
            let running = mode(core, env, n, t) == MODE_RUNNING;
            let v = &core.vcs[n];
            let mut stage_times = v.stage_times;
            if running {
                stage_times[v.stage] = ds(t - v.stage_start);
            }
            let coordinated = running && v.coordinated_plan && !env.held[n] && v.offset_error == 0;
            json!({
                "CurrentPlanId": if running { v.plan } else { 0 },
                "ExchangingPlan": false,
                "LastCycle": v.last_cycle,
                "StageTimes": stage_times,
                "Coordinated": coordinated,
                "CycleTime": v.cycle_time,
                "Offset": if running { v.offset } else { 0 },
                "CycleCounter": v.cycle_counter,
                "UTCTimestamp": env.cx.utc(),
                "OffsetError": v.offset_error,
            })
        })
    }

    fn vc_state(&self, cx: &mut Cx<'_>, vc: usize) -> Value {
        let n = vc - 1;
        self.with(cx, |core, env| {
            let t = env.cx.host_ms;
            let mode = mode(core, env, n, t);
            let plan = match mode {
                MODE_RUNNING => core.vcs[n].plan,
                // r3#13996: Mode 5 já mostra o plano que vai entrar.
                MODE_STARTUP => desired(&core.vcs[n], env, n, t).map_or(0, |p| p.id),
                _ => 0,
            };
            json!({"Mode": mode, "CurrentPlanId": plan, "UsedGroups": env.used[n]})
        })
    }

    fn base_controller_state(&self, cx: &mut Cx<'_>) -> Value {
        // r1: Mode 0 em modo seguro; r3/r4: 2 com o motor saindo do modo seguro ou rodando.
        let safe = self.in_safe_mode(cx);
        // `Health` 2 com um foco sem corrente injetado (v0.4.1-dev; o medido foi sempre 0).
        let health = if cx.shared.config.faults.lamps.is_empty() { 0 } else { 2 };
        json!({"Mode": if safe { 0 } else { 2 }, "Health": health, "SafeModeSwitchActive": false, "InternalModeSwitchActive": true})
    }

    fn plan_forcing(&self, cx: &mut Cx<'_>, vc: usize, stored: &Value) -> Value {
        let n = vc - 1;
        let since = self.with(cx, |core, _| core.vcs[n].forcing.map(|f| f.put));
        let mut out = stored.clone();
        let active = stored.get("ForcingActive").and_then(Value::as_bool).unwrap_or(false);
        if active && let Some(since) = since {
            // r1 seq 1340–1879, r3, r4: segundos inteiros desde o PUT.
            let running = (cx.host_ms - since).div_euclid(1000).max(0);
            if let Some(field) = out.get_mut("ForcedPlanRunningTime") {
                *field = Value::from(running);
            }
        }
        out
    }

    fn emergency_plan(&self, cx: &mut Cx<'_>, vc: usize, stored: &Value) -> Value {
        let n = vc - 1;
        let on = self.with(cx, |core, _| core.vcs[n].emergency.is_some_and(|e| e.on));
        let mut out = stored.clone();
        // `Demanded` segue o episódio de demanda. O dispositivo não segue 894/895 um a um e fica true depois de
        // desligar (§10 gap 4); sem a fonte da demanda, o modelo mostra o episódio.
        if let Some(field) = out.get_mut("Demanded") {
            *field = Value::Bool(on);
        }
        out
    }

    fn on_plan_forcing(&self, cx: &mut Cx<'_>, vc: usize, written: &Value) {
        let n = vc - 1;
        let active = written.get("ForcingActive").and_then(Value::as_bool).unwrap_or(false);
        let plan = written
            .get("ForcedPlanId")
            .and_then(Value::as_u64)
            .and_then(|p| u8::try_from(p).ok())
            .unwrap_or(0);
        let duration_ms = written
            .get("ForcedPlanDuration")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0)
            .saturating_mul(1000);
        self.with(cx, |core, env| {
            let t = env.cx.host_ms;
            let v = &mut core.vcs[n];
            match (v.forcing, active) {
                (None, true) => {
                    v.forcing = Some(Forcing {
                        put: t,
                        plan,
                        duration_ms,
                        registered: None,
                    });
                }
                (Some(f), true) => {
                    let registered = if f.plan == plan { f.registered } else { None };
                    if f.plan != plan {
                        env.log(t, 776, forced_message(plan, n, "Alterado"));
                    }
                    v.forcing = Some(Forcing {
                        put: t,
                        plan,
                        duration_ms,
                        registered,
                    });
                }
                (Some(_), false) => {
                    // r4 Ids 450–451: 776 com o plano novo (0) no PUT, 775 com P = 0 2 s depois.
                    env.log(t, 776, forced_message(plan, n, "Alterado"));
                    v.forcing = None;
                    v.unforce_end = Some(t + UNFORCE_END_MS);
                }
                (None, false) => {}
            }
        });
    }

    fn on_strategy(&self, cx: &mut Cx<'_>, vc: usize, before: &Value, written: &Value) {
        let n = vc - 1;
        let manual = |v: &Value| v.get("EnableManualControl").and_then(Value::as_bool).unwrap_or(false);
        if manual(before) && !manual(written) {
            // r4#5625: soltar a retenção encerra o verde retido na hora (a limpeza começa já).
            self.with(cx, |core, env| {
                let t = env.cx.host_ms;
                let v = &mut core.vcs[n];
                if v.running && !v.main_done {
                    v.main_end = v.main_end.max(t);
                }
            });
        }
    }

    fn on_emergency_plan(&self, cx: &mut Cx<'_>, vc: usize, written: &Value) {
        let n = vc - 1;
        let enable = written.get("Enable").and_then(Value::as_bool).unwrap_or(false);
        let plan = written
            .get("TrafficPlanId")
            .and_then(Value::as_u64)
            .and_then(|p| u8::try_from(p).ok())
            .unwrap_or(0);
        self.with(cx, |core, env| {
            let t = env.cx.host_ms;
            let v = &mut core.vcs[n];
            match (v.emergency.as_mut(), enable) {
                (None, true) => {
                    // A grade começa no primeiro segundo depois do PUT (§6: r4 ≡ 3 mod 5 a partir de …1378).
                    v.emergency = Some(Emergency {
                        enabled: t,
                        plan,
                        episode: 0,
                        next: (t.div_euclid(1000) + 1) * 1000,
                        on: false,
                    });
                }
                (Some(e), true) => e.plan = plan,
                (Some(_), false) => {
                    // r4 Id 457: 896 com P = 0 no segundo do PUT; a demanda acaba sem 895.
                    v.emergency = None;
                    env.log(t, 896, emergency_message(plan, n, "Alterado"));
                }
                (None, false) => {}
            }
        });
    }

    fn timeline(&self, cx: &mut Cx<'_>, from_ms: i64) -> Timeline {
        self.with(cx, |core, env| {
            let now = env.cx.host_ms;
            let mut timeline = Timeline::default();
            for n in 0..VIRTUAL_CONTROLLERS {
                if !env.is_used(n) {
                    timeline.vcs.push(Vec::new());
                    continue;
                }
                for g in 0..SIGNAL_GROUPS {
                    if env.used[n][g] {
                        timeline.owner[g] = Some(n);
                    }
                }
                timeline.vcs.push(vc_segments(core, env, n, from_ms, now));
            }
            timeline
        })
    }

    fn on_real_time_controls(&self, _cx: &mut Cx<'_>, _body: &Value) -> Result<(), DeviceError> {
        // §4 e §10 gaps 1–2: AdvanceStage e os setpoints foram aceitos sem efeito em r3 e r4 (o esticamento único de
        // um estágio na r4 não tem explicação). Aceito sem efeito até a lacuna ser fechada.
        Ok(())
    }

    fn on_safe_mode(&self, cx: &mut Cx<'_>, _before: bool, after: bool) {
        self.with(cx, |core, env| {
            let t = env.cx.host_ms;
            if !after && core.safe {
                env.log(
                    t,
                    events::SAFE_MODE_OFF,
                    Cow::Borrowed(events::message(events::SAFE_MODE_OFF)),
                );
                if conflict_table_empty(env.cx) {
                    // Histórico do armazenamento: 761, 201, 760 no mesmo segundo; o controlador fica em modo seguro.
                    env.log(
                        t,
                        events::PLAN_ERROR,
                        Cow::Borrowed(events::message(events::PLAN_ERROR)),
                    );
                    env.log(
                        t,
                        events::SAFE_MODE_ON,
                        Cow::Borrowed(events::message(events::SAFE_MODE_ON)),
                    );
                } else {
                    core.safe = false;
                    core.started = false;
                    core.start = t.max(env.cx.shared.boot_ms + BOOT_INIT_MS);
                    for v in &mut core.vcs {
                        v.running = false;
                    }
                }
            } else if after && !core.safe {
                // r3#13678: sem limpeza; `StageTimes`, `LastCycle` e `CycleTime` congelam.
                env.log(
                    t,
                    events::SAFE_MODE_ON,
                    Cow::Borrowed(events::message(events::SAFE_MODE_ON)),
                );
                core.safe = true;
                for v in &mut core.vcs {
                    if v.running {
                        v.stage_times[v.stage] = ds(t - v.stage_start);
                        // O estágio é cortado no PUT, sem limpeza (r3#13686).
                        let main_end = if v.main_done { v.main_end } else { t };
                        let cut = span_of(v, t, main_end);
                        push_span(v, cut, [false; SIGNAL_GROUPS], &[DARK; SIGNAL_GROUPS]);
                    }
                    v.running = false;
                }
            }
        });
    }
}
