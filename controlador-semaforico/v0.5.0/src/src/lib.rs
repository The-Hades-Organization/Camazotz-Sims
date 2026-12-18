//! Modelo com estado de um controlador semafórico: cada pedido é lido, respondido a partir do estado da instância, e as
//! escritas persistem. O simulador do Camazotz cuida do transporte; os ganchos ([`hooks::DeviceHooks`]) entregam cada
//! quadro ao [`device::Device`].

pub mod api;
pub mod clock;
pub mod config;
pub mod device;
pub mod dynamic;
pub mod engine;
pub mod events;
pub mod frame;
pub mod hooks;
pub mod persist;
pub mod store;
pub mod traffic;

use camazotz_sim::Identity;
use camazotz_sim::cli::SimulateOptions;
use serde_json::Value;

use crate::device::InstanceIdentity;
use crate::store::Baseline;

/// A especificação embutida.
pub const SPEC: &str = include_str!("../spec.json");
/// Documentos iniciais (gerados por `tools/make_baseline.py`).
pub const BASELINE: &str = include_str!("../baseline.json");
/// A gravação embutida: dela sai o modelo do dispositivo, que a linha de base não carrega.
pub const RECORDING: &str = include_str!("../recording.jsonl");

/// Lê a linha de base e preenche `/Device.Model` com o valor da resposta a `/Device` em `recording` (JSON lines com
/// `direction` e `hex`).
pub fn load_baseline(baseline: &str, recording: &str) -> Result<Baseline, String> {
    let mut base = Baseline::parse(baseline)?;
    if let Some(model) = model_from_recording(recording)
        && let Some(mut device) = base.get("/Device").map(|doc| doc.value.clone())
    {
        if let Some(object) = device.as_object_mut() {
            object.insert("Model".to_owned(), Value::String(model));
        }
        base.set("/Device", device);
    }
    Ok(base)
}

fn model_from_recording(recording: &str) -> Option<String> {
    recording.lines().find_map(|line| {
        let row: Value = serde_json::from_str(line).ok()?;
        if row.get("direction")?.as_str()? != "device_to_client" {
            return None;
        }
        let bytes = decode_hex(row.get("hex")?.as_str()?)?;
        let frame::Parse::Complete(reply, _) = frame::parse(&bytes) else {
            return None;
        };
        if reply.url != b"/Device" {
            return None;
        }
        let body: Value = serde_json::from_slice(reply.body).ok()?;
        Some(body.get("Model")?.as_str()?.to_owned())
    })
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    bytes
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// As identidades das instâncias, pelas mesmas regras do simulador (`--serial`/`--mac`, `--identity-file`,
/// `--identity-seed`). Um serial não dado fica `None`: o modelo usa o que o simulador pôs no rascunho.
///
/// `serials` (`CTL_SERIALS`) troca o serial de cada instância, na ordem; um só vale para todas.
pub fn identities(options: &SimulateOptions, serials: &[String]) -> Result<(Vec<InstanceIdentity>, usize), String> {
    let seed = options.identity_seed;
    let count = options.instances.map_or(1, usize::from);
    let list: Vec<Identity> = if let Some(path) = &options.identity_file {
        let text = std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
        Identity::from_json(&text, seed).map_err(|err| format!("{}: {err}", path.display()))?
    } else if options.serial.is_some() || options.mac.is_some() {
        let one = Identity::explicit(options.serial.as_deref(), options.mac.as_deref(), seed, 0)
            .map_err(|err| err.to_string())?;
        vec![one; count]
    } else {
        (0..count).map(|index| Identity::derived(seed, index)).collect()
    };
    let count = count.max(list.len());
    let mut list: Vec<InstanceIdentity> = list
        .iter()
        .map(|identity| InstanceIdentity {
            serial: identity
                .serial()
                .and_then(|s| std::str::from_utf8(s).ok())
                .map(Into::into),
            mac: identity.mac(),
        })
        .collect();
    if !serials.is_empty() {
        while list.len() < count {
            let index = list.len();
            list.push(InstanceIdentity {
                serial: None,
                mac: Identity::derived(seed, index).mac(),
            });
        }
        for (index, identity) in list.iter_mut().enumerate() {
            let serial = if serials.len() == 1 {
                serials.first()
            } else {
                serials.get(index)
            };
            if let Some(serial) = serial {
                identity.serial = Some(serial.as_str().into());
            }
        }
    }
    Ok((list, count))
}
