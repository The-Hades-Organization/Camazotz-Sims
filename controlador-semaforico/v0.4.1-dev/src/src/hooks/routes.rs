//! Rotas do firmware: cada pedido ACP vira a resposta JSON que o controlador manda.
//!
//! Envelopes do firmware (os textos estão no binário de referência):
//! - escrita aceita: `{"message":"Sucesso", "statusCode":200}`; criação: `{"message":"Sucesso","id":N, "statusCode":200}`;
//! - rota ou método desconhecido: `{"message":"Rota/Método não reconhecido","statusCode":404}`;
//! - recursos que o modelo não implementa: `{"message":"Não implementado","statusCode":501}`;
//! - edição, criação ou remoção recusada: 400, 400 e 403, com "Não foi possível ...";
//! - credencial: `{"message":"Usuário sem permissão","statusCode":600}` e, depois de 5 erros seguidos,
//!   `{"message":"Credencial inválida, tente novamente em alguns instantes","statusCode":831}` por 30 s.
//!
//! O conector traduz qualquer `statusCode` diferente de 200 para HTTP 406 com o envelope original na mensagem.

use serde_json::{Value, json};

use super::acp::Method;
use super::detectors::Model;
use super::device::{Device, VIRTUAL_CONTROLLERS, VcMode};
use super::plan::{self, GROUPS};
use super::store::{self, Slot};

const OK: &str = r#"{"message":"Sucesso", "statusCode":200}"#;
const NOT_FOUND: &str = r#"{"message":"Rota/Método não reconhecido","statusCode":404}"#;
const NOT_IMPLEMENTED: &str = r#"{"message":"Não implementado","statusCode":501}"#;
const CANNOT_EDIT: &str = r#"{"message":"Não foi possível editar","statusCode":400}"#;
const CANNOT_CREATE: &str = r#"{"message":"Não foi possível criar","statusCode":400}"#;
const CANNOT_REMOVE: &str = r#"{"message":"Não foi possível remover","statusCode":403}"#;
const LIMIT: &str = r#"{"message":"Não é possível criar novos itens pois o limite foi excedido","statusCode":400}"#;
const NO_PERMISSION: &str = r#"{"message":"Usuário sem permissão","statusCode":600}"#;
const BLOCKED: &str = r#"{"message":"Credencial inválida, tente novamente em alguns instantes","statusCode":831}"#;

/// Rotas que o firmware atende sem credencial (`GET:any` na árvore), usadas no aperto de mão do conector.
const ANONYMOUS: [&str; 3] = ["/Device", "/GPS", "/BaseController"];
/// Rotas que o firmware de referência responde com "Não implementado" (a gravação mostra o 501), e as binárias.
const UNIMPLEMENTED: [&str; 4] = [
    "/PowerInfo",
    "/CriticalConfig/FaultDetectionSensitivity",
    "/Bin",
    "/Map",
];

/// Um pedido já lido do quadro.
pub struct Request<'a> {
    pub method: Option<Method>,
    pub url: &'a str,
    pub login: &'a [u8],
    pub password: &'a [u8],
    pub body: &'a [u8],
}

/// Corpo da resposta ao pedido.
pub fn handle(device: &mut Device, request: &Request<'_>, system_ms: i64) -> Vec<u8> {
    let route = normalize(request.url);
    let Some(method) = request.method else {
        return NOT_FOUND.as_bytes().to_vec();
    };
    let anonymous = method == Method::Get && ANONYMOUS.contains(&route.as_str());
    if !anonymous && let Err(code) = device.check_credential(request.login, request.password, system_ms) {
        return if code == 831 { BLOCKED } else { NO_PERMISSION }.as_bytes().to_vec();
    }
    device.tick(system_ms);
    if UNIMPLEMENTED
        .iter()
        .any(|prefix| route == *prefix || route.starts_with(&format!("{prefix}/")))
    {
        return NOT_IMPLEMENTED.as_bytes().to_vec();
    }
    let body = serde_json::from_slice::<Value>(request.body).ok();
    let reply = match method {
        Method::Get => get(device, &route, system_ms).map(|value| value.to_string()),
        Method::Put => Some(put(device, &route, body.as_ref(), system_ms)),
        Method::Post => Some(post(device, &route, body.as_ref(), system_ms)),
        Method::Delete => Some(delete(device, &route, system_ms)),
    };
    reply.unwrap_or_else(|| NOT_FOUND.to_owned()).into_bytes()
}

/// Caminho sem consulta e sem barra final.
fn normalize(url: &str) -> String {
    let path = url.split('?').next().unwrap_or_default();
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Segmentos depois de um prefixo, quando a rota começa por ele.
fn tail<'a>(route: &'a str, prefix: &str) -> Option<Vec<&'a str>> {
    let rest = route.strip_prefix(prefix)?;
    if rest.is_empty() {
        return Some(Vec::new());
    }
    Some(rest.strip_prefix('/')?.split('/').collect())
}

// ---- leitura ----------------------------------------------------------------------------------------------------

fn get(device: &mut Device, route: &str, system_ms: i64) -> Option<Value> {
    if let Some(value) = live(device, route, system_ms) {
        return value;
    }
    refresh(device, system_ms);
    if route == "/CriticalConfig" {
        return Some(critical_config(device));
    }
    // Lista de planos: só os cabeçalhos, como o firmware.
    if let Some(parts) = tail(route, "/VirtualControllers")
        && parts.len() == 2
        && parts[1] == "TrafficPlans"
    {
        let list = device.tree.get_doc(route)?.as_array()?;
        return Some(Value::Array(list.iter().map(plan_header).collect()));
    }
    match device.tree.locate(route) {
        Some(slot) => device.tree.read(&slot).or(Some(json!([]))),
        None => None,
    }
}

/// Rotas montadas a cada leitura. `Some(None)` é rota viva que não existe (404).
fn live(device: &mut Device, route: &str, system_ms: i64) -> Option<Option<Value>> {
    let value = match route {
        "/RealTime" | "/RealTime/TrafficPlans" => Some(Value::Array(
            (1..=VIRTUAL_CONTROLLERS)
                .map(|vc| realtime(device, vc, system_ms))
                .collect(),
        )),
        "/RealTime/Detectors" => Some(Model::new(device, system_ms).realtime()),
        "/SignalGroupsStates" => Some(signal_groups_states(device, system_ms)),
        "/DetectorData" => Some(Model::new(device, system_ms).data()),
        "/DetectorStates" => Some(Model::new(device, system_ms).states()),
        "/DetectorRaw/latest" => {
            let (text, cursor) = Model::new(device, system_ms).latest(device.raw_cursor);
            device.raw_cursor = cursor;
            Some(json!({"latest": text}))
        }
        "/DetectorRaw/5s" | "/DetectorRaw/10s" | "/DetectorRaw/30s" => {
            let key = route.trim_start_matches("/DetectorRaw/");
            let seconds = key.trim_end_matches('s').parse().unwrap_or(5);
            let mut object = serde_json::Map::new();
            object.insert(key.to_owned(), json!(Model::new(device, system_ms).window(seconds)));
            Some(Value::Object(object))
        }
        "/Events/LastEvent" => {
            let last = device.last_event_id();
            if last == 0 {
                return Some(None);
            }
            Some(json!({"LastEvent": last}))
        }
        "/Events" => Some(json!({"LastEvent": device.last_event_id(), "EventList": device.events_page(0, 20)})),
        "/Histories/Commands" => Some(Value::Array(device.command_history(0, 20, system_ms))),
        _ => None,
    };
    if value.is_some() {
        return Some(value);
    }
    if let Some(parts) = tail(route, "/RealTime/TrafficPlans").or_else(|| tail(route, "/RealTime"))
        && let [id] = parts.as_slice()
        && let Ok(vc) = id.parse::<usize>()
    {
        return Some(
            (1..=VIRTUAL_CONTROLLERS)
                .contains(&vc)
                .then(|| realtime(device, vc, system_ms)),
        );
    }
    let page = |parts: Vec<&str>| -> Option<(usize, usize)> {
        let [offset, size] = parts.as_slice() else {
            return None;
        };
        Some((offset.parse().ok()?, size.parse().ok()?))
    };
    if let Some(parts) = tail(route, "/Events/EventList").or_else(|| tail(route, "/Events"))
        && let Some((offset, size)) = page(parts)
    {
        return Some(Some(Value::Array(device.events_page(offset, size))));
    }
    if let Some(parts) = tail(route, "/Histories/Commands")
        && let Some((offset, size)) = page(parts)
    {
        return Some(Some(Value::Array(device.command_history(offset, size, system_ms))));
    }
    None
}

/// Campos vivos dentro dos documentos guardados: modos, plano corrente, relógio, saúde, porta.
fn refresh(device: &mut Device, system_ms: i64) {
    let now_s = device.now_ms_at(system_ms).div_euclid(1000);
    let tz = device.tz_offset_s();
    let safe = device.force_safe_mode();
    let lamp_fault = (0..GROUPS).any(|group| device.lamp_fault(group));
    let statuses = device.status.clone();
    let forcing_start: Vec<Option<i64>> = (1..=VIRTUAL_CONTROLLERS)
        .map(|vc| {
            device
                .tree
                .get_doc("#meta")
                .and_then(|meta| meta.get(format!("ForcingStart{vc}")))
                .and_then(Value::as_i64)
        })
        .collect();
    let used: Vec<Vec<usize>> = (1..=VIRTUAL_CONTROLLERS).map(|vc| device.groups_of(vc)).collect();
    if let Some(Value::Array(vcs)) = device.tree.doc_mut("/VirtualControllers") {
        for vc in vcs.iter_mut() {
            let Some(id) = store::item_id(vc).and_then(|id| usize::try_from(id).ok()) else {
                continue;
            };
            let Some(status) = statuses.get(id.wrapping_sub(1)) else {
                continue;
            };
            vc["State"]["Mode"] = json!(status.mode as i64);
            vc["State"]["CurrentPlanId"] = json!(status.plan_id);
            let mut flags = [false; GROUPS];
            for group in &used[id - 1] {
                flags[*group] = true;
            }
            vc["State"]["UsedGroups"] = json!(flags);
            let active = vc
                .pointer("/PlanForcing/ForcingActive")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if active && let Some(start) = forcing_start[id - 1] {
                vc["PlanForcing"]["ForcedPlanRunningTime"] = json!((now_s - start).max(0));
            }
            let emergency = vc
                .pointer("/EmergencyPlan/Enable")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && status.plan_id
                    == vc
                        .pointer("/EmergencyPlan/TrafficPlanId")
                        .and_then(Value::as_i64)
                        .unwrap_or(0)
                && status.plan_id > 0;
            if vc.get("EmergencyPlan").is_some() {
                vc["EmergencyPlan"]["Demanded"] = json!(emergency);
            }
        }
    }
    if let Some(base) = device.tree.doc_mut("/BaseController") {
        base["State"]["Mode"] = json!(if safe { 0 } else { 1 });
        base["State"]["Health"] = json!(if lamp_fault { 2 } else { 0 });
    }
    if let Some(clock) = device.tree.doc_mut("/Clock/State") {
        clock["CurrentState"] =
            json!({"UTCEpoch": now_s, "LocalEpoch": now_s + tz, "ClockSourceId": 1, "SourceOk": true});
        if let Some(Value::Array(sources)) = clock.get_mut("Sources") {
            for source in sources {
                source["CurrentUTCEpoch"] = json!(now_s);
                if source.get("Id").and_then(Value::as_i64) == Some(1) {
                    source["SourceOk"] = json!(true);
                }
            }
        }
    }
    if let Some(health) = device.tree.doc_mut("/HealthCheckup") {
        health["LastRegisterUTCEpoch"] = json!(now_s - now_s.rem_euclid(60));
    }
    let door = device.config.faults.iter().any(|fault| fault == "door");
    if let Some(cabinet) = device.tree.doc_mut("/Cabinet") {
        cabinet["State"]["DoorIsOpen"] = json!(door);
    }
    let faults: Vec<bool> = (0..GROUPS).map(|group| device.lamp_fault(group)).collect();
    if let Some(Value::Array(groups)) = device
        .tree
        .doc_mut("/ControllerHealth")
        .and_then(|h| h.get_mut("SignalGroups"))
    {
        for (group, entry) in groups.iter_mut().enumerate() {
            if let Some(green) = entry.pointer_mut("/SignalHeads/2") {
                green["NoCurrent"] = json!(faults.get(group).copied().unwrap_or(false));
            }
        }
    }
}

/// `/CriticalConfig` sem sufixo: todos os documentos de configuração crítica num objeto.
fn critical_config(device: &Device) -> Value {
    let mut object = serde_json::Map::new();
    for (route, value) in device.tree.docs() {
        if let Some(name) = route.strip_prefix("/CriticalConfig/") {
            object.insert(name.to_owned(), value.clone());
        }
    }
    Value::Object(object)
}

fn plan_header(plan: &Value) -> Value {
    const KEYS: [&str; 8] = [
        "Id",
        "Description",
        "StageCount",
        "CycleTime",
        "CycleOffset",
        "EnableCoordination",
        "EnableActuation",
        "EnableAdvancedAdaptative",
    ];
    let mut out = serde_json::Map::new();
    for key in KEYS {
        if let Some(value) = plan.get(key) {
            out.insert(key.to_owned(), value.clone());
        }
    }
    Value::Object(out)
}

/// `RealTime/:vc`: plano corrente e o ciclo em décimos.
fn realtime(device: &Device, vc: usize, system_ms: i64) -> Value {
    let now_ms = device.now_ms_at(system_ms);
    let now_s = now_ms.div_euclid(1000);
    let zeros = [0i64; plan::MAX_STAGES];
    let Some(status) = device.status.get(vc - 1) else {
        return json!({});
    };
    match (&status.timing, status.mode) {
        (Some((timing, start)), VcMode::Running) => {
            let position = timing.position(now_ms.div_euclid(100), *start);
            let base = if timing.coordinated { timing.offset } else { *start };
            let started_cycles = start.saturating_sub(base).div_euclid(timing.cycle);
            json!({
                "CurrentPlanId": status.plan_id,
                "ExchangingPlan": status.exchanging,
                "LastCycle": timing.stage_durations(),
                "StageTimes": timing.stage_times(&position),
                "Coordinated": timing.coordinated,
                "CycleTime": timing.cycle,
                "Offset": timing.offset,
                "CycleCounter": (position.cycle_index - started_cycles).max(0),
                "UTCTimestamp": now_s,
                "OffsetError": 0
            })
        }
        _ => json!({
            "CurrentPlanId": 0, "ExchangingPlan": false, "LastCycle": zeros, "StageTimes": zeros, "Coordinated": false,
            "CycleTime": 0, "Offset": 0, "CycleCounter": 0, "UTCTimestamp": now_s, "OffsetError": 0
        }),
    }
}

/// `SignalGroupsStates`: lâmpadas comandadas e medidas (iguais, salvo falha injetada) e corrente em mA.
fn signal_groups_states(device: &Device, system_ms: i64) -> Value {
    let now_ms = device.now_ms_at(system_ms);
    let enabled: Vec<bool> = (0..GROUPS).map(|group| device.vc_of_group(group).is_some()).collect();
    let list: Vec<Value> = (0..GROUPS)
        .map(|group| {
            let lamps = device.group_lamps(group, now_ms, system_ms);
            let desired = lamps.map(|lamp| lamp.lit(now_ms));
            let mut current = desired;
            if device.lamp_fault(group) {
                current[2] = false;
            }
            let analog = current.map(|on| if on { 150 } else { 0 });
            json!({
                "Id": group + 1,
                "DesiredState": desired,
                "CurrentState": current,
                "AnalogRead": analog,
                "IsConnected": enabled[group],
                "AnalogSignalHeadType": 0
            })
        })
        .collect();
    Value::Array(list)
}

// ---- escrita ----------------------------------------------------------------------------------------------------

fn put(device: &mut Device, route: &str, body: Option<&Value>, system_ms: i64) -> String {
    let Some(body) = body else {
        return CANNOT_EDIT.to_owned();
    };
    if route == "/RealTimeControls" {
        return realtime_controls(device, body, system_ms);
    }
    if let Some(parts) = tail(route, "/Clock/State/Sources")
        && let [id] = parts.as_slice()
    {
        return clock_source(device, id, body, system_ms);
    }
    let Some(slot) = device.tree.locate(route) else {
        return NOT_FOUND.to_owned();
    };
    if matches!(&slot, Slot::Doc(doc) if is_read_only(doc)) {
        return NOT_FOUND.to_owned();
    }
    let vc_of =
        tail(route, "/VirtualControllers").and_then(|parts| parts.first().and_then(|id| id.parse::<usize>().ok()));
    let forcing_before = vc_of.and_then(|vc| device.vc_doc(vc)).map(|doc| {
        (
            doc.pointer("/PlanForcing/ForcingActive")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            doc.pointer("/PlanForcing/ForcedPlanId")
                .and_then(Value::as_i64)
                .unwrap_or(0),
        )
    });
    let is_plan = route.contains("/TrafficPlans/");
    if is_plan && matches!(&slot, Slot::Item(_, _, 0)) {
        return CANNOT_EDIT.to_owned();
    }
    let Some(target) = device.tree.slot_mut(&slot) else {
        return CANNOT_EDIT.to_owned();
    };
    let changed = if is_plan {
        // Plano: substitui o objeto inteiro (a central manda o plano completo), mantendo o Id.
        let id = store::item_id(target);
        let mut plan = body.clone();
        if let (Some(id), Value::Object(map)) = (id, &mut plan) {
            map.insert("Id".to_owned(), json!(id));
        }
        plan::normalize_plan(&mut plan);
        *target = plan;
        true
    } else {
        store::apply_put(target, body)
    };
    if !changed {
        return CANNOT_EDIT.to_owned();
    }
    let now_s = device.now_ms_at(system_ms).div_euclid(1000);
    if is_plan && let (Some(vc), Slot::Item(_, _, id)) = (vc_of, &slot) {
        device.push_event(
            now_s,
            252,
            &format!("O plano {id} foi editado no Controlador Virtual {vc}"),
        );
    }
    if let (Some(vc), Some((was_active, previous))) = (vc_of, forcing_before) {
        device.forcing_written(vc, was_active, previous, system_ms);
    }
    if route == "/Users" || route.starts_with("/Users/") {
        sync_passwords(device, body);
    }
    device.tick(system_ms);
    device.save();
    OK.to_owned()
}

/// Documentos que só se leem.
fn is_read_only(route: &str) -> bool {
    matches!(
        route,
        "/Defines" | "/HealthCheckup" | "/ModuleStates" | "/Clock/State" | "/ControllerHealth" | "/GPS"
    )
}

fn sync_passwords(device: &mut Device, body: &Value) {
    let users: Vec<&Value> = match body {
        Value::Array(list) => list.iter().collect(),
        single => vec![single],
    };
    for user in users {
        if let (Some(name), Some(password)) = (
            user.get("Username").and_then(Value::as_str),
            user.get("Password").and_then(Value::as_str),
        ) {
            device.set_password(name, password);
        }
    }
}

/// `PUT /Clock/State/Sources/:id`: só o RTC (1) é editável; acerta o relógio do controlador.
fn clock_source(device: &mut Device, id: &str, body: &Value, system_ms: i64) -> String {
    if id != "1" {
        return CANNOT_EDIT.to_owned();
    }
    let Some(epoch) = body.get("CurrentUTCEpoch").and_then(Value::as_i64) else {
        return CANNOT_EDIT.to_owned();
    };
    device.push_event(
        device.now_ms_at(system_ms).div_euclid(1000),
        630,
        "Alteracao da data/hora solicitada.",
    );
    device.set_clock(system_ms, epoch);
    if let Some(Value::Array(sources)) = device.tree.doc_mut("/Clock/State").and_then(|c| c.get_mut("Sources"))
        && let Some(rtc) = sources
            .iter_mut()
            .find(|s| s.get("Id").and_then(Value::as_i64) == Some(1))
    {
        rtc["LastUpdateUTCEpoch"] = json!(epoch);
    }
    device.push_event(epoch, 631, "Nova data/hora registrada.");
    device.save();
    OK.to_owned()
}

/// `PUT /RealTimeControls`: setpoints habilitados rodam o plano pedido até o tempo de controle em tempo real.
fn realtime_controls(device: &mut Device, body: &Value, system_ms: i64) -> String {
    let timeout = body.get("RealtimeControlTimeout").and_then(Value::as_i64).unwrap_or(20);
    let Some(Value::Array(setpoints)) = body.get("RealTimeSetpoints") else {
        return if body.get("RemoteManualInput").is_some() {
            OK.to_owned()
        } else {
            CANNOT_EDIT.to_owned()
        };
    };
    for (index, setpoint) in setpoints.iter().enumerate() {
        let vc = setpoint
            .get("Id")
            .and_then(Value::as_i64)
            .and_then(|id| usize::try_from(id).ok())
            .unwrap_or(index + 1);
        let enabled = setpoint.get("Enable").and_then(Value::as_bool).unwrap_or(false);
        let plan = setpoint.get("PlanId").and_then(Value::as_i64).unwrap_or(0);
        device.realtime_override(vc, if enabled { plan } else { 0 }, timeout, system_ms);
    }
    device.tick(system_ms);
    OK.to_owned()
}

fn post(device: &mut Device, route: &str, body: Option<&Value>, system_ms: i64) -> String {
    let Some(body) = body.filter(|body| body.is_object()) else {
        return CANNOT_CREATE.to_owned();
    };
    let Some(Slot::Doc(doc)) = device.tree.locate(route) else {
        return NOT_FOUND.to_owned();
    };
    let limit = limit_of(&doc);
    let Some(Value::Array(list)) = device.tree.doc_mut(&doc) else {
        return NOT_FOUND.to_owned();
    };
    if limit == 0 {
        return NOT_FOUND.to_owned();
    }
    if list.iter().filter(|item| store::item_id(item).unwrap_or(0) > 0).count() >= limit {
        return LIMIT.to_owned();
    }
    // O firmware escolhe o Id (e ignora o pedido).
    let id = store::next_id(list);
    let mut item = body.clone();
    item["Id"] = json!(id);
    if doc.ends_with("/TrafficPlans") {
        plan::normalize_plan(&mut item);
    }
    let password = item.get("Password").and_then(Value::as_str).map(str::to_owned);
    if doc == "/Users"
        && let Some(object) = item.as_object_mut()
    {
        object.remove("Password");
    }
    list.push(item.clone());
    if let (Some(name), Some(password)) = (item.get("Username").and_then(Value::as_str), password) {
        device.set_password(name, &password);
    }
    if let Some(parts) = tail(&doc, "/VirtualControllers")
        && parts.get(1) == Some(&"TrafficPlans")
    {
        let now_s = device.now_ms_at(system_ms).div_euclid(1000);
        device.push_event(
            now_s,
            251,
            &format!("O plano {id} foi criado no Controlador Virtual {}", parts[0]),
        );
    }
    device.tick(system_ms);
    device.save();
    format!(r#"{{"message":"Sucesso","id":{id}, "statusCode":200}}"#)
}

/// Itens que cada lista aceita (`Defines`); 0 = a lista não aceita criação.
fn limit_of(doc: &str) -> usize {
    if doc.ends_with("/TrafficPlans")
        || doc.ends_with("/ScheduleEvents")
        || doc.ends_with("/PeriodicEvents")
        || doc == "/DetectorGroups"
    {
        99
    } else if doc == "/Users" {
        11
    } else {
        0
    }
}

fn delete(device: &mut Device, route: &str, system_ms: i64) -> String {
    let Some(Slot::Item(doc, keys, id)) = device.tree.locate(route) else {
        return NOT_FOUND.to_owned();
    };
    if !keys.is_empty() || limit_of(&doc) == 0 {
        return NOT_FOUND.to_owned();
    }
    // Não remove o plano em execução nem o último administrador.
    let vc = tail(&doc, "/VirtualControllers").and_then(|parts| parts.first().and_then(|v| v.parse::<usize>().ok()));
    if doc.ends_with("/TrafficPlans")
        && let Some(vc) = vc
        && device.status.get(vc - 1).is_some_and(|status| status.plan_id == id)
    {
        return CANNOT_REMOVE.to_owned();
    }
    let Some(Value::Array(list)) = device.tree.doc_mut(&doc) else {
        return NOT_FOUND.to_owned();
    };
    let Some(index) = list.iter().position(|item| store::item_id(item) == Some(id)) else {
        return CANNOT_REMOVE.to_owned();
    };
    if doc == "/Users" && list.len() <= 1 {
        return r#"{"message":"Não é possível remover o último usuário que é administrador","statusCode":400}"#
            .to_owned();
    }
    let removed = list.remove(index);
    if let Some(name) = removed.get("Username").and_then(Value::as_str) {
        device.remove_password(name);
    }
    if doc.ends_with("/TrafficPlans")
        && let Some(vc) = vc
    {
        let now_s = device.now_ms_at(system_ms).div_euclid(1000);
        device.push_event(
            now_s,
            253,
            &format!("O plano {id} foi deletado no Controlador Virtual {vc}"),
        );
    }
    device.tick(system_ms);
    device.save();
    OK.to_owned()
}

/// Lâmpada acesa agora, para testes.
#[cfg(test)]
fn lit(states: &Value, group: usize, lamp: usize) -> bool {
    states[group]["DesiredState"][lamp].as_bool().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::config::Config;
    use crate::hooks::device::tests::device_with;

    const T0: i64 = 1_800_000_000_000 + 30_000;

    fn call(device: &mut Device, method: Method, url: &str, body: &str) -> Value {
        let request = Request {
            method: Some(method),
            url,
            login: b"0",
            password: b"0",
            body: body.as_bytes(),
        };
        serde_json::from_slice(&handle(device, &request, T0)).unwrap()
    }

    #[test]
    fn unknown_route_gets_firmware_404() {
        let mut device = device_with(Config::default());
        for url in ["/Nope", "/VirtualControllers/9/State", "/SignalGroups", "/Cabinet/Nope"] {
            let reply = call(&mut device, Method::Get, url, "");
            assert_eq!(reply["statusCode"], json!(404), "{url}");
            assert_eq!(reply["message"], json!("Rota/Método não reconhecido"));
        }
        assert_eq!(call(&mut device, Method::Put, "/Nope", "{}")["statusCode"], json!(404));
        assert_eq!(
            call(&mut device, Method::Get, "/PowerInfo", "")["statusCode"],
            json!(501)
        );
    }

    #[test]
    fn wrong_password_refused() {
        let mut device = device_with(Config::default());
        let request = Request {
            method: Some(Method::Get),
            url: "/Cabinet",
            login: b"0",
            password: b"nope",
            body: b"",
        };
        let reply: Value = serde_json::from_slice(&handle(&mut device, &request, T0)).unwrap();
        assert_eq!(reply["statusCode"], json!(600));
        // O aperto de mão do conector (sem credencial) segue atendido.
        let anonymous = Request {
            method: Some(Method::Get),
            url: "/Device",
            login: b"",
            password: b"",
            body: b"",
        };
        let reply: Value = serde_json::from_slice(&handle(&mut device, &anonymous, T0)).unwrap();
        assert_eq!(reply["Serial"], json!("ZZSIMCT9Z9"));
    }

    #[test]
    fn safe_mode_put_round_trip() {
        let mut device = device_with(Config::default());
        let base = call(&mut device, Method::Get, "/BaseController", "");
        assert_eq!(base["Config"]["ForceSafeMode"], json!(false));
        let mut body = base.clone();
        body["Config"]["ForceSafeMode"] = json!(true);
        let reply = call(&mut device, Method::Put, "/BaseController", &body.to_string());
        assert_eq!(reply["statusCode"], json!(200));
        let base = call(&mut device, Method::Get, "/BaseController", "");
        assert_eq!(base["Config"]["ForceSafeMode"], json!(true));
        assert_eq!(base["State"]["Mode"], json!(0));
        let vc = call(&mut device, Method::Get, "/VirtualControllers/1/State", "");
        assert_eq!(vc["Mode"], json!(2));
        let states = call(&mut device, Method::Get, "/SignalGroupsStates", "");
        assert!(!lit(&states, 0, 2) && !lit(&states, 1, 2));
        assert_eq!(
            call(&mut device, Method::Get, "/RealTime/1", "")["CurrentPlanId"],
            json!(0)
        );
    }

    #[test]
    fn plan_forcing_changes_realtime() {
        let mut device = device_with(Config::default());
        let mut forcing = call(&mut device, Method::Get, "/VirtualControllers/1/PlanForcing", "");
        forcing["ForcingActive"] = json!(true);
        forcing["ForcedPlanId"] = json!(4);
        forcing["ForcedPlanDuration"] = json!(86400);
        forcing["ForcedPlanRunningTime"] = json!(0);
        let reply = call(
            &mut device,
            Method::Put,
            "/VirtualControllers/1/PlanForcing",
            &forcing.to_string(),
        );
        assert_eq!(reply["statusCode"], json!(200));
        let realtime = call(&mut device, Method::Get, "/RealTime", "");
        assert_eq!(realtime[0]["CurrentPlanId"], json!(4));
        assert_eq!(realtime[0]["CycleTime"], json!(1000));
        assert_eq!(
            call(&mut device, Method::Get, "/VirtualControllers/1/State", "")["CurrentPlanId"],
            json!(4)
        );
        let last = call(&mut device, Method::Get, "/Events/0/20", "");
        assert_eq!(last[0]["Code"], json!(774));
    }

    #[test]
    fn traffic_plan_crud() {
        let mut device = device_with(Config::default());
        let full = call(&mut device, Method::Get, "/VirtualControllers/1/TrafficPlans/1", "");
        assert_eq!(full["Stages"].as_array().unwrap().len(), 16);
        let mut new_plan = full.clone();
        new_plan["Description"] = json!("Plano novo");
        new_plan["Stages"][0]["Intervals"][0]["Duration"] = json!(220);
        let created = call(
            &mut device,
            Method::Post,
            "/VirtualControllers/1/TrafficPlans",
            &new_plan.to_string(),
        );
        assert_eq!(created["statusCode"], json!(200));
        let id = created["id"].as_i64().unwrap();
        assert_eq!(id, 6);
        let read = call(
            &mut device,
            Method::Get,
            &format!("/VirtualControllers/1/TrafficPlans/{id}"),
            "",
        );
        assert_eq!(read["CycleTime"], json!(440));
        let list = call(&mut device, Method::Get, "/VirtualControllers/1/TrafficPlans", "");
        assert_eq!(list.as_array().unwrap().len(), 6);
        assert!(list[0].get("Stages").is_none());
        let mut edited = read.clone();
        edited["CycleOffset"] = json!(50);
        let url = format!("/VirtualControllers/1/TrafficPlans/{id}");
        assert_eq!(
            call(&mut device, Method::Put, &url, &edited.to_string())["statusCode"],
            json!(200)
        );
        assert_eq!(call(&mut device, Method::Get, &url, "")["CycleOffset"], json!(50));
        assert_eq!(call(&mut device, Method::Delete, &url, "")["statusCode"], json!(200));
        assert_eq!(call(&mut device, Method::Get, &url, ""), json!([]));
        assert_eq!(call(&mut device, Method::Delete, &url, "")["statusCode"], json!(403));
        // Eventos periódicos e agendados: criar, ler e remover.
        let periodic = r#"{"TrafficPlanId":2,"WeekDays":[true,true,true,true,true,true,true],"hour":1,"minute":0,"second":0,"switchingRule":0,"Enabled":true}"#;
        let created = call(
            &mut device,
            Method::Post,
            "/VirtualControllers/1/PeriodicEvents",
            periodic,
        );
        assert_eq!(created["id"], json!(6));
        let schedule = r#"{"TrafficPlanId":3,"Start":1700000000,"End":1900000000,"SwitchingRule":0,"Enabled":true}"#;
        let created = call(
            &mut device,
            Method::Post,
            "/VirtualControllers/1/ScheduleEvents",
            schedule,
        );
        assert_eq!(created["id"], json!(1));
        // A agenda especial vale sobre a tabela horária.
        assert_eq!(
            call(&mut device, Method::Get, "/RealTime/1", "")["CurrentPlanId"],
            json!(3)
        );
        let removed = call(
            &mut device,
            Method::Delete,
            "/VirtualControllers/1/ScheduleEvents/1",
            "",
        );
        assert_eq!(removed["statusCode"], json!(200));
    }

    #[test]
    fn special_demands_and_clock() {
        let mut device = device_with(Config::default());
        let demand = call(&mut device, Method::Get, "/CriticalConfig/SpecialDemands/2", "");
        assert_eq!(demand["VirtualControllerId"], json!(2));
        let mut edited = demand.clone();
        edited["Enable"] = json!(true);
        edited["DetectorGroupId"] = json!(3);
        let reply = call(
            &mut device,
            Method::Put,
            "/CriticalConfig/SpecialDemands/2",
            &edited.to_string(),
        );
        assert_eq!(reply["statusCode"], json!(200));
        assert_eq!(
            call(&mut device, Method::Get, "/CriticalConfig/SpecialDemands/2", "")["DetectorGroupId"],
            json!(3)
        );
        // Relógio: só a fonte 1 (RTC) é editável.
        let refused = call(
            &mut device,
            Method::Put,
            "/Clock/State/Sources/0",
            r#"{"Id":0,"CurrentUTCEpoch":1}"#,
        );
        assert_eq!(refused["statusCode"], json!(400));
        let body = r#"{"Id":1,"CurrentUTCEpoch":1900000000,"SourceOk":true}"#;
        assert_eq!(
            call(&mut device, Method::Put, "/Clock/State/Sources/1", body)["statusCode"],
            json!(200)
        );
        let state = call(&mut device, Method::Get, "/Clock/State", "");
        assert_eq!(state["CurrentState"]["UTCEpoch"], json!(1_900_000_000));
    }

    #[test]
    fn command_history_pages() {
        let mut device = device_with(Config::default());
        let page = call(&mut device, Method::Get, "/Histories/Commands/0/20", "");
        let page = page.as_array().unwrap();
        assert_eq!(page.len(), 20);
        let first = page[0]["Timestamp"].as_i64().unwrap();
        assert!(first <= T0 / 1000 && page[1]["Timestamp"].as_i64().unwrap() <= first);
        assert_eq!(page[0]["Command"].as_array().unwrap().len(), GROUPS);
        let next = call(&mut device, Method::Get, "/Histories/Commands/20/20", "");
        assert!(next[0]["Timestamp"].as_i64().unwrap() <= page[19]["Timestamp"].as_i64().unwrap());
        // Um verde por estágio: algum grupo com o verde (índice 2) aceso (2).
        assert!(page.iter().any(|entry| entry["Command"][0][2] == json!(2)));
    }
}
