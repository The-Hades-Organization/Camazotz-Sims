//! Conteúdo dos PMVs da cena, lido do simulador de PMVs (`pmv-simulator`, API HTTP na porta 3700): a matriz de LEDs
//! acesa agora (`leds`, `widthPixels` x `heightPixels`) e a cor do painel. O vídeo desenha a matriz no painel do
//! objeto `pmv` da cena (`props.rs`), então a mensagem trocada pelo Attlas aparece na câmera.
//!
//! Cada PMV pedido ganha uma thread que consulta `GET <url>/api/pmvs/<id>` a cada `CAMERA_SCENE_PMV_POLL_S`. Sem
//! `CAMERA_SCENE_PMV_URL`, ou antes da primeira resposta, o painel aparece apagado. Uma consulta que falha mantém o
//! último conteúdo e é avisada no log uma vez a cada sequência de falhas.
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_SCENE_PMV_URL` | Endereço do simulador de PMVs, `http://host:porta` (ex.: `http://pmv-simulator:3700`); sem ela, painéis apagados |
//! | `CAMERA_SCENE_PMV_POLL_S` | Segundos entre consultas de cada PMV (padrão 1, de 0.2 a 60) |

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(4);
/// Teto da resposta lida: a matriz de um painel grande cabe com folga.
const MAX_BODY: usize = 16 * 1024 * 1024;
const AMBER: [u8; 3] = [255, 191, 0];

/// O que o painel mostra: brilho de cada LED (0 a 1), linha a linha, e a cor acesa. `sums` é a tabela de somas
/// acumuladas do brilho, para a média de um bloco de LEDs sair em tempo constante.
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub width: usize,
    pub height: usize,
    pub lit: [u8; 3],
    pub online: bool,
    sums: Vec<f64>,
}

impl Board {
    pub fn new(width: usize, height: usize, levels: &[f64], lit: [u8; 3], online: bool) -> Self {
        let mut sums = vec![0.0; (width + 1) * (height + 1)];
        for y in 0..height {
            let mut row = 0.0;
            for x in 0..width {
                row += levels.get(y * width + x).copied().unwrap_or(0.0);
                sums[(y + 1) * (width + 1) + x + 1] = sums[y * (width + 1) + x + 1] + row;
            }
        }
        Self {
            width,
            height,
            lit,
            online,
            sums,
        }
    }

    /// Brilho médio dos LEDs no retângulo `[x0, x1) x [y0, y1)` da matriz, em frações da largura e da altura (0 a 1).
    /// Um retângulo menor que um LED lê o LED em que o centro cai.
    pub fn coverage(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
        if !self.online || self.width == 0 || self.height == 0 {
            return 0.0;
        }
        let (w, h) = (self.width as f64, self.height as f64);
        let span = |a: f64, b: f64, size: f64| {
            let (lo, hi) = ((a * size).floor().max(0.0), (b * size).ceil().min(size));
            if hi - lo < 1.0 {
                let center = ((a + b) / 2.0 * size).floor().clamp(0.0, size - 1.0);
                (center as usize, center as usize + 1)
            } else {
                (lo as usize, hi as usize)
            }
        };
        let ((cx0, cx1), (cy0, cy1)) = (span(x0, x1, w), span(y0, y1, h));
        let at = |x: usize, y: usize| self.sums[y * (self.width + 1) + x];
        let total = at(cx1, cy1) - at(cx0, cy1) - at(cx1, cy0) + at(cx0, cy0);
        total / ((cx1 - cx0) * (cy1 - cy0)) as f64
    }
}

/// Lê o painel da resposta de `GET /api/pmvs/<id>`.
pub fn parse_board(body: &Value) -> Result<Board, String> {
    let dimension = |key: &str| {
        body.get(key)
            .and_then(Value::as_u64)
            .filter(|&size| size > 0 && size <= 4096)
            .map(|size| size as usize)
            .ok_or_else(|| format!("`{key}` missing"))
    };
    let (width, height) = (dimension("widthPixels")?, dimension("heightPixels")?);
    let raw: Vec<f64> = body
        .get("leds")
        .and_then(Value::as_array)
        .ok_or("`leds` missing")?
        .iter()
        .flat_map(|cell| match cell {
            Value::Array(row) => row.iter().map(|led| led.as_f64().unwrap_or(0.0)).collect(),
            other => vec![other.as_f64().unwrap_or(0.0)],
        })
        .collect();
    // 0/1 na matriz monocromática; um painel que mande intensidade vem normalizado pelo maior valor.
    let peak = raw.iter().copied().fold(1.0, f64::max);
    let levels: Vec<f64> = raw.iter().map(|level| (level / peak).clamp(0.0, 1.0)).collect();
    let lit = ["currentForegroundRGB", "defaultForegroundRGB"]
        .iter()
        .find_map(|key| {
            let rgb = body.get(*key)?.as_array()?;
            let channel = |n: usize| rgb.get(n)?.as_u64().map(|c| c.min(255) as u8);
            Some([channel(0)?, channel(1)?, channel(2)?])
        })
        .filter(|rgb| rgb.iter().any(|&c| c > 40))
        .unwrap_or(AMBER);
    let online = body.get("online").and_then(Value::as_bool).unwrap_or(true);
    Ok(Board::new(width, height, &levels, lit, online))
}

struct PmvSettings {
    url: Option<(String, u16, String)>,
    poll: Duration,
}

fn settings() -> &'static PmvSettings {
    static SETTINGS: OnceLock<PmvSettings> = OnceLock::new();
    SETTINGS.get_or_init(|| {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        let url = var("CAMERA_SCENE_PMV_URL").and_then(|text| match split_url(text.trim()) {
            Ok(parts) => Some(parts),
            Err(failure) => {
                eprintln!("pmv: CAMERA_SCENE_PMV_URL ignored: {failure}");
                None
            }
        });
        let poll = var("CAMERA_SCENE_PMV_POLL_S")
            .and_then(|text| text.trim().parse::<f64>().ok())
            .unwrap_or(1.0)
            .clamp(0.2, 60.0);
        PmvSettings {
            url,
            poll: Duration::from_secs_f64(poll),
        }
    })
}

/// `http://host[:porta][/prefixo]` em host, porta e prefixo sem a barra final.
pub fn split_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url.strip_prefix("http://").ok_or("only http:// is supported")?;
    let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().map_err(|_| format!("bad port in {url}"))?),
        None => (authority, 80),
    };
    if host.is_empty() {
        return Err(format!("no host in {url}"));
    }
    let prefix = path.trim_end_matches('/');
    let prefix = if prefix.is_empty() {
        String::new()
    } else {
        format!("/{prefix}")
    };
    Ok((host.to_owned(), port, prefix))
}

/// GET simples em HTTP/1.1 com `Connection: close`; devolve o corpo de uma resposta 200 (com ou sem chunked).
pub fn http_get(host: &str, port: u16, path: &str) -> Result<Vec<u8>, String> {
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|failure| format!("{host}: {failure}"))?
        .next()
        .ok_or_else(|| format!("{host}: no address"))?;
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT).map_err(|failure| failure.to_string())?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .map_err(|failure| failure.to_string())?;
    stream
        .set_write_timeout(Some(TIMEOUT))
        .map_err(|failure| failure.to_string())?;
    let request =
        format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|failure| failure.to_string())?;
    let mut raw = Vec::new();
    stream
        .take(MAX_BODY as u64)
        .read_to_end(&mut raw)
        .map_err(|failure| failure.to_string())?;
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("response without headers")?;
    let head = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    let status = head.split_whitespace().nth(1).unwrap_or("");
    if status != "200" {
        return Err(format!("HTTP {status}"));
    }
    let body = &raw[split + 4..];
    if head.contains("transfer-encoding: chunked") {
        dechunk(body)
    } else {
        Ok(body.to_vec())
    }
}

fn dechunk(mut body: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let line_end = body
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or("truncated chunk")?;
        let size_text = String::from_utf8_lossy(&body[..line_end]);
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| "bad chunk size")?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if body.len() < size {
            return Err("truncated chunk".to_owned());
        }
        out.extend_from_slice(&body[..size]);
        body = body.get(size + 2..).unwrap_or(&[]);
    }
}

type Slot = Arc<Mutex<Option<Arc<Board>>>>;

/// O conteúdo mais recente do PMV `id`; a primeira chamada liga a consulta periódica dele.
pub fn board(id: &str) -> Option<Arc<Board>> {
    let (host, port, prefix) = settings().url.clone()?;
    static SLOTS: OnceLock<Mutex<HashMap<String, Slot>>> = OnceLock::new();
    let slot = {
        let mut slots = SLOTS
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(slot) = slots.get(id) {
            slot.clone()
        } else {
            let slot: Slot = Arc::default();
            slots.insert(id.to_owned(), slot.clone());
            let (feed, owned, poll) = (slot.clone(), id.to_owned(), settings().poll);
            let path = format!("{prefix}/api/pmvs/{}", encode_segment(id));
            let spawned = std::thread::Builder::new()
                .name(format!("pmv-{id}"))
                .spawn(move || poll_board(&host, port, &path, &owned, poll, &feed));
            if let Err(failure) = spawned {
                eprintln!("pmv: cannot start the poller for {id}: {failure}");
            }
            slot
        }
    };
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

fn poll_board(host: &str, port: u16, path: &str, id: &str, poll: Duration, slot: &Slot) {
    let mut failing = false;
    loop {
        let fetched = http_get(host, port, path).and_then(|body| {
            let value: Value = serde_json::from_slice(&body).map_err(|failure| failure.to_string())?;
            parse_board(&value)
        });
        match fetched {
            Ok(board) => {
                if failing {
                    eprintln!("pmv: {id} reachable again");
                }
                failing = false;
                *slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(board));
            }
            Err(failure) => {
                if !failing {
                    eprintln!("pmv: reading {id} from {host}:{port}{path} failed: {failure}");
                }
                failing = true;
            }
        }
        std::thread::sleep(poll);
    }
}

/// Codifica um segmento de caminho (o id do PMV) só com os caracteres seguros sem escape.
fn encode_segment(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::net::TcpListener;

    #[test]
    fn coverage_averages_the_leds_under_the_area() {
        // 4x2: metade esquerda acesa.
        let board = Board::new(4, 2, &[1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0], AMBER, true);
        assert_eq!(board.coverage(0.0, 0.0, 1.0, 1.0), 0.5);
        assert_eq!(board.coverage(0.0, 0.0, 0.5, 1.0), 1.0);
        assert_eq!(board.coverage(0.5, 0.0, 1.0, 1.0), 0.0);
        // Menor que um LED: o LED do centro.
        assert_eq!(board.coverage(0.1, 0.1, 0.12, 0.12), 1.0);
        let off = Board::new(4, 2, &[1.0; 8], AMBER, false);
        assert_eq!(off.coverage(0.0, 0.0, 1.0, 1.0), 0.0);
    }

    #[test]
    fn the_board_is_read_from_the_simulator_payload() {
        let mut leds = vec![0; 200 * 100];
        leds[0] = 1;
        let body =
            json!({"widthPixels": 200, "heightPixels": 100, "leds": leds, "defaultForegroundRGB": [255, 191, 0]});
        let board = parse_board(&body).unwrap();
        assert_eq!(
            (board.width, board.height, board.lit, board.online),
            (200, 100, AMBER, true)
        );
        assert_eq!(board.coverage(0.0, 0.0, 0.005, 0.01), 1.0);
        assert!(parse_board(&json!({"widthPixels": 2})).is_err());
    }

    #[test]
    fn urls_split_into_host_port_and_prefix() {
        assert_eq!(
            split_url("http://pmv-simulator:3700").unwrap(),
            ("pmv-simulator".into(), 3700, String::new())
        );
        assert_eq!(split_url("http://h/base/").unwrap(), ("h".into(), 80, "/base".into()));
        assert!(split_url("https://h").is_err());
    }

    #[test]
    fn http_get_reads_plain_and_chunked_bodies() {
        for (reply, expected) in [
            ("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}", "{}"),
            (
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n[1,\r\n2\r\n2]\r\n0\r\n\r\n",
                "[1,2]",
            ),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0u8; 1024];
                let read = socket.read(&mut request).unwrap();
                assert!(String::from_utf8_lossy(&request[..read]).starts_with("GET /api/pmvs/fleet-001 HTTP/1.1"));
                socket.write_all(reply.as_bytes()).unwrap();
            });
            let body = http_get("127.0.0.1", port, "/api/pmvs/fleet-001").unwrap();
            server.join().unwrap();
            assert_eq!(String::from_utf8(body).unwrap(), expected);
        }
    }

    #[test]
    fn ids_are_escaped_in_the_path() {
        assert_eq!(encode_segment("fleet-001"), "fleet-001");
        assert_eq!(encode_segment("a b/c"), "a%20b%2Fc");
    }
}
