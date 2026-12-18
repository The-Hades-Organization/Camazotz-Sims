//! Costura do motor de sinais. A API chama o motor para tudo o que depende do plano em execução (`/RealTime*`,
//! `/SignalGroupsStates`, `/VirtualControllers/*/State`, forçamento de plano, estratégia, controle em tempo real, plano
//! de emergência e o modo seguro do controlador base).
//!
//! Por ora só existe o modo seguro medido (BEHAVIOR.md §2.1): amarelo piscante de 1 Hz nos grupos usados, lâmpadas todas
//! acesas na realimentação e nenhum plano rodando. O motor real (unidade B) implementa [`Engine`] e guarda o que precisar
//! por instância em [`EngineState`]; a mesma instância de `Engine` atende todas as instâncias do dispositivo.

use serde_json::{Value, json};

use crate::device::{Cx, DeviceError};
use crate::dynamic::mix;
use crate::events;

/// Controladores virtuais (`Defines.Controller.VirtualControllers`).
pub const VIRTUAL_CONTROLLERS: usize = 4;
/// Grupos semafóricos (`Defines.Controller.SignalGroup`).
pub const SIGNAL_GROUPS: usize = 8;
/// Depois do boot, a realimentação fica toda apagada e desconectada por cerca de 1–2 s (r1 seq 78 vs 81).
pub const LAMPS_UP_MS: i64 = 1500;
/// Período do pisca do modo seguro.
const FLASH_PERIOD_MS: i64 = 1000;
/// Parte acesa do período (50% assumido; BEHAVIOR.md §10 gap 5).
const FLASH_ON_MS: i64 = 500;
/// `LastCycle`/`StageTimes` sem plano rodando.
const ZEROS: [u8; 16] = [0; 16];

/// O que o motor guarda por instância. Fica pequeno: 2000 instâncias por processo.
#[derive(Debug, Default, Clone)]
pub struct EngineState {
    /// Instante (ms do host) do PUT que ligou o forçamento, por VC; `ForcedPlanRunningTime` conta a partir dele.
    pub forcing_since: [Option<i64>; VIRTUAL_CONTROLLERS],
}

/// O motor de sinais. Todos os métodos recebem o contexto da instância e o instante do pedido: o tempo do motor é o do
/// relógio, calculado na leitura, nunca um timer por instância.
pub trait Engine: Send + Sync {
    /// `GET /SignalGroupsStates`.
    fn signal_groups_states(&self, cx: &mut Cx<'_>) -> Value;
    /// `GET /RealTime/{vc}` (vc de 1 a 4).
    fn real_time(&self, cx: &mut Cx<'_>, vc: usize) -> Value;
    /// `GET /VirtualControllers/{vc}/State`.
    fn vc_state(&self, cx: &mut Cx<'_>, vc: usize) -> Value;
    /// `State` de `GET /BaseController`.
    fn base_controller_state(&self, cx: &mut Cx<'_>) -> Value;
    /// `GET /VirtualControllers/{vc}/PlanForcing`, a partir do registro guardado.
    fn plan_forcing(&self, cx: &mut Cx<'_>, vc: usize, stored: &Value) -> Value;
    /// Depois de `PUT /VirtualControllers/{vc}/PlanForcing` (já guardado).
    fn on_plan_forcing(&self, cx: &mut Cx<'_>, vc: usize, written: &Value);
    /// Depois de `PUT /VirtualControllers/{vc}/Strategy` (já guardado).
    fn on_strategy(&self, _cx: &mut Cx<'_>, _vc: usize, _written: &Value) {}
    /// Depois de `PUT /VirtualControllers/{vc}/EmergencyPlan` (já guardado).
    fn on_emergency_plan(&self, _cx: &mut Cx<'_>, _vc: usize, _written: &Value) {}
    /// `PUT /RealTimeControls`: `Err` recusa com o código do dispositivo.
    fn on_real_time_controls(&self, cx: &mut Cx<'_>, body: &Value) -> Result<(), DeviceError>;
    /// `PUT /BaseController` mudou (ou repetiu) `Config.ForceSafeMode`.
    fn on_safe_mode(&self, cx: &mut Cx<'_>, before: bool, after: bool);
    /// Um documento de configuração que o motor lê foi escrito (planos, tabela de conflitos, grupos...).
    fn on_config_written(&self, _cx: &mut Cx<'_>, _path: &str) {}
}

/// O modo seguro medido: nunca roda plano.
#[derive(Debug, Default, Clone, Copy)]
pub struct SafeModeEngine;

/// Grupos de cada VC: `Enable` e `VirtualControllerId` de `/CriticalConfig/SignalGroups`.
pub fn used_groups(cx: &Cx<'_>, vc: usize) -> [bool; SIGNAL_GROUPS] {
    let mut out = [false; SIGNAL_GROUPS];
    if let Some(doc) = cx.doc("/CriticalConfig/SignalGroups")
        && let Some(list) = doc.value.as_array()
    {
        for (slot, group) in out.iter_mut().zip(list) {
            let enabled = group.get("Enable").and_then(Value::as_bool).unwrap_or(false);
            let owner = group.get("VirtualControllerId").and_then(Value::as_u64).unwrap_or(0);
            *slot = enabled && usize::try_from(owner).ok() == Some(vc);
        }
    }
    out
}

/// `true` quando a tabela de conflitos de verde não tem nenhum conflito (o dispositivo não roda plano assim).
pub fn conflict_table_empty(cx: &Cx<'_>) -> bool {
    cx.doc("/CriticalConfig/GreenConflictTable").is_none_or(|doc| {
        doc.value.as_array().is_none_or(|rows| {
            rows.iter()
                .all(|row| row.as_array().is_none_or(|r| r.iter().all(|c| c != true)))
        })
    })
}

impl SafeModeEngine {
    /// Amarelo aceso agora? Oscilador livre de 500 ms iniciado no boot, com fase própria por instância.
    fn flash_on(cx: &Cx<'_>) -> bool {
        let phase = cx.shared.boot_ms + i64::try_from(mix(cx.inst.seed) % 1000).unwrap_or(0);
        (cx.host_ms - phase).rem_euclid(FLASH_PERIOD_MS) < FLASH_ON_MS
    }
}

impl Engine for SafeModeEngine {
    fn signal_groups_states(&self, cx: &mut Cx<'_>) -> Value {
        let up = cx.elapsed_ms() >= LAMPS_UP_MS;
        let mut flashing = [false; SIGNAL_GROUPS];
        for vc in 1..=VIRTUAL_CONTROLLERS {
            for (f, used) in flashing.iter_mut().zip(used_groups(cx, vc)) {
                *f |= used;
            }
        }
        let on = Self::flash_on(cx);
        let list: Vec<Value> = (0..SIGNAL_GROUPS)
            .map(|g| {
                let yellow = up && flashing[g] && on;
                json!({
                    "Id": g + 1,
                    "DesiredState": [false, yellow, false, false],
                    "CurrentState": [up, up, up, up],
                    "AnalogRead": [0, 0, 0, 0],
                    "IsConnected": up,
                    "AnalogSignalHeadType": 0,
                })
            })
            .collect();
        Value::Array(list)
    }

    fn real_time(&self, cx: &mut Cx<'_>, _vc: usize) -> Value {
        json!({
            "CurrentPlanId": 0,
            "ExchangingPlan": false,
            "LastCycle": ZEROS,
            "StageTimes": ZEROS,
            "Coordinated": false,
            "CycleTime": 0,
            "Offset": 0,
            "CycleCounter": 0,
            "UTCTimestamp": cx.utc(),
            "OffsetError": 0,
        })
    }

    fn vc_state(&self, cx: &mut Cx<'_>, vc: usize) -> Value {
        let used = used_groups(cx, vc);
        // r2#43: VC1 (com grupos) em Mode 2; VC2–4 em Mode 1.
        let mode = if used.iter().any(|u| *u) { 2 } else { 1 };
        json!({"Mode": mode, "CurrentPlanId": 0, "UsedGroups": used})
    }

    fn base_controller_state(&self, _cx: &mut Cx<'_>) -> Value {
        json!({"Mode": 0, "Health": 0, "SafeModeSwitchActive": false, "InternalModeSwitchActive": true})
    }

    fn plan_forcing(&self, cx: &mut Cx<'_>, vc: usize, stored: &Value) -> Value {
        let mut out = stored.clone();
        let active = stored.get("ForcingActive").and_then(Value::as_bool).unwrap_or(false);
        if active && let Some(since) = cx.inst.engine.forcing_since.get(vc - 1).copied().flatten() {
            // r1 seq 1340–1879: +1 por segundo desde o PUT (24/24 amostras).
            let running = (cx.host_ms - since).div_euclid(1000).max(0);
            if let Some(field) = out.get_mut("ForcedPlanRunningTime") {
                *field = Value::from(running);
            }
        }
        out
    }

    fn on_plan_forcing(&self, cx: &mut Cx<'_>, vc: usize, written: &Value) {
        let active = written.get("ForcingActive").and_then(Value::as_bool).unwrap_or(false);
        let host_ms = cx.host_ms;
        if let Some(slot) = cx.inst.engine.forcing_since.get_mut(vc - 1) {
            *slot = active.then_some(host_ms);
        }
    }

    fn on_real_time_controls(&self, _cx: &mut Cx<'_>, _body: &Value) -> Result<(), DeviceError> {
        // PUT não observado (BEHAVIOR.md §10 gap 3): aceito sem efeito até o motor existir.
        Ok(())
    }

    fn on_safe_mode(&self, cx: &mut Cx<'_>, before: bool, after: bool) {
        match (before, after) {
            (true, false) => {
                // Histórico do armazenamento: 761, 201, 760 no mesmo segundo quando a tabela de conflitos está vazia.
                cx.log(events::SAFE_MODE_OFF);
                if conflict_table_empty(cx) {
                    cx.log(events::PLAN_ERROR);
                    cx.log(events::SAFE_MODE_ON);
                }
            }
            (false, true) => {
                cx.log(events::SAFE_MODE_ON);
            }
            // r1 seq 2313/2452: repetir o mesmo valor não registra nada.
            _ => {}
        }
    }
}
