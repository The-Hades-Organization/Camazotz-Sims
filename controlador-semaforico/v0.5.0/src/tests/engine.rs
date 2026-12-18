//! Testes de aceitação do motor, um por item da lista de BEHAVIOR.md §11, na mesma ordem. Cada teste dirige o modelo
//! por quadros, com um relógio falso, e lê `/RealTime/1`, `/SignalGroupsStates` e `/VirtualControllers/1/State` como a
//! central faz. Tolerância: ±0,2 s nos tempos e ±2 ds nos contadores, como §11 pede.

use controlador_semaforico::device::{Device, InstanceIdentity, Outcome};
use controlador_semaforico::frame::{self, Parse};
use controlador_semaforico::{BASELINE, RECORDING, load_baseline};
use serde_json::{Value, json};

/// Sexta-feira 2026-12-18 13:10:00Z = 10:10 local: a agenda guardada escolhe o plano 1 (§2.7).
const BOOT: i64 = 1_797_599_400_000;
const TOL_MS: i64 = 200;
const SAFE_BODY: &str = "Configurações críticas necessitam do modo seguro habilitado";

fn device(count: usize) -> Device {
    let base = load_baseline(BASELINE, RECORDING).expect("baseline");
    let ids = (1..=count)
        .map(|i| InstanceIdentity {
            serial: Some(format!("SIM{i:07}").into()),
            mac: [0x02, 0, 0, 0, 0, u8::try_from(i).unwrap()],
        })
        .collect();
    Device::new(base, ids, count, BOOT)
}

/// A central falando com uma instância.
struct Rig<'d> {
    device: &'d Device,
    instance: usize,
    t: i64,
}

impl<'d> Rig<'d> {
    fn new(device: &'d Device, instance: usize) -> Self {
        Self {
            device,
            instance,
            t: BOOT + 1000,
        }
    }

    fn call(&mut self, method: &str, url: &str, body: Option<&Value>) -> (String, Value) {
        let body = body.map(|b| serde_json::to_vec(b).unwrap()).unwrap_or_default();
        let req = frame::request(b"ab", method, url, "0", "0", &body);
        let raw = match self.device.handle(self.instance, 1, &req, &[], self.t) {
            Outcome::Reply(raw) | Outcome::ReplyThenDrop(raw) => raw,
            Outcome::Wait => panic!("no reply to {url}"),
        };
        let Parse::Complete(reply, _) = frame::parse(&raw) else {
            panic!("bad frame");
        };
        let text = String::from_utf8_lossy(reply.body).into_owned();
        let value = serde_json::from_slice(reply.body).unwrap_or(Value::Null);
        (text, value)
    }

    fn get(&mut self, url: &str) -> Value {
        self.call("000", url, None).1
    }

    fn put(&mut self, url: &str, body: &Value) -> String {
        self.call("002", url, Some(body)).0
    }

    fn at(&mut self, t: i64) -> &mut Self {
        assert!(t >= self.t, "time goes forward");
        self.t = t;
        self
    }

    /// Cores dos 8 grupos: R, Y, G, `-`.
    fn colours(&mut self) -> String {
        self.get("/SignalGroupsStates")
            .as_array()
            .unwrap()
            .iter()
            .map(|g| match g["DesiredState"].as_array().unwrap().as_slice() {
                [
                    Value::Bool(true),
                    Value::Bool(false),
                    Value::Bool(false),
                    Value::Bool(false),
                ] => 'R',
                [
                    Value::Bool(false),
                    Value::Bool(true),
                    Value::Bool(false),
                    Value::Bool(false),
                ] => 'Y',
                [
                    Value::Bool(false),
                    Value::Bool(false),
                    Value::Bool(true),
                    Value::Bool(false),
                ] => 'G',
                _ => '-',
            })
            .collect()
    }

    fn g12(&mut self) -> String {
        self.colours()[..2].to_owned()
    }

    fn rt(&mut self) -> Value {
        self.get("/RealTime/1")
    }

    fn mode(&mut self) -> (i64, i64) {
        let s = self.get("/VirtualControllers/1/State");
        (s["Mode"].as_i64().unwrap(), s["CurrentPlanId"].as_i64().unwrap())
    }

    /// Códigos dos últimos eventos de ação (sem as rajadas de saúde dos detectores), do mais novo para o mais antigo.
    fn codes(&mut self, n: u32) -> Vec<(u64, String)> {
        self.get(&format!("/Events/0/{}", n * 4 + 40))
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| !matches!(e["Code"].as_u64(), Some(901 | 903)))
            .take(n as usize)
            .map(|e| (e["Code"].as_u64().unwrap(), e["Message"].as_str().unwrap().to_owned()))
            .collect()
    }

    /// Prepara a corrida como a r4 (tabela G1↔G2, controle manual desligado; opcionalmente o plano padrão fixo sem
    /// agenda) e sai do modo seguro em `put`.
    fn leave_safe(&mut self, put: i64, default_plan: Option<u8>, manual: bool) {
        let mut table = vec![vec![false; 8]; 8];
        table[0][1] = true;
        table[1][0] = true;
        assert!(
            self.put("/CriticalConfig/GreenConflictTable", &json!(table))
                .contains("Sucesso")
        );
        let mut strategy = self.get("/VirtualControllers/1/Strategy");
        strategy["EnableManualControl"] = json!(manual);
        if let Some(plan) = default_plan {
            strategy["PlanSelection"]["EnablePeriodicEvent"] = json!(false);
            strategy["PlanSelection"]["DefaultPlanId"] = json!(plan);
        }
        self.put("/VirtualControllers/1/Strategy", &strategy);
        let mut base = self.get("/BaseController");
        base["Config"]["ForceSafeMode"] = json!(false);
        self.at(put);
        assert!(self.put("/BaseController", &base).contains("Sucesso"));
    }

    /// Sai do modo seguro de modo que o plano comece em `start` (partida = PUT + 4 s de pisca + 5 s de vermelho geral).
    fn run_plan_from(&mut self, start: i64, default_plan: Option<u8>) {
        self.leave_safe(start - 9000, default_plan, false);
        self.at(start + 50);
        assert_eq!(self.mode().0, 6, "plan running at {start}");
    }

    fn strategy_manual(&mut self, manual: bool) {
        let mut strategy = self.get("/VirtualControllers/1/Strategy");
        strategy["EnableManualControl"] = json!(manual);
        self.put("/VirtualControllers/1/Strategy", &strategy);
    }

    /// Instantes (relativos a `origin`) em que as cores de G1/G2 mudam entre `from` e `to`, amostrando a cada 50 ms.
    fn transitions(&mut self, origin: i64, from: i64, to: i64) -> Vec<(i64, String)> {
        let mut out = Vec::new();
        let mut last = String::new();
        let mut t = from;
        while t <= to {
            self.at(t);
            let c = self.g12();
            if c != last {
                out.push((t - origin, c.clone()));
                last = c;
            }
            t += 50;
        }
        out
    }
}

/// Começo (ms) num segundo ≡ `residue` (mod `c`), meio segundo depois do segundo, pelo menos 20 s depois do boot.
fn start_with_residue(c: i64, residue: i64) -> i64 {
    let s0 = BOOT / 1000 + 20;
    let s = s0 + (residue - s0).rem_euclid(c);
    s * 1000 + 500
}

fn assert_near(actual: i64, expected: i64, what: &str) {
    assert!(
        (actual - expected).abs() <= TOL_MS,
        "{what}: {actual} ms vs {expected} ms"
    );
}

/// `(instante relativo, cores)` esperado, com tolerância.
fn assert_sequence(seen: &[(i64, String)], expected: &[(i64, &str)]) {
    assert_eq!(
        seen.iter().map(|(_, c)| c.as_str()).collect::<Vec<_>>(),
        expected.iter().map(|(_, c)| *c).collect::<Vec<_>>(),
        "{seen:?}"
    );
    for ((t, c), (want, _)) in seen.iter().zip(expected) {
        assert_near(*t, *want, c);
    }
}

fn array16(v: &Value) -> Vec<i64> {
    v.as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect()
}

// 1 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item01_given_plan_running_when_sampling_then_only_used_groups_are_driven_and_never_both_green() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    for k in 1..(68 * 5) {
        r.at(start + k * 200);
        let groups = r.get("/SignalGroupsStates");
        let colours = r.colours();
        assert_eq!(&colours[2..], "------", "groups 3–8 dark at {k}");
        assert_ne!(&colours[..2], "GG", "conflicting greens at {k}");
        assert!(!colours[..2].contains('-'), "used groups always driven: {colours}");
        for g in groups.as_array().unwrap() {
            assert_eq!(g["CurrentState"], json!([true, true, true, true]));
        }
    }
}

// 2 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item02_given_green_when_safe_mode_is_forced_then_flashing_starts_without_clearance() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    r.at(start + 5000);
    assert_eq!(r.g12(), "GR");
    let frozen = r.rt()["StageTimes"].clone();
    let mut base = r.get("/BaseController");
    base["Config"]["ForceSafeMode"] = json!(true);
    r.put("/BaseController", &base);
    r.at(start + 5050);
    assert_eq!(r.mode(), (2, 0));
    assert_eq!(r.get("/BaseController")["State"]["Mode"], 0);
    let rt = r.rt();
    assert_eq!(rt["CurrentPlanId"], 0);
    assert_eq!(rt["CycleTime"], 340);
    let frozen_now = rt["StageTimes"].clone();
    assert!((array16(&frozen_now)[0] - array16(&frozen)[0]).abs() <= 2);
    let mut lit = 0;
    for k in 0..20 {
        r.at(start + 5100 + k * 100);
        let c = r.g12();
        assert!(
            c == "YY" || c == "--",
            "flashing only, no yellow/red clearance first: {c}"
        );
        lit += usize::from(c == "YY");
        assert_eq!(r.rt()["StageTimes"], frozen_now, "StageTimes frozen");
    }
    assert_eq!(lit, 10, "500 ms on / 500 ms off");
    assert_eq!(r.codes(1)[0].0, 760);
}

// 3 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item03_given_safe_off_late_when_starting_then_flash_all_red_and_plan() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let put = BOOT + 10_000;
    r.leave_safe(put, None, false);
    assert_eq!(r.codes(1)[0].0, 761);
    r.at(put + 50);
    assert_eq!(r.mode(), (5, 1), "Mode 5 with the scheduled plan");
    assert_eq!(r.get("/BaseController")["State"]["Mode"], 2);
    let seen = r.transitions(put, put + 100, put + 8950);
    let red = seen.iter().find(|(_, c)| c == "RR").expect("all red").0;
    assert!((4000..=4200).contains(&red), "all red at {red}");
    assert_eq!(r.mode().0, 5);
    r.at(put + 9100);
    assert_eq!(r.mode(), (6, 1));
    let rt = r.rt();
    assert!(array16(&rt["StageTimes"])[0] <= 2);
    assert_eq!(rt["CycleCounter"], 1);
}

#[test]
fn item03_given_safe_off_right_after_boot_when_starting_then_boot_flashing_comes_first() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let put = BOOT + 2000;
    r.leave_safe(put, None, false);
    r.at(BOOT + 3000);
    assert_eq!(r.mode(), (4, 0));
    r.at(BOOT + 5400);
    assert_eq!(r.mode().0, 4);
    r.at(BOOT + 5700);
    assert_eq!(r.mode(), (5, 1));
    // r4: plano rodando 12,6 s depois do PUT.
    let mut t = BOOT + 5700;
    while r.at(t).mode().0 != 6 {
        t += 50;
    }
    assert_near(t - put, 12_550, "plan start after the PUT");
}

#[test]
fn item03_given_empty_conflict_table_when_leaving_safe_mode_then_the_device_refuses() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let mut base = r.get("/BaseController");
    base["Config"]["ForceSafeMode"] = json!(false);
    r.at(BOOT + 10_000);
    r.put("/BaseController", &base);
    let codes: Vec<u64> = r.codes(3).iter().map(|c| c.0).collect();
    assert_eq!(codes, vec![760, 201, 761]);
    r.at(BOOT + 30_000);
    assert_eq!(r.mode(), (2, 0));
}

// 4 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item04_given_plan_one_free_running_when_sampling_then_intervals_follow_the_measured_table() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    let seen = r.transitions(start, start + 50, start + 34_000);
    assert_sequence(
        &seen,
        &[
            (0, "GR"),
            (12_000, "YR"),
            (16_000, "RR"),
            (17_000, "RG"),
            (29_000, "RY"),
            (33_000, "RR"),
            (34_000, "GR"),
        ],
    );
}

#[test]
fn item04_given_plan_two_when_stage_three_wraps_then_group_one_keeps_green_without_clearance() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(51, 0);
    r.run_plan_from(start, Some(2));
    assert_eq!(r.rt()["CurrentPlanId"], 2);
    let seen = r.transitions(start, start + 50, start + 51_000 + 13_000);
    assert_sequence(
        &seen,
        &[
            (0, "GR"),
            (12_000, "YR"),
            (16_000, "RR"),
            (17_000, "RG"),
            (29_000, "RY"),
            (33_000, "RR"),
            (34_000, "GR"),
            (51_000 + 12_000, "YR"),
        ],
    );
}

// 5 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item05_given_plan_one_cycle_when_reading_real_time_then_counters_match() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    let counter = r.rt()["CycleCounter"].as_i64().unwrap();
    r.at(start + 12_050);
    assert!((array16(&r.rt()["StageTimes"])[0] - 120).abs() <= 2);
    r.at(start + 17_100);
    let st = array16(&r.rt()["StageTimes"]);
    assert_eq!(st[0], 170);
    assert!(st[1] <= 2);
    r.at(start + 34_100);
    let rt = r.rt();
    assert_eq!(array16(&rt["LastCycle"])[..3], [170, 170, 0]);
    assert_eq!(rt["CycleCounter"].as_i64().unwrap(), counter + 1);
    assert_eq!(rt["UTCTimestamp"].as_i64().unwrap(), (start + 34_100) / 1000);
    assert_eq!(rt["ExchangingPlan"], false);
}

// 6 ------------------------------------------------------------------------------------------------------------------

fn corrective(plan: Option<u8>, c: i64, residue: i64, offset_error: i64, stages: &[i64]) {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(c, residue);
    r.run_plan_from(start, plan);
    let rt = r.rt();
    assert_eq!(rt["OffsetError"], offset_error);
    assert_eq!(rt["Coordinated"], false);
    let total: i64 = stages.iter().sum::<i64>() * 100;
    r.at(start + total + 100);
    let rt = r.rt();
    assert_eq!(&array16(&rt["LastCycle"])[..stages.len()], stages);
    assert_eq!(rt["CycleCounter"], 2);
    assert_eq!(rt["OffsetError"], 0);
    assert_eq!(rt["Coordinated"], true);
    // O ciclo seguinte começa no ponto de sincronismo.
    assert_eq!(((start + total) / 1000).rem_euclid(c), 0);
}

#[test]
fn item06_given_plan_one_started_29_s_late_when_correcting_then_stage_one_is_lengthened() {
    corrective(None, 34, 29, -50, &[220, 170]);
}

#[test]
fn item06_given_plan_two_started_at_18_when_correcting_then_stages_are_cut_in_order() {
    corrective(Some(2), 51, 18, 180, &[90, 90, 150]);
}

#[test]
fn item06_given_plan_one_started_at_9_when_correcting_then_stages_are_cut_to_ninety() {
    corrective(None, 34, 9, 90, &[90, 160]);
}

// 7 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item07_given_friday_morning_when_selecting_then_plan_one_and_a_new_weekday_takes_over_at_cycle_end() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    assert_eq!(r.mode(), (6, 1));
    // Evento das 06:30 (plano 3) passa a valer às sextas (índice 5): entra só no fim do ciclo (regra B).
    r.at(start + 10_000);
    let mut event = r.get("/VirtualControllers/1/PeriodicEvents/3");
    event["WeekDays"][5] = json!(true);
    assert!(
        r.put("/VirtualControllers/1/PeriodicEvents/3", &event)
            .contains("Sucesso")
    );
    r.at(start + 33_900);
    assert_eq!(r.rt()["CurrentPlanId"], 1);
    r.at(start + 34_100);
    let rt = r.rt();
    assert_eq!(rt["CurrentPlanId"], 3);
    assert_eq!(rt["CycleTime"], 900);
    assert_eq!(array16(&rt["LastCycle"])[..2], [170, 170]);
}

// 8 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item08_given_forcing_early_in_stage_one_when_registered_then_plan_two_enters_after_safety_green() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    r.at(start + 1000);
    let force =
        json!({"ForcingActive": true, "ForcedPlanId": 2, "ForcedPlanDuration": 150, "ForcedPlanRunningTime": 0});
    r.put("/VirtualControllers/1/PlanForcing", &force);
    let mut t = start + 1000;
    while r.at(t).rt()["CurrentPlanId"] == 1 {
        t += 50;
    }
    let rt = r.rt();
    let cut = array16(&rt["LastCycle"])[0];
    assert!((40..=41).contains(&cut), "cut at {cut}");
    assert_near(t - start, 4000, "switch at the safety green");
    assert_eq!(rt["CycleCounter"], 2);
    assert_eq!(rt["OffsetError"], 0, "kept");
    assert_eq!(r.codes(1)[0], (774, "Plano forçado 2, virtual 1: Iniciado.".to_owned()));
    assert_eq!(r.g12(), "GR", "no clearance");
    r.at(start + 1000 + 7500);
    assert_eq!(r.get("/VirtualControllers/1/PlanForcing")["ForcedPlanRunningTime"], 7);
    // O estágio de entrada roda Duration − corte + 1 (r4: 41→130, 95→76, 40→131); depois 170 e 170.
    let ran = 171 - cut;
    let wrap = start + cut * 100 + (ran + 340) * 100;
    r.at(wrap + 100);
    let rt = r.rt();
    assert_eq!(array16(&rt["LastCycle"])[..3], [ran, 170, 170]);
    assert_eq!(rt["CurrentPlanId"], 2);
    let c = 51;
    let d_s = (wrap / 1000).rem_euclid(c);
    let expected = if d_s == 0 {
        0
    } else if 2 * d_s <= c {
        if 2 * d_s == c { -10 * d_s } else { 10 * d_s }
    } else {
        10 * (d_s - c)
    };
    assert_eq!(rt["OffsetError"], expected, "item 6 rule at the wrap");
}

#[test]
fn item08_given_forcing_late_in_stage_two_when_registered_then_plan_two_enters_at_stage_two() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    let put = start + 17_000 + 9500;
    r.at(put);
    let force =
        json!({"ForcingActive": true, "ForcedPlanId": 2, "ForcedPlanDuration": 150, "ForcedPlanRunningTime": 0});
    r.put("/VirtualControllers/1/PlanForcing", &force);
    let mut t = put;
    while r.at(t).rt()["CurrentPlanId"] == 1 {
        t += 50;
    }
    assert!(
        t - put <= 1000 + 50,
        "switch within the registration delay: {}",
        t - put
    );
    let rt = r.rt();
    let cut = array16(&rt["LastCycle"])[1];
    assert_eq!(array16(&rt["StageTimes"])[0], 0);
    assert!(array16(&rt["StageTimes"])[1] <= 2, "entered at stage 2");
    assert_eq!(r.g12(), "RG");
    // O estágio 2 do plano 2 roda Duration − corte + 1.
    let ran = 171 - cut;
    let end = t - 50 + ran * 100;
    let seen = r.transitions(end, t, end + 1500);
    assert_eq!(
        seen.last().unwrap().1,
        "GR",
        "stage 3 of plan 2 after the rest of stage 2"
    );
    assert_near(seen.last().unwrap().0, 0, "end of the entered stage");
}

// 9 ------------------------------------------------------------------------------------------------------------------

#[test]
fn item09_given_unforce_in_stage_three_when_cycle_ends_then_schedule_plan_returns() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    r.at(start + 1000);
    let force =
        json!({"ForcingActive": true, "ForcedPlanId": 2, "ForcedPlanDuration": 600, "ForcedPlanRunningTime": 0});
    r.put("/VirtualControllers/1/PlanForcing", &force);
    // Entrada em 4,0 s, estágio de entrada de 131 ds: o estágio 3 começa em 4,0 + 13,1 + 17,0 = 34,1 s.
    let stage3 = start + 34_100;
    let put = stage3 + 3000;
    r.at(put);
    assert_eq!(r.rt()["CurrentPlanId"], 2);
    assert!((array16(&r.rt()["StageTimes"])[2] - 30).abs() <= 2);
    let unforce =
        json!({"ForcingActive": false, "ForcedPlanId": 0, "ForcedPlanDuration": 86400, "ForcedPlanRunningTime": 0});
    r.put("/VirtualControllers/1/PlanForcing", &unforce);
    assert_eq!(r.codes(1)[0], (776, "Plano forçado 0, virtual 1: Alterado.".to_owned()));
    r.at(put + 2100);
    assert_eq!(
        r.codes(1)[0],
        (775, "Plano forçado 0, virtual 1: Encerrado.".to_owned())
    );
    r.at(put + 13_900);
    assert_eq!(r.rt()["CurrentPlanId"], 2, "plan 2 finishes its cycle");
    r.at(put + 14_100);
    let rt = r.rt();
    assert_eq!(rt["CurrentPlanId"], 1);
    assert_eq!(array16(&rt["LastCycle"])[1..3], [170, 170]);
    assert!(array16(&rt["StageTimes"])[0] <= 2, "plan 1 starts at stage 1");
}

#[test]
fn item09_given_forcing_duration_when_it_expires_then_775_and_plan_one_at_the_cycle_end() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    r.at(start + 1000);
    let force = json!({"ForcingActive": true, "ForcedPlanId": 2, "ForcedPlanDuration": 60, "ForcedPlanRunningTime": 0});
    r.put("/VirtualControllers/1/PlanForcing", &force);
    r.at(start + 2100);
    let registered = start + 2000;
    let expiry = registered + 60_000;
    r.at(expiry - 100);
    assert_eq!(r.get("/VirtualControllers/1/PlanForcing")["ForcingActive"], true);
    r.at(expiry + 100);
    assert_eq!(
        r.get("/VirtualControllers/1/PlanForcing"),
        json!({"ForcingActive": false, "ForcedPlanId": 2, "ForcedPlanDuration": 60, "ForcedPlanRunningTime": 0})
    );
    assert_eq!(
        r.codes(1)[0],
        (775, "Plano forçado 2, virtual 1: Encerrado.".to_owned())
    );
    // Plano 2 continua até o fim do ciclo dele; o plano 1 entra no estágio 1.
    let mut t = expiry + 100;
    let mut last_cycle_end = None;
    let mut prev = r.rt();
    while r.at(t).rt()["CurrentPlanId"] == 2 {
        let rt = r.rt();
        if rt["CycleCounter"] != prev["CycleCounter"] {
            last_cycle_end = Some(t);
        }
        prev = rt;
        t += 100;
        assert!(t < expiry + 60_000, "plan 1 never came back");
    }
    assert_eq!(last_cycle_end, None, "no plan-2 wrap after expiry");
    let rt = r.rt();
    assert!(array16(&rt["StageTimes"])[0] <= 2);
    assert_eq!(array16(&prev["StageTimes"]).iter().filter(|v| **v > 0).count(), 3);
}

// 10 -----------------------------------------------------------------------------------------------------------------

#[test]
fn item10_given_manual_hold_when_holding_and_releasing_then_green_is_kept_and_cleared_at_once() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    let on = start + 17_000 + 5600;
    r.at(on);
    assert_eq!(r.rt()["Coordinated"], true);
    r.strategy_manual(true);
    r.at(on + 50);
    assert_eq!(r.rt()["Coordinated"], false);
    r.at(on + 40_000);
    assert_eq!(r.g12(), "RG", "G2 still green");
    let held = array16(&r.rt()["StageTimes"])[1];
    assert!((held - 456).abs() <= 2, "StageTimes[1] {held}");
    r.strategy_manual(false);
    let off = on + 40_000;
    let counter = r.rt()["CycleCounter"].as_i64().unwrap();
    let seen = r.transitions(off, off + 50, off + 5200);
    assert_sequence(&seen, &[(50, "RY"), (4000, "RR"), (5000, "GR")]);
    let rt = r.rt();
    assert_eq!(rt["CycleCounter"].as_i64().unwrap(), counter + 1);
}

#[test]
fn item10_given_hold_of_200_s_when_green_reaches_max_green_then_yellow_comes_at_180_s() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    r.at(start + 1000);
    r.strategy_manual(true);
    let seen = r.transitions(start, start + 1000, start + 200_000);
    assert_eq!(seen[1].1, "YR");
    assert_near(seen[1].0, 180_000, "MaxGreen 1800 ds");
}

// 11 -----------------------------------------------------------------------------------------------------------------

#[test]
fn item11_given_emergency_when_demand_episodes_run_then_rule_a_enters_and_rule_b_returns() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    let enable = start + 20_300;
    r.at(enable);
    let body =
        json!({"Enable": true, "TrafficPlanId": 2, "DetectorGroupId": 1, "RequisitionMode": 1, "Demanded": false});
    r.put("/VirtualControllers/1/EmergencyPlan", &body);
    r.at(enable + 1000);
    assert_eq!(
        r.codes(1)[0],
        (894, "Plano de emergência 2, virtual 1: Iniciado.".to_owned())
    );
    assert_eq!(r.get("/VirtualControllers/1/EmergencyPlan")["Demanded"], true);
    // Invariantes ao longo de 3 min: entrar no plano 2 só com demanda; voltar ao 1 só em começo de ciclo (estágio 1).
    let mut prev = r.rt();
    let mut entries = 0;
    let mut returns = 0;
    let disable = enable + 180_000;
    let mut t = enable + 1000;
    while t < disable + 60_000 {
        r.at(t);
        if t >= disable && t < disable + 100 {
            r.put(
                "/VirtualControllers/1/EmergencyPlan",
                &json!({"Enable": false, "TrafficPlanId": 0, "DetectorGroupId": 0, "RequisitionMode": 0, "Demanded": false}),
            );
            assert_eq!(
                r.codes(1)[0],
                (896, "Plano de emergência 0, virtual 1: Alterado.".to_owned())
            );
        }
        let rt = r.rt();
        let demanded = r.get("/VirtualControllers/1/EmergencyPlan")["Demanded"] == true;
        match (prev["CurrentPlanId"].as_i64(), rt["CurrentPlanId"].as_i64()) {
            (Some(1), Some(2)) => {
                entries += 1;
                assert!(demanded, "plan 2 only on demand");
                // Entrada pela regra A num estágio > 1 (`StageTimes [0, n]`): `OffsetError` mantido. Com a demanda ativa
                // no fim do ciclo, o plano 2 também pode começar um ciclo novo no estágio 1, com a regra do item 6.
                if array16(&rt["StageTimes"])[1..].iter().any(|v| *v > 0) {
                    assert_eq!(rt["OffsetError"], prev["OffsetError"], "rule A keeps OffsetError");
                }
            }
            (Some(2), Some(1)) => {
                returns += 1;
                assert!(!demanded, "return only after the demand ended");
                assert!(array16(&rt["StageTimes"])[0] <= 2, "rule B: at a cycle start");
                assert_eq!(
                    rt["CycleCounter"].as_i64().unwrap(),
                    prev["CycleCounter"].as_i64().unwrap() + 1
                );
            }
            _ => {}
        }
        prev = rt;
        t += 100;
    }
    assert!(entries >= 1 && returns >= 1, "entries {entries}, returns {returns}");
    assert_eq!(r.rt()["CurrentPlanId"], 1, "back on the schedule after disable");
    assert_eq!(r.get("/VirtualControllers/1/EmergencyPlan")["Demanded"], false);
}

// 12 -----------------------------------------------------------------------------------------------------------------

#[test]
fn item12_given_engine_running_when_probing_config_paths_then_critical_ones_refuse_with_650() {
    let d = device(1);
    let mut r = Rig::new(&d, 1);
    let start = start_with_residue(34, 0);
    r.run_plan_from(start, None);
    r.at(start + 1000);
    let counter = r.rt()["CycleCounter"].clone();
    let refused = [
        "/CriticalConfig/SignalGroups",
        "/CriticalConfig/GreenConflictTable",
        "/CriticalConfig/SignalHeadFaultsByType",
        "/CriticalConfig/FaultIsolation",
        "/CriticalConfig/GroupFaultRecovery",
        "/CriticalConfig/GlobalSafetyParameters",
        "/CriticalConfig/StartupSequence",
        "/CriticalConfig/SpecialDemands/1",
    ];
    let accepted = [
        "/DetectorConfigs/Detectors",
        "/DetectorConfigs/GlobalConfig",
        "/ModuleConfigs",
        "/Clock/Config",
        "/Cabinet/Config",
        "/VirtualControllers/1/Config",
    ];
    for path in refused {
        let body = r.get(path);
        let reply = r.put(path, &body);
        assert_eq!(
            reply,
            format!("{{\"message\":\"{SAFE_BODY}\",\"statusCode\":650}}"),
            "{path}"
        );
    }
    for path in accepted {
        let body = r.get(path);
        assert_eq!(
            r.put(path, &body),
            "{\"message\":\"Sucesso\", \"statusCode\":200}",
            "{path}"
        );
    }
    assert_eq!(r.rt()["CycleCounter"], counter);
    assert_eq!(r.g12(), "GR");
}

// 13 -----------------------------------------------------------------------------------------------------------------

#[test]
fn item13_given_commands_without_effect_when_sent_then_colours_match_a_run_without_them() {
    let d = device(2);
    let mut with = Rig::new(&d, 1);
    let mut without = Rig::new(&d, 2);
    let start = start_with_residue(34, 0);
    with.run_plan_from(start, None);
    without.run_plan_from(start, None);
    let controls = json!({
        "RealTimeSetpoints": [{"Id": 1, "Enable": true, "PlanId": 1, "CycleTime": 500, "EnableCoordination": false,
                               "Offset": 0, "RunStage": [1, 2, 0, 0, 0, 0, 0, 0], "StageDuration": [300, 200, 0, 0, 0, 0, 0, 0]}],
        "RemoteManualInput": [{"Id": 1, "RemoteControlEnable": true, "AdvanceStage": true}],
        "ManualControlTimeout": 120, "RealtimeControlTimeout": 30
    });
    let mut mismatches = 0;
    for k in 0..600 {
        let t = start + 100 + k * 200;
        with.at(t);
        match k {
            10 | 60 | 110 => assert_eq!(
                with.put("/RealTimeControls", &controls),
                "{\"message\":\"Sucesso\", \"statusCode\":200}"
            ),
            150 => {
                let utc = t / 1000;
                let last = with.get("/Events/LastEvent")["LastEvent"].as_u64().unwrap();
                with.put(
                    "/Clock/State/Sources/1",
                    &json!({"Id": 1, "CurrentUTCEpoch": utc + 600, "SourceOk": true}),
                );
                assert_eq!(with.get("/Events/LastEvent")["LastEvent"].as_u64().unwrap(), last + 2);
                let codes: Vec<u64> = with.codes(2).iter().map(|c| c.0).collect();
                assert_eq!(codes, vec![631, 630]);
            }
            200 => {
                let state = with.get("/Clock/State");
                assert_eq!(
                    state["CurrentState"]["UTCEpoch"].as_i64().unwrap(),
                    t / 1000,
                    "main clock unchanged"
                );
                let (text, _) = with.call("002", "/Clock/State", Some(&state));
                assert!(text.starts_with("{\"message\":\"Não implementado\",\"statusCode\":501}"));
                let config = with.get("/Clock/Config");
                assert!(with.put("/Clock/Config", &config).contains("Sucesso"));
                let last = with.get("/Events/LastEvent")["LastEvent"].as_u64().unwrap();
                with.put(
                    "/Clock/State/Sources/1",
                    &json!({"Id": 1, "CurrentUTCEpoch": t / 1000, "SourceOk": true}),
                );
                assert_eq!(
                    with.get("/Events/LastEvent")["LastEvent"].as_u64().unwrap(),
                    last,
                    "no event on the way back"
                );
            }
            _ => {}
        }
        without.at(t);
        if with.colours() != without.colours() || with.rt()["StageTimes"] != without.rt()["StageTimes"] {
            mismatches += 1;
        }
    }
    assert_eq!(mismatches, 0);
}

// Avanço preguiçoso --------------------------------------------------------------------------------------------------

#[test]
fn given_instance_left_alone_for_hours_when_read_then_state_matches_one_polled_all_along() {
    // Doze horas de sexta a partir das 10:10 local cruzam o evento das 22:00 (plano 5): o salto de ciclos inteiros
    // tem de parar na troca da agenda e dar o mesmo estado que avançar amostra a amostra.
    let d = device(2);
    let mut polled = Rig::new(&d, 1);
    let mut idle = Rig::new(&d, 2);
    let start = start_with_residue(34, 0);
    polled.run_plan_from(start, None);
    idle.run_plan_from(start, None);
    let end = start + 12 * 3600 * 1000 + 7_300;
    let mut t = start;
    while t < end {
        t = (t + 5000).min(end);
        polled.at(t);
        polled.rt();
    }
    idle.at(end);
    let (a, b) = (polled.rt(), idle.rt());
    assert_eq!(a, b);
    assert_eq!(a["CurrentPlanId"], 5);
    assert_eq!(polled.colours(), idle.colours());
}
