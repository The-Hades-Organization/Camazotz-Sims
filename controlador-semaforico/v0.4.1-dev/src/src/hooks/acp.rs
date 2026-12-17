//! Quadro ACP: leitura e montagem das revisões 01 (texto puro) e 03 (XOR com o próprio CRC32).
//!
//! Layout comum, depois do `SOH` e da revisão: acknowledge (2), ackId (2) e os campos separados por `\0`: origem,
//! destino, método (`000` GET, `001` POST, `002` PUT, `003` DELETE), URL, login, senha, tamanho do corpo (5 dígitos),
//! corpo, data `DD/MM/YYYY` e hora `HH:MM:SS`, cada um seguido de `\0`, e o `EOT`. A revisão 02 (cifra própria) não é
//! atendida: o conector do ambiente fala 01, e 03 só nas rotas binárias.

/// Início do quadro.
const SOH: u8 = 0x01;
/// Fim do quadro.
const EOT: u8 = 0x04;
/// Separador de campos.
const SEP: u8 = 0x00;
/// Polinômio do CRC32 da revisão 03 (big-endian, sem reflexão).
const CRC32_POLYNOMIAL: u32 = 0x04c1_1db7;
/// Campos antes do corpo: origem, destino, método, URL, login, senha e tamanho.
const FIELDS_BEFORE_BODY: usize = 7;

/// Método ACP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl Method {
    fn parse(code: &[u8]) -> Option<Self> {
        match code {
            b"000" => Some(Self::Get),
            b"001" => Some(Self::Post),
            b"002" => Some(Self::Put),
            b"003" => Some(Self::Delete),
            _ => None,
        }
    }
}

/// Um quadro ACP já separado em campos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Revisão (`01` ou `03`).
    pub revision: [u8; 2],
    pub ack_id: [u8; 2],
    pub origin: Vec<u8>,
    pub destination: Vec<u8>,
    /// Código do método como veio (o firmware ecoa mesmo um código que não conhece).
    pub method_code: Vec<u8>,
    pub url: String,
    pub login: Vec<u8>,
    pub password: Vec<u8>,
    pub body: Vec<u8>,
    pub date: String,
    pub time: String,
}

impl Frame {
    /// Método do pedido; `None` num código desconhecido.
    pub fn method(&self) -> Option<Method> {
        Method::parse(&self.method_code)
    }

    /// Lê um quadro inteiro (`SOH` .. `EOT`). `None` se não for revisão 01 nem 03 ou se estiver truncado.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 8 || bytes[0] != SOH {
            return None;
        }
        match &bytes[1..3] {
            b"01" => Self::parse_fields(*b"01", bytes.get(3..)?),
            b"03" => {
                let length: usize = std::str::from_utf8(bytes.get(3..8)?).ok()?.parse().ok()?;
                let message = bytes.get(9..9 + length)?;
                let crc = bytes.get(bytes.len().checked_sub(5)?..bytes.len() - 1)?;
                let plain = xor(message, crc);
                Self::parse_fields(*b"03", &plain)
            }
            _ => None,
        }
    }

    /// Campos a partir do acknowledge.
    fn parse_fields(revision: [u8; 2], rest: &[u8]) -> Option<Self> {
        let ack_id = [*rest.get(2)?, *rest.get(3)?];
        let mut cursor = rest.get(4..)?;
        let mut head: Vec<&[u8]> = Vec::with_capacity(FIELDS_BEFORE_BODY);
        while head.len() < FIELDS_BEFORE_BODY {
            let end = cursor.iter().position(|&b| b == SEP)?;
            head.push(&cursor[..end]);
            cursor = &cursor[end + 1..];
        }
        // O corpo vai pelo tamanho declarado quando ele bate com um separador; senão, até o próximo `\0`.
        let declared: Option<usize> = std::str::from_utf8(head[6]).ok().and_then(|text| text.parse().ok());
        let body_len = match declared {
            Some(len) if cursor.get(len) == Some(&SEP) => len,
            _ => cursor.iter().position(|&b| b == SEP)?,
        };
        let body = cursor[..body_len].to_vec();
        let mut tail = cursor[body_len + 1..].split(|&b| b == SEP);
        let date = String::from_utf8_lossy(tail.next().unwrap_or_default()).into_owned();
        let time = String::from_utf8_lossy(tail.next().unwrap_or_default()).into_owned();
        Some(Self {
            revision,
            ack_id,
            origin: head[0].to_vec(),
            destination: head[1].to_vec(),
            method_code: head[2].to_vec(),
            url: String::from_utf8_lossy(head[3]).into_owned(),
            login: head[4].to_vec(),
            password: head[5].to_vec(),
            body,
            date,
            time,
        })
    }

    /// Resposta do dispositivo a este pedido: origem e destino trocados (a origem passa a ser a serial), método, URL e
    /// credencial ecoados, o corpo dado e a data e hora locais do dispositivo.
    pub fn reply(&self, serial: &str, body: &[u8], date: &str, time: &str) -> Vec<u8> {
        let reply = Self {
            revision: self.revision,
            ack_id: self.ack_id,
            origin: serial.as_bytes().to_vec(),
            destination: self.origin.clone(),
            method_code: self.method_code.clone(),
            url: self.url.clone(),
            login: self.login.clone(),
            password: self.password.clone(),
            body: body.to_vec(),
            date: date.to_owned(),
            time: time.to_owned(),
        };
        reply.to_bytes()
    }

    /// Quadro na revisão do próprio quadro.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut message = Vec::with_capacity(self.body.len() + 128);
        message.extend_from_slice(b"06");
        message.extend_from_slice(&self.ack_id);
        let length = format!("{:05}", self.body.len());
        let fields: [&[u8]; 10] = [
            &self.origin,
            &self.destination,
            &self.method_code,
            self.url.as_bytes(),
            &self.login,
            &self.password,
            length.as_bytes(),
            &self.body,
            self.date.as_bytes(),
            self.time.as_bytes(),
        ];
        for field in fields {
            message.extend_from_slice(field);
            message.push(SEP);
        }
        let mut out = Vec::with_capacity(message.len() + 16);
        out.push(SOH);
        out.extend_from_slice(&self.revision);
        if &self.revision == b"03" {
            let length = format!("{:05}", message.len());
            let mut header = vec![SOH];
            header.extend_from_slice(&self.revision);
            header.extend_from_slice(length.as_bytes());
            header.push(SEP);
            header.extend_from_slice(&message);
            let crc = crc32(&header).to_be_bytes();
            out.extend_from_slice(length.as_bytes());
            out.push(SEP);
            out.extend_from_slice(&xor(&message, &crc));
            out.extend_from_slice(&crc);
        } else {
            out.extend_from_slice(&message);
        }
        out.push(EOT);
        out
    }
}

/// CRC32 da revisão 03, igual ao do conector.
fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &byte in data {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ CRC32_POLYNOMIAL
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// XOR byte a byte com a chave repetida (cifra e decifra).
fn xor(data: &[u8], key: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    data.iter().zip(key.iter().cycle()).map(|(a, b)| a ^ b).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(revision: [u8; 2]) -> Frame {
        Frame {
            revision,
            ack_id: *b"0F",
            origin: b"::ffff:127.0.0.1:21079".to_vec(),
            destination: b"127.0.0.1:44640".to_vec(),
            method_code: b"002".to_vec(),
            url: "/BaseController".to_owned(),
            login: b"0".to_vec(),
            password: b"0".to_vec(),
            body: br#"{"Config":{"ForceSafeMode":false}}"#.to_vec(),
            date: "17/12/2026".to_owned(),
            time: "10:00:00".to_owned(),
        }
    }

    #[test]
    fn rev01_round_trip() {
        let frame = sample(*b"01");
        let bytes = frame.to_bytes();
        assert_eq!(&bytes[..7], b"\x0101060F");
        assert_eq!(Frame::parse(&bytes), Some(frame));
    }

    #[test]
    fn rev03_round_trip() {
        let frame = sample(*b"03");
        let bytes = frame.to_bytes();
        assert_eq!(&bytes[..3], b"\x0103");
        assert_eq!(*bytes.last().unwrap(), EOT);
        assert_eq!(Frame::parse(&bytes), Some(frame));
    }

    #[test]
    fn recorded_request_parses() {
        let bytes = b"\x01010601::ffff:127.0.0.1:21079\x00127.0.0.1:44640\x00000\x00/Device\x00\x00\x0000000\x00\x0002/12/2026\x0012:35:06\x00\x04";
        let frame = Frame::parse(bytes).unwrap();
        assert_eq!(frame.method(), Some(Method::Get));
        assert_eq!(frame.url, "/Device");
        assert_eq!(frame.ack_id, *b"01");
        assert!(frame.login.is_empty());
    }
}
