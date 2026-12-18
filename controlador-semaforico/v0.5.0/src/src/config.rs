//! Opções que o modelo lê de fora: as da linha de comando do simulador (`--state-dir`, `--password-file`, `--serial`,
//! `--identity-file`) e as variáveis de ambiente `CTL_*`.
//!
//! Variáveis de ambiente:
//!
//! - `CTL_SERIALS=<s1,s2,...>`: serial de cada instância, na ordem, no lugar de `--serial`/`--identity-file`. Serve
//!   para seriais de largura diferente da gravada (10 bytes), que o simulador recusa em `--identity-file`.
//! - `CTL_START_SAFE_MODE=1`: começa como o dispositivo gravado (modo seguro, tabela de conflitos vazia, retenção
//!   manual). Sem ela o controlador sobe rodando os planos (o perfil da r4, ver [`apply_running_profile`]). O estado de
//!   `--state-dir` prevalece sobre os dois.
//! - `CTL_TRAFFIC_SCALE=<f>`: escala do fluxo sintético dos detectores (padrão 1.0; 0 desliga as passagens).
//! - `CTL_FAULTS=<lista>`: falhas injetadas, separadas por vírgula: `door`, `lamp:<grupo>`, `detector:<n>`.
//! - `CTL_LOGIN_RETRIES=<n>`: erros de credencial seguidos que bloqueiam por 30 s (código 831). O padrão 0 é o do
//!   dispositivo medido (`users/bf.DAT` com `MaxRetries 0`): sem bloqueio.
//! - `CTL_EXTRA_ROUTES=1`: serve as rotas que o dispositivo de referência não mostrou (agregados de detectores,
//!   janelas cruas, histórico de comandos, `/Events` e `/CriticalConfig` inteiros); sem ela essas rotas dão 501, como
//!   no dispositivo.

use std::path::PathBuf;

use camazotz_sim::cli::SimulateOptions;
use serde_json::{Value, json};

use crate::store::{Baseline, pad};

/// Falhas injetadas (`CTL_FAULTS`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Faults {
    /// Porta do gabinete aberta (evento 841 no boot, `Cabinet.State.DoorIsOpen`).
    pub door: bool,
    /// Grupos (1–8) cujo foco verde está sem corrente.
    pub lamps: Vec<u8>,
    /// Detectores (1–48) em falha.
    pub detectors: Vec<u8>,
}

impl Faults {
    /// Lê a lista `door,lamp:2,detector:5`; itens desconhecidos são ignorados.
    pub fn parse(text: &str) -> Self {
        let mut faults = Self::default();
        for item in text.split(',').map(str::trim).filter(|item| !item.is_empty()) {
            if item == "door" {
                faults.door = true;
            } else if let Some(group) = item.strip_prefix("lamp:").and_then(|g| g.parse::<u8>().ok()) {
                if (1..=8).contains(&group) {
                    faults.lamps.push(group);
                }
            } else if let Some(n) = item.strip_prefix("detector:").and_then(|n| n.parse::<u8>().ok())
                && (1..=48).contains(&n)
            {
                faults.detectors.push(n);
            }
        }
        faults
    }

    /// Foco verde do grupo `g` (0–7) sem corrente.
    pub fn lamp(&self, g: usize) -> bool {
        self.lamps.iter().any(|l| usize::from(*l) == g + 1)
    }

    /// Detector na posição `i` (0–47) em falha.
    pub fn detector(&self, i: usize) -> bool {
        self.detectors.iter().any(|d| usize::from(*d) == i + 1)
    }
}

/// Configuração do modelo, a mesma para todas as instâncias do processo.
#[derive(Debug, Clone)]
pub struct Config {
    /// Serial de cada instância dada por `CTL_SERIALS` (vazio: as do simulador).
    pub serials: Vec<String>,
    /// Senha do usuário padrão (`--password-file`); sem ela, a da linha de base.
    pub password: Option<String>,
    /// Diretório do estado de cada controlador (`--state-dir`).
    pub state_dir: Option<PathBuf>,
    /// Começa como o dispositivo gravado, em modo seguro (`CTL_START_SAFE_MODE=1`).
    pub start_safe_mode: bool,
    /// Escala do fluxo sintético dos detectores.
    pub traffic_scale: f64,
    pub faults: Faults,
    /// Erros de credencial seguidos antes do bloqueio (0 = sem bloqueio).
    pub login_retries: u32,
    /// Rotas que o dispositivo de referência não mostrou.
    pub extra_routes: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            serials: Vec::new(),
            password: None,
            state_dir: None,
            start_safe_mode: true,
            traffic_scale: 1.0,
            faults: Faults::default(),
            login_retries: 0,
            extra_routes: false,
        }
    }
}

impl Config {
    /// Lê as opções já interpretadas pelo `clap` e o ambiente.
    pub fn from_options(options: &SimulateOptions) -> Result<Self, String> {
        let password = match &options.password_file {
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
                text.lines().next().map(str::to_owned).filter(|line| !line.is_empty())
            }
            None => None,
        };
        let var = |name: &str| std::env::var(name).ok();
        Ok(Self {
            serials: var("CTL_SERIALS").map_or_else(Vec::new, |list| {
                list.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            }),
            password,
            state_dir: options.state_dir.clone(),
            start_safe_mode: flag(var("CTL_START_SAFE_MODE").as_deref()),
            traffic_scale: var("CTL_TRAFFIC_SCALE")
                .and_then(|text| text.trim().parse::<f64>().ok())
                .filter(|scale| scale.is_finite() && *scale >= 0.0)
                .unwrap_or(1.0),
            faults: Faults::parse(&var("CTL_FAULTS").unwrap_or_default()),
            login_retries: var("CTL_LOGIN_RETRIES")
                .and_then(|text| text.trim().parse().ok())
                .unwrap_or(0),
            extra_routes: flag(var("CTL_EXTRA_ROUTES").as_deref()),
        })
    }
}

fn flag(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("1" | "true" | "yes"))
}

/// Perfil "rodando" (padrão sem `CTL_START_SAFE_MODE=1`): a configuração com que a r4 pôs o dispositivo a rodar livre
/// (BEHAVIOR.md §0): tabela de conflitos G1↔G2 (r4#2), `EnableManualControl:false` no VC1 (r4#4) e `ForceSafeMode:false`
/// (r4#6). Troca só a linha de base compartilhada; o boot segue a sequência medida (§2.5).
pub fn apply_running_profile(base: &mut Baseline) {
    if let Some(mut doc) = base.get("/BaseController").map(|d| d.value.clone()) {
        if let Some(config) = doc.get_mut("Config").and_then(Value::as_object_mut) {
            config.insert("ForceSafeMode".to_owned(), Value::Bool(false));
        }
        base.set("/BaseController", doc);
    }
    if let Some(table) = base.get("/CriticalConfig/GreenConflictTable").map(|d| d.value.clone()) {
        let empty = table.as_array().is_none_or(|rows| {
            rows.iter()
                .all(|row| row.as_array().is_none_or(|r| r.iter().all(|c| c != true)))
        });
        if empty {
            let mut rows = vec![vec![false; 8]; 8];
            rows[0][1] = true;
            rows[1][0] = true;
            base.set("/CriticalConfig/GreenConflictTable", json!(rows));
        }
    }
    if let Some(mut strategy) = base.get("/VirtualControllers/1/Strategy").map(|d| d.value.clone()) {
        if let Some(object) = strategy.as_object_mut() {
            object.insert("EnableManualControl".to_owned(), Value::Bool(false));
        }
        base.set("/VirtualControllers/1/Strategy", strategy);
    }
}

/// Senha do usuário padrão (`/Users/1`) trocada pela de `--password-file`.
pub fn apply_password(base: &mut Baseline, password: &str) {
    if let Some(mut user) = base.get("/Users/1").map(|d| d.value.clone()) {
        if let Some(object) = user.as_object_mut() {
            // A senha guardada tem a largura fixa do campo (12 bytes, BEHAVIOR.md §9).
            object.insert("Password".to_owned(), Value::String(pad(password, 12)));
        }
        base.set("/Users/1", user);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_fault_list_when_parsing_then_known_items_are_kept() {
        let faults = Faults::parse(" door, lamp:2,detector:48, lamp:9, detector:0, nope");
        assert!(faults.door);
        assert_eq!(faults.lamps, vec![2]);
        assert_eq!(faults.detectors, vec![48]);
        assert!(faults.lamp(1) && !faults.lamp(0));
        assert!(faults.detector(47));
    }

    #[test]
    fn given_flag_values_when_reading_then_only_truthy_ones_count() {
        assert!(flag(Some("1")) && flag(Some("true")) && flag(Some(" yes ")));
        assert!(!flag(Some("0")) && !flag(None) && !flag(Some("")));
    }
}
