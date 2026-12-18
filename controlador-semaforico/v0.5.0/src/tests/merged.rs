//! Integração do que veio da v0.4.1-dev: configuração de fora (`CTL_*`, `--state-dir`), perfil rodando, revisão 03,
//! falhas injetadas, rotas extras e as respostas de erro que o dispositivo de referência não mostrou. Onde a v0.4.1-dev
//! diverge do medido, o teste fixa o medido (BEHAVIOR.md) e o comentário diz de onde veio.

use std::path::PathBuf;

use controlador_semaforico::config::{self, Config, Faults};
use controlador_semaforico::device::{Device, InstanceIdentity, Outcome};
use controlador_semaforico::frame::{self, Parse, Rev03};
use controlador_semaforico::{BASELINE, RECORDING, load_baseline};
use serde_json::{Value, json};

/// 2026-12-18 12:57:46.000Z, boot da r2.
const BOOT: i64 = 1_797_598_666_000;

fn ids() -> Vec<InstanceIdentity> {
    vec![InstanceIdentity {
        serial: Some("SIM0000001".into()),
        mac: [0x02, 0, 0, 0, 0, 0x01],
    }]
}

fn device_with(config: Config, running: bool, boot: i64) -> Device {
    let mut base = load_baseline(BASELINE, RECORDING).expect("baseline");
    if running {
        config::apply_running_profile(&mut base);
    }
    if let Some(password) = &config.password {
        config::apply_password(&mut base, password);
    }
    Device::with_config(base, ids(), 1, boot, config)
}

struct Central<'a> {
    device: &'a Device,
    t: i64,
    ack: u16,
    login: &'static str,
    pass: &'static str,
}

impl<'a> Central<'a> {
    fn new(device: &'a Device) -> Self {
        Self {
            device,
            t: BOOT + 10_000,
            ack: 0,
            login: "0",
            pass: "0",
        }
    }

    fn frame(&mut self, method: &str, url: &str, body: &[u8]) -> Vec<u8> {
        self.ack += 1;
        let ack = [b'a' + (self.ack / 26 % 26) as u8, b'a' + (self.ack % 26) as u8];
        frame::request(&ack, method, url, self.login, self.pass, body)
    }

    fn send(&mut self, bytes: &[u8]) -> Vec<u8> {
        match self.device.handle(1, 1, bytes, &[], self.t) {
            Outcome::Reply(raw) | Outcome::ReplyThenDrop(raw) => raw,
            Outcome::Wait => panic!("no reply"),
        }
    }

    fn call(&mut self, method: &str, url: &str, body: Option<Value>) -> String {
        let body = body.map(|b| serde_json::to_vec(&b).unwrap()).unwrap_or_default();
        let req = self.frame(method, url, &body);
        let raw = self.send(&req);
        let Parse::Complete(reply, _) = frame::parse(&raw) else {
            panic!("not a frame");
        };
        String::from_utf8_lossy(reply.body).into_owned()
    }

    fn get(&mut self, url: &str) -> Value {
        let text = self.call("000", url, None);
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{url}: {e}: {text}"))
    }
    fn put(&mut self, url: &str, body: Value) -> String {
        self.call("002", url, Some(body))
    }
    fn post(&mut self, url: &str, body: Value) -> String {
        self.call("001", url, Some(body))
    }
    fn delete(&mut self, url: &str) -> String {
        self.call("003", url, None)
    }
}

const SUCCESS: &str = "{\"message\":\"Sucesso\", \"statusCode\":200}";

fn green(groups: &Value, g: usize) -> bool {
    groups[g]["DesiredState"][2] == true
}

#[test]
fn given_running_profile_when_booted_then_the_schedule_plan_alternates_groups_one_and_two() {
    // Padrão do executável (v0.4.1-dev parte rodando), com a configuração da r4: modo 2 e verdes alternados de G1/G2.
    let d = device_with(Config::default(), true, BOOT);
    let mut c = Central::new(&d);
    c.t = BOOT + 60_000;
    let base = c.get("/BaseController");
    assert_eq!(base["Config"]["ForceSafeMode"], false);
    assert_eq!(base["State"]["Mode"], 2, "BEHAVIOR.md §2: 2 fora do modo seguro");
    let (mut one, mut two) = (0, 0);
    for k in 0..800 {
        c.t = BOOT + 60_000 + k * 500;
        let groups = c.get("/SignalGroupsStates");
        assert!(
            !(green(&groups, 0) && green(&groups, 1)),
            "G1 and G2 green at once at {k}"
        );
        one += i32::from(green(&groups, 0));
        two += i32::from(green(&groups, 1));
    }
    assert!(one > 100 && two > 100, "G1 {one} G2 {two}");
    assert_ne!(c.get("/VirtualControllers/1/State")["CurrentPlanId"], 0);
}

#[test]
fn given_rev03_request_when_handled_then_the_reply_comes_back_in_rev03() {
    let d = device_with(Config::default(), false, BOOT);
    let mut c = Central::new(&d);
    let plain = c.frame("000", "/Device", b"");
    let raw = c.send(&frame::wrap_rev03(&plain));
    assert!(raw.starts_with(b"\x0103"));
    let Rev03::Complete(back, _) = frame::unwrap_rev03(&raw) else {
        panic!("reply is not rev03");
    };
    let Parse::Complete(reply, _) = frame::parse(&back) else {
        panic!("decoded reply is not a frame");
    };
    let device: Value = serde_json::from_slice(reply.body).unwrap();
    assert_eq!(device["Serial"], "SIM0000001");
}

#[test]
fn given_empty_credentials_when_leaving_the_handshake_then_the_request_is_echoed() {
    // BEHAVIOR.md §7: o aperto de mão (/Device, /GPS, /BaseController) vai sem credencial; o resto recebe o eco.
    let d = device_with(Config::default(), false, BOOT);
    let mut c = Central::new(&d);
    c.login = "";
    c.pass = "";
    for url in ["/Device", "/GPS", "/BaseController"] {
        assert!(c.get(url).is_object(), "{url}");
    }
    let req = c.frame("000", "/Clock/Config", b"");
    assert_eq!(c.send(&req), req);
    // Escrever sem credencial não é aperto de mão: volta o eco, sem o corpo (r1 seq 2831).
    let req = c.frame("002", "/BaseController", b"{}");
    let raw = c.send(&req);
    let Parse::Complete(echo, _) = frame::parse(&raw) else {
        panic!("echo is not a frame");
    };
    assert_eq!(
        (echo.method, echo.url, echo.body),
        (&b"002"[..], &b"/BaseController"[..], &b""[..])
    );
}

#[test]
fn given_login_retries_when_failing_then_the_instance_blocks_with_831_for_thirty_seconds() {
    // Medido: sem `CTL_LOGIN_RETRIES` não há bloqueio (MaxRetries 0); com ele, o 831 da v0.4.1-dev.
    let d = device_with(Config::default(), false, BOOT);
    let mut c = Central::new(&d);
    c.pass = "wrong";
    for _ in 0..10 {
        let req = c.frame("000", "/Clock/Config", b"");
        assert_eq!(c.send(&req), req);
    }
    let config = Config {
        login_retries: 3,
        password: Some("s3cret".to_owned()),
        ..Config::default()
    };
    let d = device_with(config, false, BOOT);
    let mut c = Central::new(&d);
    c.pass = "wrong";
    for _ in 0..2 {
        let req = c.frame("000", "/Clock/Config", b"");
        assert_eq!(c.send(&req), req);
    }
    let blocked = "{\"message\":\"Credencial inválida, tente novamente em alguns instantes\",\"statusCode\":831}";
    assert_eq!(c.call("000", "/Clock/Config", None), blocked);
    c.pass = "s3cret";
    c.t += 29_000;
    assert_eq!(c.call("000", "/Clock/Config", None), blocked);
    c.t += 1_000;
    assert!(c.get("/Clock/Config").is_object());
}

#[test]
fn given_injected_faults_when_reading_then_door_lamp_and_detector_show_them() {
    let config = Config {
        faults: Faults::parse("door,lamp:1,detector:2"),
        ..Config::default()
    };
    let d = device_with(config, true, BOOT);
    let mut c = Central::new(&d);
    c.t = BOOT + 1_000;
    let codes: Vec<u64> = c
        .get("/Events/0/20")
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["Code"].as_u64().unwrap())
        .collect();
    assert!(codes.contains(&841) && codes.contains(&1000), "{codes:?}");
    c.t = BOOT + 120_000;
    assert_eq!(c.get("/Cabinet/State")["DoorIsOpen"], true);
    assert_eq!(c.get("/Cabinet")["State"]["DoorIsOpen"], true);
    let health = c.get("/ControllerHealth");
    assert_eq!(health["SignalGroups"][0]["SignalHeads"][2]["NoCurrent"], true);
    assert_eq!(health["SignalGroups"][1]["SignalHeads"][2]["NoCurrent"], false);
    let states = c.get("/DetectorStates");
    assert_eq!(states[1]["ST"]["CS"], 4);
    assert_eq!(states[1]["ST"]["FS"], 1);
    let raw = c.get("/DetectorRaw/latest");
    assert!(raw["latest"].as_str().unwrap().contains("h=1F110000"));
    // G1 sem corrente no verde: o comando acende, a leitura não.
    let mut commanded = false;
    for k in 0..400 {
        c.t = BOOT + 120_000 + k * 500;
        let groups = c.get("/SignalGroupsStates");
        if green(&groups, 0) {
            commanded = true;
            assert_eq!(groups[0]["CurrentState"][2], false);
        }
    }
    assert!(commanded);
}

#[test]
fn given_extra_routes_flag_when_reading_then_unmeasured_routes_answer_and_default_is_501() {
    let d = device_with(Config::default(), true, BOOT);
    let mut c = Central::new(&d);
    c.t = BOOT + 300_000;
    for url in ["/Histories/Commands", "/Histories/Commands/0/5"] {
        assert!(c.call("000", url, None).contains("501"), "{url}");
    }
    // r2#10: o dispositivo devolveu agregados zerados.
    let stored = c.get("/DetectorData");
    let config = Config {
        extra_routes: true,
        ..Config::default()
    };
    let d = device_with(config, true, BOOT);
    let mut c = Central::new(&d);
    c.t = BOOT + 300_000;
    let history = c.get("/Histories/Commands/0/5");
    let list = history.as_array().unwrap();
    assert_eq!(list.len(), 5);
    assert_eq!(list[0]["Command"].as_array().unwrap().len(), 8);
    assert!(list[0]["Timestamp"].as_i64() > list[1]["Timestamp"].as_i64());
    let data = c.get("/DetectorData");
    assert_ne!(data, stored);
    assert_eq!(data["TS"].as_array().unwrap().len(), 12);
    let window = c.get("/DetectorRaw/5s");
    assert!(window["5s"].as_str().unwrap().starts_with("v=1;"));
    assert_eq!(c.get("/RealTime/TrafficPlans").as_array().unwrap().len(), 4);
    assert!(c.get("/CriticalConfig")["SignalGroups"].is_array());
    assert_eq!(c.get("/Events")["EventList"].as_array().unwrap().len(), 20);
}

#[test]
fn given_plan_writes_when_normalizing_then_cycle_follows_the_intervals_and_stored_plans_round_trip() {
    // r1 seq 1197–1203: regravar o que se leu não muda nada; a normalização da v0.4.1-dev só mexe em plano incoerente.
    let d = device_with(Config::default(), false, BOOT);
    let mut c = Central::new(&d);
    for id in 1..=5 {
        let path = format!("/VirtualControllers/1/TrafficPlans/{id}");
        let plan = c.get(&path);
        assert_eq!(c.put(&path, plan.clone()), SUCCESS);
        assert_eq!(c.get(&path), plan, "plan {id}");
    }
    let path = "/VirtualControllers/1/TrafficPlans/1";
    let mut plan = c.get(path);
    plan["Stages"][0]["Intervals"][0]["Duration"] = json!(150);
    plan["CycleTime"] = json!(1);
    c.put(path, plan);
    let stored = c.get(path);
    assert_eq!(stored["Stages"][0]["Duration"], 200);
    assert_eq!(stored["CycleTime"], 370);
}

#[test]
fn given_refused_writes_when_creating_or_removing_then_v041_error_envelopes_come_back() {
    let d = device_with(Config::default(), true, BOOT);
    let mut c = Central::new(&d);
    c.t = BOOT + 120_000;
    let cannot_remove = "{\"message\":\"Não foi possível remover\",\"statusCode\":403}";
    assert_eq!(c.delete("/VirtualControllers/1/TrafficPlans/30"), cannot_remove);
    let running = c.get("/VirtualControllers/1/State")["CurrentPlanId"].as_u64().unwrap();
    assert_ne!(running, 0);
    assert_eq!(
        c.delete(&format!("/VirtualControllers/1/TrafficPlans/{running}")),
        cannot_remove
    );
    assert!(
        c.delete("/Users/1")
            .contains("Não é possível remover o último usuário que é administrador")
    );
    assert_eq!(
        c.post("/VirtualControllers/1/TrafficPlans", json!([1, 2])),
        "{\"message\":\"Não foi possível criar\",\"statusCode\":400}"
    );
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ctl-v050-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn given_state_dir_when_rebooting_then_writes_and_event_ids_come_back() {
    let dir = scratch("persist");
    let config = Config {
        state_dir: Some(dir.clone()),
        ..Config::default()
    };
    let path = "/CriticalConfig/GlobalSafetyParameters";
    let (last, written) = {
        let d = device_with(config.clone(), false, BOOT);
        let mut c = Central::new(&d);
        let mut params = c.get(path);
        params["MinYellow"] = json!(31);
        assert_eq!(c.put(path, params.clone()), SUCCESS);
        c.t += 1_000;
        let last = c.get("/Events/LastEvent")["LastEvent"].as_u64().unwrap();
        (last, c.get(path))
    };
    assert!(dir.join("controller-SIM0000001.state.json").is_file());
    let d = device_with(config, false, BOOT + 3_600_000);
    let mut c = Central::new(&d);
    c.t = BOOT + 3_600_000 + 1_000;
    assert_eq!(c.get(path), written);
    let after = c.get("/Events/LastEvent")["LastEvent"].as_u64().unwrap();
    assert!(after > last, "event ids continue after reboot: {last} -> {after}");
    let page = c.get(&format!("/Events/{}/1", after - last + 2));
    assert!(page[0]["Id"].as_u64().unwrap() <= last);
    // Sem `--state-dir` nada é lido.
    let d = device_with(Config::default(), false, BOOT + 3_600_000);
    let mut c = Central::new(&d);
    assert_eq!(c.get(path)["MinYellow"], 30);
    let _ = std::fs::remove_dir_all(&dir);
}
