//! O dispositivo: estado por instância e a entrada que transforma bytes recebidos em quadros de resposta.

use std::borrow::Cow;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;

use crate::api;
use crate::clock::{Civil, ClockState, SourceDefaults};
use crate::config::Config;
use crate::dynamic::mix;
use crate::engine::{Engine, EngineState, MeasuredEngine};
use crate::events::{self, EventLog};
use crate::frame::{self, BodyFraming, Parse, Rev03};
use crate::persist;
use crate::store::{Baseline, Doc, Overlay};

/// Recusa do dispositivo: `{"message":"<texto>","statusCode":<código>}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceError {
    pub code: u16,
    pub message: &'static str,
}

/// Um pedido maior que isto é descartado (o lado central recusa quadros acima de 2 MB).
const MAX_PENDING: usize = 2 * 1024 * 1024;

/// O que vale para todas as instâncias.
pub struct Shared {
    pub base: Arc<Baseline>,
    /// Instante do boot (ms do host), o mesmo para todas as instâncias do processo.
    pub boot_ms: i64,
    pub engine: Arc<dyn Engine>,
    pub clock_defaults: SourceDefaults,
    pub config: Config,
}

/// Identidade de uma instância: serial (quando dado; senão vem do rascunho do simulador) e MAC.
#[derive(Debug, Clone, Default)]
pub struct InstanceIdentity {
    pub serial: Option<Box<str>>,
    pub mac: [u8; 6],
}

/// Estado de uma instância.
pub struct Instance {
    pub number: usize,
    pub seed: u64,
    pub serial: Option<Box<str>>,
    pub mac: [u8; 6],
    pub store: Overlay,
    pub events: EventLog,
    pub clock: ClockState,
    pub engine: EngineState,
    /// Até onde `/DetectorRaw/latest` já foi lido (tick de 100 ms).
    pub raw_tick: Option<i64>,
    /// Erros de credencial seguidos e até quando a instância recusa com 831 (`CTL_LOGIN_RETRIES`).
    pub login_failures: u32,
    pub blocked_until: i64,
    session: Option<u64>,
    /// Bytes de um quadro que chegou partido.
    partial: Vec<u8>,
    /// Marca do que já está em `--state-dir` ([`persist::mark`]); `None` até o arquivo ser lido.
    persisted: Option<(u64, u32, u32)>,
}

impl Instance {
    fn new(number: usize, identity: InstanceIdentity, shared: &Shared) -> Self {
        let mut inst = Self {
            number,
            seed: mix(number as u64),
            serial: identity.serial,
            mac: identity.mac,
            store: Overlay::default(),
            events: EventLog::default(),
            clock: ClockState::default(),
            engine: EngineState::default(),
            raw_tick: None,
            login_failures: 0,
            blocked_until: 0,
            session: None,
            partial: Vec::new(),
            persisted: None,
        };
        // Rajada de boot (BEHAVIOR.md §6): 632, 102 com a hora do último desligamento, 100.
        let boot = shared.boot_ms.div_euclid(1000);
        let last_alive = boot - 3600 - i64::try_from(inst.seed % 86_400).unwrap_or(0);
        inst.events.append_code(0, boot, events::CLOCK_SOURCE);
        inst.events.append_code(0, last_alive, events::POWER_LOSS);
        inst.events.append_code(0, boot, events::BOOT);
        // Falhas injetadas (`CTL_FAULTS`, v0.4.1-dev): presentes desde o boot.
        let faults = &shared.config.faults;
        if faults.door {
            inst.events.append_code(0, boot, events::DOOR_OPENED);
        }
        for group in &faults.lamps {
            inst.events.append(
                0,
                boot,
                events::LAMP_NO_CURRENT,
                Cow::Owned(format!("GS {group}. Nao ha corrente no foco verde")),
            );
        }
        inst
    }
}

/// Contexto de um pedido: a instância, o que é compartilhado e o instante.
pub struct Cx<'a> {
    pub shared: &'a Shared,
    pub inst: &'a mut Instance,
    /// Relógio do host no pedido (ms desde a época).
    pub host_ms: i64,
}

impl Cx<'_> {
    pub fn elapsed_ms(&self) -> i64 {
        self.host_ms - self.shared.boot_ms
    }

    /// UTC da instância (s).
    pub fn utc(&self) -> i64 {
        self.inst.clock.utc(self.host_ms)
    }

    /// `TimezoneOffset` de `/Clock/Config` mais o ajuste de horário de verão em curso
    /// (`DST.AutoAdjust.CurrentDSTAdjustment`, v0.4.1-dev; medido 0), em minutos.
    pub fn timezone_min(&self) -> i64 {
        self.doc("/Clock/Config").map_or(0, |doc| {
            let offset = doc.value.get("TimezoneOffset").and_then(Value::as_i64).unwrap_or(0);
            let dst = doc
                .value
                .pointer("/DST/AutoAdjust/CurrentDSTAdjustment")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            offset + dst
        })
    }

    /// Hora local da instância (s).
    pub fn local(&self) -> i64 {
        self.utc() + self.timezone_min() * 60
    }

    pub fn doc(&self, path: &str) -> Option<Arc<Doc>> {
        self.inst.store.get(&self.shared.base, path).cloned()
    }

    pub fn put(&mut self, path: &str, value: Value) {
        self.inst.store.put(path, value);
    }

    pub fn delete(&mut self, path: &str) {
        self.inst.store.delete(path);
    }

    /// Acrescenta ao log um evento de mensagem fixa, agora.
    pub fn log(&mut self, code: u16) -> u32 {
        let (elapsed, utc) = (self.elapsed_ms(), self.utc());
        self.inst.events.append_code(elapsed, utc, code)
    }

    /// Acrescenta ao log um evento com mensagem própria, agora.
    pub fn log_message(&mut self, code: u16, message: String) -> u32 {
        let (elapsed, utc) = (self.elapsed_ms(), self.utc());
        self.inst.events.append(elapsed, utc, code, Cow::Owned(message))
    }

    /// Serial da instância, ou um fictício derivado do número quando o simulador ainda não informou.
    pub fn serial(&self) -> Cow<'_, str> {
        match &self.inst.serial {
            Some(serial) => Cow::Borrowed(serial),
            None => Cow::Owned(format!("SIM{:07}", self.inst.number)),
        }
    }
}

/// Resultado de entregar bytes a uma instância.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Quadros de resposta (um ou mais, concatenados).
    Reply(Vec<u8>),
    /// Responde e derruba a conexão (`PUT /Network`): o dispositivo volta a discar cerca de 1 s depois.
    ReplyThenDrop(Vec<u8>),
    /// Nada a responder ainda (quadro partido).
    Wait,
}

/// O dispositivo simulado, com todas as instâncias do processo.
pub struct Device {
    shared: Shared,
    identities: Vec<InstanceIdentity>,
    instances: Vec<OnceLock<Mutex<Instance>>>,
}

impl Device {
    /// `count` instâncias (a partir de 1), com as identidades dadas (as que faltarem usam a última, ou nenhuma).
    pub fn new(base: Baseline, identities: Vec<InstanceIdentity>, count: usize, boot_ms: i64) -> Self {
        Self::build(
            base,
            identities,
            count,
            boot_ms,
            Arc::new(MeasuredEngine),
            Config::default(),
        )
    }

    /// Com a configuração de fora (`--state-dir`, `CTL_*`).
    pub fn with_config(
        base: Baseline,
        identities: Vec<InstanceIdentity>,
        count: usize,
        boot_ms: i64,
        config: Config,
    ) -> Self {
        Self::build(base, identities, count, boot_ms, Arc::new(MeasuredEngine), config)
    }

    pub fn with_engine(
        base: Baseline,
        identities: Vec<InstanceIdentity>,
        count: usize,
        boot_ms: i64,
        engine: Arc<dyn Engine>,
    ) -> Self {
        Self::build(base, identities, count, boot_ms, engine, Config::default())
    }

    fn build(
        base: Baseline,
        identities: Vec<InstanceIdentity>,
        count: usize,
        boot_ms: i64,
        engine: Arc<dyn Engine>,
        config: Config,
    ) -> Self {
        let clock_defaults = SourceDefaults::from_state(base.get("/Clock/State").map(|doc| &doc.value));
        Self {
            shared: Shared {
                base: Arc::new(base),
                boot_ms,
                engine,
                clock_defaults,
                config,
            },
            identities,
            instances: (0..count.max(1)).map(|_| OnceLock::new()).collect(),
        }
    }

    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    fn instance(&self, number: usize) -> Option<&Mutex<Instance>> {
        let slot = self.instances.get(number.checked_sub(1)?)?;
        Some(slot.get_or_init(|| {
            let identity = self
                .identities
                .get(number - 1)
                .or(self.identities.last())
                .cloned()
                .unwrap_or_default();
            Mutex::new(Instance::new(number, identity, &self.shared))
        }))
    }

    /// Roda `f` com o contexto da instância `number` (testes e medição).
    pub fn with_instance<R>(&self, number: usize, host_ms: i64, f: impl FnOnce(&mut Cx<'_>) -> R) -> Option<R> {
        let mut inst = self.instance(number)?.lock().unwrap_or_else(|p| p.into_inner());
        let mut cx = Cx {
            shared: &self.shared,
            inst: &mut inst,
            host_ms,
        };
        Some(f(&mut cx))
    }

    /// Entrega `bytes` (um ou mais quadros, ou parte de um) recebidos pela sessão `session` da instância `number`.
    /// `draft` é a resposta que o simulador montou por replay, quando há: dela sai o serial que o simulador escolheu.
    pub fn handle(&self, number: usize, session: u64, bytes: &[u8], draft: &[u8], host_ms: i64) -> Outcome {
        let Some(slot) = self.instance(number) else {
            return Outcome::Wait;
        };
        let mut inst = slot.lock().unwrap_or_else(|p| p.into_inner());
        if inst.serial.is_none()
            && let Some(serial) = serial_of(draft)
        {
            inst.serial = Some(serial.into());
        }
        let mut cx = Cx {
            shared: &self.shared,
            inst: &mut inst,
            host_ms,
        };
        let state_file = self
            .shared
            .config
            .state_dir
            .as_deref()
            .map(|dir| persist::state_file(dir, &cx.serial()));
        if cx.inst.persisted.is_none() {
            // Primeiro pedido: retoma o estado guardado da serial, antes de registrar a sessão.
            if let Some(path) = &state_file
                && let Some(saved) = persist::load(path)
                && !persist::restore(cx.inst, &saved)
            {
                eprintln!(
                    "warning: {}: not a state file of this simulator; starting fresh",
                    path.display()
                );
            }
            cx.inst.persisted = Some(persist::mark(cx.inst));
        }
        if cx.inst.session != Some(session) {
            // Sessão nova: o dispositivo registra a rede restabelecida (611) e descarta o que sobrou da anterior.
            cx.inst.session = Some(session);
            cx.inst.partial.clear();
            cx.log(events::NETWORK_UP);
        }
        let mut pending = std::mem::take(&mut cx.inst.partial);
        let data: &[u8] = if pending.is_empty() {
            bytes
        } else {
            pending.extend_from_slice(bytes);
            &pending
        };
        let mut out = Vec::new();
        let mut drop = false;
        let mut at = 0;
        while at < data.len() {
            if frame::is_rev03(&data[at..]) {
                // Revisão 03 (v0.4.1-dev): a mensagem vem cifrada com XOR do CRC32; a resposta volta na mesma revisão.
                match frame::unwrap_rev03(&data[at..]) {
                    Rev03::Complete(plain, len) => {
                        if let Parse::Complete(req, _) = frame::parse(&plain) {
                            let (reply, then_drop) = respond(&mut cx, &req);
                            out.extend_from_slice(&frame::wrap_rev03(&reply));
                            drop |= then_drop;
                        }
                        at += len;
                    }
                    Rev03::Invalid(skip) => at += skip,
                    Rev03::Incomplete => break,
                }
                continue;
            }
            match frame::parse(&data[at..]) {
                Parse::Complete(req, len) => {
                    let (reply, then_drop) = respond(&mut cx, &req);
                    out.extend_from_slice(&reply);
                    drop |= then_drop;
                    at += len;
                }
                Parse::Invalid(skip) => at += skip,
                Parse::Incomplete => break,
            }
        }
        let rest = &data[at..];
        let keep = if rest.len() > MAX_PENDING {
            Vec::new()
        } else {
            rest.to_vec()
        };
        cx.inst.partial = keep;
        if let Some(path) = &state_file {
            let mark = persist::mark(cx.inst);
            if cx.inst.persisted != Some(mark) {
                let snapshot = persist::snapshot(cx.inst, &cx.serial(), cx.elapsed_ms(), self.shared.boot_ms);
                match persist::save(path, &snapshot) {
                    Ok(()) => cx.inst.persisted = Some(mark),
                    Err(err) => eprintln!("warning: could not save {}: {err}", path.display()),
                }
            }
        }
        match (out.is_empty(), drop) {
            (true, _) => Outcome::Wait,
            (false, true) => Outcome::ReplyThenDrop(out),
            (false, false) => Outcome::Reply(out),
        }
    }
}

/// Origem (serial) de um quadro de resposta montado pelo simulador.
fn serial_of(draft: &[u8]) -> Option<&str> {
    if draft.len() < 8 || draft[0] != 0x01 {
        return None;
    }
    let end = draft[7..].iter().position(|b| *b == 0)?;
    std::str::from_utf8(&draft[7..7 + end]).ok().filter(|s| !s.is_empty())
}

/// Responde um quadro: os bytes e se a conexão cai depois.
fn respond(cx: &mut Cx<'_>, req: &frame::Request<'_>) -> (Vec<u8>, bool) {
    let response = api::dispatch(cx, req);
    let local = Civil::from_epoch(cx.local());
    let serial = cx.serial().into_owned();
    let serial = serial.as_bytes();
    match response {
        api::Response::Body(body) => (frame::reply(req, serial, &body, BodyFraming::Normal, &local), false),
        api::Response::Success => (
            frame::reply(req, serial, frame::SUCCESS, BodyFraming::Normal, &local),
            false,
        ),
        api::Response::SuccessThenDrop => (
            frame::reply(req, serial, frame::SUCCESS, BodyFraming::Normal, &local),
            true,
        ),
        api::Response::Created(id) => {
            let body = format!("{{\"message\":\"Sucesso\",\"id\":{id}, \"statusCode\":200}}");
            (
                frame::reply(req, serial, body.as_bytes(), BodyFraming::Normal, &local),
                false,
            )
        }
        api::Response::Error(err) => {
            let body = format!("{{\"message\":\"{}\",\"statusCode\":{}}}", err.message, err.code);
            (
                frame::reply(req, serial, body.as_bytes(), BodyFraming::Normal, &local),
                false,
            )
        }
        api::Response::NotImplemented => (
            frame::reply(
                req,
                serial,
                frame::NOT_IMPLEMENTED,
                BodyFraming::NotImplementedQuirk,
                &local,
            ),
            false,
        ),
        api::Response::AuthEcho => (frame::auth_echo(req), false),
    }
}
