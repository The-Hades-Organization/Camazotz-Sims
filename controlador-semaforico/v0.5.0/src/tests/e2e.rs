//! Ponta a ponta: o simulador do Camazotz com os ganchos do modelo, atendendo por TCP como o dispositivo atende.

use std::sync::Arc;
use std::time::Duration;

use camazotz_sim::cli::{SimulateOptions, Source, Sources, run};
use clap::Parser;
use controlador_semaforico::device::Device;
use controlador_semaforico::frame::{self, Parse};
use controlador_semaforico::hooks::{DeviceHooks, now_ms};
use controlador_semaforico::{BASELINE, RECORDING, SPEC, identities, load_baseline};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Parser)]
struct Args {
    #[command(flatten)]
    options: SimulateOptions,
}

async fn start(extra: &[&str]) -> u16 {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let listen = format!("127.0.0.1:{port}");
    let mut argv = vec!["sim", "--listen", &listen, "--log", "/dev/null", "--timing", "none"];
    argv.extend_from_slice(extra);
    let args = Args::parse_from(argv);
    let (ids, count) = identities(&args.options, &[]).unwrap();
    let device = Device::new(load_baseline(BASELINE, RECORDING).unwrap(), ids, count, now_ms());
    let hooks = Arc::new(DeviceHooks::new(device));
    // O futuro do simulador é grande: roda numa thread própria com pilha folgada, como no `main` do executável.
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let sources = Sources {
                spec: Source::Embedded(SPEC),
                recording: Source::Embedded(RECORDING),
                manifest: None,
            };
            let _ = runtime.block_on(run(&sources, &args.options, Some(hooks)));
        })
        .unwrap();
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return port;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("simulator did not start");
}

struct Conn {
    stream: TcpStream,
    buf: Vec<u8>,
    ack: u8,
}

impl Conn {
    async fn open(port: u16) -> Self {
        Self {
            stream: TcpStream::connect(("127.0.0.1", port)).await.unwrap(),
            buf: Vec::new(),
            ack: 0,
        }
    }

    async fn read_frame(&mut self) -> Option<Vec<u8>> {
        loop {
            if let Parse::Complete(_, len) = frame::parse(&self.buf) {
                return Some(self.buf.drain(..len).collect());
            }
            let mut chunk = [0u8; 65536];
            let n = tokio::time::timeout(Duration::from_secs(3), self.stream.read(&mut chunk))
                .await
                .ok()?
                .ok()?;
            if n == 0 {
                return None;
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }

    fn next_ack(&mut self) -> [u8; 2] {
        self.ack += 1;
        [b'A' + self.ack / 26, b'a' + self.ack % 26]
    }

    async fn send(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).await.unwrap();
    }

    async fn call(&mut self, method: &str, url: &str, login: &str, body: Option<Value>) -> Option<(Vec<u8>, Value)> {
        let body = body.map(|b| serde_json::to_vec(&b).unwrap()).unwrap_or_default();
        let ack = self.next_ack();
        let req = frame::request(&ack, method, url, login, login, &body);
        self.send(&req).await;
        let raw = self.read_frame().await?;
        let Parse::Complete(reply, _) = frame::parse(&raw) else {
            unreachable!()
        };
        assert_eq!(reply.ack, ack, "ackId echoed");
        let value = serde_json::from_slice(reply.body).unwrap_or(Value::Null);
        Some((raw, value))
    }
}

/// Roda `body` numa thread de pilha folgada: o parser de opções e o simulador, em debug, passam dos 2 MiB da thread
/// de teste.
fn big_stack(body: impl std::future::Future<Output = ()> + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_stack_size(16 * 1024 * 1024)
                .enable_all()
                .build()
                .unwrap()
                .block_on(body);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn given_running_simulator_when_central_talks_then_model_answers_and_persists() {
    big_stack(scenario());
}

async fn scenario() {
    let port = start(&[]).await;
    let mut c = Conn::open(port).await;
    // Aperto de mão com credenciais vazias: o serial é o fictício que o simulador derivou.
    let (raw, device) = c.call("000", "/Device", "", None).await.expect("/Device");
    let serial = device["Serial"].as_str().unwrap().to_owned();
    assert!(!serial.is_empty());
    assert_eq!(&raw[7..7 + serial.len()], serial.as_bytes());
    assert_eq!(device["Model"].as_str().unwrap().len(), 20);

    // Escrita e leitura de volta, por um caminho que a gravação nunca viu escrito.
    let (_, mut startup) = c
        .call("000", "/CriticalConfig/StartupSequence", "0", None)
        .await
        .unwrap();
    startup["AllRedTime"] = json!(51);
    let (_, ok) = c
        .call("002", "/CriticalConfig/StartupSequence", "0", Some(startup))
        .await
        .unwrap();
    assert_eq!(ok["statusCode"], 200);
    let (_, after) = c
        .call("000", "/CriticalConfig/StartupSequence", "0", None)
        .await
        .unwrap();
    assert_eq!(after["AllRedTime"], 51);

    // POST (tipo 001, que a especificação não conhece) chega por answer_unknown.
    let (_, group) = c.call("000", "/DetectorGroups/1", "0", None).await.unwrap();
    let (_, created) = c
        .call("001", "/DetectorGroups", "0", Some(group))
        .await
        .expect("POST answered");
    assert_eq!(created["id"], 5);
    let (_, deleted) = c
        .call("003", "/DetectorGroups/5", "0", None)
        .await
        .expect("DELETE answered");
    assert_eq!(deleted["statusCode"], 200);

    // Um quadro partido em duas escritas TCP.
    let ack = c.next_ack();
    let req = frame::request(&ack, "000", "/GPS", "0", "0", b"");
    c.send(&req[..20]).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    c.send(&req[20..]).await;
    let raw = c.read_frame().await.expect("split frame answered");
    assert!(String::from_utf8_lossy(&raw).contains("\"Latitude\":-10000000"));

    // PUT /Network: responde, e o próximo pedido fecha a conexão.
    let (_, network) = c.call("000", "/Network", "0", None).await.unwrap();
    let (_, ok) = c.call("002", "/Network", "0", Some(network)).await.unwrap();
    assert_eq!(ok["statusCode"], 200);
    assert!(
        c.call("000", "/GPS", "0", None).await.is_none(),
        "session must drop after PUT /Network"
    );

    // Uma conexão nova é uma sessão nova da mesma instância: o estado continua lá, e o 611 foi registrado.
    let mut c = Conn::open(port).await;
    let (_, after) = c
        .call("000", "/CriticalConfig/StartupSequence", "0", None)
        .await
        .unwrap();
    assert_eq!(after["AllRedTime"], 51);
    let (_, events) = c.call("000", "/Events/0/2", "0", None).await.unwrap();
    assert_eq!(events[0]["Code"], 611);
    assert_eq!(events[1]["Code"], 613);
}
