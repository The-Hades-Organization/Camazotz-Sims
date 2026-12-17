//! Configuração dos ganchos, tirada das mesmas opções da linha de comando do simulador e de variáveis de ambiente.

use std::path::PathBuf;

use camazotz_sim::cli::SimulateOptions;
use serde_json::Value;

/// O que os ganchos precisam saber de fora.
#[derive(Debug, Clone)]
pub struct Config {
    /// Serial de cada instância: `CTL_SERIALS`, ou a ordem de `--identity-file` (ou a de `--serial`); vazio quando
    /// não foi dada.
    pub serials: Vec<String>,
    /// Senha do usuário padrão (`--password-file`); sem ela vale a da gravação.
    pub password: Option<Vec<u8>>,
    /// Diretório onde cada instância guarda o próprio estado (`--state-dir`).
    pub state_dir: Option<PathBuf>,
    /// Começa em modo seguro, como o controlador gravado (`CTL_START_SAFE_MODE=1`).
    pub start_safe_mode: bool,
    /// Escala do fluxo sintético dos detectores (`CTL_TRAFFIC_SCALE`, 1.0 = fluxo urbano típico).
    pub traffic_scale: f64,
    /// Falhas injetadas (`CTL_FAULTS`, lista separada por vírgula: `door`, `lamp:<grupo>`, `detector:<id>`).
    pub faults: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            serials: Vec::new(),
            password: None,
            state_dir: None,
            start_safe_mode: false,
            traffic_scale: 1.0,
            faults: Vec::new(),
        }
    }
}

impl Config {
    /// Lê as opções já interpretadas pelo `clap` e o ambiente.
    pub fn from_options(options: &SimulateOptions) -> Self {
        let mut serials = Vec::new();
        if let Some(path) = &options.identity_file
            && let Ok(text) = std::fs::read_to_string(path)
            && let Ok(value) = serde_json::from_str::<Value>(&text)
        {
            let entries = match value {
                Value::Array(list) => list,
                single => vec![single],
            };
            serials = entries
                .iter()
                .map(|entry| {
                    entry
                        .get("serial")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                })
                .collect();
        } else if let Some(serial) = &options.serial {
            serials.push(serial.clone());
        }
        // `CTL_SERIALS` vale sobre a linha de comando: o simulador só troca a serial gravada (10 bytes) por outra de
        // mesma largura, e as seriais de uma frota passam disso a partir da décima (`ZZSIMCT1N10`).
        if let Ok(list) = std::env::var("CTL_SERIALS") {
            serials = list
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
        let password = options
            .password_file
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| text.lines().next().map(|line| line.as_bytes().to_vec()));
        Self {
            serials,
            password,
            state_dir: options.state_dir.clone(),
            start_safe_mode: env_flag("CTL_START_SAFE_MODE"),
            traffic_scale: std::env::var("CTL_TRAFFIC_SCALE")
                .ok()
                .and_then(|text| text.parse().ok())
                .filter(|scale: &f64| scale.is_finite() && *scale >= 0.0)
                .unwrap_or(1.0),
            faults: std::env::var("CTL_FAULTS")
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }

    /// Serial dada para a instância `index` (a partir de 0), quando há.
    pub fn serial_for(&self, index: usize) -> Option<&str> {
        let serial = if self.serials.len() == 1 {
            self.serials.first()
        } else {
            self.serials.get(index)
        };
        serial.map(String::as_str).filter(|serial| !serial.is_empty())
    }
}

fn env_flag(name: &str) -> bool {
    matches!(std::env::var(name).as_deref(), Ok("1" | "true" | "yes"))
}
