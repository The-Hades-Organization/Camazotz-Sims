//! Comportamento próprio do controlador semafórico: um controlador "vivo" atrás do protocolo inferido.
//!
//! A especificação inferida conhece dois tipos de pedido (`to_device.key_000`, GET, e `to_device.key_002`, PUT) e a
//! gravação cobre 37 rotas com o controlador parado em modo seguro. A cópia embutida ganhou os tipos de POST (`001`) e
//! DELETE (`003`), com uma troca sintética de cada na gravação, para que o simulador enquadre esses pedidos por
//! `SOH`/`EOT` (sem tipo, um POST maior que um bloco de leitura chegava cortado e um DELETE curto ficava esperando).
//! Os ganchos respondem a todo pedido ACP (também rotas fora da gravação, por `answer_unknown`) a partir de um modelo
//! do controlador:
//!
//! - `acp`: leitura e montagem do quadro (revisões 01 e 03);
//! - `store`: a árvore de configuração por rota, persistida em `--state-dir`;
//! - `device`: relógio, modo seguro, seleção de plano (tempo real, emergência, forçado, manual, agenda, tabela
//!   horária, padrão), eventos, credenciais e histórico de comandos;
//! - `plan`: execução do plano no tempo (estágios e intervalos em décimos de segundo) e cores dos grupos;
//! - `detectors`: passagens sintéticas coerentes com as cores (fluxo no verde, fila no vermelho);
//! - `routes`: as rotas do firmware e os envelopes de sucesso e erro.
//!
//! Cada instância (`--instances`, ou uma por processo) tem o próprio controlador, com a serial de `--serial` ou de
//! `--identity-file`; a senha do usuário padrão vem de `--password-file` (senão, a da sessão gravada).
//!
//! Variáveis de ambiente:
//!
//! - `CTL_SERIALS=<s1,s2,...>`: serial de cada instância, na ordem, no lugar de `--serial`/`--identity-file`. Serve
//!   para seriais de largura diferente da gravada (10 bytes), que o simulador recusa em `--identity-file`: rode com
//!   `--instances N` sem identidade (o simulador deriva uma por instância) e dê as seriais aqui.
//! - `CTL_START_SAFE_MODE=1`: começa com `BaseController.Config.ForceSafeMode` ligado, como o controlador gravado
//!   (o padrão é começar rodando os planos). Só vale para um estado novo; o de `--state-dir` prevalece.
//! - `CTL_TRAFFIC_SCALE=<f>`: escala do fluxo sintético dos detectores (padrão 1.0; 0 desliga as passagens).
//! - `CTL_FAULTS=<lista>`: falhas injetadas, separadas por vírgula: `door` (porta do gabinete aberta, evento 841),
//!   `lamp:<grupo>` (verde do grupo sem corrente: `CurrentState`, `ControllerHealth`, `Health` 2, evento 1000),
//!   `detector:<n>` (detector n, 1 a 48, em falha: nibble `F`, `CS` 4).

pub mod acp;
pub mod clock;
pub mod config;
pub mod detectors;
pub mod device;
pub mod plan;
pub mod routes;
pub mod seed;
pub mod store;

use std::collections::HashMap;
use std::sync::Mutex;

use camazotz_sim::{Call, HookReply, ReplyEdit};
use serde_json::Value;

use crate::handlers::Handlers;
use acp::Frame;
use config::Config;
use device::Device;
use seed::Seed;

/// Serial gravada, usada quando nem a linha de comando nem o rascunho do simulador dão outra.
const RECORDED_SERIAL: &str = "ZZSIMCT1N1";

/// Os controladores deste processo, um por instância.
pub struct Behavior {
    config: Config,
    seed: Seed,
    devices: Mutex<HashMap<usize, Device>>,
}

impl Behavior {
    pub fn new(config: Config, recording: &str) -> Self {
        Self {
            config,
            seed: seed::from_recording(recording),
            devices: Mutex::new(HashMap::new()),
        }
    }

    /// Resposta inteira (quadro ACP) ao pedido; `None` se o pedido não for um quadro que o controlador lê.
    fn answer(&self, call: &Call<'_>) -> Option<Vec<u8>> {
        let frame = Frame::parse(call.request)?;
        let system_ms = clock::now_ms();
        let index = call.instance.map_or(0, |n| n.saturating_sub(1));
        let mut devices = self.devices.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let device = devices.entry(index).or_insert_with(|| {
            let serial = self
                .config
                .serial_for(index)
                .map(str::to_owned)
                .or_else(|| serial_from_draft(call.draft))
                .unwrap_or_else(|| RECORDED_SERIAL.to_owned());
            Device::new(&serial, &self.seed, &self.config, system_ms)
        });
        let request = routes::Request {
            method: frame.method(),
            url: &frame.url,
            login: &frame.login,
            password: &frame.password,
            body: &frame.body,
        };
        let body = routes::handle(device, &request, system_ms);
        let (date, time) = device.frame_date_time(system_ms);
        Some(frame.reply(&device.serial, &body, &date, &time))
    }
}

/// Serial que o simulador pôs no rascunho (identidade derivada da seed), lida da origem do quadro de resposta.
fn serial_from_draft(draft: &[u8]) -> Option<String> {
    let frame = Frame::parse(draft)?;
    if let Ok(body) = serde_json::from_slice::<Value>(&frame.body)
        && let Some(serial) = body.get("Serial").and_then(Value::as_str)
    {
        return Some(serial.to_owned());
    }
    let origin = String::from_utf8(frame.origin).ok()?;
    (!origin.is_empty()).then_some(origin)
}

impl Handlers for Behavior {
    fn answer_unknown(&self, call: &Call<'_>) -> Option<HookReply> {
        self.answer(call).map(|bytes| HookReply::new("ctl.reply", bytes))
    }

    fn to_device_key_000_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        if let Some(bytes) = self.answer(call) {
            edit.replace_all(bytes);
        }
    }

    fn to_device_key_002_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        if let Some(bytes) = self.answer(call) {
            edit.replace_all(bytes);
        }
    }

    fn to_device_key_001_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        if let Some(bytes) = self.answer(call) {
            edit.replace_all(bytes);
        }
    }

    fn to_device_key_003_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        if let Some(bytes) = self.answer(call) {
            edit.replace_all(bytes);
        }
    }

    fn respond_other(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        if let Some(bytes) = self.answer(call) {
            edit.replace_all(bytes);
        }
    }
}
