//! Rotas do dispositivo: GET/POST/PUT/DELETE sobre os caminhos de BEHAVIOR.md §1, com a semântica observada.

use serde_json::{Map, Value, json};

use crate::clock::SourceWrite;
use crate::device::{Cx, DeviceError};
use crate::dynamic;
use crate::engine::plan::{self, MAX_STAGES};
use crate::engine::{SIGNAL_GROUPS, VIRTUAL_CONTROLLERS};
use crate::events;
use crate::frame::Request;
use crate::store::conform;
use crate::traffic::Traffic;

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
// Textos da v0.4.1-dev para casos que o dispositivo de referência não mostrou.
const CANNOT_CREATE: DeviceError = DeviceError {
    code: 400,
    message: "Não foi possível criar",
};
const LIMIT: DeviceError = DeviceError {
    code: 400,
    message: "Não é possível criar novos itens pois o limite foi excedido",
};
const CANNOT_REMOVE: DeviceError = DeviceError {
    code: 403,
    message: "Não foi possível remover",
};
const LAST_USER: DeviceError = DeviceError {
    code: 400,
    message: "Não é possível remover o último usuário que é administrador",
};
const BLOCKED: DeviceError = DeviceError {
    code: 831,
    message: "Credencial inválida, tente novamente em alguns instantes",
};
/// Quanto dura o bloqueio depois de `CTL_LOGIN_RETRIES` erros seguidos (v0.4.1-dev).
const BLOCK_MS: i64 = 30_000;
/// Rotas que o dispositivo responde sem credencial: o aperto de mão do lado central (BEHAVIOR.md §7).
const ANONYMOUS: [&[u8]; 3] = [b"/Device", b"/GPS", b"/BaseController"];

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
    if let Some(refusal) = check_credentials(cx, req) {
        return refusal;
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

/// Credenciais (BEHAVIOR.md §7): o aperto de mão (`GET /Device`, `/GPS`, `/BaseController`) vai sem credencial; o
/// resto precisa de um usuário com a mesma senha, e uma credencial errada recebe o eco do pedido. Com
/// `CTL_LOGIN_RETRIES` (v0.4.1-dev; o dispositivo medido tem o bloqueio desligado), tantos erros seguidos bloqueiam a
/// instância por 30 s com 831.
fn check_credentials(cx: &mut Cx<'_>, req: &Request<'_>) -> Option<Response> {
    let handshake = req.method == b"000" && ANONYMOUS.contains(&req.url);
    if handshake && req.login.is_empty() && req.pass.is_empty() {
        return None;
    }
    let retries = cx.shared.config.login_retries;
    if retries > 0 && cx.host_ms < cx.inst.blocked_until {
        return Some(Response::Error(BLOCKED));
    }
    if authorized(cx, req.login, req.pass) {
        cx.inst.login_failures = 0;
        return None;
    }
    if retries > 0 {
        cx.inst.login_failures += 1;
        if cx.inst.login_failures >= retries {
            cx.inst.login_failures = 0;
            cx.inst.blocked_until = cx.host_ms + BLOCK_MS;
            return Some(Response::Error(BLOCKED));
        }
    }
    Some(Response::AuthEcho)
}

/// Um usuário com este login e esta senha.
fn authorized(cx: &Cx<'_>, login: &[u8], pass: &[u8]) -> bool {
    if login.is_empty() {
        return false;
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
        // Sob `CTL_EXTRA_ROUTES` as rotas da v0.4.1-dev vêm antes das medidas (`/DetectorData`, `/RealTime/...`).
        _ if shared.config.extra_routes
            && let Some(answer) = extra_get(cx, s) =>
        {
            answer
        }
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
        ["RealTime", "Detectors"] => Ok(body(&Traffic::new(cx).realtime())),
        ["RealTime", vc] => {
            let vc = vc_of(vc).map_err(|_| Fail::NotImplemented)?;
            Ok(body(&engine.real_time(cx, vc)))
        }
        ["SignalGroupsStates"] => Ok(body(&engine.signal_groups_states(cx))),
        ["DetectorStates"] => Ok(body(&Traffic::new(cx).states())),
        ["DetectorRaw", "latest"] => {
            let traffic = Traffic::new(cx);
            let utc = cx.utc();
            Ok(body(&traffic.raw_latest(utc, &mut cx.inst.raw_tick)))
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
            let state = cabinet_state(cx);
            Ok(body(&json!({"Config": config, "State": state})))
        }
        ["Cabinet", "State"] => Ok(body(&cabinet_state(cx))),
        ["ControllerHealth"] => Ok(body(&controller_health(cx))),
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
        ["GPS" | "Defines" | "ModuleConfigs" | "Network" | "DetectorData"]
        | ["ControllerHealth", "RetainFault"]
        | ["Cabinet", "Config"]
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

/// `/Cabinet/State` com a porta de `CTL_FAULTS=door` (v0.4.1-dev).
fn cabinet_state(cx: &Cx<'_>) -> Value {
    let mut state = stored_value(cx, "/Cabinet/State");
    if cx.shared.config.faults.door
        && let Some(door) = state.get_mut("DoorIsOpen")
    {
        *door = Value::Bool(true);
    }
    state
}

/// `/ControllerHealth` com os focos verdes sem corrente de `CTL_FAULTS=lamp:<g>` (v0.4.1-dev).
fn controller_health(cx: &Cx<'_>) -> Value {
    let mut health = stored_value(cx, "/ControllerHealth");
    let faults = &cx.shared.config.faults;
    if let Some(groups) = health.get_mut("SignalGroups").and_then(Value::as_array_mut) {
        for (g, group) in groups.iter_mut().enumerate() {
            if faults.lamp(g)
                && let Some(green) = group.pointer_mut("/SignalHeads/2/NoCurrent")
            {
                *green = Value::Bool(true);
            }
        }
    }
    health
}

/// Rotas que o dispositivo de referência não mostrou (`CTL_EXTRA_ROUTES`, v0.4.1-dev). `None`: a rota segue o caminho
/// medido.
fn extra_get(cx: &mut Cx<'_>, s: &[&str]) -> Option<Answer> {
    let page = |offset: &str, count: &str| Some((offset.parse::<u32>().ok()?, count.parse::<u32>().ok()?.min(20)));
    let shared = cx.shared;
    let answer = match s {
        ["DetectorData"] => Ok(body(&Traffic::new(cx).data())),
        ["DetectorRaw", window @ ("5s" | "10s" | "30s")] => {
            let seconds = window.trim_end_matches('s').parse().unwrap_or(5);
            let traffic = Traffic::new(cx);
            let mut object = Map::new();
            object.insert(
                (*window).to_owned(),
                Value::String(traffic.raw_window(cx.utc(), seconds)),
            );
            Ok(body(&Value::Object(object)))
        }
        ["Histories", "Commands"] => Ok(body(&command_history(cx, 0, 20))),
        ["Histories", "Commands", offset, count] => {
            let (offset, count) = page(offset, count)?;
            Ok(body(&command_history(cx, offset, count)))
        }
        ["Events"] => {
            let elapsed = cx.elapsed_ms();
            let list = cx.inst.events.page(elapsed, shared.boot_ms, 0, 20);
            Ok(body(
                &json!({"LastEvent": cx.inst.events.last_id(elapsed), "EventList": list}),
            ))
        }
        ["Events", "EventList", offset, count] => {
            let (offset, count) = page(offset, count)?;
            Ok(body(&cx.inst.events.page(
                cx.elapsed_ms(),
                shared.boot_ms,
                offset,
                count,
            )))
        }
        ["RealTime", "TrafficPlans"] => {
            let list: Vec<Value> = (1..=VIRTUAL_CONTROLLERS)
                .map(|vc| shared.engine.real_time(cx, vc))
                .collect();
            Ok(body(&Value::Array(list)))
        }
        ["RealTime", "TrafficPlans", vc] => {
            let vc = vc_of(vc).ok()?;
            Ok(body(&shared.engine.real_time(cx, vc)))
        }
        ["CriticalConfig"] => {
            let mut object = Map::new();
            for name in [
                "FaultIsolation",
                "GlobalSafetyParameters",
                "GreenConflictTable",
                "GroupFaultRecovery",
                "SignalGroups",
                "SignalHeadFaultsByType",
                "StartupSequence",
            ] {
                object.insert(name.to_owned(), stored_value(cx, &format!("/CriticalConfig/{name}")));
            }
            let demands: Vec<Value> = (1..=VIRTUAL_CONTROLLERS)
                .map(|vc| stored_value(cx, &format!("/CriticalConfig/SpecialDemands/{vc}")))
                .collect();
            object.insert("SpecialDemands".to_owned(), Value::Array(demands));
            Ok(body(&Value::Object(object)))
        }
        _ => return None,
    };
    Some(answer)
}

/// `/Histories/Commands/{offset}/{count}` (`CTL_EXTRA_ROUTES`, v0.4.1-dev): uma entrada por troca de cor, do mais novo
/// para o mais antigo, com as lâmpadas de cada grupo (`[R, Y, G, PR]`, 0 apagada, 1 piscando, 2 acesa). Cobre os
/// estágios que o motor lembra (os últimos 16 de cada VC); sem plano rodando, só a entrada do estado atual.
fn command_history(cx: &mut Cx<'_>, offset: u32, count: u32) -> Value {
    let shared = cx.shared;
    let from = cx.host_ms - 3_600_000;
    let timeline = shared.engine.timeline(cx, from);
    let pedestrian: Vec<bool> = cx
        .doc("/CriticalConfig/SignalGroups")
        .and_then(|doc| doc.value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|g| g.get("GroupType").and_then(Value::as_i64) == Some(1))
        .collect();
    let mut instants: Vec<i64> = timeline.changes().into_iter().filter(|t| *t > from).collect();
    instants.dedup_by_key(|t| t.div_euclid(1000));
    if instants.is_empty() {
        instants.push(cx.host_ms.max(shared.boot_ms));
    }
    let list: Vec<Value> = instants
        .into_iter()
        .skip(usize::try_from(offset).unwrap_or(usize::MAX))
        .take(usize::try_from(count).unwrap_or(0))
        .map(|t| {
            let command: Vec<Value> = (0..SIGNAL_GROUPS)
                .map(|g| {
                    let levels = match timeline.owner[g] {
                        Some(_) => plan::lamp_levels(timeline.code(g, t), pedestrian.get(g).copied().unwrap_or(false)),
                        None => [plan::OFF; 4],
                    };
                    json!(levels)
                })
                .collect();
            json!({"Timestamp": t.div_euclid(1000), "Command": command})
        })
        .collect();
    Value::Array(list)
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
            if kind == Collection::TrafficPlans {
                normalize_plan(&mut value);
            }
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
    let collection = matches!(s, ["VirtualControllers", _, kind] if Collection::parse(kind).is_some())
        || matches!(s, ["DetectorGroups" | "Users"]);
    if collection && !body.is_object() {
        // v0.4.1-dev: criar exige um objeto.
        return Err(CANNOT_CREATE.into());
    }
    match s {
        ["VirtualControllers", vc, kind] if Collection::parse(kind).is_some() => {
            let vc = vc_of(vc)?;
            let kind = Collection::parse(kind).unwrap_or(Collection::TrafficPlans);
            if kind == Collection::PeriodicEvents && periodic_clash(cx, vc, body) {
                return Err(SAME_SLOT.into());
            }
            let id = free_id(cx, kind.max(), |id| item_path(vc, kind, id)).ok_or(Fail::Device(LIMIT))?;
            let template = match kind {
                Collection::TrafficPlans => Some(PLAN_TEMPLATE),
                Collection::PeriodicEvents => Some(PERIODIC_TEMPLATE),
                Collection::ScheduleEvents => None,
            };
            let path = item_path(vc, kind, id);
            // r1 seq 1313: o Id do corpo é ignorado; o novo é o menor livre.
            let mut value = replace(cx, &path, template, body, false);
            set_id(&mut value, id);
            if kind == Collection::TrafficPlans {
                normalize_plan(&mut value);
            }
            cx.put(&path, value);
            cx.shared.engine.on_config_written(cx, &path);
            Ok(Response::Created(id))
        }
        ["DetectorGroups"] => {
            // r1 seq 1324: o primeiro slot livre (Id 5 com 1–4 ocupados).
            let id = free_id(cx, MAX_GROUPS, |id| format!("/DetectorGroups/{id}")).ok_or(Fail::Device(LIMIT))?;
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
            let id = free_id(cx, MAX_USERS, |id| format!("/Users/{id}")).ok_or(Fail::Device(LIMIT))?;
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
    let shared = cx.shared;
    let path = match s {
        ["VirtualControllers", vc, kind, id] if Collection::parse(kind).is_some() => {
            let vc = vc_of(vc)?;
            let kind = Collection::parse(kind).unwrap_or(Collection::TrafficPlans);
            let id = id_of(id, kind.max()).ok_or(Fail::Device(CANNOT_REMOVE))?;
            if kind == Collection::TrafficPlans
                && shared
                    .engine
                    .real_time(cx, vc)
                    .get("CurrentPlanId")
                    .and_then(Value::as_u64)
                    == Some(u64::from(id))
            {
                // v0.4.1-dev: o plano em execução não é removido.
                return Err(CANNOT_REMOVE.into());
            }
            item_path(vc, kind, id)
        }
        ["DetectorGroups", id] => format!(
            "/DetectorGroups/{}",
            id_of(id, MAX_GROUPS).ok_or(Fail::Device(CANNOT_REMOVE))?
        ),
        ["Users", id] => {
            let id = id_of(id, MAX_USERS).ok_or(Fail::Device(CANNOT_REMOVE))?;
            let users = (1..=MAX_USERS)
                .filter(|u| cx.doc(&format!("/Users/{u}")).is_some())
                .count();
            if users <= 1 && cx.doc(&format!("/Users/{id}")).is_some() {
                return Err(LAST_USER.into());
            }
            format!("/Users/{id}")
        }
        // r2#64: DELETE num recurso único é 501.
        _ => return Err(Fail::NotImplemented),
    };
    if cx.doc(&path).is_none() {
        // v0.4.1-dev: remover o que não existe é recusado (o dispositivo só foi visto removendo o que existia).
        return Err(CANNOT_REMOVE.into());
    }
    cx.delete(&path);
    let shared = cx.shared;
    shared.engine.on_config_written(cx, &path);
    Ok(Response::Success)
}

/// Recalcula `Duration` de cada estágio em uso e `CycleTime` a partir dos intervalos, como a v0.4.1-dev (e, segundo
/// ela, o firmware) faz ao gravar. Os estágios além de `StageCount` guardam memória não inicializada e ficam como
/// vieram (BEHAVIOR.md §2.6).
fn normalize_plan(plan: &mut Value) {
    let count = plan
        .get("StageCount")
        .and_then(Value::as_u64)
        .and_then(|c| usize::try_from(c).ok())
        .unwrap_or(0)
        .min(MAX_STAGES);
    let mut cycle = 0;
    if let Some(stages) = plan.get_mut("Stages").and_then(Value::as_array_mut) {
        for stage in stages.iter_mut().take(count) {
            let used = stage
                .get("IntervalCount")
                .and_then(Value::as_u64)
                .and_then(|c| usize::try_from(c).ok())
                .unwrap_or(0);
            let duration: i64 = stage
                .get("Intervals")
                .and_then(Value::as_array)
                .map(|list| list.iter().take(used).filter_map(|i| i.get("Duration")?.as_i64()).sum())
                .unwrap_or(0);
            if let Some(field) = stage.get_mut("Duration") {
                *field = Value::from(duration);
            }
            cycle += duration;
        }
    }
    if cycle > 0
        && let Some(field) = plan.get_mut("CycleTime")
    {
        *field = Value::from(cycle);
    }
}
