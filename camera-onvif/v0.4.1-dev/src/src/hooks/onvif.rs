//! O comportamento próprio do dispositivo. Este arquivo é seu: `emit simulator` não o sobrescreve.
//!
//! Serviço de eventos ONVIF (PullPoint), que a captura não tem: `CreatePullPointSubscription`, `PullMessages` com
//! espera longa (long-poll), `Renew`, `Unsubscribe`, `SetSynchronizationPoint`, `GetEventProperties` e
//! `GetServiceCapabilities`. Entra pelo gancho `answer_unknown`, então só responde o que a especificação não sabe
//! responder; Device, Media, PTZ e Imaging seguem a gravação.
//!
//! PTZ e foto (com `CAMERA_PTZ` e `CAMERA_SNAPSHOT` ligados, o padrão): o serviço PTZ responde pelo estado de
//! `ptz.rs`, gravado ou não na captura: `GetStatus` (a posição atual, não a gravada), `AbsoluteMove`, `RelativeMove`,
//! `ContinuousMove`, `Stop`, `GotoHomePosition`, `GetPresets`, `SetPreset`, `GotoPreset`, `RemovePreset`,
//! `GetConfigurations`, `GetConfiguration`, `GetNodes`, `GetNode` e `GetServiceCapabilities`. A gravação só tem
//! `Stop` logo depois de um `ContinuousMove` na mesma conexão; fora disso o plano não tinha resposta e o pedido ficava
//! sem resposta até o timeout do cliente. Agora toda operação PTZ responde na hora, venha pelo plano (os ganchos de
//! resposta trocam o corpo) ou pelo `answer_unknown`. `RelativeMove` anda no espaço genérico em campo de visão: 1 é
//! um campo inteiro no pan e no tilt e dobra a ampliação no zoom. `Stop` sem `PanTilt` ou `Zoom` para o eixo omitido,
//! como manda a norma. O `GetSnapshotUri` aponta para `/onvif/snapshot` no endereço (`Host`) que o cliente usou, e
//! as rotas `/axis-cgi/com/ptz.cgi` (`ptz.rs`) e `/axis-cgi/jpg/image.cgi` e `/onvif/snapshot` (`snapshot.rs`)
//! entram antes do app analítico.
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
//! | `CAMERA_ONVIF_MANUFACTURER` | `Manufacturer` do `GetDeviceInformation` no lugar do gravado |
//! | `CAMERA_ONVIF_MODEL` | `Model` do `GetDeviceInformation` no lugar do gravado |
//! | `CAMERA_ONVIF_HARDWARE_ID` | `HardwareId` do `GetDeviceInformation` no lugar do gravado |

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use camazotz_sim::{Call, HookReply, ReplyEdit};
use sha1::{Digest, Sha1};

use crate::handlers::onvif::Handlers;
use crate::hooks::analytic::{self, Analytic, Request};
use crate::hooks::event_stream::EventStream;
use crate::hooks::ptz::{Command, Position, Ptz, epoch_now};
use crate::hooks::scene::SceneSettings;
use crate::hooks::snapshot;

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
    r#"xmlns:tev="http://www.onvif.org/ver10/events/wsdl" "#,
    r#"xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl" "#,
    r#"xmlns:trt="http://www.onvif.org/ver10/media/wsdl""#
);
const PTZ_FAULT_ACTION: &str = "http://www.onvif.org/ver10/fault";
/// Token da configuração e do nó PTZ: o mesmo que o `GetProfiles` gravado anuncia.
const PTZ_TOKEN: &str = "ptz_node_0";
const SPACES: &str = "http://www.onvif.org/ver10/tptz";

/// Configuração lida do ambiente uma vez, na partida.
struct Settings {
    hold: Option<Duration>,
    max_hold: Duration,
    event_every: Option<Duration>,
    expire: bool,
    password: Option<String>,
    fault_every: Option<u64>,
    /// Elementos do `GetDeviceInformation` trocados: (nome local, valor).
    identity: Vec<(&'static str, String)>,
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
            identity: [
                ("Manufacturer", "CAMERA_ONVIF_MANUFACTURER"),
                ("Model", "CAMERA_ONVIF_MODEL"),
                ("HardwareId", "CAMERA_ONVIF_HARDWARE_ID"),
            ]
            .into_iter()
            .filter_map(|(element, name)| {
                let value = std::env::var(name).ok().filter(|value| !value.trim().is_empty())?;
                Some((element, value))
            })
            .collect(),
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
    analytic: Analytic,
    event_stream: EventStream,
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            settings: Settings::from_env(),
            subscriptions: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            analytic: Analytic::default(),
            event_stream: EventStream::default(),
        }
    }
}

impl Handlers for Behavior {
    fn to_device_key_onvif_device_service_getdeviceinformation_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        if self.settings.identity.is_empty() {
            return;
        }
        if let Some(bytes) = rewrite_elements(call.draft, &self.settings.identity) {
            edit.replace_all(bytes);
        }
    }

    fn to_device_key_onvif_media_service_getsnapshoturi_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        if !snapshot::enabled() {
            return;
        }
        let Some(request) = HttpRequest::parse(call.request) else {
            return;
        };
        let Some(host) = request.header("host") else {
            return;
        };
        // A URI gravada aponta para o endereço da referência: passa a apontar para o desta câmera.
        let recorded = std::str::from_utf8(call.draft)
            .ok()
            .and_then(|text| element_text(text, "Uri"))
            .map(str::to_owned);
        if let Some(uri) = recorded.and_then(|uri| retarget(&uri, host))
            && let Some(bytes) = rewrite_elements(call.draft, &[("Uri", uri)])
        {
            edit.replace_all(bytes);
        }
    }

    fn to_device_key_onvif_ptz_service_getstatus_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.intercept(call, edit);
    }

    fn to_device_key_onvif_ptz_service_continuousmove_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.intercept(call, edit);
    }

    fn to_device_key_onvif_ptz_service_stop_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.intercept(call, edit);
    }

    /// Resposta 200 ou 400 de um pedido sem método próprio: se for uma operação PTZ, responde o estado.
    fn to_device_key_onvif_device_service_getcapabilities_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.intercept(call, edit);
    }

    fn answer_unknown(&self, call: &Call<'_>) -> Option<HookReply> {
        // A API do app analítico e a do fabricante não são ONVIF: têm caminho próprio.
        // O fluxo de eventos por WebSocket vem antes: as rotas dele também ficam sob `/axis-cgi/`.
        if let Some(reply) = self.event_stream.answer(call) {
            return Some(reply);
        }
        let instance = call.instance.unwrap_or(0);
        // Foto e PTZ do fabricante antes do app analítico, que responde 404 a todo `/axis-cgi/` que não conhece.
        if let Some(reply) = vendor_route(instance, call.request) {
            return Some(reply);
        }
        if let Some(reply) = self.analytic.answer(call) {
            return Some(reply);
        }
        let request = HttpRequest::parse(call.request)?;
        let operation = request.operation()?;
        if let Some(password) = &self.settings.password
            && !request.proves(password)
        {
            return Some(fault(
                "ter:NotAuthorized",
                "Sender not authorized",
                "http://www.w3.org/2005/08/addressing/soap/fault",
            ));
        }
        if let Some(reply) = ptz_answer(&request, operation, instance) {
            return Some(reply);
        }
        if operation == "GetSnapshotUri" && snapshot::enabled() {
            return Some(snapshot_uri(&request));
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
    /// Troca a resposta do plano pela do estado PTZ (ou pela URI da foto) quando o pedido é desses.
    fn intercept(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        let Some(request) = HttpRequest::parse(call.request) else {
            return;
        };
        let Some(operation) = request.operation() else {
            return;
        };
        let reply = ptz_answer(&request, operation, call.instance.unwrap_or(0))
            .or_else(|| (operation == "GetSnapshotUri" && snapshot::enabled()).then(|| snapshot_uri(&request)));
        if let Some(reply) = reply {
            edit.replace_all(reply.bytes);
        }
    }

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

/// `GET /axis-cgi/jpg/image.cgi`, `GET /onvif/snapshot` e `/axis-cgi/com/ptz.cgi`, com o Digest do app analítico.
fn vendor_route(instance: usize, bytes: &[u8]) -> Option<HookReply> {
    let request = Request::parse(bytes)?;
    if let Some((name, bytes)) = snapshot::answer(instance, &request) {
        return Some(HookReply::new(name, bytes));
    }
    let ptz = Ptz::global();
    if request.path != "/axis-cgi/com/ptz.cgi" || !ptz.settings().enabled || !ptz.settings().vapix {
        return None;
    }
    if let Some(password) = &ptz.settings().password
        && !request.authorized(password)
    {
        return Some(HookReply::new("Unauthorized", analytic::unauthorized()));
    }
    let (name, bytes) = ptz.vapix(instance, &request, epoch_now());
    Some(HookReply::new(name, bytes))
}

/// `GetSnapshotUri` montado aqui: a foto no endereço que o cliente usou.
fn snapshot_uri(request: &HttpRequest<'_>) -> HookReply {
    let host = request.header("host").unwrap_or("127.0.0.1");
    let profile = request.element("ProfileToken").unwrap_or("profile_0");
    let uri = escape(&format!("http://{host}{}?profile={profile}", snapshot::ONVIF_PATH));
    ok(
        "GetSnapshotUriResponse",
        "http://www.onvif.org/ver10/media/wsdl/GetSnapshotUriResponse",
        &format!(
            "<trt:GetSnapshotUriResponse><trt:MediaUri><tt:Uri>{uri}</tt:Uri><tt:InvalidAfterConnect>false</tt:InvalidAfterConnect><tt:InvalidAfterReboot>false</tt:InvalidAfterReboot><tt:Timeout>PT0S</tt:Timeout></trt:MediaUri></trt:GetSnapshotUriResponse>"
        ),
    )
}

/// A URI com a autoridade trocada por `host`; `None` se já aponta para ele (ou não é `http://`).
fn retarget(uri: &str, host: &str) -> Option<String> {
    let rest = uri.trim().strip_prefix("http://")?;
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    (!authority.eq_ignore_ascii_case(host)).then(|| format!("http://{host}{path}"))
}

/// A operação PTZ respondida pelo estado de `ptz.rs`; `None` se não é PTZ (ou o PTZ está desligado).
fn ptz_answer(request: &HttpRequest<'_>, operation: &str, instance: usize) -> Option<HookReply> {
    let ptz = Ptz::global();
    let settings = ptz.settings();
    // Imaging também tem `Stop`, `Move` e `GetStatus`: só o caminho do serviço PTZ entra aqui.
    if !settings.enabled || !request.path.to_ascii_lowercase().contains("ptz") {
        return None;
    }
    let now = epoch_now();
    let body = request.body;
    let current = ptz.position_at(instance, now);
    let body = match operation {
        "GetStatus" => {
            let (position, moving) = ptz.status(instance, now);
            let state = |moving: bool| if moving { "MOVING" } else { "IDLE" };
            format!(
                "<tptz:GetStatusResponse><tptz:PTZStatus><tt:Position>{}</tt:Position><tt:MoveStatus><tt:PanTilt>{}</tt:PanTilt><tt:Zoom>{}</tt:Zoom></tt:MoveStatus><tt:UtcTime>{}</tt:UtcTime></tptz:PTZStatus></tptz:GetStatusResponse>",
                vector_xml(ptz, position),
                state(moving[0] || moving[1]),
                state(moving[2]),
                utc(SystemTime::now())
            )
        }
        "AbsoluteMove" => {
            let ([pan, tilt], zoom) = vector(scope(body, "Position").unwrap_or(""));
            let target = [
                pan.map(|x| settings.generic_to_native(0, x)),
                tilt.map(|y| settings.generic_to_native(1, y)),
                zoom.map(|z| settings.generic_to_native(2, z)),
            ];
            ptz.command(
                instance,
                now,
                Command::Absolute {
                    target,
                    speed: speeds(body, "Speed"),
                },
            );
            "<tptz:AbsoluteMoveResponse/>".to_owned()
        }
        "RelativeMove" => {
            let ([pan, tilt], zoom) = vector(scope(body, "Translation").unwrap_or(""));
            let video = SceneSettings::get();
            let (horizontal, vertical) = settings.fov(current.zoom, video.height as f64 / video.width as f64);
            let magnification = settings.magnification(current.zoom);
            let target = [
                pan.map(|x| current.pan + x * horizontal),
                tilt.map(|y| current.tilt + y * vertical),
                zoom.map(|z| settings.zoom_for(magnification * 2f64.powf(z.clamp(-1.0, 1.0)))),
            ];
            ptz.command(
                instance,
                now,
                Command::Absolute {
                    target,
                    speed: speeds(body, "Speed"),
                },
            );
            "<tptz:RelativeMoveResponse/>".to_owned()
        }
        "ContinuousMove" => {
            let ([pan, tilt], zoom) = vector(scope(body, "Velocity").unwrap_or(""));
            let timeout = request
                .element("Timeout")
                .and_then(iso_duration)
                .map(|timeout| timeout.as_secs_f64());
            let velocity = [pan, tilt, zoom];
            ptz.command(instance, now, Command::Continuous { velocity, timeout });
            "<tptz:ContinuousMoveResponse/>".to_owned()
        }
        "Stop" => {
            // Eixo omitido para; só `false` explícito o deixa andar.
            let stops = |name: &str| {
                request
                    .element(name)
                    .is_none_or(|text| !text.eq_ignore_ascii_case("false"))
            };
            let (pan_tilt, zoom) = (stops("PanTilt"), stops("Zoom"));
            ptz.command(
                instance,
                now,
                Command::Stop {
                    axes: [pan_tilt, pan_tilt, zoom],
                },
            );
            "<tptz:StopResponse/>".to_owned()
        }
        "GotoHomePosition" => {
            let target = settings.home();
            let target = [Some(target.pan), Some(target.tilt), Some(target.zoom)];
            ptz.command(
                instance,
                now,
                Command::Absolute {
                    target,
                    speed: speeds(body, "Speed"),
                },
            );
            "<tptz:GotoHomePositionResponse/>".to_owned()
        }
        "SetHomePosition" => {
            return Some(fault(
                "ter:CannotOverwriteHome",
                "The home position is fixed",
                PTZ_FAULT_ACTION,
            ));
        }
        "GetPresets" => {
            let presets: String = ptz
                .presets(instance)
                .into_iter()
                .map(|(id, preset)| {
                    format!(
                        "<tptz:Preset token=\"{id}\"><tt:Name>{}</tt:Name><tt:PTZPosition>{}</tt:PTZPosition></tptz:Preset>",
                        escape(&preset.name),
                        vector_xml(ptz, preset.position)
                    )
                })
                .collect();
            format!("<tptz:GetPresetsResponse>{presets}</tptz:GetPresetsResponse>")
        }
        "SetPreset" => {
            let name = request
                .element("PresetName")
                .filter(|name| !name.is_empty())
                .map(unescape);
            let token = match request.element("PresetToken").filter(|token| !token.is_empty()) {
                Some(token) => match token.parse::<u32>() {
                    Ok(id) if id > 0 => Some(id),
                    _ => return Some(fault("ter:NoToken", "No such preset token", PTZ_FAULT_ACTION)),
                },
                None => None,
            };
            let id = ptz.set_preset(instance, now, token, name.as_deref());
            format!("<tptz:SetPresetResponse><tptz:PresetToken>{id}</tptz:PresetToken></tptz:SetPresetResponse>")
        }
        "GotoPreset" | "RemovePreset" => {
            let id = request
                .element("PresetToken")
                .and_then(|token| token.parse::<u32>().ok());
            let done = id.is_some_and(|id| {
                if operation == "GotoPreset" {
                    ptz.goto_preset(instance, now, id, speeds(body, "Speed"))
                } else {
                    ptz.remove_preset(instance, id)
                }
            });
            if !done {
                return Some(fault("ter:NoToken", "No such preset token", PTZ_FAULT_ACTION));
            }
            format!("<tptz:{operation}Response/>")
        }
        "GetConfigurations" => {
            format!(
                "<tptz:GetConfigurationsResponse>{}</tptz:GetConfigurationsResponse>",
                configuration_xml(ptz)
            )
        }
        "GetConfiguration" => {
            format!(
                "<tptz:GetConfigurationResponse>{}</tptz:GetConfigurationResponse>",
                configuration_xml(ptz)
            )
        }
        "GetNodes" => format!("<tptz:GetNodesResponse>{}</tptz:GetNodesResponse>", node_xml()),
        "GetNode" => format!("<tptz:GetNodeResponse>{}</tptz:GetNodeResponse>", node_xml()),
        "GetServiceCapabilities" => concat!(
            "<tptz:GetServiceCapabilitiesResponse><tptz:Capabilities EFlip=\"false\" Reverse=\"false\" ",
            "GetCompatibleConfigurations=\"false\" MoveStatus=\"true\" StatusPosition=\"true\"/>",
            "</tptz:GetServiceCapabilitiesResponse>"
        )
        .to_owned(),
        _ => return None,
    };
    Some(ok(
        &format!("{operation}Response"),
        &format!("http://www.onvif.org/ver20/ptz/wsdl/{operation}Response"),
        &body,
    ))
}

/// `PanTilt` e `Zoom` de uma posição, no espaço genérico.
fn vector_xml(ptz: &Ptz, position: Position) -> String {
    let [x, y, z] = ptz.settings().to_generic(position);
    format!(
        "<tt:PanTilt x=\"{}\" y=\"{}\" space=\"{SPACES}/PanTiltSpaces/PositionGenericSpace\"/><tt:Zoom x=\"{}\" space=\"{SPACES}/ZoomSpaces/PositionGenericSpace\"/>",
        number(x),
        number(y),
        number(z)
    )
}

/// Número curto e sem expoente (o cliente lê com `Number()`).
fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// Velocidades da seção `name` (`Speed`), em fração da máxima por eixo; ausente vale a máxima (0).
fn speeds(body: &str, name: &str) -> [f64; 3] {
    let ([pan, tilt], zoom) = vector(scope(body, name).unwrap_or(""));
    let pan_tilt = pan.or(tilt).map_or(0.0, f64::abs);
    [pan_tilt, pan_tilt, zoom.map_or(0.0, f64::abs)]
}

/// Os atributos `x` e `y` do `PanTilt` e o `x` do `Zoom` de um trecho do corpo.
fn vector(xml: &str) -> ([Option<f64>; 2], Option<f64>) {
    let value = |tag: Option<&str>, name: &str| {
        tag.and_then(|tag| attribute(tag, name))
            .and_then(|text| text.trim().parse::<f64>().ok())
            .filter(|value| value.is_finite())
    };
    let pan_tilt = start_tag(xml, "PanTilt");
    let zoom = start_tag(xml, "Zoom");
    ([value(pan_tilt, "x"), value(pan_tilt, "y")], value(zoom, "x"))
}

fn configuration_xml(ptz: &Ptz) -> String {
    let timeout = ptz.settings().continuous_timeout.round().max(1.0);
    format!(
        concat!(
            "<tptz:PTZConfiguration token=\"{token}\"><tt:Name>PTZ</tt:Name><tt:UseCount>1</tt:UseCount>",
            "<tt:NodeToken>{token}</tt:NodeToken>",
            "<tt:DefaultAbsolutePantTiltPositionSpace>{s}/PanTiltSpaces/PositionGenericSpace</tt:DefaultAbsolutePantTiltPositionSpace>",
            "<tt:DefaultAbsoluteZoomPositionSpace>{s}/ZoomSpaces/PositionGenericSpace</tt:DefaultAbsoluteZoomPositionSpace>",
            "<tt:DefaultRelativePanTiltTranslationSpace>{s}/PanTiltSpaces/TranslationGenericSpace</tt:DefaultRelativePanTiltTranslationSpace>",
            "<tt:DefaultRelativeZoomTranslationSpace>{s}/ZoomSpaces/TranslationGenericSpace</tt:DefaultRelativeZoomTranslationSpace>",
            "<tt:DefaultContinuousPanTiltVelocitySpace>{s}/PanTiltSpaces/VelocityGenericSpace</tt:DefaultContinuousPanTiltVelocitySpace>",
            "<tt:DefaultContinuousZoomVelocitySpace>{s}/ZoomSpaces/VelocityGenericSpace</tt:DefaultContinuousZoomVelocitySpace>",
            "<tt:DefaultPTZSpeed><tt:PanTilt x=\"1\" y=\"1\" space=\"{s}/PanTiltSpaces/GenericSpeedSpace\"/>",
            "<tt:Zoom x=\"1\" space=\"{s}/ZoomSpaces/ZoomGenericSpeedSpace\"/></tt:DefaultPTZSpeed>",
            "<tt:DefaultPTZTimeout>PT{timeout}S</tt:DefaultPTZTimeout>",
            "<tt:PanTiltLimits><tt:Range><tt:URI>{s}/PanTiltSpaces/PositionGenericSpace</tt:URI>",
            "<tt:XRange><tt:Min>-1</tt:Min><tt:Max>1</tt:Max></tt:XRange><tt:YRange><tt:Min>-1</tt:Min><tt:Max>1</tt:Max></tt:YRange>",
            "</tt:Range></tt:PanTiltLimits>",
            "<tt:ZoomLimits><tt:Range><tt:URI>{s}/ZoomSpaces/PositionGenericSpace</tt:URI>",
            "<tt:XRange><tt:Min>0</tt:Min><tt:Max>1</tt:Max></tt:XRange></tt:Range></tt:ZoomLimits>",
            "</tptz:PTZConfiguration>"
        ),
        token = PTZ_TOKEN,
        s = SPACES,
        timeout = timeout
    )
}

fn node_xml() -> String {
    let space = |element: &str, uri: &str, two: bool, min: i32| {
        let y = if two {
            format!("<tt:YRange><tt:Min>{min}</tt:Min><tt:Max>1</tt:Max></tt:YRange>")
        } else {
            String::new()
        };
        format!(
            "<tt:{element}><tt:URI>{SPACES}/{uri}</tt:URI><tt:XRange><tt:Min>{min}</tt:Min><tt:Max>1</tt:Max></tt:XRange>{y}</tt:{element}>"
        )
    };
    let spaces = [
        space(
            "AbsolutePanTiltPositionSpace",
            "PanTiltSpaces/PositionGenericSpace",
            true,
            -1,
        ),
        space("AbsoluteZoomPositionSpace", "ZoomSpaces/PositionGenericSpace", false, 0),
        space(
            "RelativePanTiltTranslationSpace",
            "PanTiltSpaces/TranslationGenericSpace",
            true,
            -1,
        ),
        space(
            "RelativeZoomTranslationSpace",
            "ZoomSpaces/TranslationGenericSpace",
            false,
            -1,
        ),
        space(
            "ContinuousPanTiltVelocitySpace",
            "PanTiltSpaces/VelocityGenericSpace",
            true,
            -1,
        ),
        space(
            "ContinuousZoomVelocitySpace",
            "ZoomSpaces/VelocityGenericSpace",
            false,
            -1,
        ),
        space("PanTiltSpeedSpace", "PanTiltSpaces/GenericSpeedSpace", false, 0),
        space("ZoomSpeedSpace", "ZoomSpaces/ZoomGenericSpeedSpace", false, 0),
    ]
    .concat();
    format!(
        "<tptz:PTZNode token=\"{PTZ_TOKEN}\" FixedHomePosition=\"true\"><tt:Name>PTZ</tt:Name><tt:SupportedPTZSpaces>{spaces}</tt:SupportedPTZSpaces><tt:MaximumNumberOfPresets>100</tt:MaximumNumberOfPresets><tt:HomeSupported>true</tt:HomeSupported></tptz:PTZNode>"
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// O conteúdo do primeiro elemento de nome local `name` (entre a abertura e o fechamento); vazio se autofechado.
fn scope<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = find_element(xml, name)?;
    let open_end = start + xml[start..].find('>')?;
    if xml[..open_end].ends_with('/') {
        return Some("");
    }
    let inner = &xml[open_end + 1..];
    let mut from = 0;
    while let Some(found) = inner[from..].find("</") {
        let at = from + found;
        let tag = inner[at + 2..]
            .split(|c: char| c == '>' || c.is_whitespace())
            .next()
            .unwrap_or("");
        if local(tag) == name {
            return Some(&inner[..at]);
        }
        from = at + 2;
    }
    None
}

/// A tag de abertura (sem `<` e `>`) do primeiro elemento de nome local `name`.
fn start_tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = find_element(xml, name)?;
    let end = start + xml[start..].find('>')?;
    Some(&xml[start + 1..end])
}

/// Valor do atributo `name` (sem prefixo) de uma tag, com aspas simples ou duplas e espaços em volta do `=`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag.split_once(char::is_whitespace)?.1;
    loop {
        rest = rest.trim_start();
        let (key, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let value_and_more = &after[1..];
        let end = value_and_more.find(quote)?;
        if local(key.trim()) == name {
            return Some(&value_and_more[..end]);
        }
        rest = &value_and_more[end + 1..];
    }
}

/// Texto do primeiro elemento `name` de um XML qualquer.
fn element_text<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let inner = scope(xml, name)?;
    (!inner.contains('<')).then(|| inner.trim())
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

/// Troca o texto dos elementos `(nome local, valor)` no corpo da resposta HTTP e refaz o `Content-Length`.
fn rewrite_elements(response: &[u8], values: &[(&str, String)]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(response).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let mut body = body.to_owned();
    for (name, value) in values {
        let Some(start) = find_element(&body, name) else {
            continue;
        };
        let Some(open) = body[start..].find('>').map(|end| start + end + 1) else {
            continue;
        };
        let Some(close) = body[open..].find('<').map(|end| open + end) else {
            continue;
        };
        body.replace_range(open..close, value);
    }
    let head: Vec<String> = head
        .lines()
        .map(|line| match line.split_once(':') {
            Some((key, _)) if key.trim().eq_ignore_ascii_case("content-length") => {
                format!("{}: {}", key.trim(), body.len())
            }
            _ => line.to_owned(),
        })
        .collect();
    Some(format!("{}\r\n\r\n{body}", head.join("\r\n")).into_bytes())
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
    fn device_information_elements_are_rewritten_and_the_length_follows() {
        let body = "<s:Body><tds:GetDeviceInformationResponse><tds:Manufacturer>onvif-go</tds:Manufacturer><tds:HardwareId>x</tds:HardwareId></tds:GetDeviceInformationResponse></s:Body>";
        let raw = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let values = vec![("Manufacturer", "AXIS".to_owned()), ("HardwareId", "A01".to_owned())];
        let out = String::from_utf8(rewrite_elements(raw.as_bytes(), &values).unwrap()).unwrap();
        let (head, body) = out.split_once("\r\n\r\n").unwrap();
        assert!(body.contains("<tds:Manufacturer>AXIS</tds:Manufacturer>") && body.contains(">A01<"));
        assert!(head.contains(&format!("Content-Length: {}", body.len())));
    }

    /// Pedido SOAP como o cliente ONVIF do lado consumidor monta (`tptz`/`tt`, `PanTilt` autofechado, sem `SOAPAction`).
    fn soap(path: &str, body: &str) -> Vec<u8> {
        let envelope = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><s:Envelope xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\" xmlns:tt=\"http://www.onvif.org/ver10/schema\" xmlns:tptz=\"http://www.onvif.org/ver20/ptz/wsdl\"><s:Header><Security s:mustUnderstand=\"1\"><UsernameToken><Username>admin</Username><Password>x</Password></UsernameToken></Security></s:Header><s:Body>{body}</s:Body></s:Envelope>"
        );
        format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.2.60:80\r\nContent-Type: application/soap+xml; charset=utf-8;\r\nContent-Length: {}\r\n\r\n{envelope}",
            envelope.len()
        )
        .into_bytes()
    }

    fn call(instance: usize, path: &str, body: &str) -> String {
        let raw = soap(path, body);
        let request = HttpRequest::parse(&raw).unwrap();
        let operation = request.operation().unwrap();
        let reply = ptz_answer(&request, operation, instance).unwrap();
        String::from_utf8(reply.bytes).unwrap()
    }

    #[test]
    fn given_the_client_ptz_envelopes_when_answered_then_the_state_moves_and_the_replies_carry_it() {
        let instance = 101;
        let path = "/onvif/ptz_service";
        let absolute = concat!(
            "<tptz:AbsoluteMove><tptz:ProfileToken>profile_0</tptz:ProfileToken><tptz:Position>",
            "<tt:PanTilt x=\"0.5\" y=\"-0.5\" /><tt:Zoom x=\"0.25\"/></tptz:Position><tptz:Speed>",
            "<tt:PanTilt x=\"1\" y=\"1\" /><tt:Zoom x=\"1\"/></tptz:Speed></tptz:AbsoluteMove>"
        );
        let reply = call(instance, path, absolute);
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
        assert!(reply.contains("<tptz:AbsoluteMoveResponse/>"));
        let ptz = Ptz::global();
        let target = ptz.position_at(instance, epoch_now() + 10.0);
        assert_eq!((target.pan, target.tilt), (90.0, -45.0));
        assert!((target.zoom - (1.0 + 0.25 * 9998.0)).abs() < 1e-6);
        // Status: a posição de agora no espaço genérico; o cliente lê `PanTilt.$.x` e o `MoveStatus`.
        let status = call(
            instance,
            path,
            "<tptz:GetStatus><tptz:ProfileToken>profile_0</tptz:ProfileToken></tptz:GetStatus>",
        );
        let pan_tilt = start_tag(&status, "PanTilt").unwrap();
        let x: f64 = attribute(pan_tilt, "x").unwrap().parse().unwrap();
        assert!(x > 0.0 && x <= 0.5, "{status}");
        assert!(status.contains("<tt:MoveStatus><tt:PanTilt>"));
        // Stop do cliente: só `PanTilt` (o `Zoom` falso nem sai no envelope) para os dois eixos, como manda a norma.
        let stop = call(
            instance,
            path,
            "<tptz:Stop><tptz:ProfileToken>profile_0</tptz:ProfileToken><tptz:PanTilt>true</tptz:PanTilt></tptz:Stop>",
        );
        assert!(stop.contains("<tptz:StopResponse/>"));
        let (_, moving) = ptz.status(instance, epoch_now() + 0.5);
        assert_eq!(moving, [false; 3]);
        // Contínuo com `Timeout` e `Zoom` explícito falso no Stop: o zoom segue.
        let continuous = concat!(
            "<tptz:ContinuousMove><tptz:ProfileToken>profile_0</tptz:ProfileToken><tptz:Velocity>",
            "<tt:Zoom x=\"-0.5\"></tt:Zoom></tptz:Velocity><tptz:Timeout>PT5S</tptz:Timeout></tptz:ContinuousMove>"
        );
        assert!(call(instance, path, continuous).contains("<tptz:ContinuousMoveResponse/>"));
        call(
            instance,
            path,
            "<tptz:Stop><tptz:PanTilt>true</tptz:PanTilt><tptz:Zoom>false</tptz:Zoom></tptz:Stop>",
        );
        assert!(ptz.status(instance, epoch_now()).1[2]);
        call(instance, path, "<tptz:Stop><tptz:Zoom>true</tptz:Zoom></tptz:Stop>");
        // Relativo: x = 1 é um campo de visão.
        let before = ptz.position_at(instance, epoch_now());
        let relative = concat!(
            "<tptz:RelativeMove><tptz:ProfileToken>profile_0</tptz:ProfileToken><tptz:Translation>",
            "<tt:PanTilt x=\"-1\" y=\"0\" /><tt:Zoom x=\"0\"/></tptz:Translation>",
            "<tptz:Speed><tt:PanTilt x=\"0.5\" y=\"0.5\" /><tt:Zoom x=\"0.5\"/></tptz:Speed></tptz:RelativeMove>"
        );
        assert!(call(instance, path, relative).contains("<tptz:RelativeMoveResponse/>"));
        let after = ptz.position_at(instance, epoch_now() + 30.0);
        let (horizontal, _) = ptz.settings().fov(before.zoom, 9.0 / 16.0);
        assert!((before.pan - after.pan - horizontal).abs() < 1e-6);
        // Imaging também tem `Stop`: fora do serviço PTZ, não é daqui.
        let raw = soap(
            "/onvif/imaging_service",
            "<timg:Stop><timg:VideoSourceToken>v</timg:VideoSourceToken></timg:Stop>",
        );
        let request = HttpRequest::parse(&raw).unwrap();
        assert!(ptz_answer(&request, "Stop", instance).is_none());
    }

    #[test]
    fn given_presets_over_soap_when_set_listed_and_recalled_then_tokens_round_trip() {
        let instance = 102;
        let path = "/onvif/ptz_service";
        let set = call(
            instance,
            path,
            "<tptz:SetPreset><tptz:ProfileToken>profile_0</tptz:ProfileToken><tptz:PresetName>Ponte &amp; Rio</tptz:PresetName></tptz:SetPreset>",
        );
        let token = element_text(&set, "PresetToken").unwrap().to_owned();
        assert_eq!(token, "1");
        let list = call(
            instance,
            path,
            "<tptz:GetPresets><tptz:ProfileToken>profile_0</tptz:ProfileToken></tptz:GetPresets>",
        );
        assert!(
            list.contains("<tptz:Preset token=\"1\"><tt:Name>Ponte &amp; Rio</tt:Name><tt:PTZPosition>"),
            "{list}"
        );
        let goto = format!(
            "<tptz:GotoPreset><tptz:ProfileToken>profile_0</tptz:ProfileToken><tptz:PresetToken>{token}</tptz:PresetToken></tptz:GotoPreset>"
        );
        assert!(call(instance, path, &goto).contains("<tptz:GotoPresetResponse/>"));
        let remove = format!("<tptz:RemovePreset><tptz:PresetToken>{token}</tptz:PresetToken></tptz:RemovePreset>");
        assert!(call(instance, path, &remove).contains("<tptz:RemovePresetResponse/>"));
        let missing = call(instance, path, &goto);
        assert!(
            missing.starts_with("HTTP/1.1 400") && missing.contains("ter:NoToken"),
            "{missing}"
        );
        // Configuração e nó: o mesmo token do `GetProfiles` gravado, com os espaços genéricos.
        let configurations = call(instance, path, "<tptz:GetConfigurations />");
        assert!(configurations.contains("<tptz:PTZConfiguration token=\"ptz_node_0\">"));
        assert!(
            configurations.contains("PanTiltSpaces/PositionGenericSpace</tt:DefaultAbsolutePantTiltPositionSpace>")
        );
        assert!(call(instance, path, "<tptz:GetNodes />").contains("<tt:HomeSupported>true</tt:HomeSupported>"));
    }

    #[test]
    fn given_a_snapshot_uri_when_retargeted_then_it_points_to_the_host_the_client_used() {
        assert_eq!(
            retarget("http://127.0.0.1:22580/onvif/snapshot?profile=profile_0", "127.0.2.60"),
            Some("http://127.0.2.60/onvif/snapshot?profile=profile_0".to_owned())
        );
        assert_eq!(retarget("http://127.0.2.60/onvif/snapshot", "127.0.2.60"), None);
        let raw = soap(
            "/onvif/media_service",
            "<trt:GetSnapshotUri><trt:ProfileToken>profile_1</trt:ProfileToken></trt:GetSnapshotUri>",
        );
        let reply = String::from_utf8(snapshot_uri(&HttpRequest::parse(&raw).unwrap()).bytes).unwrap();
        assert!(
            reply.contains("<tt:Uri>http://127.0.2.60:80/onvif/snapshot?profile=profile_1</tt:Uri>"),
            "{reply}"
        );
    }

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
