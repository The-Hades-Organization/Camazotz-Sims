//! Um controlador simulado: a árvore de configuração, o relógio, a seleção do plano de cada controlador virtual, o
//! modo seguro, o forçamento, os eventos e o histórico de comandos.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::clock;
use super::config::Config;
use super::plan::{self, DARK, FLASHING_YELLOW, GROUPS, Lamps, RED, Timing};
use super::seed::Seed;
use super::store::{self, Tree};

/// Número de controladores virtuais (`Defines.Controller.VirtualControllers`).
pub const VIRTUAL_CONTROLLERS: usize = 4;
/// Eventos guardados (o firmware guarda até 1000).
const MAX_EVENTS: usize = 1000;
/// Entradas do histórico de comandos que o controlador ainda tem.
const MAX_COMMANDS: usize = 1000;
/// Rota interna (nunca servida) dos eventos.
const EVENTS_DOC: &str = "#events";
/// Rota interna das senhas, por usuário.
const PASSWORDS_DOC: &str = "#passwords";
/// Rota interna de valores de execução que sobrevivem ao reinício (relógio, forçamento).
const META_DOC: &str = "#meta";

/// Modo de um controlador virtual (`State.Mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcMode {
    Off = 1,
    SafeFlashing = 2,
    Flashing = 4,
    Startup = 5,
    Running = 6,
}

/// O que um controlador virtual faz agora.
#[derive(Debug, Clone)]
pub struct VcStatus {
    pub mode: VcMode,
    pub plan_id: i64,
    /// Plano em execução e o instante (décimos de segundo) em que entrou, quando roda um plano.
    pub timing: Option<(Timing, i64)>,
    /// Troca de plano há menos de um ciclo.
    pub exchanging: bool,
}

/// Valores de execução que não estão na árvore.
#[derive(Debug, Clone, Default)]
struct VcRuntime {
    plan_id: i64,
    since_ms: i64,
    /// Controle em tempo real (`RealTimeControls`): plano e fim em milissegundos.
    realtime: Option<(i64, i64)>,
}

/// O controlador.
pub struct Device {
    pub serial: String,
    pub tree: Tree,
    pub config: Config,
    path: Option<PathBuf>,
    boot_ms: i64,
    runtime: [VcRuntime; VIRTUAL_CONTROLLERS],
    pub status: Vec<VcStatus>,
    /// Último número de amostra entregue por `DetectorRaw/latest`.
    pub raw_cursor: i64,
    /// Falhas de login seguidas e até quando o usuário fica bloqueado.
    login_failures: u32,
    blocked_until_ms: i64,
    safe_mode: bool,
}

impl Device {
    /// Carrega o estado de `--state-dir` ou parte da gravação.
    pub fn new(serial: &str, seed: &Seed, config: &Config, now_ms: i64) -> Self {
        let path = config.state_dir.as_ref().map(|dir| {
            let _ = std::fs::create_dir_all(dir);
            store::state_file(dir, serial)
        });
        let loaded = path.as_deref().and_then(Tree::load);
        let fresh = loaded.is_none();
        let tree = Tree::new(loaded.unwrap_or_else(|| initial_docs(serial, seed, config)));
        let mut device = Self {
            serial: serial.to_owned(),
            tree,
            config: config.clone(),
            path,
            boot_ms: now_ms,
            runtime: Default::default(),
            status: Vec::new(),
            raw_cursor: 0,
            login_failures: 0,
            blocked_until_ms: 0,
            safe_mode: false,
        };
        device.safe_mode = device.force_safe_mode();
        let now = device.now_s_at(now_ms);
        device.push_event(now, 100, "Controlador inicializado.");
        if fresh && device.safe_mode {
            device.push_event(now, 760, "Modo Seguro: Ativado");
        }
        if device.config.faults.iter().any(|fault| fault == "door") {
            device.push_event(now, 841, "A porta foi aberta");
        }
        for fault in &device.config.faults.clone() {
            if let Some(group) = fault.strip_prefix("lamp:") {
                device.push_event(now, 1000, &format!("GS {group}. Nao ha corrente no foco verde"));
            }
        }
        device.save();
        device
    }

    /// Grava a árvore em `--state-dir`, quando há.
    pub fn save(&self) {
        if let Some(path) = &self.path
            && let Err(err) = self.tree.save(path)
        {
            eprintln!(
                "warning: could not save the controller state to {}: {err}",
                path.display()
            );
        }
    }

    // ---- relógio ----------------------------------------------------------------------------------------------

    /// Diferença entre o relógio do controlador e o do sistema (ajustada por `Clock/State/Sources/1`).
    fn clock_offset_ms(&self) -> i64 {
        self.meta("ClockOffsetMs").as_i64().unwrap_or(0)
    }

    /// Agora no relógio do controlador, em milissegundos.
    pub fn now_ms_at(&self, system_ms: i64) -> i64 {
        system_ms + self.clock_offset_ms()
    }

    fn now_s_at(&self, system_ms: i64) -> i64 {
        self.now_ms_at(system_ms).div_euclid(1000)
    }

    /// Ajusta o relógio para que agora seja `epoch_s`.
    pub fn set_clock(&mut self, system_ms: i64, epoch_s: i64) {
        let offset = epoch_s * 1000 - system_ms;
        self.set_meta("ClockOffsetMs", json!(offset));
    }

    /// Deslocamento do fuso em segundos (`TimezoneOffset` em minutos mais o ajuste de horário de verão).
    pub fn tz_offset_s(&self) -> i64 {
        let config = self.tree.get_doc("/Clock/Config");
        let minutes = config
            .and_then(|c| c.get("TimezoneOffset"))
            .and_then(Value::as_i64)
            .unwrap_or(-180);
        let dst = config
            .and_then(|c| c.pointer("/DST/AutoAdjust/CurrentDSTAdjustment"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        (minutes + dst) * 60
    }

    /// Data e hora locais para o quadro de resposta.
    pub fn frame_date_time(&self, system_ms: i64) -> (String, String) {
        clock::frame_date_time(self.now_s_at(system_ms) + self.tz_offset_s())
    }

    // ---- valores internos -------------------------------------------------------------------------------------

    fn meta(&self, key: &str) -> Value {
        self.tree
            .get_doc(META_DOC)
            .and_then(|meta| meta.get(key))
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn set_meta(&mut self, key: &str, value: Value) {
        if self.tree.get_doc(META_DOC).is_none() {
            self.tree.set_doc(META_DOC, json!({}));
        }
        if let Some(Value::Object(meta)) = self.tree.doc_mut(META_DOC) {
            meta.insert(key.to_owned(), value);
        }
    }

    pub fn force_safe_mode(&self) -> bool {
        self.tree
            .get_doc("/BaseController")
            .and_then(|base| base.pointer("/Config/ForceSafeMode"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    fn force_off_mode(&self) -> bool {
        self.tree
            .get_doc("/BaseController")
            .and_then(|base| base.pointer("/Config/ForceOffMode"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    // ---- eventos ----------------------------------------------------------------------------------------------

    /// Registra um evento com o próximo `Id` (nunca reinicia).
    pub fn push_event(&mut self, timestamp: i64, code: u32, message: &str) {
        let last = self.last_event_id();
        let event = json!({"Id": last + 1, "TimestampUTC": timestamp, "Code": code, "Message": message});
        if self.tree.get_doc(EVENTS_DOC).is_none() {
            self.tree.set_doc(EVENTS_DOC, json!([]));
        }
        if let Some(Value::Array(list)) = self.tree.doc_mut(EVENTS_DOC) {
            list.push(event);
            if list.len() > MAX_EVENTS {
                let excess = list.len() - MAX_EVENTS;
                list.drain(..excess);
            }
        }
        self.set_meta("LastEventId", json!(last + 1));
    }

    pub fn last_event_id(&self) -> i64 {
        self.meta("LastEventId").as_i64().unwrap_or(0)
    }

    /// Eventos do mais novo para o mais antigo, a partir de `offset`, no máximo `size` (até 20, como o firmware).
    pub fn events_page(&self, offset: usize, size: usize) -> Vec<Value> {
        let Some(Value::Array(list)) = self.tree.get_doc(EVENTS_DOC) else {
            return Vec::new();
        };
        list.iter().rev().skip(offset).take(size.min(20)).cloned().collect()
    }

    // ---- credenciais ------------------------------------------------------------------------------------------

    /// Confere login e senha contra os usuários do controlador. `Err` traz o código de recusa do firmware.
    pub fn check_credential(&mut self, login: &[u8], password: &[u8], system_ms: i64) -> Result<(), u32> {
        if system_ms < self.blocked_until_ms {
            return Err(831);
        }
        let login = String::from_utf8_lossy(login).trim().to_owned();
        let password = String::from_utf8_lossy(password).trim().to_owned();
        let known = self
            .tree
            .get_doc(PASSWORDS_DOC)
            .and_then(|map| map.get(&login))
            .and_then(Value::as_str)
            .is_some_and(|stored| stored == password);
        if known {
            self.login_failures = 0;
            return Ok(());
        }
        self.login_failures += 1;
        // Cinco erros seguidos bloqueiam o usuário por 30 s ("tente novamente em alguns instantes").
        if self.login_failures >= 5 {
            self.login_failures = 0;
            self.blocked_until_ms = system_ms + 30_000;
            return Err(831);
        }
        Err(600)
    }

    /// Guarda a senha de um usuário criado ou editado.
    pub fn set_password(&mut self, username: &str, password: &str) {
        if self.tree.get_doc(PASSWORDS_DOC).is_none() {
            self.tree.set_doc(PASSWORDS_DOC, json!({}));
        }
        if let Some(Value::Object(map)) = self.tree.doc_mut(PASSWORDS_DOC) {
            map.insert(username.trim().to_owned(), json!(password.trim()));
        }
    }

    pub fn remove_password(&mut self, username: &str) {
        if let Some(Value::Object(map)) = self.tree.doc_mut(PASSWORDS_DOC) {
            map.remove(username.trim());
        }
    }

    // ---- execução ---------------------------------------------------------------------------------------------

    /// Documento de um controlador virtual (`/VirtualControllers` item `vc`).
    pub fn vc_doc(&self, vc: usize) -> Option<&Value> {
        self.tree
            .get_doc("/VirtualControllers")?
            .as_array()?
            .iter()
            .find(|item| store::item_id(item) == Some(vc as i64))
    }

    fn vc_doc_mut(&mut self, vc: usize) -> Option<&mut Value> {
        self.tree
            .doc_mut("/VirtualControllers")?
            .as_array_mut()?
            .iter_mut()
            .find(|item| store::item_id(item) == Some(vc as i64))
    }

    /// Plano completo `id` do controlador virtual `vc`.
    pub fn plan(&self, vc: usize, id: i64) -> Option<&Value> {
        self.tree
            .get_doc(&format!("/VirtualControllers/{vc}/TrafficPlans"))?
            .as_array()?
            .iter()
            .find(|plan| store::item_id(plan) == Some(id))
    }

    /// Grupos (índices a partir de 0) de um controlador virtual, pela configuração crítica dos grupos.
    pub fn groups_of(&self, vc: usize) -> Vec<usize> {
        let Some(Value::Array(groups)) = self.tree.get_doc("/CriticalConfig/SignalGroups") else {
            return Vec::new();
        };
        groups
            .iter()
            .filter(|group| group.get("Enable").and_then(Value::as_bool).unwrap_or(false))
            .filter(|group| group.get("VirtualControllerId").and_then(Value::as_i64) == Some(vc as i64))
            .filter_map(store::item_id)
            .filter_map(|id| usize::try_from(id - 1).ok())
            .filter(|index| *index < GROUPS)
            .collect()
    }

    /// Atualiza modo e plano de cada controlador virtual e os efeitos que dependem do tempo (fim de forçamento).
    pub fn tick(&mut self, system_ms: i64) {
        let now_ms = self.now_ms_at(system_ms);
        let now_s = now_ms.div_euclid(1000);
        let safe = self.force_safe_mode();
        if safe != self.safe_mode {
            self.safe_mode = safe;
            if safe {
                self.push_event(now_s, 760, "Modo Seguro: Ativado");
            } else {
                // Ao sair do modo seguro o controlador refaz a sequência de partida.
                self.boot_ms = system_ms;
                self.push_event(now_s, 761, "Modo Seguro: Desativado");
            }
        }
        let startup_ms = self.startup_ds() * 100;
        let mut status = Vec::with_capacity(VIRTUAL_CONTROLLERS);
        for vc in 1..=VIRTUAL_CONTROLLERS {
            self.expire_forcing(vc, now_s);
            let enabled = self
                .vc_doc(vc)
                .and_then(|doc| doc.pointer("/Config/Enable"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let wanted = if enabled { self.select_plan(vc, now_ms) } else { 0 };
            let runtime = &mut self.runtime[vc - 1];
            if runtime.plan_id != wanted || runtime.since_ms == 0 {
                runtime.plan_id = wanted;
                runtime.since_ms = now_ms;
            }
            let since_ms = runtime.since_ms;
            let timing = self.plan(vc, wanted).and_then(Timing::from_plan).map(|mut timing| {
                timing.coordinated &= self.strategy_flag(vc, "EnableCoordination");
                (timing, since_ms / 100)
            });
            let mode = if !enabled {
                VcMode::Off
            } else if safe {
                VcMode::SafeFlashing
            } else if system_ms - self.boot_ms < startup_ms {
                VcMode::Startup
            } else if timing.is_some() {
                VcMode::Running
            } else {
                VcMode::Flashing
            };
            let exchanging = timing.as_ref().is_some_and(|(timing, _)| {
                now_ms - since_ms < timing.cycle * 100 && now_ms - self.boot_ms > startup_ms
            });
            let running = mode == VcMode::Running;
            status.push(VcStatus {
                mode,
                plan_id: if running { wanted } else { 0 },
                timing: if running { timing } else { None },
                exchanging: running && exchanging,
            });
        }
        self.status = status;
    }

    /// Duração da sequência de partida (amarelo piscante e vermelho geral), em décimos.
    fn startup_ds(&self) -> i64 {
        let seq = self.tree.get_doc("/CriticalConfig/StartupSequence");
        let field = |name: &str| seq.and_then(|s| s.get(name)).and_then(Value::as_i64).unwrap_or(0);
        field("BlinkingYellowTime") + field("AllRedTime")
    }

    fn strategy_flag(&self, vc: usize, name: &str) -> bool {
        self.vc_doc(vc)
            .and_then(|doc| doc.get("Strategy"))
            .and_then(|strategy| strategy.get(name))
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    /// Plano que o controlador virtual deve rodar: tempo real, emergência, forçado, manual, agenda especial,
    /// tabela horária e, por fim, o plano padrão.
    fn select_plan(&self, vc: usize, now_ms: i64) -> i64 {
        let now_s = now_ms.div_euclid(1000);
        if let Some((plan, until)) = self.runtime[vc - 1].realtime
            && now_ms < until
            && self.plan(vc, plan).is_some()
        {
            return plan;
        }
        let Some(doc) = self.vc_doc(vc) else {
            return 0;
        };
        let int = |pointer: &str| doc.pointer(pointer).and_then(Value::as_i64).unwrap_or(0);
        let flag = |pointer: &str| doc.pointer(pointer).and_then(Value::as_bool).unwrap_or(false);
        if flag("/EmergencyPlan/Enable") && int("/EmergencyPlan/TrafficPlanId") > 0 {
            return int("/EmergencyPlan/TrafficPlanId");
        }
        if flag("/PlanForcing/ForcingActive") {
            return int("/PlanForcing/ForcedPlanId");
        }
        if flag("/Strategy/PlanSelection/EnableManualPlan") && int("/Strategy/PlanSelection/ManualPlanId") > 0 {
            return int("/Strategy/PlanSelection/ManualPlanId");
        }
        if flag("/Strategy/PlanSelection/EnableScheduledEvent")
            && let Some(plan) = self.scheduled_plan(vc, now_s)
        {
            return plan;
        }
        if flag("/Strategy/PlanSelection/EnablePeriodicEvent")
            && let Some(plan) = self.periodic_plan(vc, now_s)
        {
            return plan;
        }
        let default = int("/Strategy/PlanSelection/DefaultPlanId");
        if default > 0 {
            return default;
        }
        // Sem agenda nem padrão, o primeiro plano cadastrado.
        self.tree
            .get_doc(&format!("/VirtualControllers/{vc}/TrafficPlans"))
            .and_then(Value::as_array)
            .and_then(|plans| plans.iter().filter_map(store::item_id).find(|id| *id > 0))
            .unwrap_or(0)
    }

    fn scheduled_plan(&self, vc: usize, now_s: i64) -> Option<i64> {
        let list = self
            .tree
            .get_doc(&format!("/VirtualControllers/{vc}/ScheduleEvents"))?
            .as_array()?;
        list.iter()
            .filter(|event| event.get("Enabled").and_then(Value::as_bool).unwrap_or(true))
            .filter(|event| {
                let start = event.get("Start").and_then(Value::as_i64).unwrap_or(i64::MAX);
                let end = event.get("End").and_then(Value::as_i64).unwrap_or(0);
                start <= now_s && now_s < end
            })
            .max_by_key(|event| event.get("Start").and_then(Value::as_i64).unwrap_or(0))
            .and_then(|event| event.get("TrafficPlanId").and_then(Value::as_i64))
    }

    /// O evento periódico mais recente já passado (procura até uma semana para trás, no horário local).
    fn periodic_plan(&self, vc: usize, now_s: i64) -> Option<i64> {
        let list = self
            .tree
            .get_doc(&format!("/VirtualControllers/{vc}/PeriodicEvents"))?
            .as_array()?;
        let local = now_s + self.tz_offset_s();
        let today = local.div_euclid(86_400);
        let mut best: Option<(i64, i64)> = None;
        for event in list {
            if !event.get("Enabled").and_then(Value::as_bool).unwrap_or(true) {
                continue;
            }
            let field = |lower: &str, upper: &str| {
                event
                    .get(lower)
                    .or_else(|| event.get(upper))
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
            };
            let second_of_day =
                field("hour", "Hour") * 3600 + field("minute", "Minute") * 60 + field("second", "Second");
            let days = event.get("WeekDays").and_then(Value::as_array);
            for back in 0..8 {
                let day = today - back;
                let weekday = clock::weekday(day * 86_400);
                let active = days
                    .and_then(|days| days.get(weekday))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let at = day * 86_400 + second_of_day;
                if active && at <= local {
                    if best.is_none_or(|(when, _)| at > when) {
                        best = Some((at, event.get("TrafficPlanId").and_then(Value::as_i64).unwrap_or(0)));
                    }
                    break;
                }
            }
        }
        best.map(|(_, plan)| plan)
    }

    /// Encerra um forçamento cuja duração acabou.
    fn expire_forcing(&mut self, vc: usize, now_s: i64) {
        let started = self.meta(&format!("ForcingStart{vc}")).as_i64();
        let Some(doc) = self.vc_doc(vc) else {
            return;
        };
        let active = doc
            .pointer("/PlanForcing/ForcingActive")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !active {
            return;
        }
        let duration = doc
            .pointer("/PlanForcing/ForcedPlanDuration")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let started = started.unwrap_or(now_s);
        if duration > 0 && now_s - started >= duration {
            self.stop_forcing(vc, now_s);
        }
    }

    /// Começo (ou troca) de forçamento depois de um PUT em `PlanForcing`.
    pub fn forcing_written(&mut self, vc: usize, was_active: bool, previous_plan: i64, system_ms: i64) {
        let now_s = self.now_s_at(system_ms);
        let Some(doc) = self.vc_doc(vc) else {
            return;
        };
        let active = doc
            .pointer("/PlanForcing/ForcingActive")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let plan = doc
            .pointer("/PlanForcing/ForcedPlanId")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        match (was_active, active) {
            (_, true) => {
                let running = doc
                    .pointer("/PlanForcing/ForcedPlanRunningTime")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                self.set_meta(&format!("ForcingStart{vc}"), json!(now_s - running.max(0)));
                if was_active && plan != previous_plan {
                    self.push_event(now_s, 776, &format!("Plano forçado {plan}, virtual {vc}: Alterado."));
                } else if !was_active {
                    self.push_event(now_s, 774, &format!("Plano forçado {plan}, virtual {vc}: Iniciado."));
                }
            }
            (true, false) => self.stop_forcing(vc, now_s),
            (false, false) => {}
        }
    }

    fn stop_forcing(&mut self, vc: usize, now_s: i64) {
        if let Some(forcing) = self.vc_doc_mut(vc).and_then(|doc| doc.get_mut("PlanForcing"))
            && let Value::Object(map) = forcing
        {
            map.insert("ForcingActive".to_owned(), json!(false));
            map.insert("ForcedPlanId".to_owned(), json!(0));
            map.insert("ForcedPlanRunningTime".to_owned(), json!(0));
        }
        self.set_meta(&format!("ForcingStart{vc}"), Value::Null);
        self.push_event(now_s, 775, &format!("Plano forçado 0, virtual {vc}: Encerrado."));
        self.save();
    }

    /// Controle em tempo real: roda `plan` até `seconds` depois de agora.
    pub fn realtime_override(&mut self, vc: usize, plan: i64, seconds: i64, system_ms: i64) {
        let until = self.now_ms_at(system_ms) + seconds.max(1) * 1000;
        if let Some(runtime) = self.runtime.get_mut(vc.wrapping_sub(1)) {
            runtime.realtime = (plan > 0).then_some((plan, until));
        }
    }

    // ---- lâmpadas ---------------------------------------------------------------------------------------------

    /// Grupo de pedestre (`GroupType` 1).
    fn is_pedestrian(&self, group: usize) -> bool {
        self.tree
            .get_doc("/CriticalConfig/SignalGroups")
            .and_then(|groups| groups.get(group))
            .and_then(|g| g.get("GroupType"))
            .and_then(Value::as_i64)
            == Some(1)
    }

    /// VC do grupo (índice a partir de 0), quando habilitado.
    pub fn vc_of_group(&self, group: usize) -> Option<usize> {
        (1..=VIRTUAL_CONTROLLERS).find(|vc| self.groups_of(*vc).contains(&group))
    }

    /// Lâmpadas comandadas de um grupo no instante `at_ms` (relógio do controlador), pelo estado atual.
    pub fn group_lamps(&self, group: usize, at_ms: i64, system_ms: i64) -> Lamps {
        if self.force_safe_mode() {
            return FLASHING_YELLOW;
        }
        if self.force_off_mode() {
            return DARK;
        }
        let Some(vc) = self.vc_of_group(group) else {
            return DARK;
        };
        let Some(status) = self.status.get(vc - 1) else {
            return DARK;
        };
        match status.mode {
            VcMode::Off => DARK,
            VcMode::SafeFlashing | VcMode::Flashing => FLASHING_YELLOW,
            VcMode::Startup => {
                let elapsed_ds = (system_ms - self.boot_ms) / 100;
                let blinking = self
                    .tree
                    .get_doc("/CriticalConfig/StartupSequence")
                    .and_then(|s| s.get("BlinkingYellowTime"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if elapsed_ds < blinking { FLASHING_YELLOW } else { RED }
            }
            VcMode::Running => match &status.timing {
                Some((timing, start)) => {
                    let position = timing.position(at_ms.div_euclid(100), *start);
                    plan::lamps_of(position.group_status[group], self.is_pedestrian(group))
                }
                None => FLASHING_YELLOW,
            },
        }
    }

    /// Grupo com falha de lâmpada injetada (`CTL_FAULTS=lamp:<grupo>`), a partir de 0.
    pub fn lamp_fault(&self, group: usize) -> bool {
        self.config
            .faults
            .iter()
            .any(|fault| fault == &format!("lamp:{}", group + 1))
    }

    /// Histórico de comandos (`/Histories/Commands/:offset/:size`): uma entrada por troca de intervalo dos planos em
    /// execução, do mais novo para o mais antigo, com as lâmpadas de todos os grupos naquele instante.
    pub fn command_history(&self, offset: usize, size: usize, system_ms: i64) -> Vec<Value> {
        let wanted = (offset + size.min(20)).min(MAX_COMMANDS);
        let now_ms = self.now_ms_at(system_ms);
        let mut instants: Vec<i64> = Vec::new();
        for status in &self.status {
            if let Some((timing, start)) = &status.timing {
                instants.extend(boundaries_back(timing, *start, now_ms / 100, wanted));
            }
        }
        instants.sort_unstable_by(|a, b| b.cmp(a));
        instants.dedup_by_key(|ds| *ds / 10);
        if instants.is_empty() {
            // Sem plano rodando, só a entrada da última mudança de modo.
            instants.push(self.boot_ms.max(self.runtime[0].since_ms) / 100);
        }
        instants
            .into_iter()
            .skip(offset)
            .take(size.min(20))
            .map(|ds| {
                let at_ms = ds * 100 + 50;
                let command: Vec<Value> = (0..GROUPS)
                    .map(|group| {
                        let lamps = self.group_lamps(group, at_ms, system_ms);
                        json!(lamps.map(|lamp| match lamp {
                            plan::Lamp::Off => 0,
                            plan::Lamp::Flashing => 1,
                            plan::Lamp::On => 2,
                        }))
                    })
                    .collect();
                json!({"Timestamp": ds / 10, "Command": command})
            })
            .collect()
    }
}

/// Inícios de intervalo de um plano, de `now_ds` para trás, até `count` instantes.
fn boundaries_back(timing: &Timing, start_ds: i64, now_ds: i64, count: usize) -> Vec<i64> {
    let position = timing.position(now_ds, start_ds);
    let cycle_start = now_ds - position.in_cycle;
    let mut starts_in_cycle = Vec::new();
    let mut cursor = 0;
    for stage in &timing.stages {
        for interval in &stage.intervals {
            if interval.duration > 0 {
                starts_in_cycle.push(cursor);
            }
            cursor += interval.duration;
        }
    }
    // Um plano coordenado tem o ciclo preso ao relógio: o histórico segue para antes da entrada do plano, como se
    // ele já rodasse (o controlador simulado não guarda o passado). Sem coordenação, para no início do plano.
    let floor = if timing.coordinated { i64::MIN } else { start_ds };
    let mut out = Vec::with_capacity(count);
    let mut base = cycle_start;
    while out.len() < count && base + timing.cycle > floor {
        for offset in starts_in_cycle.iter().rev() {
            let at = base + offset;
            if at <= now_ds && at >= floor && out.len() < count {
                out.push(at);
            }
        }
        base -= timing.cycle;
    }
    out
}

/// Árvore inicial: os corpos gravados, a serial, os planos completos e o que a gravação não mostrou.
fn initial_docs(serial: &str, seed: &Seed, config: &Config) -> BTreeMap<String, Value> {
    // Rotas vivas não são estado: são montadas a cada leitura.
    const LIVE: [&str; 8] = [
        "/RealTime",
        "/SignalGroupsStates",
        "/DetectorRaw/latest",
        "/DetectorData",
        "/DetectorStates",
        "/Events",
        "/Events/LastEvent",
        "/Histories/Commands",
    ];
    let mut docs: BTreeMap<String, Value> = seed
        .bodies
        .iter()
        .filter(|(route, _)| !LIVE.contains(&route.as_str()) && !route.starts_with("/RealTime/"))
        .map(|(route, body)| (route.clone(), body.clone()))
        .collect();
    if let Some(Value::Object(device)) = docs.get_mut("/Device") {
        device.insert("Serial".to_owned(), json!(serial));
    }
    if let Some(base) = docs.get_mut("/BaseController") {
        if let Some(Value::Object(cfg)) = base.get_mut("Config") {
            cfg.insert("ForceSafeMode".to_owned(), json!(config.start_safe_mode));
            cfg.entry("ForceOffMode").or_insert(json!(false));
        }
    } else {
        docs.insert(
            "/BaseController".to_owned(),
            json!({"State": {"Mode": 1, "Health": 0, "SafeModeSwitchActive": false, "InternalModeSwitchActive": false},
                   "Config": {"ForceSafeMode": config.start_safe_mode, "ForceOffMode": false}}),
        );
    }
    // Forçamento com o campo novo do firmware, que a central grava.
    if let Some(Value::Array(vcs)) = docs.get_mut("/VirtualControllers") {
        for vc in vcs {
            if let Some(Value::Object(forcing)) = vc.get_mut("PlanForcing") {
                forcing.entry("IsPlanForcingWeak").or_insert(json!(false));
            }
        }
    }
    let used: Vec<usize> = docs
        .get("/VirtualControllers")
        .and_then(Value::as_array)
        .and_then(|vcs| vcs.first())
        .and_then(|vc| vc.pointer("/State/UsedGroups"))
        .and_then(Value::as_array)
        .map(|flags| {
            flags
                .iter()
                .enumerate()
                .filter(|(_, f)| f.as_bool() == Some(true))
                .map(|(i, _)| i)
                .collect()
        })
        .unwrap_or_default();
    let safety = docs
        .get("/CriticalConfig/GlobalSafetyParameters")
        .cloned()
        .unwrap_or(json!({}));
    for vc in 1..=VIRTUAL_CONTROLLERS {
        let plans_route = format!("/VirtualControllers/{vc}/TrafficPlans");
        let plans: Vec<Value> = docs
            .get(&plans_route)
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|summary| plan::full_plan_from_summary(summary, &used, &safety))
                    .collect()
            })
            .unwrap_or_default();
        docs.insert(plans_route, Value::Array(plans));
        for list in ["PeriodicEvents", "ScheduleEvents"] {
            docs.entry(format!("/VirtualControllers/{vc}/{list}"))
                .or_insert(json!([]));
        }
    }
    docs.entry("/CriticalConfig/SpecialDemands".to_owned())
        .or_insert_with(|| {
            let closed = [4u32; GROUPS];
            let interval = json!({"Duration": 40, "GroupStatus": closed});
            Value::Array(
                (1..=VIRTUAL_CONTROLLERS)
                    .map(|vc| {
                        json!({"VirtualControllerId": vc, "Enable": false, "RequisitionMode": 0, "DetectorGroupId": 0,
                           "SpecialStage": {"IntervalCount": 1, "MainIntervalId": 1, "Duration": 40,
                                            "Intervals": vec![interval.clone(); 8]}})
                    })
                    .collect(),
            )
        });
    // Usuário padrão: o da sessão gravada, com a senha de `--password-file` quando dada.
    let (login, password) = seed.credential.clone().unwrap_or((b"0".to_vec(), b"0".to_vec()));
    let password = config.password.clone().unwrap_or(password);
    let mut passwords = serde_json::Map::new();
    passwords.insert(
        String::from_utf8_lossy(&login).trim().to_owned(),
        json!(String::from_utf8_lossy(&password).trim()),
    );
    docs.insert(PASSWORDS_DOC.to_owned(), Value::Object(passwords));
    docs.insert(EVENTS_DOC.to_owned(), json!([]));
    docs.insert(META_DOC.to_owned(), json!({"LastEventId": 0, "ClockOffsetMs": 0}));
    docs
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::hooks::seed;

    pub fn device_with(config: Config) -> Device {
        let seed = seed::from_recording(crate::RECORDING);
        Device::new("ZZSIMCT9Z9", &seed, &config, 1_800_000_000_000)
    }

    #[test]
    fn starts_running_and_follows_periodic_table() {
        let mut device = device_with(Config::default());
        // Depois da sequência de partida (9 s), o VC1 roda o plano da tabela horária.
        let now = 1_800_000_000_000 + 20_000;
        device.tick(now);
        assert_eq!(device.status[0].mode, VcMode::Running);
        assert!(device.status[0].plan_id > 0);
        assert_eq!(device.status[1].mode, VcMode::Off);
    }

    #[test]
    fn safe_mode_flashes_and_logs() {
        let mut device = device_with(Config::default());
        let now = 1_800_000_000_000 + 20_000;
        device.tick(now);
        let base = device.tree.doc_mut("/BaseController").unwrap();
        base["Config"]["ForceSafeMode"] = json!(true);
        device.tick(now + 1000);
        assert_eq!(device.status[0].mode, VcMode::SafeFlashing);
        assert_eq!(device.group_lamps(0, now, now), FLASHING_YELLOW);
        assert_eq!(device.events_page(0, 1)[0]["Code"], json!(760));
    }

    #[test]
    fn forcing_overrides_schedule_and_expires() {
        let mut device = device_with(Config::default());
        let now = 1_800_000_000_000 + 20_000;
        device.tick(now);
        let vc = device.vc_doc_mut(1).unwrap();
        vc["PlanForcing"] = json!({"ForcingActive": true, "ForcedPlanId": 4, "ForcedPlanDuration": 60,
                                    "ForcedPlanRunningTime": 0, "IsPlanForcingWeak": false});
        device.forcing_written(1, false, 0, now);
        device.tick(now + 1000);
        assert_eq!(device.status[0].plan_id, 4);
        assert_eq!(device.events_page(0, 1)[0]["Code"], json!(774));
        device.tick(now + 61_000);
        assert_ne!(device.status[0].plan_id, 4);
        assert_eq!(device.events_page(0, 1)[0]["Code"], json!(775));
    }

    #[test]
    fn wrong_password_is_refused_then_blocked() {
        let mut device = device_with(Config::default());
        assert_eq!(device.check_credential(b"0", b"0", 0), Ok(()));
        for _ in 0..4 {
            assert_eq!(device.check_credential(b"0", b"x", 0), Err(600));
        }
        assert_eq!(device.check_credential(b"0", b"x", 0), Err(831));
        assert_eq!(device.check_credential(b"0", b"0", 1000), Err(831));
        assert_eq!(device.check_credential(b"0", b"0", 31_000), Ok(()));
    }
}
