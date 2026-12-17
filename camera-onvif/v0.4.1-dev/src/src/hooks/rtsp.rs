//! O comportamento próprio do dispositivo. Este arquivo é seu: `emit simulator` não o sobrescreve.
//!
//! Servidor RTSP completo no gancho, com vídeo H.264 contínuo por RTP intercalado no TCP (RFC 2326, seção 10.12).
//! O replay da gravação não serve aqui: CSeq, Session e o fluxo RTP mudam a cada conexão, e o vídeo gravado acaba
//! depois de poucos segundos. Então todo pedido é respondido aqui (`respond_other`, o método do TEARDOWN e
//! `answer_unknown`), e o `PLAY` liga um fluxo de mídia ([`DeviceStream`]).
//!
//! O vídeo padrão é a cena de trânsito ao vivo (`scene.rs`, `video.rs`): desenhada e codificada no processo, um
//! codificador por instância repartido entre as sessões dela, com os mesmos veículos que o app analítico detecta. O
//! SDP anuncia o SPS e o PPS desse codificador. Com `CAMERA_RTSP_VIDEO=recorded`, volta o trecho gravado em laço:
//!
//! - os pacotes RTP H.264 (PT 96) vêm da própria gravação do canal (`include_str!`), quadros `$` do canal 0;
//! - o laço começa num access unit com SPS/PPS e IDR e termina antes do próximo SPS, então todo laço decodifica sozinho;
//! - número de sequência contínuo, timestamp contínuo e crescente entre laços, SSRC igual ao anunciado no `SETUP`,
//!   canal intercalado o do `interleaved=a-b` do `SETUP`, ritmo pelo relógio RTP de 90 kHz.
//!
//! Qualquer caminho (`/stream0`, `/stream1`, `/cam1`...) serve o mesmo vídeo. `SETUP` em UDP recebe `461 Unsupported
//! Transport`, e o cliente cai para TCP. `TEARDOWN` e `PAUSE` param o fluxo; `GET_PARAMETER`, `SET_PARAMETER` e
//! `OPTIONS` (keepalive) são respondidos durante o `PLAY`.
//!
//! Ajustes por variável de ambiente (opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_RTSP_PASSWORD` | Exige autenticação Digest (MD5) ou Basic com essa senha (qualquer usuário); sem ela, aceita tudo |
//! | `CAMERA_RTSP_REALM` | Realm anunciado no `WWW-Authenticate` (padrão `ipcam`) |
//! | `CAMERA_RTSP_VIDEO` | `recorded`: o trecho gravado em laço no lugar da cena ao vivo (padrão `scene`) |

use std::fmt::Write as _;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use camazotz_sim::{Call, DeviceStream, HookReply, ReplyEdit, StreamCommand, StreamItem, StreamSource};
use md5::{Digest, Md5};

use crate::handlers::rtsp::Handlers;
use crate::hooks::scene::SceneSettings;
use crate::hooks::video::{self, LiveRtp, RtpState};

const RECORDING: &str = include_str!("../../channels/rtsp/recording.jsonl");
/// Relógio RTP do vídeo (H.264, RFC 6184).
const CLOCK_HZ: u64 = 90_000;
/// Marcador de quadro intercalado.
const INTERLEAVED: u8 = b'$';
/// Tempo de sessão anunciado: o cliente manda keepalive antes dele.
const SESSION_TIMEOUT_S: u32 = 60;
const DEFAULT_REALM: &str = "ipcam";
const SERVER: &str = "camazotz-sim";
const PUBLIC: &str = "OPTIONS, DESCRIBE, SETUP, PLAY, PAUSE, GET_PARAMETER, SET_PARAMETER, TEARDOWN";

/// Um pacote RTP do trecho: o tempo desde o início do trecho (em ticks de 90 kHz) e o pacote como gravado.
struct Packet {
    offset: u64,
    rtp: Vec<u8>,
}

/// O trecho de vídeo que se repete: pacotes do primeiro SPS até antes do último, e o que o SDP anuncia.
struct Clip {
    packets: Vec<Packet>,
    /// Duração de um laço em ticks: do primeiro SPS ao SPS onde o trecho para.
    duration: u64,
    sps: Vec<u8>,
    pps: Vec<u8>,
}

impl Clip {
    fn get() -> &'static Clip {
        static CLIP: OnceLock<Clip> = OnceLock::new();
        CLIP.get_or_init(|| Clip::from_recording(RECORDING).expect("the rtsp recording holds no loopable H.264 clip"))
    }

    /// O melhor trecho da gravação: em cada sessão gravada, os pacotes RTP do canal 0 com sequência contínua e o mesmo
    /// SSRC, do primeiro ao último pacote que abre com SPS; vence o trecho com mais pacotes.
    fn from_recording(text: &str) -> Option<Clip> {
        let mut sessions: Vec<(u64, Vec<u8>)> = Vec::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            if value["direction"] != "device_to_client" {
                continue;
            }
            let session = value["session"].as_u64().unwrap_or(0);
            let Some(bytes) = value["hex"].as_str().and_then(decode_hex) else { continue };
            match sessions.iter_mut().find(|(id, _)| *id == session) {
                Some((_, buffer)) => buffer.extend_from_slice(&bytes),
                None => sessions.push((session, bytes)),
            }
        }
        sessions
            .iter()
            .flat_map(|(_, stream)| runs(&demux(stream)))
            .filter_map(|run| Clip::from_run(&run))
            .max_by_key(|clip| clip.packets.len())
    }

    fn from_run(run: &[&[u8]]) -> Option<Clip> {
        let starts: Vec<usize> = (0..run.len()).filter(|&index| opens_with_sps(run[index])).collect();
        let (&first, &last) = (starts.first()?, starts.last()?);
        if last <= first {
            return None;
        }
        let base = rtp_timestamp(run[first]);
        let duration = u64::from(rtp_timestamp(run[last]).wrapping_sub(base));
        let packets = run[first..last]
            .iter()
            .map(|rtp| Packet {
                offset: u64::from(rtp_timestamp(rtp).wrapping_sub(base)),
                rtp: rtp.to_vec(),
            })
            .collect();
        let (sps, pps) = parameter_sets(run[first])?;
        Some(Clip {
            packets,
            duration,
            sps,
            pps,
        })
    }

    /// `profile-level-id`: os três bytes depois do cabeçalho do SPS.
    fn profile_level_id(&self) -> String {
        self.sps.iter().skip(1).take(3).fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02X}");
            out
        })
    }

    fn sdp(&self) -> String {
        format!(
            "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=Stream\r\nc=IN IP4 0.0.0.0\r\nt=0 0\r\n\
             m=video 0 RTP/AVP 96\r\na=control:trackID=0\r\na=rtpmap:96 H264/90000\r\n\
             a=fmtp:96 packetization-mode=1; profile-level-id={}; sprop-parameter-sets={},{}\r\n",
            self.profile_level_id(),
            BASE64.encode(&self.sps),
            BASE64.encode(&self.pps)
        )
    }
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if digits.len() % 2 != 0 {
        return None;
    }
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// Os pacotes RTP do canal 0 num fluxo do dispositivo: quadros `$` intercalados com as respostas RTSP.
fn demux(stream: &[u8]) -> Vec<&[u8]> {
    let mut packets = Vec::new();
    let mut at = 0;
    while at < stream.len() {
        if stream[at] == INTERLEAVED {
            let Some(header) = stream.get(at..at + 4) else { break };
            let length = usize::from(u16::from_be_bytes([header[2], header[3]]));
            let Some(payload) = stream.get(at + 4..at + 4 + length) else { break };
            if header[1] == 0 && payload.len() >= 13 && payload[0] >> 6 == 2 {
                packets.push(payload);
            }
            at += 4 + length;
        } else {
            // Resposta RTSP: cabeçalhos até a linha vazia e o corpo do Content-Length.
            let Some(end) = find(&stream[at..], b"\r\n\r\n") else { break };
            let head = &stream[at..at + end];
            let body = header_value(head, "content-length").and_then(|value| value.parse::<usize>().ok());
            at += end + 4 + body.unwrap_or(0);
        }
    }
    packets
}

/// Trechos de sequência RTP contínua e mesmo SSRC.
fn runs<'a>(packets: &[&'a [u8]]) -> Vec<Vec<&'a [u8]>> {
    let mut runs: Vec<Vec<&[u8]>> = Vec::new();
    for &packet in packets {
        let continues = runs.last().and_then(|run| run.last()).is_some_and(|previous| {
            rtp_ssrc(previous) == rtp_ssrc(packet) && rtp_sequence(previous).wrapping_add(1) == rtp_sequence(packet)
        });
        match runs.last_mut() {
            Some(run) if continues => run.push(packet),
            _ => runs.push(vec![packet]),
        }
    }
    runs
}

fn rtp_sequence(rtp: &[u8]) -> u16 {
    u16::from_be_bytes([rtp[2], rtp[3]])
}

fn rtp_timestamp(rtp: &[u8]) -> u32 {
    u32::from_be_bytes([rtp[4], rtp[5], rtp[6], rtp[7]])
}

fn rtp_ssrc(rtp: &[u8]) -> u32 {
    u32::from_be_bytes([rtp[8], rtp[9], rtp[10], rtp[11]])
}

/// O payload, depois dos CSRC e da extensão.
fn rtp_payload(rtp: &[u8]) -> Option<&[u8]> {
    let mut start = 12 + 4 * usize::from(rtp[0] & 0x0f);
    if rtp[0] & 0x10 != 0 {
        let words = u16::from_be_bytes([*rtp.get(start + 2)?, *rtp.get(start + 3)?]);
        start += 4 + 4 * usize::from(words);
    }
    rtp.get(start..)
}

/// NAL units de um payload H.264: uma só, ou as de um STAP-A (tipo 24).
fn nal_units(payload: &[u8]) -> Vec<&[u8]> {
    match payload.first().map(|byte| byte & 0x1f) {
        Some(24) => {
            let mut units = Vec::new();
            let mut at = 1;
            while let Some(size) = payload.get(at..at + 2) {
                let size = usize::from(u16::from_be_bytes([size[0], size[1]]));
                let Some(unit) = payload.get(at + 2..at + 2 + size).filter(|unit| !unit.is_empty()) else {
                    break;
                };
                units.push(unit);
                at += 2 + size;
            }
            units
        }
        Some(_) => vec![payload],
        None => Vec::new(),
    }
}

fn opens_with_sps(rtp: &[u8]) -> bool {
    rtp_payload(rtp).is_some_and(|payload| nal_units(payload).first().is_some_and(|unit| unit[0] & 0x1f == 7))
}

fn parameter_sets(rtp: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let units = nal_units(rtp_payload(rtp)?);
    let sps = units.iter().find(|unit| unit[0] & 0x1f == 7)?;
    let pps = units.iter().find(|unit| unit[0] & 0x1f == 8)?;
    Some((sps.to_vec(), pps.to_vec()))
}

/// O vídeo de uma sessão: o trecho em laço, com sequência, timestamp e SSRC próprios.
struct RtpLoop {
    clip: &'static Clip,
    index: usize,
    laps: u64,
    channel: u8,
    ssrc: u32,
    sequence: u16,
    timestamp: u32,
    /// Ticks, desde o início do fluxo, do pacote anterior (o primeiro sai na hora).
    previous: u64,
}

impl StreamSource for RtpLoop {
    fn next_item(&mut self) -> Option<StreamItem> {
        let packet = self.clip.packets.get(self.index)?;
        let ticks = self.laps * self.clip.duration + packet.offset;
        let wait = ticks_to_time(ticks).saturating_sub(ticks_to_time(self.previous));
        self.previous = ticks;
        let mut rtp = packet.rtp.clone();
        rtp[2..4].copy_from_slice(&self.sequence.to_be_bytes());
        // O timestamp anda com o laço: contínuo e crescente (módulo 2^32, como manda o RTP).
        let timestamp = self.timestamp.wrapping_add(ticks as u32);
        rtp[4..8].copy_from_slice(&timestamp.to_be_bytes());
        rtp[8..12].copy_from_slice(&self.ssrc.to_be_bytes());
        self.sequence = self.sequence.wrapping_add(1);
        self.index += 1;
        if self.index == self.clip.packets.len() {
            self.index = 0;
            self.laps += 1;
        }
        let mut bytes = Vec::with_capacity(rtp.len() + 4);
        bytes.push(INTERLEAVED);
        bytes.push(self.channel);
        bytes.extend_from_slice(&(rtp.len() as u16).to_be_bytes());
        bytes.extend_from_slice(&rtp);
        Some(StreamItem::new(wait, bytes))
    }
}

fn ticks_to_time(ticks: u64) -> Duration {
    Duration::from_nanos(ticks.saturating_mul(1_000_000_000) / CLOCK_HZ)
}

/// SDP da cena ao vivo: o SPS e o PPS do codificador e a taxa de quadros.
fn scene_sdp() -> String {
    let (sps, pps) = video::parameter_sets();
    format!(
        "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=Stream\r\nc=IN IP4 0.0.0.0\r\nt=0 0\r\na=range:npt=now-\r\n\
         m=video 0 RTP/AVP 96\r\na=control:trackID=0\r\na=rtpmap:96 H264/90000\r\na=framerate:{}\r\n\
         a=fmtp:96 packetization-mode=1; profile-level-id={}; sprop-parameter-sets={},{}\r\n",
        SceneSettings::get().fps,
        video::profile_level_id(sps),
        BASE64.encode(sps),
        BASE64.encode(pps)
    )
}

/// Configuração lida do ambiente uma vez, na partida.
struct Settings {
    password: Option<String>,
    realm: String,
    /// Serve o trecho gravado em laço no lugar da cena ao vivo.
    recorded: bool,
}

impl Settings {
    fn get() -> &'static Settings {
        static SETTINGS: OnceLock<Settings> = OnceLock::new();
        SETTINGS.get_or_init(|| Settings {
            password: std::env::var("CAMERA_RTSP_PASSWORD")
                .ok()
                .filter(|value| !value.is_empty()),
            realm: std::env::var("CAMERA_RTSP_REALM")
                .ok()
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| DEFAULT_REALM.to_owned()),
            recorded: std::env::var("CAMERA_RTSP_VIDEO").is_ok_and(|value| value.trim() == "recorded"),
        })
    }
}

/// Um pedido RTSP já lido.
struct Request<'a> {
    method: &'a str,
    uri: &'a str,
    head: &'a str,
}

impl<'a> Request<'a> {
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        let end = find(bytes, b"\r\n\r\n").unwrap_or(bytes.len());
        let head = std::str::from_utf8(&bytes[..end]).ok()?;
        let mut first = head.lines().next()?.split(' ');
        let method = first.next()?;
        let uri = first.next()?;
        first.next().filter(|version| version.starts_with("RTSP/"))?;
        Some(Self { method, uri, head })
    }

    fn header(&self, name: &str) -> Option<&'a str> {
        header_value(self.head.as_bytes(), name)
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

/// Valor do cabeçalho `name` (sem diferenciar maiúsculas) num bloco de cabeçalhos.
fn header_value<'h>(head: &'h [u8], name: &str) -> Option<&'h str> {
    std::str::from_utf8(head).ok()?.split("\r\n").skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

/// Parâmetro `name="valor"` (ou sem aspas) de um cabeçalho de autenticação.
fn auth_param<'h>(header: &'h str, name: &str) -> Option<&'h str> {
    header.split(',').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        let key = key.rsplit(' ').next()?.trim();
        key.eq_ignore_ascii_case(name).then(|| value.trim().trim_matches('"'))
    })
}

fn md5_hex(text: &str) -> String {
    Md5::digest(text.as_bytes()).iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// Sessão RTSP: o id leva o SSRC e o canal intercalado, então o `PLAY` os recupera sem estado guardado.
struct RtspSession {
    ssrc: u32,
    channel: u8,
}

impl RtspSession {
    fn id(&self, serial: u64) -> String {
        format!("{:08X}{:02X}{:06X}", self.ssrc, self.channel, serial & 0xff_ffff)
    }

    fn from_id(id: &str) -> Option<Self> {
        let id = id.split(';').next()?.trim();
        if id.len() != 16 {
            return None;
        }
        Some(Self {
            ssrc: u32::from_str_radix(id.get(..8)?, 16).ok()?,
            channel: u8::from_str_radix(id.get(8..10)?, 16).ok()?,
        })
    }
}

/// Resposta montada: os bytes e o que ela faz com o fluxo.
struct Reply {
    bytes: Vec<u8>,
    stream: StreamCommand,
}

fn plain(bytes: Vec<u8>) -> Reply {
    Reply {
        bytes,
        stream: StreamCommand::Keep,
    }
}

/// Uma resposta RTSP: linha de status, CSeq ecoado, cabeçalhos dados (cada um com CRLF) e corpo.
fn status(code: u16, reason: &str, cseq: &str, headers: &str, body: &str) -> Vec<u8> {
    let mut out = format!("RTSP/1.0 {code} {reason}\r\nCSeq: {cseq}\r\nServer: {SERVER}\r\n{headers}");
    if !body.is_empty() {
        let _ = write!(out, "Content-Length: {}\r\n", body.len());
    }
    out.push_str("\r\n");
    out.push_str(body);
    out.into_bytes()
}

/// Sem senha configurada, tudo passa. Com ela, Basic com a senha certa ou Digest (MD5) que confere.
fn authorized(request: &Request<'_>, settings: &Settings) -> bool {
    let Some(password) = &settings.password else {
        return true;
    };
    let Some(header) = request.header("Authorization") else {
        return false;
    };
    if let Some(encoded) = header.strip_prefix("Basic ") {
        let decoded = BASE64.decode(encoded.trim()).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        return decoded.is_some_and(|text| text.split_once(':').is_some_and(|(_, given)| given == password));
    }
    if header.starts_with("Digest ") {
        let param = |name| auth_param(header, name).unwrap_or("");
        let ha1 = md5_hex(&format!("{}:{}:{password}", param("username"), param("realm")));
        let ha2 = md5_hex(&format!("{}:{}", request.method, param("uri")));
        let expected = md5_hex(&format!("{ha1}:{}:{ha2}", param("nonce")));
        return param("response").eq_ignore_ascii_case(&expected);
    }
    false
}

/// Estado próprio do dispositivo: só o contador que semeia ids de sessão, SSRC e números iniciais (o resto viaja no
/// id da sessão RTSP).
#[derive(Default)]
pub struct Behavior {
    serial: AtomicU64,
}

impl Behavior {
    /// Número pseudoaleatório novo (splitmix64 sobre contador e relógio): ids e SSRC distintos entre sessões.
    fn next_random(&self) -> (u64, u64) {
        let serial = self.serial.fetch_add(1, Ordering::Relaxed) + 1;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos() as u64);
        let mut z = now ^ serial.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (serial, z ^ (z >> 31))
    }

    /// Resposta a qualquer pedido RTSP; `None` para o que não é pedido (RTCP do cliente, quadro `$`).
    fn reply(&self, call: &Call<'_>) -> Option<Reply> {
        let request = Request::parse(call.request)?;
        let cseq = request.header("CSeq").unwrap_or("0");
        let settings = Settings::get();
        if request.method != "OPTIONS" && !authorized(&request, settings) {
            let nonce = format!("{:016x}{:016x}", self.next_random().1, self.next_random().1);
            let realm = &settings.realm;
            let challenge = format!(
                "WWW-Authenticate: Digest realm=\"{realm}\", nonce=\"{nonce}\", algorithm=\"MD5\"\r\n\
                 WWW-Authenticate: Basic realm=\"{realm}\"\r\n"
            );
            return Some(plain(status(401, "Unauthorized", cseq, &challenge, "")));
        }
        let session_id = request
            .header("Session")
            .map(|id| id.split(';').next().unwrap_or(id).trim());
        let session_header = session_id
            .map(|id| format!("Session: {id};timeout={SESSION_TIMEOUT_S}\r\n"))
            .unwrap_or_default();
        Some(match request.method {
            "OPTIONS" => plain(status(200, "OK", cseq, &format!("Public: {PUBLIC}\r\n"), "")),
            "DESCRIBE" => {
                let base = if request.uri.ends_with('/') {
                    request.uri.to_owned()
                } else {
                    format!("{}/", request.uri)
                };
                let headers = format!("Content-Base: {base}\r\nContent-Type: application/sdp\r\n");
                let sdp = if settings.recorded {
                    Clip::get().sdp()
                } else {
                    scene_sdp()
                };
                plain(status(200, "OK", cseq, &headers, &sdp))
            }
            "SETUP" => self.setup(&request, cseq),
            "PLAY" => {
                let session = session_id
                    .and_then(RtspSession::from_id)
                    .unwrap_or(RtspSession { ssrc: 0, channel: 0 });
                let (_, random) = self.next_random();
                let (sequence, timestamp) = (random as u16, (random >> 16) as u32);
                let track = format!("{}/trackID=0", request.uri.trim_end_matches('/'));
                let (stream, rtptime) = if settings.recorded {
                    let source = RtpLoop {
                        clip: Clip::get(),
                        index: 0,
                        laps: 0,
                        channel: session.channel,
                        ssrc: session.ssrc,
                        sequence,
                        timestamp,
                        previous: 0,
                    };
                    (DeviceStream::new("rtp.h264", source), timestamp)
                } else {
                    let rtp = RtpState {
                        channel: session.channel,
                        ssrc: session.ssrc,
                        sequence,
                        packets: 0,
                        octets: 0,
                    };
                    let source = LiveRtp::new(call.instance.unwrap_or(0), rtp, timestamp);
                    // O rtptime aponta para o primeiro quadro que a sessão vai receber (o IDR pedido agora).
                    let rtptime = source.timestamp(video::next_frame_index());
                    (DeviceStream::new("rtp.h264", source), rtptime)
                };
                let headers = format!(
                    "{session_header}Range: npt=0.000-\r\nRTP-Info: url={track};seq={sequence};rtptime={rtptime}\r\n"
                );
                Reply {
                    bytes: status(200, "OK", cseq, &headers, ""),
                    stream: StreamCommand::Start(stream),
                }
            }
            "PAUSE" | "TEARDOWN" => Reply {
                bytes: status(200, "OK", cseq, &session_header, ""),
                stream: StreamCommand::Stop,
            },
            "GET_PARAMETER" | "SET_PARAMETER" => plain(status(200, "OK", cseq, &session_header, "")),
            _ => plain(status(501, "Not Implemented", cseq, "", "")),
        })
    }

    /// `SETUP`: só RTP intercalado no TCP; UDP recebe 461, e o cliente tenta TCP.
    fn setup(&self, request: &Request<'_>, cseq: &str) -> Reply {
        let transport = request.header("Transport").unwrap_or("");
        let interleaved = transport
            .split(';')
            .find_map(|part| part.trim().strip_prefix("interleaved="))
            .map(|range| range.split('-').next().unwrap_or("0").trim().parse::<u8>().unwrap_or(0));
        if interleaved.is_none() && !transport.contains("RTP/AVP/TCP") {
            return plain(status(461, "Unsupported Transport", cseq, "", ""));
        }
        let channel = interleaved.unwrap_or(0);
        let (serial, random) = self.next_random();
        let session = RtspSession {
            ssrc: random as u32,
            channel,
        };
        let headers = format!(
            "Session: {};timeout={SESSION_TIMEOUT_S}\r\n\
             Transport: RTP/AVP/TCP;unicast;interleaved={channel}-{};ssrc={:08X}\r\n",
            session.id(serial),
            channel.saturating_add(1),
            session.ssrc
        );
        plain(status(200, "OK", cseq, &headers, ""))
    }

    /// Troca a resposta gravada pela montada aqui, na hora (sem o tempo de resposta gravado).
    fn edit(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        let Some(reply) = self.reply(call) else {
            edit.suppress();
            return;
        };
        edit.replace_all(reply.bytes).delay(Duration::ZERO);
        match reply.stream {
            StreamCommand::Start(stream) => {
                edit.start_stream(stream);
            }
            StreamCommand::Stop => {
                edit.stop_stream();
            }
            StreamCommand::Keep => {}
        }
    }
}

impl Handlers for Behavior {
    fn answer_unknown(&self, call: &Call<'_>) -> Option<HookReply> {
        let reply = self.reply(call)?;
        let hooked = HookReply::new("rtsp.reply", reply.bytes);
        Some(match reply.stream {
            StreamCommand::Start(stream) => hooked.with_stream(stream),
            StreamCommand::Stop => hooked.stopping_stream(),
            StreamCommand::Keep => hooked,
        })
    }

    fn respond_other(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.edit(call, edit);
    }

    fn to_device_key_teardown_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.edit(call, edit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recorded_clip_loops_from_an_idr_with_parameter_sets() {
        let clip = Clip::get();
        assert!(clip.packets.len() > 50, "{} packets", clip.packets.len());
        assert!(clip.duration > 0);
        assert!(opens_with_sps(&clip.packets[0].rtp));
        assert_eq!(clip.packets[0].offset, 0);
        assert!(clip.packets.windows(2).all(|pair| pair[0].offset <= pair[1].offset));
        assert!(clip.packets.last().is_some_and(|last| last.offset < clip.duration));
    }

    #[test]
    fn the_loop_keeps_sequence_and_timestamp_going_across_laps() {
        let clip = Clip::get();
        let mut source = RtpLoop {
            clip,
            index: 0,
            laps: 0,
            channel: 4,
            ssrc: 0x0102_0304,
            sequence: 65_530,
            timestamp: u32::MAX - 10,
            previous: 0,
        };
        let items: Vec<StreamItem> = (0..clip.packets.len() * 2 + 3).filter_map(|_| source.next_item()).collect();
        let mut elapsed = 0u64;
        for (index, item) in items.iter().enumerate() {
            assert_eq!(item.bytes[0], b'$');
            assert_eq!(item.bytes[1], 4);
            let rtp = &item.bytes[4..];
            assert_eq!(rtp_sequence(rtp), 65_530u16.wrapping_add(index as u16));
            assert_eq!(rtp_ssrc(rtp), 0x0102_0304);
            let ticks = u64::from(rtp_timestamp(rtp).wrapping_sub(u32::MAX - 10));
            assert!(ticks >= elapsed, "timestamp went back at {index}");
            elapsed = ticks;
        }
        // O segundo laço começa uma duração depois do primeiro.
        let second = &items[clip.packets.len()].bytes[4..];
        assert_eq!(u64::from(rtp_timestamp(second).wrapping_sub(u32::MAX - 10)), clip.duration);
    }

    #[test]
    fn udp_setup_is_refused_and_tcp_setup_announces_the_session_channel_and_ssrc() {
        let behavior = Behavior::default();
        let udp = b"SETUP rtsp://h/s/trackID=0 RTSP/1.0\r\nCSeq: 3\r\nTransport: RTP/AVP;unicast;client_port=5000-5001\r\n\r\n";
        let refused = String::from_utf8(behavior.setup(&Request::parse(udp).unwrap(), "3").bytes).unwrap();
        assert!(refused.starts_with("RTSP/1.0 461 Unsupported Transport\r\nCSeq: 3\r\n"), "{refused}");
        let tcp = b"SETUP rtsp://h/s/trackID=0 RTSP/1.0\r\nCSeq: 4\r\nTransport: RTP/AVP/TCP;unicast;interleaved=2-3\r\n\r\n";
        let accepted = String::from_utf8(behavior.setup(&Request::parse(tcp).unwrap(), "4").bytes).unwrap();
        let session = header_value(accepted.as_bytes(), "Session").unwrap();
        let parsed = RtspSession::from_id(session).unwrap();
        assert_eq!(parsed.channel, 2);
        assert!(accepted.contains(&format!("interleaved=2-3;ssrc={:08X}", parsed.ssrc)), "{accepted}");
    }

    #[test]
    fn digest_and_basic_authorization_are_checked_against_the_password() {
        let settings = Settings {
            password: Some("secret".to_owned()),
            realm: "ipcam".to_owned(),
            recorded: false,
        };
        let ha1 = md5_hex("u:ipcam:secret");
        let ha2 = md5_hex("DESCRIBE:rtsp://h/s");
        let response = md5_hex(&format!("{ha1}:n1:{ha2}"));
        let digest = format!(
            "DESCRIBE rtsp://h/s RTSP/1.0\r\nCSeq: 2\r\nAuthorization: Digest username=\"u\", realm=\"ipcam\", \
             nonce=\"n1\", uri=\"rtsp://h/s\", response=\"{response}\"\r\n\r\n"
        );
        assert!(authorized(&Request::parse(digest.as_bytes()).unwrap(), &settings));
        let wrong = digest.replace(&response, "00");
        assert!(!authorized(&Request::parse(wrong.as_bytes()).unwrap(), &settings));
        let basic = format!(
            "DESCRIBE rtsp://h/s RTSP/1.0\r\nCSeq: 2\r\nAuthorization: Basic {}\r\n\r\n",
            BASE64.encode("u:secret")
        );
        assert!(authorized(&Request::parse(basic.as_bytes()).unwrap(), &settings));
        let none = Request::parse(b"DESCRIBE rtsp://h/s RTSP/1.0\r\nCSeq: 2\r\n\r\n").unwrap();
        assert!(!authorized(&none, &settings));
    }
}
