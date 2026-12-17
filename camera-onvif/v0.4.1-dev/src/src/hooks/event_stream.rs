//! Fluxo de eventos do fabricante por WebSocket, que a gravação ONVIF não tem.
//!
//! O cliente pede um token de sessão (`GET /axis-cgi/wssession.cgi`, com Digest quando há senha), abre
//! `GET /vapix/ws-data-stream?wssession=<token>&sources=events` com `Upgrade: websocket` e manda um quadro de texto
//! `events:configure` com a lista de filtros de tópico. Daí em diante a conexão é WebSocket (RFC 6455): o simulador
//! responde ping com pong, fecha quando o cliente fecha, confirma o `events:configure` e manda, logo depois, a
//! notificação de estado `SystemReady` (tópico com estado: a câmera real anuncia o estado atual a cada conexão).
//! Com `CAMERA_EVENT_STREAM_EVERY_MS`, repete a notificação de estado nesse ritmo.
//!
//! A troca de protocolo usa `HookReply::upgrading` do Camazotz: depois do `101 Switching Protocols`, os bytes da
//! conexão vão para [`WebSocket`], não para a especificação HTTP.
//!
//! Ajustes por variável de ambiente (todas opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_EVENT_STREAM` | `0` desliga o token e o WebSocket (os caminhos respondem 404) |
//! | `CAMERA_EVENT_STREAM_EVERY_MS` | Repete a notificação de estado a cada N ms (padrão: só a do `events:configure`) |
//!
//! A senha é a do app analítico (`CAMERA_ANALYTIC_PASSWORD`, senão `CAMERA_ONVIF_PASSWORD`); sem senha, o token sai
//! sem autenticação e qualquer token abre o WebSocket.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use camazotz_sim::{
    Call, ConnectionUpgrade, DeviceStream, HookReply, StreamItem, StreamSource, UpgradeReply, UpgradedConnection,
};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};

use crate::hooks::analytic::{Request, respond, unauthorized};

const TOKEN_PATH: &str = "/axis-cgi/wssession.cgi";
const STREAM_PATH: &str = "/vapix/ws-data-stream";
/// Validade do token entre o pedido e a abertura do WebSocket.
const TOKEN_TTL: Duration = Duration::from_secs(60);
/// Sufixo fixo da chave do aperto de mão (RFC 6455, 1.3).
const HANDSHAKE_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const SYSTEM_READY: &str = "tns1:Device/tnsaxis:Status/SystemReady";
/// Teto de uma mensagem do cliente (os quadros `events:configure` têm poucos KB).
const MAX_MESSAGE: usize = 64 * 1024;

const OP_CONTINUATION: u8 = 0x0;
const OP_TEXT: u8 = 0x1;
const OP_CLOSE: u8 = 0x8;
const OP_PING: u8 = 0x9;
/// Fechamento por erro de protocolo (RFC 6455, 7.4.1).
const CLOSE_PROTOCOL_ERROR: u16 = 1002;
const CLOSE_TOO_BIG: u16 = 1009;

struct Settings {
    enabled: bool,
    password: Option<String>,
    every: Option<Duration>,
}

impl Settings {
    fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        Self {
            enabled: var("CAMERA_EVENT_STREAM").is_none_or(|value| value != "0"),
            password: var("CAMERA_ANALYTIC_PASSWORD").or_else(|| var("CAMERA_ONVIF_PASSWORD")),
            every: var("CAMERA_EVENT_STREAM_EVERY_MS")
                .and_then(|value| value.trim().parse::<u64>().ok())
                .filter(|every| *every > 0)
                .map(Duration::from_millis),
        }
    }
}

/// Os tokens emitidos (de uso único) de todas as instâncias.
pub struct EventStream {
    settings: Settings,
    tokens: Mutex<HashMap<String, Instant>>,
    next: AtomicU64,
}

impl Default for EventStream {
    fn default() -> Self {
        Self {
            settings: Settings::from_env(),
            tokens: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
        }
    }
}

impl EventStream {
    /// A resposta para o token ou para a abertura do WebSocket; `None` quando o caminho não é deste serviço.
    pub fn answer(&self, call: &Call<'_>) -> Option<HookReply> {
        if !self.settings.enabled {
            return None;
        }
        let request = Request::parse(call.request)?;
        match request.path {
            TOKEN_PATH => Some(self.token(&request)),
            STREAM_PATH => Some(self.open(&request)),
            _ => None,
        }
    }

    fn token(&self, request: &Request<'_>) -> HookReply {
        if let Some(password) = &self.settings.password
            && !request.authorized(password)
        {
            return HookReply::new("Unauthorized", unauthorized());
        }
        let serial = self.next.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let digest = Sha1::digest(format!("{serial}:{nanos}").as_bytes());
        let token: String = digest[..8].iter().map(|byte| format!("{byte:02x}")).collect();
        let now = Instant::now();
        let mut tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        tokens.retain(|_, issued| now.duration_since(*issued) < TOKEN_TTL);
        tokens.insert(token.clone(), now);
        HookReply::new("EventStreamToken", respond(200, "OK", "text/plain", &token))
    }

    fn open(&self, request: &Request<'_>) -> HookReply {
        let upgrade = request
            .header("upgrade")
            .is_some_and(|value| value.eq_ignore_ascii_case("websocket"));
        let Some(key) = request.header("sec-websocket-key").filter(|_| upgrade) else {
            return HookReply::new(
                "EventStreamBadRequest",
                respond(400, "Bad Request", "text/plain", "WebSocket upgrade required"),
            );
        };
        if !self.redeem(request.query("wssession").unwrap_or("")) {
            return HookReply::new(
                "EventStreamUnauthorized",
                respond(401, "Unauthorized", "text/plain", "Invalid wssession"),
            );
        }
        let accept = BASE64.encode(Sha1::digest(format!("{key}{HANDSHAKE_GUID}").as_bytes()));
        let head = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        let mut reply = HookReply::new("EventStreamUpgrade", head.into_bytes())
            .upgrading(ConnectionUpgrade::new("event-websocket", WebSocket::default()));
        if let Some(every) = self.settings.every {
            reply = reply.with_stream(DeviceStream::new("event-notify", Periodic { every }));
        }
        reply
    }

    /// Consome o token; sem senha configurada qualquer token vale.
    fn redeem(&self, token: &str) -> bool {
        let mut tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let issued = tokens.remove(token);
        self.settings.password.is_none() || issued.is_some_and(|at| at.elapsed() < TOKEN_TTL)
    }
}

/// Repete a notificação de estado no ritmo pedido, enquanto a conexão durar.
struct Periodic {
    every: Duration,
}

impl StreamSource for Periodic {
    fn next_item(&mut self) -> Option<StreamItem> {
        Some(StreamItem::new(self.every, text_frame(&system_ready().to_string())))
    }
}

/// O lado servidor de uma conexão WebSocket depois do aperto de mão.
#[derive(Default)]
struct WebSocket {
    /// Mensagem fragmentada em curso: o opcode do primeiro quadro e o conteúdo até aqui.
    fragments: Option<(u8, Vec<u8>)>,
}

impl UpgradedConnection for WebSocket {
    fn on_bytes(&mut self, input: &mut Vec<u8>) -> UpgradeReply {
        let mut out = Vec::new();
        loop {
            let frame = match parse_frame(input) {
                Parsed::Incomplete => return UpgradeReply::send(out),
                Parsed::Invalid(code) => {
                    out.extend(close_frame(code));
                    return UpgradeReply::close(out);
                }
                Parsed::Frame(frame) => frame,
            };
            match frame.opcode {
                OP_PING => out.extend(encode(0xA, &frame.payload)),
                OP_CLOSE => {
                    // Devolve o código recebido, como manda o fechamento ordenado.
                    let code = frame.payload.get(..2).map(|bytes| bytes.to_vec()).unwrap_or_default();
                    out.extend(encode(OP_CLOSE, &code));
                    return UpgradeReply::close(out);
                }
                OP_CONTINUATION => {
                    let Some((opcode, mut payload)) = self.fragments.take() else {
                        out.extend(close_frame(CLOSE_PROTOCOL_ERROR));
                        return UpgradeReply::close(out);
                    };
                    payload.extend_from_slice(&frame.payload);
                    if payload.len() > MAX_MESSAGE {
                        out.extend(close_frame(CLOSE_TOO_BIG));
                        return UpgradeReply::close(out);
                    }
                    if frame.fin {
                        out.extend(message(opcode, &payload));
                    } else {
                        self.fragments = Some((opcode, payload));
                    }
                }
                opcode if opcode < 0x8 => {
                    if frame.fin {
                        out.extend(message(opcode, &frame.payload));
                    } else {
                        self.fragments = Some((opcode, frame.payload));
                    }
                }
                // Pong e opcodes reservados de controle: nada a fazer.
                _ => {}
            }
        }
    }
}

/// O que responder a uma mensagem completa do cliente.
fn message(opcode: u8, payload: &[u8]) -> Vec<u8> {
    if opcode != OP_TEXT {
        return Vec::new();
    }
    let Ok(request) = serde_json::from_slice::<Value>(payload) else {
        return Vec::new();
    };
    if request.get("method").and_then(Value::as_str) != Some("events:configure") {
        return Vec::new();
    }
    let mut ack = json!({"apiVersion": "1.0", "method": "events:configure", "data": {}});
    if let Some(context) = request.get("context") {
        ack["context"] = context.clone();
    }
    let mut out = text_frame(&ack.to_string());
    // Tópico com estado: anuncia o estado atual quando o filtro o pede (ou quando não há filtro).
    let filters: Vec<&str> = request
        .pointer("/params/eventFilterList")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|entry| entry.get("topicFilter").and_then(Value::as_str))
                .collect()
        })
        .unwrap_or_default();
    if filters.is_empty() || filters.iter().any(|filter| matches_topic(filter, SYSTEM_READY)) {
        out.extend(text_frame(&system_ready().to_string()));
    }
    out
}

/// Filtro de tópico: igual ao tópico, ou subárvore (`prefixo//.`).
fn matches_topic(filter: &str, topic: &str) -> bool {
    match filter.strip_suffix("//.") {
        Some(prefix) => topic.starts_with(prefix),
        None => filter == topic,
    }
}

fn system_ready() -> Value {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    json!({
        "apiVersion": "1.0",
        "method": "events:notify",
        "params": {"notification": {
            "topic": SYSTEM_READY,
            "timestamp": timestamp,
            "message": {"source": {}, "key": {}, "data": {"ready": "1"}}
        }}
    })
}

struct Frame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

enum Parsed {
    Incomplete,
    /// Quadro que o servidor não aceita: fecha com este código.
    Invalid(u16),
    Frame(Frame),
}

/// Tira de `input` o primeiro quadro completo. O cliente sempre mascara (RFC 6455, 5.1).
fn parse_frame(input: &mut Vec<u8>) -> Parsed {
    let (Some(&first), Some(&second)) = (input.first(), input.get(1)) else {
        return Parsed::Incomplete;
    };
    if second & 0x80 == 0 {
        return Parsed::Invalid(CLOSE_PROTOCOL_ERROR);
    }
    let (length, mut offset) = match second & 0x7F {
        126 => match input.get(2..4) {
            Some(bytes) => (u64::from(u16::from_be_bytes([bytes[0], bytes[1]])), 4),
            None => return Parsed::Incomplete,
        },
        127 => match input.get(2..10) {
            Some(bytes) => (u64::from_be_bytes(bytes.try_into().unwrap_or([0xFF; 8])), 10),
            None => return Parsed::Incomplete,
        },
        short => (u64::from(short), 2),
    };
    if length > MAX_MESSAGE as u64 {
        return Parsed::Invalid(CLOSE_TOO_BIG);
    }
    let length = length as usize;
    let Some(mask) = input
        .get(offset..offset + 4)
        .map(|bytes| [bytes[0], bytes[1], bytes[2], bytes[3]])
    else {
        return Parsed::Incomplete;
    };
    offset += 4;
    if input.len() < offset + length {
        return Parsed::Incomplete;
    }
    let payload: Vec<u8> = input[offset..offset + length]
        .iter()
        .enumerate()
        .map(|(index, byte)| byte ^ mask[index % 4])
        .collect();
    input.drain(..offset + length);
    Parsed::Frame(Frame {
        fin: first & 0x80 != 0,
        opcode: first & 0x0F,
        payload,
    })
}

/// Quadro do servidor (sem máscara), inteiro.
fn encode(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![0x80 | opcode];
    match payload.len() {
        short @ 0..=125 => frame.push(short as u8),
        medium @ 126..=0xFFFF => {
            frame.push(126);
            frame.extend((medium as u16).to_be_bytes());
        }
        long => {
            frame.push(127);
            frame.extend((long as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(payload);
    frame
}

fn text_frame(text: &str) -> Vec<u8> {
    encode(OP_TEXT, text.as_bytes())
}

fn close_frame(code: u16) -> Vec<u8> {
    encode(OP_CLOSE, &code.to_be_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quadro do cliente, mascarado.
    fn client_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
        let mask = [1u8, 2, 3, 4];
        let mut frame = vec![0x80 | opcode, 0x80 | payload.len() as u8];
        frame.extend(mask);
        frame.extend(payload.iter().enumerate().map(|(index, byte)| byte ^ mask[index % 4]));
        frame
    }

    #[test]
    fn given_a_ping_and_half_a_frame_when_fed_then_a_pong_goes_out_and_the_rest_waits() {
        let mut socket = WebSocket::default();
        let mut input = client_frame(OP_PING, b"hi");
        let configure = client_frame(OP_TEXT, br#"{"method":"events:configure","context":"c"}"#);
        input.extend_from_slice(&configure[..5]);
        let reply = socket.on_bytes(&mut input);
        assert_eq!(reply.bytes, encode(0xA, b"hi"));
        assert!(!reply.close);
        assert_eq!(input.len(), 5);
        input.extend_from_slice(&configure[5..]);
        let reply = socket.on_bytes(&mut input);
        let text = String::from_utf8_lossy(&reply.bytes);
        assert!(
            text.contains(r#""context":"c""#) && text.contains(SYSTEM_READY),
            "{text}"
        );
        assert!(input.is_empty());
    }

    #[test]
    fn given_a_close_when_fed_then_the_code_echoes_and_the_connection_closes() {
        let mut socket = WebSocket::default();
        let mut input = client_frame(OP_CLOSE, &1000u16.to_be_bytes());
        let reply = socket.on_bytes(&mut input);
        assert_eq!(reply.bytes, encode(OP_CLOSE, &1000u16.to_be_bytes()));
        assert!(reply.close);
    }

    #[test]
    fn given_the_rfc_sample_key_when_hashing_then_the_accept_matches() {
        let accept = BASE64.encode(Sha1::digest(
            format!("dGhlIHNhbXBsZSBub25jZQ=={HANDSHAKE_GUID}").as_bytes(),
        ));
        assert_eq!(accept, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }
}
