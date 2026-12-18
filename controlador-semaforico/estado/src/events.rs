//! Log de eventos: anel de 1000 entradas, Ids monotônicos, leitura do mais novo para o mais antigo.
//!
//! Os eventos de saúde dos detectores chegam em rajadas a cada 5 s (BEHAVIOR.md §6). Guardar cada rajada custaria
//! memória e um timer por instância; em vez disso elas são virtuais: a quantidade e o conteúdo de cada uma são função do
//! tempo desde o boot, e só os eventos de ações (boot, sessão, rede, gabinete, modo seguro) ficam guardados. Os Ids
//! seguem a ordem do tempo: um evento guardado recebe o Id seguinte a todos os virtuais já ocorridos.

use std::borrow::Cow;

use serde_json::{Value, json};

/// Tamanho do anel.
pub const RING: u32 = 1000;
/// Período das rajadas de saúde dos detectores (`Defines.DetectorData.HealthSnapshot.Period`).
pub const BURST_PERIOD_MS: i64 = 5000;
/// Atraso das recuperações (901) depois das perdas (903) de uma rajada.
const RECOVERY_DELAY_MS: i64 = 1000;
/// Canais que perdem a saúde em cada rajada (r1: S1C1–4, S2C1–3 e S4C3).
const LOST: [(u8, u8); 8] = [(1, 1), (1, 2), (1, 3), (1, 4), (2, 1), (2, 2), (2, 3), (4, 3)];
/// Canais que se recuperam cerca de 1 s depois (r1: varia de 1 a 8; aqui fixo para o Id ser calculável).
const RECOVERED: [(u8, u8); 2] = [(1, 1), (4, 3)];
const PER_BURST: u64 = (LOST.len() + RECOVERED.len()) as u64;

pub const BOOT: u16 = 100;
pub const POWER_LOSS: u16 = 102;
pub const PLAN_ERROR: u16 = 201;
pub const CLOCK_CHANGE_REQUESTED: u16 = 630;
pub const CLOCK_CHANGED: u16 = 631;
pub const NETWORK_UP: u16 = 611;
pub const NETWORK_RECONFIGURED: u16 = 613;
pub const CLOCK_SOURCE: u16 = 632;
pub const SAFE_MODE_ON: u16 = 760;
pub const SAFE_MODE_OFF: u16 = 761;
pub const CABINET_LIGHT_ON: u16 = 843;
pub const CABINET_LIGHT_OFF: u16 = 844;
pub const DETECTOR_RECOVERED: u16 = 901;
pub const DETECTOR_HEALTH_LOST: u16 = 903;

/// Mensagem fixa de um código (texto exato do dispositivo).
pub fn message(code: u16) -> &'static str {
    match code {
        BOOT => "Controlador inicializado.",
        POWER_LOSS => "Controlador desligado por falta de energia.",
        PLAN_ERROR => "Erro ao executar plano: tabela de conflito vazia",
        CLOCK_CHANGE_REQUESTED => "Alteracao da data/hora solicitada.",
        CLOCK_CHANGED => "Nova data/hora registrada.",
        NETWORK_UP => "Conexao de rede restabelecida.",
        612 => "Conexao de rede perdida. Erro: -2",
        NETWORK_RECONFIGURED => "Conexao de rede reconfigurada.",
        CLOCK_SOURCE => "Fonte do relogio alterada para 1.",
        SAFE_MODE_ON => "Modo Seguro: Ativado",
        SAFE_MODE_OFF => "Modo Seguro: Desativado",
        842 => "Gabinete: Porta Fechada",
        CABINET_LIGHT_ON => "Gabinete: Luz Acesa",
        CABINET_LIGHT_OFF => "Gabinete: Luz Apagada",
        _ => "",
    }
}

/// Um evento guardado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: u32,
    pub timestamp: i64,
    pub code: u16,
    pub message: Cow<'static, str>,
}

impl Event {
    fn to_json(&self) -> Value {
        json!({"Id": self.id, "TimestampUTC": self.timestamp, "Code": self.code, "Message": self.message})
    }
}

/// O log de uma instância.
#[derive(Debug, Default)]
pub struct EventLog {
    /// Eventos guardados ainda dentro do anel, por Id crescente.
    stored: Vec<Event>,
    /// Quantos eventos guardados já houve (inclusive os que saíram do anel).
    appended: u32,
}

/// Quantos eventos virtuais ocorreram até `elapsed_ms` depois do boot.
fn virtual_count(elapsed_ms: i64) -> u64 {
    let lost = elapsed_ms.div_euclid(BURST_PERIOD_MS).max(0);
    let recovered = (elapsed_ms - RECOVERY_DELAY_MS).div_euclid(BURST_PERIOD_MS).max(0);
    u64::try_from(lost).unwrap_or(0) * LOST.len() as u64
        + u64::try_from(recovered).unwrap_or(0) * RECOVERED.len() as u64
}

/// O `index`-ésimo evento virtual (a partir de 0), com o boot em `boot_ms` (UTC).
fn virtual_event(id: u32, index: u64, boot_ms: i64) -> Event {
    let burst = i64::try_from(index / PER_BURST).unwrap_or(0) + 1;
    let within = usize::try_from(index % PER_BURST).unwrap_or(0);
    let at = boot_ms + burst * BURST_PERIOD_MS;
    let (code, (slot, channel), at) = if within < LOST.len() {
        (DETECTOR_HEALTH_LOST, LOST[within], at)
    } else {
        (
            DETECTOR_RECOVERED,
            RECOVERED[within - LOST.len()],
            at + RECOVERY_DELAY_MS,
        )
    };
    let text = if code == DETECTOR_HEALTH_LOST {
        "Saúde do detector perdida."
    } else {
        "Detector recuperado."
    };
    Event {
        id,
        timestamp: at.div_euclid(1000),
        code,
        message: Cow::Owned(format!("Slot {slot}, Canal {channel}: {text}")),
    }
}

impl EventLog {
    /// Id do último evento.
    pub fn last_id(&self, elapsed_ms: i64) -> u32 {
        u32::try_from(virtual_count(elapsed_ms))
            .unwrap_or(u32::MAX)
            .saturating_add(self.appended)
    }

    /// Acrescenta um evento agora e devolve o Id dele.
    pub fn append(&mut self, elapsed_ms: i64, timestamp: i64, code: u16, message: Cow<'static, str>) -> u32 {
        let id = self.last_id(elapsed_ms) + 1;
        self.stored.push(Event {
            id,
            timestamp,
            code,
            message,
        });
        self.appended += 1;
        let oldest = id.saturating_sub(RING);
        let gone = self.stored.partition_point(|e| e.id <= oldest);
        if gone > 0 {
            self.stored.drain(..gone);
        }
        id
    }

    /// Acrescenta um evento de mensagem fixa.
    pub fn append_code(&mut self, elapsed_ms: i64, timestamp: i64, code: u16) -> u32 {
        self.append(elapsed_ms, timestamp, code, Cow::Borrowed(message(code)))
    }

    /// O evento `id`, se ainda está no anel.
    fn get(&self, id: u32, last: u32, boot_ms: i64) -> Option<Event> {
        if id == 0 || id > last || id <= last.saturating_sub(RING) {
            return None;
        }
        let at = self.stored.partition_point(|e| e.id < id);
        if let Some(event) = self.stored.get(at).filter(|e| e.id == id) {
            return Some(event.clone());
        }
        // Guardados antes deste Id: os que saíram do anel (todos mais antigos) e os que ainda estão nele.
        let pruned = self.appended - u32::try_from(self.stored.len()).unwrap_or(0);
        let before = u64::from(pruned) + at as u64;
        Some(virtual_event(id, u64::from(id) - 1 - before, boot_ms))
    }

    /// `GET /Events/{offset}/{count}`: do mais novo para o mais antigo, pulando `offset`.
    pub fn page(&self, elapsed_ms: i64, boot_ms: i64, offset: u32, count: u32) -> Value {
        let last = self.last_id(elapsed_ms);
        let first = last.saturating_sub(offset);
        let count = count.min(RING);
        let list: Vec<Value> = (0..count)
            .map_while(|k| first.checked_sub(k).and_then(|id| self.get(id, last, boot_ms)))
            .map(|e| e.to_json())
            .collect();
        Value::Array(list)
    }

    /// Eventos guardados (para testes e medição).
    pub fn stored_len(&self) -> usize {
        self.stored.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOT_MS: i64 = 1_797_598_666_000;

    fn booted() -> EventLog {
        let mut log = EventLog::default();
        for code in [CLOCK_SOURCE, POWER_LOSS, BOOT] {
            log.append_code(0, BOOT_MS / 1000, code);
        }
        log
    }

    #[test]
    fn given_boot_when_reading_then_burst_order_is_newest_first() {
        // BEHAVIOR.md §6: boot = {632, 102}, 100, e 611 cerca de 1 s depois (r2#53).
        let mut log = booted();
        log.append_code(1000, BOOT_MS / 1000 + 1, NETWORK_UP);
        let page = log.page(1500, BOOT_MS, 0, 20);
        let codes: Vec<u64> = page
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["Code"].as_u64().unwrap())
            .collect();
        assert_eq!(codes, vec![611, 100, 102, 632]);
        assert_eq!(page[0]["Id"], 4);
        assert_eq!(page[0]["Message"], "Conexao de rede restabelecida.");
    }

    #[test]
    fn given_time_passing_when_reading_last_then_health_bursts_add_ten_per_period() {
        // r1: 8–16 eventos de saúde a cada 5 s (903 por canal, depois 901).
        let log = booted();
        assert_eq!(log.last_id(4_999), 3);
        assert_eq!(log.last_id(5_000), 3 + 8);
        assert_eq!(log.last_id(6_000), 3 + 10);
        assert_eq!(log.last_id(60_000), 3 + 12 * 8 + 11 * 2);
        let page = log.page(6_000, BOOT_MS, 0, 3);
        assert_eq!(page[0]["Code"], 901);
        assert_eq!(page[0]["Message"], "Slot 4, Canal 3: Detector recuperado.");
        assert_eq!(page[2]["Code"], 903);
        assert_eq!(page[2]["Message"], "Slot 4, Canal 3: Saúde do detector perdida.");
        assert_eq!(page[2]["TimestampUTC"], BOOT_MS / 1000 + 5);
    }

    #[test]
    fn given_stored_event_between_bursts_when_paging_then_ids_follow_time() {
        let mut log = booted();
        let id = log.append_code(7_000, BOOT_MS / 1000 + 7, CABINET_LIGHT_ON);
        assert_eq!(id, 3 + 10 + 1);
        let page = log.page(10_000, BOOT_MS, 0, 30);
        let list = page.as_array().unwrap();
        // Ids contíguos, do mais novo para o mais antigo.
        for pair in list.windows(2) {
            assert_eq!(pair[0]["Id"].as_u64().unwrap(), pair[1]["Id"].as_u64().unwrap() + 1);
        }
        let light = list.iter().find(|e| e["Code"] == 843).unwrap();
        assert_eq!(light["Id"], 14);
        assert_eq!(list[0]["Id"], 14 + 8);
        assert_eq!(list.last().unwrap()["Id"], 1);
    }

    #[test]
    fn given_more_than_ring_when_reading_then_only_last_thousand_remain() {
        let mut log = booted();
        let elapsed = 3_600_000;
        log.append_code(elapsed, 0, CABINET_LIGHT_OFF);
        let last = log.last_id(elapsed);
        assert!(last > RING);
        let page = log.page(elapsed, BOOT_MS, 0, 2000);
        assert_eq!(page.as_array().unwrap().len(), RING as usize);
        assert_eq!(page[999]["Id"], last - 999);
        // O boot saiu do anel e da memória.
        assert_eq!(log.stored_len(), 1);
        assert_eq!(log.page(elapsed, BOOT_MS, RING, 20), Value::Array(vec![]));
    }
}
