//! Motor de sinais. A API chama o motor para tudo o que depende do plano em execução (`/RealTime*`,
//! `/SignalGroupsStates`, `/VirtualControllers/*/State`, forçamento de plano, estratégia, controle em tempo real, plano
//! de emergência e o modo seguro do controlador base).
//!
//! [`MeasuredEngine`] implementa o comportamento medido (BEHAVIOR.md §2, §4 e §11): modo seguro, boot e sequência de
//! partida, intervalos de cada estágio, contadores de `RealTime`, coordenação com correção, agenda, regras A e B de troca
//! de plano, retenção manual e episódios de demanda de emergência. Nada roda sozinho: o estado de cada instância é o
//! último evento, e cada pedido avança esse estado até o instante do pedido, de evento em evento.

mod measured;
pub mod plan;

pub use measured::{EngineState, MeasuredEngine, flash_on};

use serde_json::Value;

use crate::device::{Cx, DeviceError};

/// Controladores virtuais (`Defines.Controller.VirtualControllers`).
pub const VIRTUAL_CONTROLLERS: usize = 4;
/// Grupos semafóricos (`Defines.Controller.SignalGroup`).
pub const SIGNAL_GROUPS: usize = 8;
/// Depois do boot, a realimentação fica toda apagada e desconectada por cerca de 1–2 s (r1 seq 78 vs 81).
pub const LAMPS_UP_MS: i64 = 1500;

/// O motor de sinais. Todos os métodos recebem o contexto da instância e o instante do pedido: o tempo do motor é o do
/// relógio, calculado na leitura, nunca um timer por instância.
pub trait Engine: Send + Sync {
    /// Avança o estado da instância até o instante do pedido. Chamado antes de qualquer pedido, para que eventos e
    /// escritas vejam o estado de agora.
    fn advance(&self, _cx: &mut Cx<'_>) {}
    /// `true` enquanto o controlador está em modo seguro (a guarda 650 da configuração crítica depende disso).
    fn in_safe_mode(&self, _cx: &mut Cx<'_>) -> bool {
        true
    }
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
    /// `GET /VirtualControllers/{vc}/EmergencyPlan`, a partir do registro guardado.
    fn emergency_plan(&self, _cx: &mut Cx<'_>, _vc: usize, stored: &Value) -> Value {
        stored.clone()
    }
    /// Depois de `PUT /VirtualControllers/{vc}/PlanForcing` (já guardado).
    fn on_plan_forcing(&self, cx: &mut Cx<'_>, vc: usize, written: &Value);
    /// Depois de `PUT /VirtualControllers/{vc}/Strategy` (já guardado); `before` é o registro anterior.
    fn on_strategy(&self, _cx: &mut Cx<'_>, _vc: usize, _before: &Value, _written: &Value) {}
    /// Depois de `PUT /VirtualControllers/{vc}/EmergencyPlan` (já guardado).
    fn on_emergency_plan(&self, _cx: &mut Cx<'_>, _vc: usize, _written: &Value) {}
    /// `PUT /RealTimeControls`: `Err` recusa com o código do dispositivo.
    fn on_real_time_controls(&self, cx: &mut Cx<'_>, body: &Value) -> Result<(), DeviceError>;
    /// `PUT /BaseController` mudou (ou repetiu) `Config.ForceSafeMode`.
    fn on_safe_mode(&self, cx: &mut Cx<'_>, before: bool, after: bool);
    /// Um documento de configuração que o motor lê foi escrito (planos, tabela de conflitos, grupos...).
    fn on_config_written(&self, _cx: &mut Cx<'_>, _path: &str) {}
    /// Cores dos grupos de `from_ms` até agora (detectores coerentes com as cores e o histórico de comandos).
    fn timeline(&self, _cx: &mut Cx<'_>, _from_ms: i64) -> Timeline {
        Timeline::default()
    }
}

/// Cores dos grupos num intervalo de tempo: por VC, trechos `(início em ms, código de cada grupo)` em ordem de tempo.
#[derive(Debug, Clone, Default)]
pub struct Timeline {
    /// VC (0–3) que comanda cada grupo; `None` para grupo não usado (apagado).
    pub owner: [Option<usize>; SIGNAL_GROUPS],
    pub vcs: Vec<Vec<(i64, [u8; SIGNAL_GROUPS])>>,
}

impl Timeline {
    /// Código do grupo `g` no instante `t` ([`plan::DARK`] para grupo não usado ou antes do primeiro trecho).
    pub fn code(&self, g: usize, t: i64) -> u8 {
        let Some(segments) = self.owner[g].and_then(|n| self.vcs.get(n)) else {
            return plan::DARK;
        };
        let at = segments.partition_point(|(start, _)| *start <= t);
        at.checked_sub(1).map_or(plan::DARK, |i| segments[i].1[g])
    }

    /// Instantes em que alguma cor muda, do mais novo para o mais antigo.
    pub fn changes(&self) -> Vec<i64> {
        let mut out: Vec<i64> = self.vcs.iter().flatten().map(|(t, _)| *t).collect();
        out.sort_unstable_by(|a, b| b.cmp(a));
        out.dedup();
        out
    }
}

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
