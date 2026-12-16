//! O comportamento próprio do dispositivo. Este arquivo é seu: `emit simulator` não o sobrescreve.
//!
//! Serviço de eventos ONVIF (PullPoint), que a captura não tem: `CreatePullPointSubscription`, `PullMessages` com
//! espera longa (long-poll), `Renew`, `Unsubscribe`, `SetSynchronizationPoint`, `GetEventProperties` e
//! `GetServiceCapabilities`. Entra pelo gancho `answer_unknown`, então só responde o que a especificação não sabe
//! responder; Device, Media, PTZ e Imaging seguem a gravação.
//!
//! Ajustes por variável de ambiente (todas opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_ONVIF_PULL_HOLD_MS` | Espera fixa de cada `PullMessages` sem evento; sem ela vale o `Timeout` do pedido |
//! | `CAMERA_ONVIF_MAX_HOLD_MS` | Teto da espera (padrão 60000) |
//! | `CAMERA_ONVIF_EVENT_EVERY_MS` | Uma notificação por assinatura a cada N ms (padrão: nenhuma) |
//! | `CAMERA_ONVIF_EXPIRE` | `1`: assinatura vencida (sem `Renew`) ou desconhecida recebe falha SOAP, como câmera estrita |
//! | `CAMERA_ONVIF_PASSWORD` | Confere o `PasswordDigest` do WS-UsernameToken; errado recebe `NotAuthorized` |
//! | `CAMERA_ONVIF_FAULT_EVERY` | A cada N `PullMessages` de uma assinatura, uma falha SOAP (teste de reconexão) |

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use camazotz_sim::{Call, HookReply};
use sha1::{Digest, Sha1};

use crate::handlers::onvif::Handlers;

/// Validade padrão da assinatura quando o pedido não traz `InitialTerminationTime`.
const DEFAULT_TTL: Duration = Duration::from_secs(60);
/// Espera padrão do `PullMessages` quando o pedido não traz `Timeout`.
const DEFAULT_PULL_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_MAX_HOLD: Duration = Duration::from_secs(60);
const PULL_FAULT_ACTION: &str = "http://www.onvif.org/ver10/events/wsdl/PullPointSubscription/PullMessagesFault";

const NS: &str = concat!(
    r#"xmlns:s="http://www.w3.org/2003/05/soap-envelope" "#,
    r#"xmlns:wsa="http://www.w3.org/2005/08/addressing" "#,
    r#"xmlns:wsnt="http://docs.oasis-open.org/wsn/b-2" "#,
    r#"xmlns:tt="http://www.onvif.org/ver10/schema" "#,
    r#"xmlns:tns1="http://www.onvif.org/ver10/topics" "#,
    r#"xmlns:ter="http://www.onvif.org/ver10/error" "#,
    r#"xmlns:tev="http://www.onvif.org/ver10/events/wsdl""#
);

/// Configuração lida do ambiente uma vez, na partida.
struct Settings {
    hold: Option<Duration>,
    max_hold: Duration,
    event_every: Option<Duration>,
    expire: bool,
    password: Option<String>,
    fault_every: Option<u64>,
}

impl Settings {
    fn from_env() -> Self {
        let millis = |name: &str| {
            std::env::var(name)
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .map(Duration::from_millis)
        };
        Self {
            hold: millis("CAMERA_ONVIF_PULL_HOLD_MS"),
            max_hold: millis("CAMERA_ONVIF_MAX_HOLD_MS").unwrap_or(DEFAULT_MAX_HOLD),
            event_every: millis("CAMERA_ONVIF_EVENT_EVERY_MS").filter(|every| !every.is_zero()),
            expire: std::env::var("CAMERA_ONVIF_EXPIRE").is_ok_and(|value| value == "1"),
            password: std::env::var("CAMERA_ONVIF_PASSWORD").ok().filter(|value| !value.is_empty()),
            fault_every: std::env::var("CAMERA_ONVIF_FAULT_EVERY")
                .ok()
                .and_then(|value| value.parse().ok())
                .filter(|every| *every > 0),
        }
    }
}

/// Uma assinatura PullPoint.
struct Subscription {
    terminates: SystemTime,
    next_event: Option<SystemTime>,
    pulls: u64,
}

type Key = (usize, String);

/// Estado do serviço de eventos de todas as instâncias: a mesma `Behavior` atende a frota inteira, então as
/// assinaturas são chaveadas pela instância e pelo caminho do endereço de assinatura.
pub struct Behavior {
    settings: Settings,
    subscriptions: Mutex<HashMap<Key, Subscription>>,
    next_id: AtomicU64,
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            settings: Settings::from_env(),
            subscriptions: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }
}

impl Handlers for Behavior {
    fn answer_unknown(&self, call: &Call<'_>) -> Option<HookReply> {
        let request = HttpRequest::parse(call.request)?;
        let operation = request.operation()?;
        let instance = call.instance.unwrap_or(0);
        if let Some(password) = &self.settings.password
            && !request.proves(password)
        {
            return Some(fault(
                "ter:NotAuthorized",
                "Sender not authorized",
                "http://www.w3.org/2005/08/addressing/soap/fault",
            ));
        }
        let now = SystemTime::now();
        match operation {
            "CreatePullPointSubscription" => Some(self.subscribe(&request, instance, now)),
            "PullMessages" => Some(self.pull(&request, instance, now)),
            "Renew" => Some(self.renew(&request, instance, now)),
            "Unsubscribe" => {
                self.lock().remove(&(instance, request.path.to_owned()));
                Some(ok(
                    "UnsubscribeResponse",
                    "http://docs.oasis-open.org/wsn/bw-2/SubscriptionManager/UnsubscribeResponse",
                    "<wsnt:UnsubscribeResponse/>",
                ))
            }
            "SetSynchronizationPoint" => Some(ok(
                "SetSynchronizationPointResponse",
                "http://www.onvif.org/ver10/events/wsdl/PullPointSubscription/SetSynchronizationPointResponse",
                "<tev:SetSynchronizationPointResponse/>",
            )),
            "GetServiceCapabilities" if request.path.contains("event") => Some(ok(
                "GetServiceCapabilitiesResponse",
                "http://www.onvif.org/ver10/events/wsdl/EventPortType/GetServiceCapabilitiesResponse",
                concat!(
                    "<tev:GetServiceCapabilitiesResponse><tev:Capabilities WSSubscriptionPolicySupport=\"false\" ",
                    "WSPausableSubscriptionManagerInterfaceSupport=\"false\" MaxNotificationProducers=\"0\" ",
                    "MaxPullPoints=\"16\" PersistentNotificationStorage=\"false\"/></tev:GetServiceCapabilitiesResponse>"
                ),
            )),
            "GetEventProperties" => Some(ok(
                "GetEventPropertiesResponse",
                "http://www.onvif.org/ver10/events/wsdl/EventPortType/GetEventPropertiesResponse",
                concat!(
                    "<tev:GetEventPropertiesResponse>",
                    "<tev:TopicNamespaceLocation>http://www.onvif.org/onvif/ver10/topics/topicns.xml</tev:TopicNamespaceLocation>",
                    "<wsnt:FixedTopicSet>true</wsnt:FixedTopicSet>",
                    "<wstop:TopicSet xmlns:wstop=\"http://docs.oasis-open.org/wsn/t-1\"><tns1:VideoSource><MotionAlarm wstop:topic=\"true\"/></tns1:VideoSource></wstop:TopicSet>",
                    "<tev:TopicExpressionDialect>http://www.onvif.org/ver10/tev/topicExpression/ConcreteSet</tev:TopicExpressionDialect>",
                    "<tev:MessageContentFilterDialect>http://www.onvif.org/ver10/tev/messageContentFilter/ItemFilter</tev:MessageContentFilterDialect>",
                    "<tev:MessageContentSchemaLocation>http://www.onvif.org/onvif/ver10/schema/onvif.xsd</tev:MessageContentSchemaLocation>",
                    "</tev:GetEventPropertiesResponse>"
                ),
            )),
            _ => None,
        }
    }
}

impl Behavior {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Key, Subscription>> {
        self.subscriptions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn fresh(&self, now: SystemTime, ttl: Duration) -> Subscription {
        Subscription {
            terminates: now + ttl,
            next_event: self.settings.event_every.map(|every| now + every),
            pulls: 0,
        }
    }

    fn subscribe(&self, request: &HttpRequest<'_>, instance: usize, now: SystemTime) -> HookReply {
        let ttl = request
            .element("InitialTerminationTime")
            .and_then(iso_duration)
            .unwrap_or(DEFAULT_TTL);
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let path = format!("/onvif/subscription/{instance}-{id}");
        // O endereço volta pelo mesmo `Host` que o cliente usou: é o que ele alcança.
        let host = request.header("host").unwrap_or("127.0.0.1");
        let subscription = self.fresh(now, ttl);
        let terminates = subscription.terminates;
        self.lock().insert((instance, path.clone()), subscription);
        ok(
            "CreatePullPointSubscriptionResponse",
            "http://www.onvif.org/ver10/events/wsdl/EventPortType/CreatePullPointSubscriptionResponse",
            &format!(
                "<tev:CreatePullPointSubscriptionResponse><tev:SubscriptionReference><wsa:Address>http://{host}{path}</wsa:Address></tev:SubscriptionReference><wsnt:CurrentTime>{}</wsnt:CurrentTime><wsnt:TerminationTime>{}</wsnt:TerminationTime></tev:CreatePullPointSubscriptionResponse>",
                utc(now),
                utc(terminates)
            ),
        )
    }

    fn pull(&self, request: &HttpRequest<'_>, instance: usize, now: SystemTime) -> HookReply {
        let timeout = request
            .element("Timeout")
            .and_then(iso_duration)
            .unwrap_or(DEFAULT_PULL_TIMEOUT);
        let limit: usize = request
            .element("MessageLimit")
            .and_then(|text| text.parse().ok())
            .unwrap_or(1);
        let hold = self.settings.hold.unwrap_or(timeout).min(self.settings.max_hold);
        let key = (instance, request.path.to_owned());
        let mut subscriptions = self.lock();
        // Câmera tolerante: um PullMessages num endereço que ela não conhece (simulador reiniciado) abre a assinatura
        // na hora. Com `CAMERA_ONVIF_EXPIRE=1` ela é estrita.
        if !subscriptions.contains_key(&key) {
            if self.settings.expire {
                return fault("ter:InvalidArgVal", "Unknown subscription", PULL_FAULT_ACTION);
            }
            subscriptions.insert(key.clone(), self.fresh(now, DEFAULT_TTL));
        }
        let Some(subscription) = subscriptions.get_mut(&key) else {
            return fault("ter:InvalidArgVal", "Unknown subscription", PULL_FAULT_ACTION);
        };
        if self.settings.expire && subscription.terminates <= now {
            subscriptions.remove(&key);
            return fault("ter:InvalidArgVal", "Subscription expired", PULL_FAULT_ACTION);
        }
        subscription.pulls += 1;
        if let Some(every) = self.settings.fault_every
            && subscription.pulls % every == 0
        {
            return fault("ter:Action", "Injected fault", PULL_FAULT_ACTION);
        }
        if !self.settings.expire {
            // Câmera tolerante: cada pull mantém a assinatura viva.
            subscription.terminates = subscription.terminates.max(now + DEFAULT_TTL);
        }
        // Evento devido dentro da espera: a resposta sai quando ele acontece, com as notificações vencidas até lá.
        let mut delay = hold;
        let mut events = Vec::new();
        if let (Some(every), Some(next)) = (self.settings.event_every, subscription.next_event)
            && next <= now + hold
        {
            delay = next.duration_since(now).unwrap_or(Duration::ZERO);
            let due = now.max(next);
            let mut at = next;
            while at <= due && events.len() < limit.max(1) {
                events.push(at);
                at += every;
            }
            // Evento que não coube no limite fica para o próximo pull.
            subscription.next_event = Some(at);
        }
        let terminates = subscription.terminates;
        drop(subscriptions);
        let sent_at = now + delay;
        let notifications: String = events.iter().map(|at| notification(*at)).collect();
        ok(
            "PullMessagesResponse",
            "http://www.onvif.org/ver10/events/wsdl/PullPointSubscription/PullMessagesResponse",
            &format!(
                "<tev:PullMessagesResponse><tev:CurrentTime>{}</tev:CurrentTime><tev:TerminationTime>{}</tev:TerminationTime>{notifications}</tev:PullMessagesResponse>",
                utc(sent_at),
                utc(terminates.max(sent_at))
            ),
        )
        .after(delay)
    }

    fn renew(&self, request: &HttpRequest<'_>, instance: usize, now: SystemTime) -> HookReply {
        let ttl = request
            .element("TerminationTime")
            .and_then(iso_duration)
            .unwrap_or(DEFAULT_TTL);
        let key = (instance, request.path.to_owned());
        let mut subscriptions = self.lock();
        match subscriptions.get_mut(&key) {
            Some(subscription) => subscription.terminates = now + ttl,
            None if self.settings.expire => {
                return fault(
                    "ter:InvalidArgVal",
                    "Unknown subscription",
                    "http://docs.oasis-open.org/wsn/fault",
                );
            }
            None => {
                subscriptions.insert(key, self.fresh(now, ttl));
            }
        }
        drop(subscriptions);
        ok(
            "RenewResponse",
            "http://docs.oasis-open.org/wsn/bw-2/SubscriptionManager/RenewResponse",
            &format!(
                "<wsnt:RenewResponse><wsnt:TerminationTime>{}</wsnt:TerminationTime><wsnt:CurrentTime>{}</wsnt:CurrentTime></wsnt:RenewResponse>",
                utc(now + ttl),
                utc(now)
            ),
        )
    }
}

fn notification(at: SystemTime) -> String {
    format!(
        "<wsnt:NotificationMessage><wsnt:Topic Dialect=\"http://www.onvif.org/ver10/tev/topicExpression/ConcreteSet\">tns1:VideoSource/MotionAlarm</wsnt:Topic><wsnt:Message><tt:Message UtcTime=\"{}\" PropertyOperation=\"Changed\"><tt:Source><tt:SimpleItem Name=\"Source\" Value=\"VideoSource_1\"/></tt:Source><tt:Data><tt:SimpleItem Name=\"State\" Value=\"true\"/></tt:Data></tt:Message></wsnt:Message></wsnt:NotificationMessage>",
        utc(at)
    )
}

/// Resposta 200 com o envelope SOAP.
fn ok(message_type: &str, action: &str, body: &str) -> HookReply {
    HookReply::new(message_type, http(200, "OK", &envelope(action, body)))
}

/// Falha SOAP 1.2 com o subcódigo ONVIF, em HTTP 400 (como as câmeras costumam responder).
fn fault(subcode: &str, reason: &str, action: &str) -> HookReply {
    let body = format!(
        "<s:Fault><s:Code><s:Value>s:Sender</s:Value><s:Subcode><s:Value>{subcode}</s:Value></s:Subcode></s:Code><s:Reason><s:Text xml:lang=\"en\">{reason}</s:Text></s:Reason></s:Fault>"
    );
    HookReply::new("Fault", http(400, "Bad Request", &envelope(action, &body)))
}

fn envelope(action: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<s:Envelope {NS}><s:Header><wsa:Action>{action}</wsa:Action></s:Header><s:Body>{body}</s:Body></s:Envelope>"
    )
}

fn http(status: u16, reason: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/soap+xml; charset=utf-8\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// O pedido HTTP já separado pelo simulador (cabeçalho e corpo com `Content-Length`).
struct HttpRequest<'a> {
    path: &'a str,
    head: &'a str,
    body: &'a str,
}

impl<'a> HttpRequest<'a> {
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let (head, body) = text.split_once("\r\n\r\n")?;
        let mut start = head.lines().next()?.split(' ');
        if start.next()? != "POST" {
            return None;
        }
        let target = start.next()?;
        // `http://host:porta/caminho` (proxy) ou só o caminho; a consulta não distingue a assinatura.
        let path = target
            .strip_prefix("http://")
            .and_then(|rest| rest.find('/').map(|slash| &rest[slash..]))
            .unwrap_or(target);
        let path = path.split('?').next().unwrap_or(path);
        Some(Self { path, head, body })
    }

    fn header(&self, name: &str) -> Option<&'a str> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    /// Nome local do primeiro elemento dentro do `Body`.
    fn operation(&self) -> Option<&'a str> {
        let body_start = find_element(self.body, "Body")?;
        let after = &self.body[body_start..];
        let open = after.find('>')? + 1;
        let rest = after[open..].trim_start().strip_prefix('<')?;
        let name = rest.split(|c: char| c == '>' || c == '/' || c.is_whitespace()).next()?;
        Some(local(name))
    }

    /// Texto do primeiro elemento de nome local `name` no corpo.
    fn element(&self, name: &str) -> Option<&'a str> {
        let start = find_element(self.body, name)?;
        let after = &self.body[start..];
        let open = after.find('>')?;
        if after[..open].ends_with('/') {
            return None;
        }
        let content = &after[open + 1..];
        let close = content.find('<')?;
        Some(content[..close].trim())
    }

    /// `PasswordDigest = Base64(SHA-1(nonce + created + senha))` do WS-UsernameToken; senha em texto também vale.
    fn proves(&self, password: &str) -> bool {
        let Some(given) = self.element("Password") else {
            return false;
        };
        let (Some(created), Some(nonce)) = (
            self.element("Created"),
            self.element("Nonce").and_then(|nonce| BASE64.decode(nonce).ok()),
        ) else {
            return given == password;
        };
        let mut hasher = Sha1::new();
        hasher.update(&nonce);
        hasher.update(created.as_bytes());
        hasher.update(password.as_bytes());
        BASE64.encode(hasher.finalize()) == given
    }
}

/// Posição do `<` de abertura do primeiro elemento de nome local `name` (com ou sem prefixo).
fn find_element(xml: &str, name: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(found) = xml[from..].find('<') {
        let at = from + found;
        let rest = &xml[at + 1..];
        let tag = rest
            .split(|c: char| c == '>' || c == '/' || c.is_whitespace())
            .next()
            .unwrap_or("");
        if !tag.is_empty() && local(tag) == name {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// Duração ISO 8601 relativa (`PT5S`, `PT1M`, `PT1H30M`, `P1D`); horário absoluto não é duração e volta `None`.
fn iso_duration(text: &str) -> Option<Duration> {
    let rest = text.strip_prefix('P')?;
    let (days, time) = rest.split_once('T').unwrap_or((rest, ""));
    let mut seconds = 0f64;
    if let Some(value) = days.strip_suffix('D') {
        seconds += value.parse::<f64>().ok()? * 86_400.0;
    } else if !days.is_empty() {
        return None;
    }
    let mut number = String::new();
    for c in time.chars() {
        let unit = match c {
            '0'..='9' | '.' => {
                number.push(c);
                continue;
            }
            'H' => 3600.0,
            'M' => 60.0,
            'S' => 1.0,
            _ => return None,
        };
        seconds += number.parse::<f64>().ok()? * unit;
        number.clear();
    }
    Duration::try_from_secs_f64(seconds).ok()
}

/// ISO 8601 em UTC, com segundos inteiros e `Z` (como a câmera típica manda).
fn utc(time: SystemTime) -> String {
    let full = camazotz_sim::format_utc(time);
    match full.split_once('.') {
        Some((seconds, _)) => format!("{seconds}Z"),
        None => full,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(iso_duration("PT5S"), Some(Duration::from_secs(5)));
        assert_eq!(iso_duration("PT1M30S"), Some(Duration::from_secs(90)));
        assert_eq!(iso_duration("P1DT1H"), Some(Duration::from_secs(90_000)));
        assert_eq!(iso_duration("2026-12-16T10:00:00Z"), None);
    }

    #[test]
    fn operation_and_elements_ignore_prefixes() {
        let raw = b"POST /onvif/event_service HTTP/1.1\r\nHost: camera:20003\r\nContent-Length: 1\r\n\r\n<s:Envelope><s:Header><wsse:Security><wsse:UsernameToken><wsse:Password>x</wsse:Password></wsse:UsernameToken></wsse:Security></s:Header><s:Body>\n <tev:PullMessages><tev:Timeout>PT5S</tev:Timeout><tev:MessageLimit>10</tev:MessageLimit></tev:PullMessages></s:Body></s:Envelope>";
        let request = HttpRequest::parse(raw).unwrap();
        assert_eq!(request.operation(), Some("PullMessages"));
        assert_eq!(request.element("Timeout"), Some("PT5S"));
        assert_eq!(request.header("host"), Some("camera:20003"));
        assert_eq!(request.path, "/onvif/event_service");
    }

    #[test]
    fn digest_proof() {
        // Nonce, horário e senha fictícios; o resumo é calculado aqui mesmo.
        let nonce = BASE64.encode(b"0123456789abcdef");
        let mut hasher = Sha1::new();
        hasher.update(b"0123456789abcdef");
        hasher.update(b"2026-12-16T10:00:00Z");
        hasher.update(b"sim");
        let digest = BASE64.encode(hasher.finalize());
        let body = format!(
            "POST / HTTP/1.1\r\n\r\n<s:Envelope><s:Header><Password>{digest}</Password><Nonce>{nonce}</Nonce><Created>2026-12-16T10:00:00Z</Created></s:Header><s:Body><tev:PullMessages/></s:Body></s:Envelope>"
        );
        let request = HttpRequest::parse(body.as_bytes()).unwrap();
        assert!(request.proves("sim"));
        assert!(!request.proves("other"));
    }
}
