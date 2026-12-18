//! Quadro do protocolo (revisão 01): leitura do pedido e montagem da resposta como o dispositivo faz.
//!
//! Layout: `SOH "01" "06" ackId(2) ORIGEM\0 DESTINO\0 MÉTODO\0 URL\0 LOGIN\0 SENHA\0 CLEN(5)\0 CORPO\0 DATA\0 HORA\0 EOT`.
//! Na resposta a origem é o serial, o destino é a origem do pedido e método, URL, login e senha voltam como vieram.

use crate::clock::Civil;

const SOH: u8 = 0x01;
const EOT: u8 = 0x04;
/// Bytes antes do primeiro campo: SOH, revisão (2), "06" (2) e ackId (2).
const HEADER: usize = 7;
/// Campos separados por `\0` antes do corpo.
const FIELDS_BEFORE_BODY: usize = 7;

/// Corpo exato do 501 (48 bytes).
pub const NOT_IMPLEMENTED: &[u8] = "{\"message\":\"Não implementado\",\"statusCode\":501}".as_bytes();
/// Corpo exato de uma escrita bem-sucedida (com o espaço depois da vírgula).
pub const SUCCESS: &[u8] = b"{\"message\":\"Sucesso\", \"statusCode\":200}";

/// Pedido já separado em campos; as fatias apontam para o quadro recebido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request<'a> {
    /// O quadro inteiro, de SOH a EOT.
    pub raw: &'a [u8],
    /// Revisão e "06" (4 bytes), ecoados na resposta.
    pub version: &'a [u8],
    pub ack: &'a [u8],
    pub origin: &'a [u8],
    pub dest: &'a [u8],
    pub method: &'a [u8],
    pub url: &'a [u8],
    pub login: &'a [u8],
    pub pass: &'a [u8],
    pub body: &'a [u8],
    pub date: &'a [u8],
    pub time: &'a [u8],
}

/// Resultado de ler o começo de um buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parse<'a> {
    /// Um quadro completo e quantos bytes ele ocupa.
    Complete(Request<'a>, usize),
    /// Faltam bytes.
    Incomplete,
    /// O buffer não começa com um quadro; descarta até o próximo SOH (a quantidade vem junto).
    Invalid(usize),
}

/// Lê o primeiro quadro de `buf`.
pub fn parse(buf: &[u8]) -> Parse<'_> {
    if buf.is_empty() {
        return Parse::Incomplete;
    }
    if buf[0] != SOH {
        let skip = buf.iter().position(|b| *b == SOH).unwrap_or(buf.len());
        return Parse::Invalid(skip.max(1));
    }
    if buf.len() < HEADER {
        return Parse::Incomplete;
    }
    // Os sete campos antes do corpo.
    let mut fields: [&[u8]; FIELDS_BEFORE_BODY] = [&[]; FIELDS_BEFORE_BODY];
    let mut at = HEADER;
    for slot in &mut fields {
        let Some(len) = buf[at..].iter().position(|b| *b == 0) else {
            return incomplete_or_invalid(buf);
        };
        *slot = &buf[at..at + len];
        at += len + 1;
    }
    let Some(clen) = parse_clen(fields[6]) else {
        return Parse::Invalid(skip_to_next(buf));
    };
    let body_end = at + clen;
    if buf.len() < body_end + 1 {
        return Parse::Incomplete;
    }
    let body = &buf[at..body_end];
    at = body_end + 1;
    let mut tail: [&[u8]; 2] = [&[]; 2];
    for slot in &mut tail {
        let Some(len) = buf[at..].iter().position(|b| *b == 0) else {
            return incomplete_or_invalid(buf);
        };
        *slot = &buf[at..at + len];
        at += len + 1;
    }
    match buf.get(at) {
        None => Parse::Incomplete,
        Some(&EOT) => Parse::Complete(
            Request {
                raw: &buf[..=at],
                version: &buf[1..5],
                ack: &buf[5..7],
                origin: fields[0],
                dest: fields[1],
                method: fields[2],
                url: fields[3],
                login: fields[4],
                pass: fields[5],
                body,
                date: tail[0],
                time: tail[1],
            },
            at + 1,
        ),
        Some(_) => Parse::Invalid(skip_to_next(buf)),
    }
}

fn parse_clen(field: &[u8]) -> Option<usize> {
    if field.is_empty() || !field.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(field).ok()?.parse().ok()
}

/// Um SOH no meio dos campos quer dizer que este quadro não termina: o próximo começa ali.
fn incomplete_or_invalid(buf: &[u8]) -> Parse<'_> {
    match buf[1..].iter().position(|b| *b == SOH) {
        Some(_) => Parse::Invalid(skip_to_next(buf)),
        None => Parse::Incomplete,
    }
}

fn skip_to_next(buf: &[u8]) -> usize {
    buf[1..].iter().position(|b| *b == SOH).map_or(buf.len(), |at| at + 1)
}

/// Como o corpo sai no quadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyFraming {
    Normal,
    /// O 501 do dispositivo declara `CLEN 00050` para 48 bytes; depois do corpo vêm `\0`, dois bytes velhos do buffer e
    /// a data sem separador.
    NotImplementedQuirk,
}

/// Monta a resposta a `req` com `body`, a hora local `local` e a origem `serial`.
pub fn reply(req: &Request<'_>, serial: &[u8], body: &[u8], framing: BodyFraming, local: &Civil) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 96 + req.url.len() + serial.len() + req.origin.len());
    out.push(SOH);
    out.extend_from_slice(req.version);
    out.extend_from_slice(req.ack);
    for field in [serial, req.origin, req.method, req.url, req.login, req.pass] {
        out.extend_from_slice(field);
        out.push(0);
    }
    match framing {
        BodyFraming::Normal => {
            push_clen(&mut out, body.len());
            out.extend_from_slice(body);
            out.push(0);
        }
        BodyFraming::NotImplementedQuirk => {
            push_clen(&mut out, body.len() + 2);
            out.extend_from_slice(body);
            out.push(0);
            // Dois bytes que sobraram no buffer do dispositivo; o conteúdo varia, aqui sai o ackId.
            out.extend_from_slice(req.ack);
        }
    }
    push_date_time(&mut out, local);
    out.push(EOT);
    out
}

/// Senha errada: o dispositivo devolve o próprio pedido com o corpo vazio (`CLEN 00000`).
pub fn auth_echo(req: &Request<'_>) -> Vec<u8> {
    let mut out = Vec::with_capacity(req.raw.len());
    out.push(SOH);
    out.extend_from_slice(req.version);
    out.extend_from_slice(req.ack);
    for field in [req.origin, req.dest, req.method, req.url, req.login, req.pass] {
        out.extend_from_slice(field);
        out.push(0);
    }
    out.extend_from_slice(b"00000\0\0");
    out.extend_from_slice(req.date);
    out.push(0);
    out.extend_from_slice(req.time);
    out.push(0);
    out.push(EOT);
    out
}

fn push_clen(out: &mut Vec<u8>, len: usize) {
    out.extend_from_slice(format!("{:05}", len.min(99_999)).as_bytes());
    out.push(0);
}

fn push_date_time(out: &mut Vec<u8>, local: &Civil) {
    let text = format!(
        "{:02}/{:02}/{:04}\0{:02}:{:02}:{:02}\0",
        local.day, local.month, local.year, local.hour, local.minute, local.second
    );
    out.extend_from_slice(text.as_bytes());
}

/// Monta um pedido (para testes e ferramentas): o mesmo layout, com `origin`/`dest` do lado central.
pub fn request(ack: &[u8; 2], method: &str, url: &str, login: &str, pass: &str, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 96);
    out.push(SOH);
    out.extend_from_slice(b"0106");
    out.extend_from_slice(ack);
    for field in ["::ffff:127.0.0.1:21079", "127.0.0.1:40000", method, url, login, pass] {
        out.extend_from_slice(field.as_bytes());
        out.push(0);
    }
    push_clen(&mut out, body.len());
    out.extend_from_slice(body);
    out.extend_from_slice(b"\x0018/12/2026\x0009:47:35\x00\x04");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Pedido e resposta do aperto de mão como estão na gravação embutida (primeira troca), com o serial trocado por um
    // fictício de mesma largura.
    const HANDSHAKE_REQ: &[u8] =
        b"\x01010601::ffff:127.0.0.1:21079\x00127.0.0.1:44640\x00000\x00/Device\x00\x00\x0000000\x00\x0002/12/2026\x0012:35:06\x00\x04";
    const GPS_REPLY: &[u8] = b"\x01010601SIM0000001\x00::ffff:127.0.0.1:21079\x00000\x00/GPS\x00\x00\x0000064\x00{\"Latitude\":-10000000,\"Longitude\":-30000000,\"LastUpdateEpoch\":0}\x0002/12/2026\x0012:35:06\x00\x04";

    fn civil() -> Civil {
        Civil {
            year: 2026,
            month: 12,
            day: 2,
            hour: 12,
            minute: 35,
            second: 6,
        }
    }

    #[test]
    fn given_recorded_request_when_parsing_then_fields_and_length_match() {
        let Parse::Complete(req, len) = parse(HANDSHAKE_REQ) else {
            panic!("not complete");
        };
        assert_eq!(len, HANDSHAKE_REQ.len());
        assert_eq!(req.ack, b"01");
        assert_eq!(req.method, b"000");
        assert_eq!(req.url, b"/Device");
        assert_eq!(req.login, b"");
        assert_eq!(req.body, b"");
        assert_eq!(req.date, b"02/12/2026");
        assert_eq!(req.time, b"12:35:06");
    }

    #[test]
    fn given_recorded_reply_shape_when_building_then_bytes_are_identical() {
        let req_bytes = String::from_utf8(HANDSHAKE_REQ.to_vec())
            .unwrap()
            .replace("/Device", "/GPS");
        let Parse::Complete(req, _) = parse(req_bytes.as_bytes()) else {
            panic!("not complete");
        };
        let body = b"{\"Latitude\":-10000000,\"Longitude\":-30000000,\"LastUpdateEpoch\":0}";
        assert_eq!(
            reply(&req, b"SIM0000001", body, BodyFraming::Normal, &civil()),
            GPS_REPLY
        );
        // E a resposta montada também é um quadro que o próprio leitor aceita.
        assert!(matches!(parse(GPS_REPLY), Parse::Complete(_, n) if n == GPS_REPLY.len()));
    }

    #[test]
    fn given_not_implemented_when_building_then_clen_is_50_and_two_stale_bytes_precede_date() {
        // BEHAVIOR.md §9: `…501}\0Re18/12/2026` (r1 seq 2310, 2834).
        let Parse::Complete(req, _) = parse(HANDSHAKE_REQ) else {
            panic!();
        };
        let out = reply(
            &req,
            b"SIM0000001",
            NOT_IMPLEMENTED,
            BodyFraming::NotImplementedQuirk,
            &civil(),
        );
        assert_eq!(NOT_IMPLEMENTED.len(), 48);
        let text = out.clone();
        let at = text.windows(6).position(|w| w == b"00050\0").expect("CLEN 00050");
        let body_start = at + 6;
        assert_eq!(&out[body_start..body_start + 48], NOT_IMPLEMENTED);
        assert_eq!(out[body_start + 48], 0);
        assert_eq!(&out[body_start + 49..body_start + 51], b"01");
        assert_eq!(&out[body_start + 51..body_start + 61], b"02/12/2026");
    }

    #[test]
    fn given_wrong_password_when_echoing_then_reply_equals_request() {
        // r1 quadros 5537/5538: o eco é byte a byte o pedido.
        let raw = request(b"IC", "000", "/Events/LastEvent", "0", "wrong-password", b"");
        let Parse::Complete(req, _) = parse(&raw) else {
            panic!();
        };
        assert_eq!(auth_echo(&req), raw);
    }

    #[test]
    fn given_split_frame_when_parsing_then_incomplete_until_eot() {
        let raw = request(b"aa", "001", "/Users", "0", "0", b"{\"Id\":1}");
        for cut in 1..raw.len() {
            assert_eq!(parse(&raw[..cut]), Parse::Incomplete, "cut {cut}");
        }
        assert!(matches!(parse(&raw), Parse::Complete(_, n) if n == raw.len()));
    }

    #[test]
    fn given_two_frames_when_parsing_then_first_length_is_its_own() {
        let a = request(b"aa", "000", "/GPS", "0", "0", b"");
        let b = request(b"ab", "000", "/Device", "0", "0", b"");
        let both = [a.clone(), b].concat();
        assert!(matches!(parse(&both), Parse::Complete(r, n) if n == a.len() && r.url == b"/GPS"));
    }

    #[test]
    fn given_garbage_when_parsing_then_skips_to_next_soh() {
        let a = request(b"aa", "000", "/GPS", "0", "0", b"");
        let junk = [b"xyz".to_vec(), a].concat();
        assert_eq!(parse(&junk), Parse::Invalid(3));
    }
}
