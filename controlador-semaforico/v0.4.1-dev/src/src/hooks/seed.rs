//! Valores de partida tirados da gravação embutida: o último corpo de cada rota lida (GET) e o usuário que a sessão
//! gravada usou.

use std::collections::BTreeMap;

use serde_json::Value;

use super::acp::{Frame, Method};

/// O que a gravação ensina sobre o controlador.
#[derive(Debug, Default, Clone)]
pub struct Seed {
    /// Último corpo JSON de cada URL lida com GET, na ordem de chaves do firmware.
    pub bodies: BTreeMap<String, Value>,
    /// Login e senha usados pela sessão gravada (o usuário padrão), quando houve.
    pub credential: Option<(Vec<u8>, Vec<u8>)>,
}

/// Lê as linhas JSON da gravação (`{"direction":..,"hex":..}`).
pub fn from_recording(recording: &str) -> Seed {
    let mut seed = Seed::default();
    for line in recording.lines() {
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(bytes) = entry.get("hex").and_then(Value::as_str).and_then(decode_hex) else {
            continue;
        };
        let Some(frame) = Frame::parse(&bytes) else {
            continue;
        };
        let to_device = entry.get("direction").and_then(Value::as_str) == Some("client_to_device");
        if to_device {
            if seed.credential.is_none() && !frame.login.is_empty() {
                seed.credential = Some((frame.login.clone(), frame.password.clone()));
            }
            continue;
        }
        if frame.method() != Some(Method::Get) {
            continue;
        }
        if let Ok(body) = serde_json::from_slice::<Value>(&frame.body) {
            // Respostas de erro (501 etc.) não são estado.
            if body.get("statusCode").is_none() {
                seed.bodies.insert(frame.url.clone(), body);
            }
        }
    }
    seed
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}
