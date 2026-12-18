//! Reprodução da corrida r4 (motor livre) contra o modelo: cada escrita da corrida entra no modelo no seu instante, e
//! cada leitura de `/SignalGroupsStates` e `/RealTime/1` é comparada com a resposta gravada.
//!
//! A gravação fica fora do repositório. O caminho vem de `CONTROLLER_REPLAY_JSONL`; sem ele, o teste procura a cópia
//! local ao lado do repositório e, se não houver, termina sem comparar nada.
//!
//! Uma divergência conta como "de fronteira" quando o modelo dá a cor gravada 0,25 s antes ou depois (a incerteza de
//! amostragem da corrida, BEHAVIOR.md §2.3); o que sobra são divergências reais.

use std::collections::BTreeMap;
use std::path::PathBuf;

use controlador_semaforico::device::{Device, InstanceIdentity, Outcome};
use controlador_semaforico::frame::{self, Parse};
use controlador_semaforico::{BASELINE, RECORDING, load_baseline};
use serde_json::Value;

/// Boot do dispositivo na r4, no relógio do dispositivo: o evento 100 está no segundo …0823. A fração (0,45 s) é o
/// único parâmetro ajustado: ela põe a primeira partida (boot + 14,5 s) em …0837,95, dentro da janela observada
/// (…0837,73 a …0837,93 no relógio do dispositivo, ±0,1 s), e o começo do ciclo 6 em …0996,05 (d = 18, medido).
const BOOT: i64 = 1_797_600_823_450;
/// O relógio do dispositivo anda atrás do host: `UTCTimestamp` limita o atraso a 0,06–0,16 s nas amostras de começo de
/// ciclo. O modelo roda no relógio do dispositivo.
const CLOCK_LAG_MS: i64 = 100;
/// Meia janela da incerteza de amostragem.
const JITTER_MS: i64 = 250;

fn source() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("CONTROLLER_REPLAY_JSONL") {
        return Some(PathBuf::from(path));
    }
    let local = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../Camazotz/targets/target-01/behavior/runs/r4/behavior.jsonl");
    local.exists().then_some(local)
}

/// Epoch (ms) de `AAAA-MM-DDTHH:MM:SS.mmmZ`.
fn epoch_ms(iso: &str) -> i64 {
    let n = |a: usize, b: usize| iso[a..b].parse::<i64>().unwrap();
    let (y, m, d) = (n(0, 4), n(5, 7), n(8, 10));
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let millis = iso.get(20..23).map_or(0, |s| s.parse::<i64>().unwrap_or(0));
    ((days * 24 + n(11, 13)) * 60 + n(14, 16)) * 60_000 + n(17, 19) * 1000 + millis
}

fn call(device: &Device, instance: usize, t: i64, method: &str, url: &str, body: &[u8]) -> Value {
    let req = frame::request(b"aa", method, url, "0", "0", body);
    let raw = match device.handle(instance, 1, &req, &[], t) {
        Outcome::Reply(raw) | Outcome::ReplyThenDrop(raw) => raw,
        Outcome::Wait => panic!("no reply to {url}"),
    };
    let Parse::Complete(reply, _) = frame::parse(&raw) else {
        panic!("bad frame");
    };
    serde_json::from_slice(reply.body).unwrap_or(Value::Null)
}

/// Cor dos grupos 1 e 2: R, Y, G, `-` (apagado).
fn colours(groups: &Value) -> String {
    groups
        .as_array()
        .unwrap()
        .iter()
        .take(2)
        .map(|g| {
            let d: Vec<bool> = g["DesiredState"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b.as_bool().unwrap())
                .collect();
            match d.as_slice() {
                [true, false, false, false] => 'R',
                [false, true, false, false] => 'Y',
                [false, false, true, false] => 'G',
                _ => '-',
            }
        })
        .collect()
}

#[derive(Default, Debug)]
struct Tally {
    samples: u32,
    boundary: u32,
    /// Dentro de um ciclo corretivo cujo `d` o modelo e o dispositivo arredondaram para segundos vizinhos.
    sync_second: u32,
    real: u32,
    first_real: Vec<String>,
}

#[test]
fn given_r4_writes_when_replayed_then_colours_match_the_recording_away_from_boundaries() {
    let Some(path) = source() else {
        eprintln!("replay: recording not found; set CONTROLLER_REPLAY_JSONL to run it");
        return;
    };
    let text = std::fs::read_to_string(&path).expect("recording");
    let base = load_baseline(BASELINE, RECORDING).expect("baseline");
    let ids: Vec<InstanceIdentity> = (1..=3)
        .map(|i| InstanceIdentity {
            serial: Some(format!("SIM000000{i}").into()),
            mac: [0x02, 0, 0, 0, 0, i],
        })
        .collect();
    // Instância 1 lida no instante da amostra; 2 e 3 lidas 0,25 s antes e depois (sondas da fronteira).
    let device = Device::new(base, ids, 3, BOOT);
    let mut colour: BTreeMap<String, Tally> = BTreeMap::new();
    let mut counters: BTreeMap<String, Tally> = BTreeMap::new();
    // Modo gravado do VC1 (a leitura de State vem logo depois das outras duas em cada amostra de 200 ms). As cores só
    // são comparadas em `Mode 6`: o pisca tem fase livre desde o boot, sem relação com o relógio (§2.5).
    let mut modes: Vec<(i64, i64)> = Vec::new();
    for line in text.lines() {
        let rec: Value = serde_json::from_str(line).expect("json line");
        if rec["path"] == "/VirtualControllers/1/State" {
            let t = epoch_ms(rec["t0"].as_str().unwrap());
            modes.push((t, rec["body"]["Mode"].as_i64().unwrap_or(0)));
        }
    }
    let mode_at = |t: i64| {
        let i = modes.partition_point(|(at, _)| *at <= t);
        modes.get(i).map_or(0, |m| m.1)
    };
    let mut sync_second = false;
    for line in text.lines() {
        let rec: Value = serde_json::from_str(line).expect("json line");
        let phase = rec["phase"].as_str().unwrap_or("").to_owned();
        let t = epoch_ms(rec["t0"].as_str().unwrap()) + rec["ms"].as_i64().unwrap_or(0) / 2 - CLOCK_LAG_MS;
        let path = rec["path"].as_str().unwrap();
        let method = rec["method"].as_str().unwrap();
        if method != "GET" {
            let code = match method {
                "PUT" => "002",
                "POST" => "001",
                _ => "003",
            };
            let body = serde_json::to_vec(&rec["req"]).unwrap();
            for instance in 1..=3 {
                call(&device, instance, t, code, path, &body);
            }
            continue;
        }
        let watched = path == "/SignalGroupsStates" || path == "/RealTime/1";
        if !watched || !phase.starts_with("engine2:") {
            continue;
        }
        let at = call(&device, 1, t, "000", path, b"");
        let before = call(&device, 2, t - JITTER_MS, "000", path, b"");
        let after = call(&device, 3, t + JITTER_MS, "000", path, b"");
        if path == "/SignalGroupsStates" && mode_at(t) != 6 {
            continue;
        }
        let seen = &rec["body"];
        if path == "/RealTime/1" {
            // O começo de ciclo cai a ±0,15 s de um segundo inteiro; quando modelo e dispositivo caem em segundos
            // vizinhos, o `d` difere de 1 s, o `OffsetError` de 10 e as fronteiras do ciclo corretivo de 1 s.
            let same = at["CycleCounter"] == seen["CycleCounter"] && at["CurrentPlanId"] == seen["CurrentPlanId"];
            let gap = at["OffsetError"].as_i64().unwrap_or(0) - seen["OffsetError"].as_i64().unwrap_or(0);
            sync_second = same && gap.abs() == 10;
        }
        let (table, key) = if path == "/SignalGroupsStates" {
            let f: fn(&Value) -> String = colours;
            (&mut colour, f)
        } else {
            let f: fn(&Value) -> String = |rt| {
                format!(
                    "plan {} cc {} oe {} coord {}",
                    rt["CurrentPlanId"], rt["CycleCounter"], rt["OffsetError"], rt["Coordinated"]
                )
            };
            (&mut counters, f)
        };
        let tally = table.entry(phase.clone()).or_default();
        tally.samples += 1;
        let want = key(seen);
        if key(&at) == want {
            continue;
        }
        if key(&before) == want || key(&after) == want {
            tally.boundary += 1;
        } else if sync_second {
            tally.sync_second += 1;
        } else {
            tally.real += 1;
            if tally.first_real.len() < 3 {
                tally.first_real.push(format!(
                    "seq {} t {:.2}: model {} / recorded {}",
                    rec["seq"],
                    t as f64 / 1000.0,
                    key(&at),
                    want
                ));
            }
        }
    }
    eprintln!("phase | colour: samples, boundary, sync-second, real | counters: samples, boundary, sync-second, real");
    let mut total = [0; 4];
    let mut checked_real = 0;
    for (phase, c) in &colour {
        let r = counters
            .get(phase)
            .map_or([0; 4], |r| [r.samples, r.boundary, r.sync_second, r.real]);
        eprintln!(
            "{phase} | {} {} {} {} | {} {} {} {} | {:?} {:?}",
            c.samples,
            c.boundary,
            c.sync_second,
            c.real,
            r[0],
            r[1],
            r[2],
            r[3],
            c.first_real,
            counters.get(phase).map(|r| &r.first_real)
        );
        for (slot, v) in total.iter_mut().zip([c.samples, c.boundary, c.sync_second, c.real]) {
            *slot += v;
        }
        // Divergências conhecidas (REPORT-B.md): o esticamento do setpoint e a demanda de emergência, cuja fonte não é
        // conhecida (o modelo gera episódios próprios); depois da emergência, o resto da corrida herda a fase.
        let known = ["setpoint", "emergency", "clock"].iter().any(|k| phase.contains(k));
        if !known {
            checked_real += c.real;
        }
    }
    eprintln!(
        "total colour samples {} boundary {} sync-second {} real {}",
        total[0], total[1], total[2], total[3]
    );
    let free = colour.get("engine2:free1").expect("free-running window");
    assert!(free.samples > 500);
    assert_eq!(free.real, 0, "free-running window: {:?}", free.first_real);
    assert_eq!(checked_real, 0, "colour mismatches outside the known divergences");
}
