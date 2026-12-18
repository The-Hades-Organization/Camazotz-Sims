//! Integração: quadros entram no `Device` como os ganchos os entregam, e as respostas são lidas de volta como quadros.
//! Os comentários citam a observação (seq da r1, `r2#` da r2) que cada teste codifica.

use controlador_semaforico::device::{Device, InstanceIdentity, Outcome};
use controlador_semaforico::frame::{self, Parse};
use controlador_semaforico::{BASELINE, RECORDING, load_baseline};
use serde_json::{Value, json};

/// 2026-12-18 12:57:46.000Z, boot da r2.
const BOOT: i64 = 1_797_598_666_000;

fn device() -> Device {
    let base = load_baseline(BASELINE, RECORDING).expect("baseline");
    let ids = vec![
        InstanceIdentity {
            serial: Some("SIM0000001".into()),
            mac: [0x02, 0, 0, 0, 0, 0x01],
        },
        InstanceIdentity {
            serial: Some("SIM0000002".into()),
            mac: [0x02, 0, 0, 0, 0, 0x02],
        },
    ];
    Device::new(base, ids, 2, BOOT)
}

struct Reply {
    raw: Vec<u8>,
    body: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&self.body)))
    }
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

struct Central<'a> {
    device: &'a Device,
    instance: usize,
    session: u64,
    t: i64,
    ack: u16,
}

impl<'a> Central<'a> {
    fn new(device: &'a Device, instance: usize) -> Self {
        Self {
            device,
            instance,
            session: 1,
            t: BOOT + 10_000,
            ack: 0,
        }
    }

    fn raw(&mut self, method: &str, url: &str, login: &str, pass: &str, body: &[u8]) -> Outcome {
        self.ack += 1;
        let ack = [b'a' + (self.ack / 26 % 26) as u8, b'a' + (self.ack % 26) as u8];
        let req = frame::request(&ack, method, url, login, pass, body);
        self.device.handle(self.instance, self.session, &req, &[], self.t)
    }

    fn call(&mut self, method: &str, url: &str, body: Option<Value>) -> Reply {
        let body = body.map(|b| serde_json::to_vec(&b).unwrap()).unwrap_or_default();
        match self.raw(method, url, "0", "0", &body) {
            Outcome::Reply(raw) | Outcome::ReplyThenDrop(raw) => split(raw),
            Outcome::Wait => panic!("no reply to {method} {url}"),
        }
    }

    fn get(&mut self, url: &str) -> Reply {
        self.call("000", url, None)
    }
    fn put(&mut self, url: &str, body: Value) -> Reply {
        self.call("002", url, Some(body))
    }
    fn post(&mut self, url: &str, body: Value) -> Reply {
        self.call("001", url, Some(body))
    }
    fn delete(&mut self, url: &str) -> Reply {
        self.call("003", url, None)
    }
}

fn split(raw: Vec<u8>) -> Reply {
    let Parse::Complete(reply, _) = frame::parse(&raw) else {
        panic!("reply is not a frame: {}", String::from_utf8_lossy(&raw));
    };
    let body = reply.body.to_vec();
    Reply { raw, body }
}

const SUCCESS: &str = "{\"message\":\"Sucesso\", \"statusCode\":200}";

#[test]
fn given_handshake_without_credentials_when_reading_device_then_identity_is_the_instance_one() {
    // r2#1: /Device com LOGIN/PASS vazios; Serial e MAC da instância, modelo da gravação, larguras 20/10/10/5/40.
    let d = device();
    let mut c = Central::new(&d, 1);
    let Outcome::Reply(raw) = c.raw("000", "/Device", "", "", b"") else {
        panic!();
    };
    let reply = split(raw);
    let v = reply.json();
    assert_eq!(v["Serial"], "SIM0000001");
    assert_eq!(v["MacString"], "02-00-00-00-00-01");
    assert_eq!(v["Model"].as_str().unwrap().len(), 20);
    assert_eq!(v["FirmwareVersion"].as_str().unwrap().len(), 10);
    assert_eq!(v["Description"].as_str().unwrap().len(), 40);
    // Origem do quadro = serial; destino = origem do pedido.
    assert!(reply.raw.starts_with(b"\x010106"));
    assert_eq!(&reply.raw[7..18], b"SIM0000001\0");
}

#[test]
fn given_roundtrip_when_writing_then_reads_follow_and_other_instances_do_not() {
    // r1 seq 1197–1203: same → 0 diffs, tweak → 1 diff, restore → valor original exato.
    let d = device();
    let mut a = Central::new(&d, 1);
    let mut b = Central::new(&d, 2);
    let path = "/CriticalConfig/GlobalSafetyParameters";
    let original = a.get(path);
    assert_eq!(original.json()["MinYellow"], 30);
    let same = a.put(path, original.json());
    assert_eq!(same.text(), SUCCESS);
    assert_eq!(a.get(path).body, original.body);
    let mut tweak = original.json();
    tweak["MinYellow"] = json!(31);
    a.put(path, tweak);
    assert_eq!(a.get(path).json()["MinYellow"], 31);
    assert_eq!(
        b.get(path).body,
        original.body,
        "instance 2 must not see instance 1's write"
    );
    a.put(path, original.json());
    assert_eq!(a.get(path).body, original.body);
}

#[test]
fn given_mistyped_vc_config_when_putting_then_record_is_replaced_whole() {
    // r1 seq 2833 / r2#62: {"Enable":"yes"} → 200 e Enable:false, Description perdida.
    let d = device();
    let mut c = Central::new(&d, 1);
    assert_eq!(c.get("/VirtualControllers/1/Config").json()["Enable"], true);
    assert_eq!(
        c.put("/VirtualControllers/1/Config", json!({"Enable": "yes"})).text(),
        SUCCESS
    );
    let v = c.get("/VirtualControllers/1/Config").json();
    assert_eq!(v["Enable"], false);
    assert_eq!(v["Description"], " ");
    // O composto /VirtualControllers/1 enxerga a escrita.
    assert_eq!(c.get("/VirtualControllers/1").json()["Config"]["Enable"], false);
}

#[test]
fn given_traffic_plan_crud_when_exercised_then_observed_semantics_hold() {
    // r1 seq 1309–1316.
    let d = device();
    let mut c = Central::new(&d, 1);
    let plan1 = c.get("/VirtualControllers/1/TrafficPlans/1").json();
    let mut copy = plan1.clone();
    copy["Description"] = json!("Copia");
    let created = c.post("/VirtualControllers/1/TrafficPlans", copy);
    assert_eq!(created.text(), "{\"message\":\"Sucesso\",\"id\":6, \"statusCode\":200}");
    let list = c.get("/VirtualControllers/1/TrafficPlans").json();
    let ids: Vec<u64> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["Id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, vec![1, 2, 3, 4, 5, 6]);
    assert!(list[0].get("Stages").is_none(), "the list carries headers only");
    let plan6 = c.get("/VirtualControllers/1/TrafficPlans/6").json();
    assert_eq!(plan6["Id"], 6);
    assert_eq!(
        plan6["Stages"], plan1["Stages"],
        "stored garbage in unused stages is replayed"
    );
    assert_eq!(plan6["Description"].as_str().unwrap().len(), 40);
    // PUT em /6 com Id 1 no corpo sobrescreve o plano 1.
    let mut edit = plan1.clone();
    edit["Description"] = json!("Dois estágiosXX");
    assert_eq!(c.put("/VirtualControllers/1/TrafficPlans/6", edit).text(), SUCCESS);
    assert!(
        c.get("/VirtualControllers/1/TrafficPlans/1").json()["Description"]
            .as_str()
            .unwrap()
            .starts_with("Dois estágiosXX")
    );
    assert!(
        c.get("/VirtualControllers/1/TrafficPlans/6").json()["Description"]
            .as_str()
            .unwrap()
            .starts_with("Copia")
    );
    assert_eq!(c.delete("/VirtualControllers/1/TrafficPlans/6").text(), SUCCESS);
    assert_eq!(c.get("/VirtualControllers/1/TrafficPlans/6").text(), "[]");
    assert_eq!(
        c.get("/VirtualControllers/1/TrafficPlans")
            .json()
            .as_array()
            .unwrap()
            .len(),
        5
    );
    // r2#58: Id inexistente.
    assert_eq!(c.get("/VirtualControllers/1/TrafficPlans/99").text(), "[]");
}

#[test]
fn given_detector_group_crud_when_exercised_then_url_addresses_the_slot() {
    // r1 seq 1324–1331.
    let d = device();
    let mut c = Central::new(&d, 1);
    let groups = c.get("/DetectorGroups").json();
    assert_eq!(groups.as_array().unwrap().len(), 99);
    assert_eq!(groups[10]["Id"], 0);
    assert_eq!(groups[10]["Description"], " ");
    let mut copy = c.get("/DetectorGroups/1").json();
    let created = c.post("/DetectorGroups", copy.clone());
    assert_eq!(created.text(), "{\"message\":\"Sucesso\",\"id\":5, \"statusCode\":200}");
    copy["Description"] = json!("Editado");
    c.put("/DetectorGroups/5", copy);
    let five = c.get("/DetectorGroups/5").json();
    assert_eq!(five["Id"], 5);
    assert!(five["Description"].as_str().unwrap().starts_with("Editado"));
    assert!(
        c.get("/DetectorGroups/1").json()["Description"]
            .as_str()
            .unwrap()
            .starts_with("Aproxima")
    );
    assert_eq!(c.delete("/DetectorGroups/5").text(), SUCCESS);
    let freed = c.get("/DetectorGroups/5").json();
    assert_eq!(freed["Id"], 0);
    assert_eq!(freed["Detectors"][0], json!({"T": 0, "S": 0, "C": 0}));
}

#[test]
fn given_duplicates_when_posting_then_device_codes_are_returned() {
    let d = device();
    let mut c = Central::new(&d, 1);
    // r1 seq 1318: mesmo dia/horário → 805.
    let events = c.get("/VirtualControllers/1/PeriodicEvents").json();
    let mut copy = events[0].clone();
    copy["TrafficPlanId"] = json!(2);
    let clash = c.post("/VirtualControllers/1/PeriodicEvents", copy);
    assert_eq!(
        clash.text(),
        "{\"message\":\"Já existe outro evento com o mesmo dia/horário\",\"statusCode\":805}"
    );
    assert_eq!(c.get("/VirtualControllers/1/PeriodicEvents").json(), events);
    // r1 seq 1336: mesmo Username → 832.
    let user = c.get("/Users/1").json();
    let clash = c.post("/Users", user);
    assert_eq!(clash.text(), "{\"message\":\"Usuário já existe\",\"statusCode\":832}");
}

#[test]
fn given_new_user_when_created_then_it_can_log_in_and_password_is_hidden() {
    let d = device();
    let mut c = Central::new(&d, 1);
    let created = c.post(
        "/Users",
        json!({"Id": 1, "Description": "operador", "Username": "op", "Password": "segredo", "Permission": 2}),
    );
    assert_eq!(created.json()["id"], 2);
    let users = c.get("/Users").json();
    assert_eq!(users.as_array().unwrap().len(), 2);
    assert!(users[1].get("Password").is_none());
    assert_eq!(users[1]["Username"].as_str().unwrap().len(), 12);
    let Outcome::Reply(raw) = c.raw("000", "/Events/LastEvent", "op", "segredo", b"") else {
        panic!();
    };
    assert!(split(raw).text().starts_with("{\"LastEvent\":"));
}

#[test]
fn given_validation_errors_when_writing_then_device_errors_are_returned() {
    let d = device();
    let mut c = Central::new(&d, 1);
    // r1 seq 1221: VirtualControllerId 2 em /SpecialDemands/1 → 780, nada aplicado.
    let mut sd = c.get("/CriticalConfig/SpecialDemands/1").json();
    let before = c.get("/CriticalConfig/SpecialDemands/1").body;
    sd["VirtualControllerId"] = json!(2);
    assert_eq!(
        c.put("/CriticalConfig/SpecialDemands/1", sd).text(),
        "{\"message\":\"Erro na especificação do controlador virtual\",\"statusCode\":780}"
    );
    assert_eq!(c.get("/CriticalConfig/SpecialDemands/1").body, before);
    // r1 seq 2830: VC fora da faixa → 601.
    assert_eq!(
        c.get("/VirtualControllers/9").text(),
        "{\"message\":\"Id de controlador virtual inválido\",\"statusCode\":601}"
    );
    // r1 seq 1212–1230: sempre recusados.
    let cannot = "{\"message\":\"Não foi possível editar\",\"statusCode\":400}";
    let retain = c.get("/ControllerHealth/RetainFault").json();
    assert_eq!(c.put("/ControllerHealth/RetainFault", retain).text(), cannot);
    let importance = c.get("/CriticalConfig/DetectorImportanceConfig").json();
    assert_eq!(
        c.put("/CriticalConfig/DetectorImportanceConfig", importance).text(),
        cannot
    );
    // r1 seq 2832/2836: a tabela de conflitos aceita qualquer coisa.
    assert_eq!(
        c.put("/CriticalConfig/GreenConflictTable", json!({"nope": 1})).text(),
        SUCCESS
    );
    let table = c.get("/CriticalConfig/GreenConflictTable").json();
    assert_eq!(table.as_array().unwrap().len(), 8);
}

#[test]
fn given_unsupported_requests_when_sent_then_exact_501_with_framing_quirk() {
    // r2#14/57/63/64 e BEHAVIOR.md §9: CLEN 00050 para 48 bytes.
    let d = device();
    let mut c = Central::new(&d, 1);
    for (method, url) in [
        ("000", "/NoSuchResource"),
        ("000", "/PowerInfo"),
        ("000", "/RealTimeControls"),
        ("000", "/Histories/Commands/0/20"),
        ("000", "/Map/Defines"),
        ("000", "/CriticalConfig/FaultDetectionSensitivity"),
        ("000", "/Clock/State/Sources/0"),
        ("001", "/Clock/Config"),
        ("003", "/Network"),
    ] {
        let reply = c.call(method, url, if method == "001" { Some(json!({})) } else { None });
        assert!(
            reply
                .text()
                .starts_with("{\"message\":\"Não implementado\",\"statusCode\":501}"),
            "{url}"
        );
        assert!(reply.raw.windows(6).any(|w| w == b"00050\0"), "{url}");
    }
}

#[test]
fn given_wrong_password_when_requesting_then_request_is_echoed_with_empty_body() {
    // r1 quadros 5537/5538, seq 2831.
    let d = device();
    let req = frame::request(b"IC", "000", "/Events/LastEvent", "0", "wrong-password", b"");
    match d.handle(1, 1, &req, &[], BOOT + 10_000) {
        Outcome::Reply(raw) => assert_eq!(raw, req),
        other => panic!("{other:?}"),
    }
}

#[test]
fn given_network_put_when_replying_then_session_drops_and_next_session_logs_611() {
    // r1 seq 1261–1266 e eventos 851–856: 613 a cada PUT e 611 na volta.
    let d = device();
    let mut c = Central::new(&d, 1);
    // Fora das rajadas de saúde (5 s, 10 s, 15 s... depois do boot).
    c.t = BOOT + 12_000;
    let network = c.get("/Network").json();
    let last = c.get("/Events/LastEvent").json()["LastEvent"].as_u64().unwrap();
    let body = serde_json::to_vec(&network).unwrap();
    match c.raw("002", "/Network", "0", "0", &body) {
        Outcome::ReplyThenDrop(raw) => assert_eq!(split(raw).text(), SUCCESS),
        other => panic!("{other:?}"),
    }
    c.session = 2;
    c.t += 1030;
    let events = c.get("/Events/0/2").json();
    assert_eq!(events[0]["Code"], 611);
    assert_eq!(events[1]["Code"], 613);
    assert_eq!(events[1]["Id"].as_u64().unwrap(), last + 1);
    // Hostname vazio sai como " " e os campos estáticos com 16 bytes.
    let after = c.get("/Network").json();
    assert_eq!(after["ClientConn"]["Hostname"], " ");
    assert_eq!(after["IPConfig"]["Static"]["Address"].as_str().unwrap().len(), 16);
}

#[test]
fn given_cabinet_light_toggle_when_writing_then_843_and_844_are_logged() {
    // r1 seq 1298/1300, eventos 857–858.
    let d = device();
    let mut c = Central::new(&d, 1);
    let config = c.get("/Cabinet/Config").json();
    let mut on = config.clone();
    on["InternalLights"] = json!(1);
    c.put("/Cabinet/Config", on);
    assert_eq!(c.get("/Events/0/1").json()[0]["Code"], 843);
    c.put("/Cabinet/Config", config.clone());
    assert_eq!(c.get("/Events/0/1").json()[0]["Code"], 844);
    assert_eq!(c.get("/Events/0/1").json()[0]["Message"], "Gabinete: Luz Apagada");
    // Mesmo valor: nada.
    let last = c.get("/Events/LastEvent").json();
    c.put("/Cabinet/Config", config);
    assert_eq!(c.get("/Events/LastEvent").json(), last);
    assert_eq!(c.get("/Cabinet").json()["Config"]["InternalLights"], 0);
}

#[test]
fn given_clock_writes_when_reading_then_utc_local_and_frame_time_follow() {
    let d = device();
    let mut c = Central::new(&d, 1);
    // r1 seq 2779: fonte 0 não existe → 400.
    assert_eq!(
        c.put(
            "/Clock/State/Sources/0",
            json!({"Id": 0, "CurrentUTCEpoch": 1, "SourceOk": true})
        )
        .text(),
        "{\"message\":\"Não foi possível editar\",\"statusCode\":400}"
    );
    let state = c.get("/Clock/State").json();
    let utc = (c.t / 1000) as u64;
    assert_eq!(state["CurrentState"]["UTCEpoch"].as_u64().unwrap(), utc);
    assert_eq!(state["CurrentState"]["LocalEpoch"].as_u64().unwrap(), utc - 10_800);
    // A data/hora do quadro é local (BEHAVIOR.md §9: 09:47:35 às 12:47:35Z).
    let raw = c.get("/GPS").raw;
    assert!(
        raw.windows(9).any(|w| w == b"\x0018/12/20"),
        "{}",
        String::from_utf8_lossy(&raw)
    );
    assert!(
        raw.windows(4).any(|w| w == b"\x0009:"),
        "{}",
        String::from_utf8_lossy(&raw)
    );
    // +1 h pela fonte 1 (BEHAVIOR.md §3, r3#12412): o relógio principal não muda; 630 e 631; fontes 2–4 com −3600.
    let last = c.get("/Events/LastEvent").json()["LastEvent"].as_u64().unwrap();
    c.put(
        "/Clock/State/Sources/1",
        json!({"Id": 1, "CurrentUTCEpoch": utc + 3600, "SourceOk": true}),
    );
    let state = c.get("/Clock/State").json();
    assert_eq!(state["CurrentState"]["UTCEpoch"].as_u64().unwrap(), utc);
    assert_eq!(state["CurrentState"]["SourceOk"], true);
    assert_eq!(state["Sources"][1]["DeviationFromMain"], -3600);
    assert_eq!(c.get("/RealTime/1").json()["UTCTimestamp"].as_u64().unwrap(), utc);
    let events = c.get("/Events/0/2").json();
    assert_eq!(events[0]["Code"], 631);
    assert_eq!(events[1]["Code"], 630);
    assert_eq!(events[1]["Id"].as_u64().unwrap(), last + 1);
    // A volta não registra nada e as fontes 2–4 mantêm o desvio (r3#13045).
    c.put(
        "/Clock/State/Sources/1",
        json!({"Id": 1, "CurrentUTCEpoch": utc, "SourceOk": true}),
    );
    assert_eq!(
        c.get("/Events/LastEvent").json()["LastEvent"].as_u64().unwrap(),
        last + 2
    );
    assert_eq!(c.get("/Clock/State").json()["Sources"][2]["DeviationFromMain"], -3600);
    // `PUT /Clock/State` é só leitura: 501 (r4#11012).
    let reply = c.put("/Clock/State", state);
    assert!(
        reply
            .text()
            .starts_with("{\"message\":\"Não implementado\",\"statusCode\":501}")
    );
    // Fuso novo.
    let mut config = c.get("/Clock/Config").json();
    config["TimezoneOffset"] = json!(-179);
    c.put("/Clock/Config", config);
    let state = c.get("/Clock/State").json();
    assert_eq!(state["CurrentState"]["LocalEpoch"].as_u64().unwrap(), utc - 179 * 60);
}

#[test]
fn given_plan_forcing_when_time_passes_then_running_time_counts_seconds() {
    // r1 seq 1340–1903: +1 por segundo desde o PUT; desforçar volta ao corpo original.
    let d = device();
    let mut c = Central::new(&d, 1);
    let original = c.get("/VirtualControllers/1/PlanForcing").json();
    c.put(
        "/VirtualControllers/1/PlanForcing",
        json!({"ForcingActive": true, "ForcedPlanId": 2, "ForcedPlanDuration": 300, "ForcedPlanRunningTime": 0}),
    );
    c.t += 300;
    assert_eq!(
        c.get("/VirtualControllers/1/PlanForcing").json()["ForcedPlanRunningTime"],
        0
    );
    c.t += 115_030;
    assert_eq!(
        c.get("/VirtualControllers/1/PlanForcing").json()["ForcedPlanRunningTime"],
        115
    );
    assert_eq!(
        c.get("/VirtualControllers/1").json()["PlanForcing"]["ForcedPlanRunningTime"],
        115
    );
    c.put("/VirtualControllers/1/PlanForcing", original.clone());
    assert_eq!(c.get("/VirtualControllers/1/PlanForcing").json(), original);
}

#[test]
fn given_safe_mode_off_with_empty_conflict_table_when_writing_then_device_falls_back() {
    // Histórico do armazenamento (sd-before Ids 45–47): 761, 201, 760.
    let d = device();
    let mut c = Central::new(&d, 1);
    let mut base = c.get("/BaseController").json();
    assert_eq!(base["Config"]["ForceSafeMode"], true);
    assert_eq!(
        base["State"],
        json!({"Mode": 0, "Health": 0, "SafeModeSwitchActive": false, "InternalModeSwitchActive": true})
    );
    let last = c.get("/Events/LastEvent").json();
    // r1 seq 2313: repetir true não registra nada.
    c.put("/BaseController", base.clone());
    assert_eq!(c.get("/Events/LastEvent").json(), last);
    base["Config"]["ForceSafeMode"] = json!(false);
    c.put("/BaseController", base);
    let codes: Vec<u64> = c
        .get("/Events/0/3")
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["Code"].as_u64().unwrap())
        .collect();
    assert_eq!(codes, vec![760, 201, 761]);
    assert_eq!(c.get("/BaseController").json()["Config"]["ForceSafeMode"], false);
}

#[test]
fn given_safe_mode_when_sampling_signal_groups_then_groups_one_and_two_flash_yellow() {
    // BEHAVIOR.md §2.1: tudo apagado logo depois do boot; depois amarelo piscante 1 Hz nos grupos 1–2.
    let d = device();
    let mut c = Central::new(&d, 1);
    c.t = BOOT + 500;
    let boot = c.get("/SignalGroupsStates").json();
    assert!(
        boot.as_array()
            .unwrap()
            .iter()
            .all(|g| g["IsConnected"] == false && g["CurrentState"] == json!([false, false, false, false]))
    );
    let mut on = 0;
    for k in 0..40 {
        c.t = BOOT + 20_000 + k * 100;
        let groups = c.get("/SignalGroupsStates").json();
        assert_eq!(groups[0]["DesiredState"], groups[1]["DesiredState"]);
        for g in 2..8 {
            assert_eq!(groups[g]["DesiredState"], json!([false, false, false, false]));
        }
        assert_eq!(groups[7]["CurrentState"], json!([true, true, true, true]));
        if groups[0]["DesiredState"] == json!([false, true, false, false]) {
            on += 1;
        } else {
            assert_eq!(groups[0]["DesiredState"], json!([false, false, false, false]));
        }
    }
    assert_eq!(on, 20, "50% duty over 4 s at 100 ms sampling");
    let state = c.get("/VirtualControllers/1/State").json();
    assert_eq!(
        state,
        json!({"Mode": 2, "CurrentPlanId": 0, "UsedGroups": [true, true, false, false, false, false, false, false]})
    );
    assert_eq!(c.get("/VirtualControllers/2/State").json()["Mode"], 1);
    assert_eq!(c.get("/RealTime").json().as_array().unwrap().len(), 4);
}

#[test]
fn given_split_and_pipelined_frames_when_delivered_then_each_frame_is_answered_once() {
    let d = device();
    let a = frame::request(b"aa", "000", "/GPS", "0", "0", b"");
    let b = frame::request(
        b"ab",
        "001",
        "/DetectorGroups",
        "0",
        "0",
        br#"{"Id":1,"Description":"x"}"#,
    );
    let (head, tail) = b.split_at(40);
    // O GPS inteiro e o começo do POST: só o GPS é respondido.
    let Outcome::Reply(first) = d.handle(1, 1, &[a.clone(), head.to_vec()].concat(), &[], BOOT + 9_000) else {
        panic!("the complete frame must be answered");
    };
    let Parse::Complete(gps, len) = frame::parse(&first) else {
        panic!()
    };
    assert_eq!(len, first.len(), "exactly one reply frame");
    assert_eq!(gps.url, b"/GPS");
    // Dois quadros inteiros de uma vez: duas respostas.
    let Outcome::Reply(two) = d.handle(2, 1, &[a.clone(), a.clone()].concat(), &[], BOOT + 9_000) else {
        panic!()
    };
    let Parse::Complete(_, len) = frame::parse(&two) else {
        panic!()
    };
    assert!(matches!(frame::parse(&two[len..]), Parse::Complete(_, n) if len + n == two.len()));
    let Outcome::Reply(raw) = d.handle(1, 1, tail, &[], BOOT + 9_000) else {
        panic!("tail must complete the frame");
    };
    assert_eq!(
        split(raw).text(),
        "{\"message\":\"Sucesso\",\"id\":5, \"statusCode\":200}"
    );
}

#[test]
fn given_time_when_reading_events_then_health_bursts_and_boot_burst_are_there() {
    // BEHAVIOR.md §6: boot 632/102/100, 611 na sessão; rajadas de 903/901 a cada 5 s.
    let d = device();
    let mut c = Central::new(&d, 1);
    c.t = BOOT + 1_000;
    let first = c.get("/Events/0/20").json();
    let codes: Vec<u64> = first
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["Code"].as_u64().unwrap())
        .collect();
    assert_eq!(codes, vec![611, 100, 102, 632]);
    c.t = BOOT + 31_000;
    let last = c.get("/Events/LastEvent").json()["LastEvent"].as_u64().unwrap();
    assert_eq!(last, 4 + 6 * 10);
    let page = c.get("/Events/0/20").json();
    assert_eq!(page.as_array().unwrap().len(), 20);
    assert_eq!(page[0]["Id"].as_u64().unwrap(), last);
}

#[test]
fn given_detectors_when_reading_then_configured_channels_and_raw_delta() {
    let d = device();
    let mut c = Central::new(&d, 1);
    let states = c.get("/DetectorStates").json();
    let linked = states.as_array().unwrap().iter().filter(|s| s["ST"]["LS"] == 1).count();
    assert_eq!(linked, 14, "r1: S1–S4 C1–4 except S3C4 and S4C4");
    let raw = c.get("/DetectorRaw/latest").json();
    assert!(
        raw["latest"]
            .as_str()
            .unwrap()
            .contains("h=111100001111000011100000111000000000000000000000;")
    );
    assert_eq!(c.get("/ModuleStates").json().as_array().unwrap().len(), 6);
    assert_eq!(
        c.get("/HealthCheckup").json()["LastRegisterUTCEpoch"].as_i64().unwrap(),
        BOOT / 1000
    );
}
