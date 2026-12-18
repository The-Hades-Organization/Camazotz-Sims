//! Estado de cada controlador em `--state-dir` (v0.4.1-dev): um arquivo JSON por serial, lido no primeiro pedido da
//! instância e regravado depois de cada pedido que mudou algo.
//!
//! Vai para o arquivo só o que a instância tem de próprio: os documentos que ela escreveu (a linha de base continua
//! compartilhada), o anel de eventos com o último Id e a contabilidade das fontes do relógio. O motor não é guardado:
//! depois de um reinício o controlador refaz o boot e a partida, como o dispositivo (BEHAVIOR.md §2.2: `CycleCounter`
//! recomeça em 1 depois de um reboot).

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::device::Instance;
use crate::events::Event;

/// Identifica o formato do arquivo (os da v0.4.1-dev, `controller-<serial>.json`, têm outro nome e não são lidos).
const FORMAT: &str = "controlador-semaforico/state-1";

/// Arquivo de estado de uma serial: `controller-<serial>.state.json`, só com os caracteres alfanuméricos da serial.
pub fn state_file(dir: &Path, serial: &str) -> PathBuf {
    let safe: String = serial.chars().filter(char::is_ascii_alphanumeric).collect();
    dir.join(format!("controller-{safe}.state.json"))
}

/// Marca do que pode mudar no arquivo: escritas de documento, eventos guardados e escritas de fonte do relógio.
pub fn mark(inst: &Instance) -> (u64, u32, u32) {
    (inst.store.generation(), inst.events.appended(), inst.clock.writes())
}

/// O conteúdo do arquivo.
pub fn snapshot(inst: &Instance, serial: &str, elapsed_ms: i64, boot_ms: i64) -> Value {
    let mut docs = Map::new();
    for (path, value) in inst.store.entries() {
        docs.insert(path.to_owned(), value.cloned().unwrap_or(Value::Null));
    }
    let (events, last) = inst.events.snapshot(elapsed_ms, boot_ms);
    let events: Vec<Value> = events
        .iter()
        .map(|e| json!([e.id, e.timestamp, e.code, e.message]))
        .collect();
    json!({
        "format": FORMAT,
        "serial": serial,
        "docs": docs,
        "events": {"last": last, "list": events},
        "clock": inst.clock.snapshot(),
    })
}

/// Retoma o que [`snapshot`] gravou. `false` se o arquivo não é deste formato (nada muda).
pub fn restore(inst: &mut Instance, value: &Value) -> bool {
    if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return false;
    }
    if let Some(docs) = value.get("docs").and_then(Value::as_object) {
        for (path, doc) in docs {
            if doc.is_null() {
                inst.store.delete(path);
            } else {
                inst.store.put(path, doc.clone());
            }
        }
    }
    if let Some(events) = value.get("events") {
        let last = events
            .get("last")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        let list: Vec<Event> = events
            .get("list")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(event_of).collect())
            .unwrap_or_default();
        inst.events.restore(list, last);
    }
    if let Some(clock) = value.get("clock") {
        inst.clock.restore(clock);
    }
    true
}

fn event_of(value: &Value) -> Option<Event> {
    let item = value.as_array()?;
    Some(Event {
        id: u32::try_from(item.first()?.as_u64()?).ok()?,
        timestamp: item.get(1)?.as_i64()?,
        code: u16::try_from(item.get(2)?.as_u64()?).ok()?,
        message: Cow::Owned(item.get(3)?.as_str()?.to_owned()),
    })
}

/// Lê o arquivo; `None` se não existe ou não é JSON.
pub fn load(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Grava por renomeação (o arquivo nunca fica pela metade).
pub fn save(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_vec(value).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}
