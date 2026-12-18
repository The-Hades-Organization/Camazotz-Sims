//! Rotas do dispositivo: GET/POST/PUT/DELETE sobre os caminhos de BEHAVIOR.md §1, com a semântica observada.

use serde_json::{Map, Value, json};

use crate::clock::SourceWrite;
use crate::device::{Cx, DeviceError};
use crate::dynamic;
use crate::engine::VIRTUAL_CONTROLLERS;
use crate::events;
use crate::frame::Request;
use crate::store::conform;

/// O que a rota responde; o dispositivo monta o quadro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response {
    /// 200 com este corpo.
    Body(Vec<u8>),
    /// `{"message":"Sucesso", "statusCode":200}`.
    Success,
    /// Sucesso e a conexão cai em seguida.
    SuccessThenDrop,
    /// POST: `{"message":"Sucesso","id":N, "statusCode":200}`.
    Created(u32),
    Error(DeviceError),
    /// 501 com o defeito de enquadramento do dispositivo.
    NotImplemented,
    /// Credencial errada: eco do pedido com corpo vazio.
    AuthEcho,
}

const CANNOT_EDIT: DeviceError = DeviceError {
    code: 400,
    message: "Não foi possível editar",
};
const BAD_VC: DeviceError = DeviceError {
    code: 601,
    message: "Id de controlador virtual inválido",
};
const VC_MISMATCH: DeviceError = DeviceError {
    code: 780,
    message: "Erro na especificação do controlador virtual",
};
const SAME_SLOT: DeviceError = DeviceError {
    code: 805,
    message: "Já existe outro evento com o mesmo dia/horário",
};
const CRITICAL_NEEDS_SAFE: DeviceError = DeviceError {
    code: 650,
    message: "Configurações críticas necessitam do modo seguro habilitado",
};
const USER_EXISTS: DeviceError = DeviceError {
    code: 832,
    message: "Usuário já existe",
};

/// Máximos de `/Defines`.
const MAX_PLANS: u32 = 99;
const MAX_GROUPS: u32 = 99;
const MAX_EVENTS: u32 = 99;
const MAX_USERS: u32 = 11;

/// Modelos para registros criados do zero (formato e larguras).
const PLAN_TEMPLATE: &str = "/VirtualControllers/1/TrafficPlans/1";
const PERIODIC_TEMPLATE: &str = "/VirtualControllers/1/PeriodicEvents/1";
const USER_TEMPLATE: &str = "/Users/1";

/// Coleções com Id alocado pelo dispositivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Collection {
    TrafficPlans,
    PeriodicEvents,
    ScheduleEvents,
}

impl Collection {
    fn name(self) -> &'static str {
        match self {
            Self::TrafficPlans => "TrafficPlans",
            Self::PeriodicEvents => "PeriodicEvents",
            Self::ScheduleEvents => "ScheduleEvents",
        }
    }

    fn max(self) -> u32 {
        match self {
            Self::TrafficPlans => MAX_PLANS,
            Self::PeriodicEvents | Self::ScheduleEvents => MAX_EVENTS,
        }
    }

    fn parse(name: &str) -> Option<Self> {
        match name {
            "TrafficPlans" => Some(Self::TrafficPlans),
            "PeriodicEvents" => Some(Self::PeriodicEvents),
            "ScheduleEvents" => Some(Self::ScheduleEvents),
            _ => None,
        }
    }
}

/// Responde um pedido.
pub fn dispatch(cx: &mut Cx<'_>, req: &Request<'_>) -> Response {
    if !authorized(cx, req.login, req.pass) {
        return Response::AuthEcho;
    }
    let Ok(url) = std::str::from_utf8(req.url) else {
        return Response::NotImplemented;
    };
    let segments: Vec<&str> = url.trim_start_matches('/').split('/').collect();
    // O motor avança até agora antes de qualquer leitura ou escrita: eventos e escritas veem o estado de agora.
    let shared = cx.shared;
    shared.engine.advance(cx);
    let result = match req.method {
        b"000" => get(cx, &segments),
        b"001" => with_body(req.body, |body| post(cx, &segments, body)),
        b"002" => with_body(req.body, |body| put(cx, &segments, body)),
        b"003" => delete(cx, &segments),
        _ => Err(Fail::NotImplemented),
    };
    match result {
        Ok(response) => response,
        Err(Fail::NotImplemented) => Response::NotImplemented,
        Err(Fail::Device(err)) => Response::Error(err),
    }
}

enum Fail {
    NotImplemented,
    Device(DeviceError),
}

impl From<DeviceError> for Fail {
    fn from(err: DeviceError) -> Self {
        Self::Device(err)
    }
}

type Answer = Result<Response, Fail>;

/// Corpo JSON do pedido; um corpo que não é JSON não edita nada.
fn with_body(body: &[u8], f: impl FnOnce(&Value) -> Answer) -> Answer {
    if body.is_empty() {
        return f(&Value::Null);
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(value) => f(&value),
        Err(_) => Err(CANNOT_EDIT.into()),
    }
}

/// Credenciais: vazias (aperto de mão) ou um usuário com a mesma senha (BEHAVIOR.md §7).
fn authorized(cx: &Cx<'_>, login: &[u8], pass: &[u8]) -> bool {
    if login.is_empty() && pass.is_empty() {
        return true;
    }
    (1..=MAX_USERS).any(|id| {
        cx.doc(&format!("/Users/{id}")).is_some_and(|user| {
            let field = |name| {
                user.value
                    .get(name)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim_end()
                    .as_bytes()
            };
            field("Username") == login && field("Password") == pass
        })
    })
}

fn body(value: &Value) -> Response {
    Response::Body(serde_json::to_vec(value).unwrap_or_default())
}

fn stored(cx: &Cx<'_>, path: &str) -> Answer {
    cx.doc(path)
        .map(|doc| Response::Body(doc.wire.to_vec()))
        .ok_or(Fail::NotImplemented)
}

fn stored_value(cx: &Cx<'_>, path: &str) -> Value {
    cx.doc(path).map_or(Value::Null, |doc| doc.value.clone())
}

fn vc_of(segment: &str) -> Result<usize, Fail> {
    segment
        .parse::<usize>()
        .ok()
        .filter(|vc| (1..=VIRTUAL_CONTROLLERS).contains(vc))
        .ok_or(Fail::Device(BAD_VC))
}

fn id_of(segment: &str, max: u32) -> Option<u32> {
    segment.parse::<u32>().ok().filter(|id| (1..=max).contains(id))
}

// ---------------------------------------------------------------------------------------------------------------- GET

fn get(cx: &mut Cx<'_>, s: &[&str]) -> Answer {
    let shared = cx.shared;
    let engine = &shared.engine;
    match s {
        ["Device"] => Ok(body(&device(cx))),
        ["BaseController"] => {
            let state = engine.base_controller_state(cx);
            let config = stored_value(cx, "/BaseController")
                .get("Config")
                .cloned()
                .unwrap_or(Value::Null);
            Ok(body(&json!({"State": state, "Config": config})))
        }
        ["RealTime"] => {
            let list: Vec<Value> = (1..=VIRTUAL_CONTROLLERS).map(|vc| engine.real_time(cx, vc)).collect();
            Ok(body(&Value::Array(list)))
        }
        ["RealTime", "Detectors"] => {
            let configured = configured(cx);
            Ok(body(&dynamic::realtime_detectors(
                cx.inst.seed,
                cx.elapsed_ms(),
                &configured,
            )))
        }
        ["RealTime", vc] => {
            let vc = vc_of(vc).map_err(|_| Fail::NotImplemented)?;
            Ok(body(&engine.real_time(cx, vc)))
        }
        ["SignalGroupsStates"] => Ok(body(&engine.signal_groups_states(cx))),
        ["DetectorStates"] => {
            let configured = configured(cx);
            Ok(body(&dynamic::detector_states(
                cx.inst.seed,
                cx.elapsed_ms(),
                &configured,
            )))
        }
        ["DetectorRaw", "latest"] => {
            let configured = configured(cx);
            let (seed, elapsed, utc) = (cx.inst.seed, cx.elapsed_ms(), cx.utc());
            Ok(body(&dynamic::detector_raw(
                seed,
                elapsed,
                utc,
                &configured,
                &mut cx.inst.raw_tick,
            )))
        }
        ["ModuleStates"] => Ok(body(&dynamic::module_states(cx.inst.seed, cx.elapsed_ms()))),
        ["HealthCheckup"] => {
            let mut value = stored_value(cx, "/HealthCheckup");
            if let Some(field) = value.get_mut("LastRegisterUTCEpoch") {
                *field = Value::from(shared.boot_ms.div_euclid(1000));
            }
            Ok(body(&value))
        }
        ["Cabinet"] => {
            let config = stored_value(cx, "/Cabinet/Config");
            let state = stored_value(cx, "/Cabinet/State");
            Ok(body(&json!({"Config": config, "State": state})))
        }
        ["Clock", "State"] => Ok(body(&cx.inst.clock.state(
            &shared.clock_defaults,
            cx.host_ms,
            cx.timezone_min(),
        ))),
        // r2#55: GET de uma fonte é 501.
        ["Clock", "State", "Sources", ..] => Err(Fail::NotImplemented),
        ["Users"] => {
            let list: Vec<Value> = (1..=MAX_USERS)
                .filter_map(|id| cx.doc(&format!("/Users/{id}")).map(|doc| public_user(&doc.value)))
                .collect();
            Ok(body(&Value::Array(list)))
        }
        ["Users", id] => {
            let doc = id_of(id, MAX_USERS).and_then(|id| cx.doc(&format!("/Users/{id}")));
            Ok(doc.map_or_else(|| Response::Body(b"[]".to_vec()), |doc| body(&public_user(&doc.value))))
        }
        ["DetectorGroups"] => {
            let mut out = Vec::with_capacity(26_000);
            out.push(b'[');
            for id in 1..=MAX_GROUPS {
                if id > 1 {
                    out.push(b',');
                }
                match cx.doc(&format!("/DetectorGroups/{id}")) {
                    Some(doc) => out.extend_from_slice(&doc.wire),
                    None => out.extend_from_slice(&serde_json::to_vec(&free_group()).unwrap_or_default()),
                }
            }
            out.push(b']');
            Ok(Response::Body(out))
        }
        ["DetectorGroups", id] => {
            let id = id_of(id, MAX_GROUPS).ok_or(Fail::NotImplemented)?;
            match cx.doc(&format!("/DetectorGroups/{id}")) {
                Some(doc) => Ok(Response::Body(doc.wire.to_vec())),
                // r1 seq 1331: depois do DELETE o slot volta zerado, com Id 0.
                None => Ok(body(&free_group())),
            }
        }
        ["CriticalConfig", "SpecialDemands"] => {
            let mut out = b"[".to_vec();
            for vc in 1..=VIRTUAL_CONTROLLERS {
                if vc > 1 {
                    out.push(b',');
                }
                if let Some(doc) = cx.doc(&format!("/CriticalConfig/SpecialDemands/{vc}")) {
                    out.extend_from_slice(&doc.wire);
                }
            }
            out.push(b']');
            Ok(Response::Body(out))
        }
        ["CriticalConfig", "SpecialDemands", vc] => {
            let vc = vc_of(vc)?;
            stored(cx, &format!("/CriticalConfig/SpecialDemands/{vc}"))
        }
        ["VirtualControllers"] => {
            let list: Vec<Value> = (1..=VIRTUAL_CONTROLLERS).map(|vc| virtual_controller(cx, vc)).collect();
            Ok(body(&Value::Array(list)))
        }
        ["VirtualControllers", vc] => {
            let vc = vc_of(vc)?;
            Ok(body(&virtual_controller(cx, vc)))
        }
        ["VirtualControllers", vc, "State"] => {
            let vc = vc_of(vc)?;
            Ok(body(&engine.vc_state(cx, vc)))
        }
        ["VirtualControllers", vc, "PlanForcing"] => {
            let vc = vc_of(vc)?;
            let stored = stored_value(cx, &format!("/VirtualControllers/{vc}/PlanForcing"));
            Ok(body(&engine.plan_forcing(cx, vc, &stored)))
        }
        ["VirtualControllers", vc, "EmergencyPlan"] => {
            let vc = vc_of(vc)?;
            let stored = stored_value(cx, &format!("/VirtualControllers/{vc}/EmergencyPlan"));
            Ok(body(&engine.emergency_plan(cx, vc, &stored)))
        }
        ["VirtualControllers", vc, part @ ("Config" | "Strategy")] => {
            let vc = vc_of(vc)?;
            stored(cx, &format!("/VirtualControllers/{vc}/{part}"))
        }
        ["VirtualControllers", vc, kind] if Collection::parse(kind).is_some() => {
            let vc = vc_of(vc)?;
            let kind = Collection::parse(kind).unwrap_or(Collection::TrafficPlans);
            Ok(Response::Body(list(cx, vc, kind)))
        }
        ["VirtualControllers", vc, kind, id] if Collection::parse(kind).is_some() => {
            let vc = vc_of(vc)?;
            let kind = Collection::parse(kind).unwrap_or(Collection::TrafficPlans);
            let doc = id_of(id, kind.max()).and_then(|id| cx.doc(&item_path(vc, kind, id)));
            // r2#58 / r1 seq 2829: Id inexistente devolve 200 `[]`.
            Ok(doc.map_or_else(
                || Response::Body(b"[]".to_vec()),
                |doc| Response::Body(doc.wire.to_vec()),
            ))
        }
        ["Events", "LastEvent"] => Ok(body(&json!({"LastEvent": cx.inst.events.last_id(cx.elapsed_ms())}))),
        ["Events", offset, count] => {
            let (Ok(offset), Ok(count)) = (offset.parse::<u32>(), count.parse::<u32>()) else {
                return Err(Fail::NotImplemented);
            };
            Ok(body(&cx.inst.events.page(
                cx.elapsed_ms(),
                shared.boot_ms,
                offset,
                count,
            )))
        }
        // r2#14/31/51/54/56: 501 neste firmware.
        ["PowerInfo"] | ["RealTimeControls"] | ["Histories", ..] | ["Map", ..] => Err(Fail::NotImplemented),
        ["GPS" | "Defines" | "ControllerHealth" | "ModuleConfigs" | "Network" | "DetectorData"]
        | ["ControllerHealth", "RetainFault"]
        | ["Cabinet", "Config" | "State"]
        | ["Clock", "Config"]
        | ["DetectorConfigs", "Detectors" | "GlobalConfig"]
        | ["CriticalConfig", _] => stored(cx, &format!("/{}", s.join("/"))),
        _ => Err(Fail::NotImplemented),
    }
}

/// `/Device` com a identidade da instância.
fn device(cx: &Cx<'_>) -> Value {
    let mut value = stored_value(cx, "/Device");
    let mac = cx.inst.mac;
    let mac = format!(
        "{:02x}-{:02x}-{:02x}-{:02x}-{:02x}-{:02x}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    );
    if let Some(object) = value.as_object_mut() {
        object.insert("Serial".to_owned(), Value::String(cx.serial().into_owned()));
        object.insert("MacString".to_owned(), Value::String(mac));
    }
    value
}

/// Usuário sem a senha (BEHAVIOR.md §1: a senha nunca volta).
fn public_user(user: &Value) -> Value {
    let mut out = user.clone();
    if let Some(object) = out.as_object_mut() {
        object.shift_remove("Password");
    }
    out
}

fn free_group() -> Value {
    json!({"Id": 0, "Description": " ", "Detectors": [{"T":0,"S":0,"C":0}, {"T":0,"S":0,"C":0}, {"T":0,"S":0,"C":0},
        {"T":0,"S":0,"C":0}, {"T":0,"S":0,"C":0}, {"T":0,"S":0,"C":0}, {"T":0,"S":0,"C":0}, {"T":0,"S":0,"C":0}]})
}

fn configured(cx: &Cx<'_>) -> [bool; dynamic::DETECTORS] {
    let doc = cx.doc("/DetectorConfigs/Detectors");
    dynamic::configured(doc.as_ref().map(|d| &d.value))
}

fn virtual_controller(cx: &mut Cx<'_>, vc: usize) -> Value {
    let shared = cx.shared;
    let state = shared.engine.vc_state(cx, vc);
    let forcing = stored_value(cx, &format!("/VirtualControllers/{vc}/PlanForcing"));
    let forcing = shared.engine.plan_forcing(cx, vc, &forcing);
    let mut out = Map::new();
    out.insert("Id".to_owned(), Value::from(vc));
    out.insert(
        "Config".to_owned(),
        stored_value(cx, &format!("/VirtualControllers/{vc}/Config")),
    );
    out.insert("State".to_owned(), state);
    out.insert(
        "Strategy".to_owned(),
        stored_value(cx, &format!("/VirtualControllers/{vc}/Strategy")),
    );
    out.insert("PlanForcing".to_owned(), forcing);
    let emergency = stored_value(cx, &format!("/VirtualControllers/{vc}/EmergencyPlan"));
    out.insert(
        "EmergencyPlan".to_owned(),
        shared.engine.emergency_plan(cx, vc, &emergency),
    );
    Value::Object(out)
}

fn item_path(vc: usize, kind: Collection, id: u32) -> String {
    format!("/VirtualControllers/{vc}/{}/{id}", kind.name())
}

/// Lista de uma coleção do VC, por Id. Planos saem só com o cabeçalho (`th/`), sem `Stages`.
fn list(cx: &Cx<'_>, vc: usize, kind: Collection) -> Vec<u8> {
    let mut out = b"[".to_vec();
    let mut first = true;
    for id in 1..=kind.max() {
        let Some(doc) = cx.doc(&item_path(vc, kind, id)) else {
            continue;
        };
        if !first {
            out.push(b',');
        }
        first = false;
        if kind == Collection::TrafficPlans {
            let mut header = doc.value.clone();
            if let Some(object) = header.as_object_mut() {
                object.shift_remove("Stages");
            }
            out.extend_from_slice(&serde_json::to_vec(&header).unwrap_or_default());
        } else {
            out.extend_from_slice(&doc.wire);
        }
    }
    out.push(b']');
    out
}

// ---------------------------------------------------------------------------------------------------------------- PUT

/// Troca o registro inteiro em `path` pelo corpo no formato do registro atual (ou de `template`).
fn replace(cx: &mut Cx<'_>, path: &str, template: Option<&str>, body: &Value, users: bool) -> Value {
    let model = cx
        .doc(path)
        .or_else(|| template.and_then(|t| cx.doc(t)))
        .map_or(Value::Null, |doc| doc.value.clone());
    let value = if model.is_null() {
        body.clone()
    } else {
        conform(&model, Some(body), users)
    };
    cx.put(path, value.clone());
    value
}

fn put(cx: &mut Cx<'_>, s: &[&str], body: &Value) -> Answer {
    let shared = cx.shared;
    let engine = &shared.engine;
    if let ["CriticalConfig", ..] = s
        && !engine.in_safe_mode(cx)
    {
        // r4#1933–1960: todo o prefixo /CriticalConfig/ recusa com o motor rodando, antes de olhar o corpo.
        return Err(CRITICAL_NEEDS_SAFE.into());
    }
    match s {
        // r1 seq 1212–1230: recusados sempre, até com o corpo inalterado.
        ["ControllerHealth", "RetainFault"] | ["CriticalConfig", "DetectorImportanceConfig"] => Err(CANNOT_EDIT.into()),
        ["BaseController"] => {
            let before = force_safe_mode(&stored_value(cx, "/BaseController"));
            let written = replace(cx, "/BaseController", None, body, false);
            engine.on_safe_mode(cx, before, force_safe_mode(&written));
            Ok(Response::Success)
        }
        ["CriticalConfig", "SpecialDemands", vc] => {
            let vc = vc_of(vc)?;
            let given = body.get("VirtualControllerId").and_then(Value::as_u64);
            if given.and_then(|g| usize::try_from(g).ok()) != Some(vc) {
                // r1 seq 1221: VirtualControllerId 2 em /SpecialDemands/1.
                return Err(VC_MISMATCH.into());
            }
            let path = format!("/CriticalConfig/SpecialDemands/{vc}");
            replace(cx, &path, None, body, false);
            engine.on_config_written(cx, &path);
            Ok(Response::Success)
        }
        ["CriticalConfig", name] => {
            let path = format!("/CriticalConfig/{name}");
            if cx.doc(&path).is_none() {
                return Err(Fail::NotImplemented);
            }
            replace(cx, &path, None, body, false);
            engine.on_config_written(cx, &path);
            Ok(Response::Success)
        }
        ["DetectorConfigs", "Detectors" | "GlobalConfig"] | ["ModuleConfigs"] | ["Clock", "Config"] => {
            let path = format!("/{}", s.join("/"));
            replace(cx, &path, None, body, false);
            Ok(Response::Success)
        }
        ["Cabinet", "Config"] => {
            let lights = |v: &Value| v.get("InternalLights").and_then(Value::as_i64).unwrap_or(0);
            let before = lights(&stored_value(cx, "/Cabinet/Config"));
            let after = lights(&replace(cx, "/Cabinet/Config", None, body, false));
            // r1 seq 1298/1300: 0→1 registra 843, 1→0 registra 844.
            match (before != 0, after != 0) {
                (false, true) => {
                    cx.log(events::CABINET_LIGHT_ON);
                }
                (true, false) => {
                    cx.log(events::CABINET_LIGHT_OFF);
                }
                _ => {}
            }
            Ok(Response::Success)
        }
        ["Network"] => {
            replace(cx, "/Network", None, body, false);
            // r1 seq 1261–1266: 613, a sessão cai, e 611 quando a nova sessão abre.
            cx.log(events::NETWORK_RECONFIGURED);
            Ok(Response::SuccessThenDrop)
        }
        ["Clock", "State", "Sources", id] => {
            let id = id.parse::<i64>().unwrap_or(0);
            match cx.inst.clock.set_source(&shared.clock_defaults, id, body, cx.host_ms) {
                SourceWrite::Refused => Err(CANNOT_EDIT.into()),
                SourceWrite::Accepted { moved } => {
                    if moved {
                        // r3 Ids 457–458, r4 Ids 458–459: 630 e 631 no mesmo segundo; a volta não registra nada.
                        cx.log(events::CLOCK_CHANGE_REQUESTED);
                        cx.log(events::CLOCK_CHANGED);
                    }
                    Ok(Response::Success)
                }
            }
        }
        ["RealTimeControls"] => {
            engine.on_real_time_controls(cx, body)?;
            Ok(Response::Success)
        }
        [
            "VirtualControllers",
            vc,
            part @ ("Config" | "Strategy" | "PlanForcing" | "EmergencyPlan"),
        ] => {
            let vc = vc_of(vc)?;
            let path = format!("/VirtualControllers/{vc}/{part}");
            let before = stored_value(cx, &path);
            let written = replace(cx, &path, None, body, false);
            match *part {
                "PlanForcing" => engine.on_plan_forcing(cx, vc, &written),
                "Strategy" => engine.on_strategy(cx, vc, &before, &written),
                "EmergencyPlan" => engine.on_emergency_plan(cx, vc, &written),
                _ => {}
            }
            Ok(Response::Success)
        }
        ["VirtualControllers", vc, kind, id] if Collection::parse(kind).is_some() => {
            let vc = vc_of(vc)?;
            let kind = Collection::parse(kind).unwrap_or(Collection::TrafficPlans);
            let id = if kind == Collection::TrafficPlans {
                // r1 seq 1315: o Id do corpo endereça o plano, não a URL.
                body.get("Id")
                    .and_then(Value::as_u64)
                    .and_then(|i| u32::try_from(i).ok())
            } else {
                id.parse::<u32>().ok()
            }
            .filter(|id| (1..=kind.max()).contains(id))
            .ok_or(Fail::Device(CANNOT_EDIT))?;
            let path = item_path(vc, kind, id);
            let template = match kind {
                Collection::TrafficPlans => Some(PLAN_TEMPLATE),
                Collection::PeriodicEvents => Some(PERIODIC_TEMPLATE),
                Collection::ScheduleEvents => None,
            };
            let mut value = replace(cx, &path, template, body, false);
            set_id(&mut value, id);
            cx.put(&path, value);
            engine.on_config_written(cx, &path);
            Ok(Response::Success)
        }
        ["DetectorGroups", id] => {
            let id = id_of(id, MAX_GROUPS).ok_or(Fail::Device(CANNOT_EDIT))?;
            let path = format!("/DetectorGroups/{id}");
            let model = cx.doc(&path).map_or_else(free_group, |doc| doc.value.clone());
            // r1 seq 1325: a URL endereça o grupo; o Id do corpo é ignorado.
            let mut value = conform(&model, Some(body), false);
            set_id(&mut value, id);
            cx.put(&path, value);
            Ok(Response::Success)
        }
        ["Users", id] => {
            let id = id_of(id, MAX_USERS).ok_or(Fail::Device(CANNOT_EDIT))?;
            let path = format!("/Users/{id}");
            let old_password = cx.doc(&path).and_then(|d| d.value.get("Password").cloned());
            let mut value = replace(cx, &path, Some(USER_TEMPLATE), body, true);
            if body.get("Password").is_none()
                && let (Some(object), Some(password)) = (value.as_object_mut(), old_password)
            {
                object.insert("Password".to_owned(), password);
            }
            set_id(&mut value, id);
            cx.put(&path, value);
            Ok(Response::Success)
        }
        _ => Err(Fail::NotImplemented),
    }
}

fn force_safe_mode(value: &Value) -> bool {
    value
        .pointer("/Config/ForceSafeMode")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn set_id(value: &mut Value, id: u32) {
    if let Some(object) = value.as_object_mut()
        && object.contains_key("Id")
    {
        object.insert("Id".to_owned(), Value::from(id));
    }
}

// --------------------------------------------------------------------------------------------------------------- POST

fn post(cx: &mut Cx<'_>, s: &[&str], body: &Value) -> Answer {
    match s {
        ["VirtualControllers", vc, kind] if Collection::parse(kind).is_some() => {
            let vc = vc_of(vc)?;
            let kind = Collection::parse(kind).unwrap_or(Collection::TrafficPlans);
            if kind == Collection::PeriodicEvents && periodic_clash(cx, vc, body) {
                return Err(SAME_SLOT.into());
            }
            let id = free_id(cx, kind.max(), |id| item_path(vc, kind, id)).ok_or(Fail::Device(CANNOT_EDIT))?;
            let template = match kind {
                Collection::TrafficPlans => Some(PLAN_TEMPLATE),
                Collection::PeriodicEvents => Some(PERIODIC_TEMPLATE),
                Collection::ScheduleEvents => None,
            };
            let path = item_path(vc, kind, id);
            // r1 seq 1313: o Id do corpo é ignorado; o novo é o menor livre.
            let mut value = replace(cx, &path, template, body, false);
            set_id(&mut value, id);
            cx.put(&path, value);
            cx.shared.engine.on_config_written(cx, &path);
            Ok(Response::Created(id))
        }
        ["DetectorGroups"] => {
            // r1 seq 1324: o primeiro slot livre (Id 5 com 1–4 ocupados).
            let id = free_id(cx, MAX_GROUPS, |id| format!("/DetectorGroups/{id}")).ok_or(Fail::Device(CANNOT_EDIT))?;
            let mut value = conform(&free_group(), Some(body), false);
            set_id(&mut value, id);
            cx.put(&format!("/DetectorGroups/{id}"), value);
            Ok(Response::Created(id))
        }
        ["Users"] => {
            let wanted = body.get("Username").and_then(Value::as_str).unwrap_or("").trim_end();
            let clash = (1..=MAX_USERS).any(|id| {
                cx.doc(&format!("/Users/{id}"))
                    .is_some_and(|u| u.value.get("Username").and_then(Value::as_str).unwrap_or("").trim_end() == wanted)
            });
            if clash {
                // r1 seq 1336: mesmo Username → 832.
                return Err(USER_EXISTS.into());
            }
            let id = free_id(cx, MAX_USERS, |id| format!("/Users/{id}")).ok_or(Fail::Device(CANNOT_EDIT))?;
            let path = format!("/Users/{id}");
            let mut value = replace(cx, &path, Some(USER_TEMPLATE), body, true);
            set_id(&mut value, id);
            cx.put(&path, value);
            Ok(Response::Created(id))
        }
        _ => Err(Fail::NotImplemented),
    }
}

/// Menor Id livre (r1: 6 com 1–5 ocupados; sem lacunas não dá para distinguir de máximo + 1).
fn free_id(cx: &Cx<'_>, max: u32, path: impl Fn(u32) -> String) -> Option<u32> {
    (1..=max).find(|id| cx.doc(&path(*id)).is_none())
}

/// Já existe evento periódico com os mesmos dias e horário? (r1 seq 1318 → 805.)
fn periodic_clash(cx: &Cx<'_>, vc: usize, body: &Value) -> bool {
    let key = |v: &Value| {
        (
            v.get("WeekDays").cloned(),
            v.get("hour").and_then(Value::as_i64),
            v.get("minute").and_then(Value::as_i64),
            v.get("second").and_then(Value::as_i64),
        )
    };
    let wanted = key(body);
    (1..=MAX_EVENTS).any(|id| {
        cx.doc(&item_path(vc, Collection::PeriodicEvents, id))
            .is_some_and(|doc| key(&doc.value) == wanted)
    })
}

// ------------------------------------------------------------------------------------------------------------- DELETE

fn delete(cx: &mut Cx<'_>, s: &[&str]) -> Answer {
    let path = match s {
        ["VirtualControllers", vc, kind, id] if Collection::parse(kind).is_some() => {
            let vc = vc_of(vc)?;
            let kind = Collection::parse(kind).unwrap_or(Collection::TrafficPlans);
            let id = id_of(id, kind.max()).ok_or(Fail::Device(CANNOT_EDIT))?;
            item_path(vc, kind, id)
        }
        ["DetectorGroups", id] => format!(
            "/DetectorGroups/{}",
            id_of(id, MAX_GROUPS).ok_or(Fail::Device(CANNOT_EDIT))?
        ),
        ["Users", id] => format!("/Users/{}", id_of(id, MAX_USERS).ok_or(Fail::Device(CANNOT_EDIT))?),
        // r2#64: DELETE num recurso único é 501.
        _ => return Err(Fail::NotImplemented),
    };
    cx.delete(&path);
    let shared = cx.shared;
    shared.engine.on_config_written(cx, &path);
    Ok(Response::Success)
}
