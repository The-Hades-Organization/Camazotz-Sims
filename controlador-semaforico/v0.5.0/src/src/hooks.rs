//! O comportamento próprio do dispositivo. Este arquivo é seu: `emit simulator` não o sobrescreve.
//!
//! Todo pedido vai para o modelo do dispositivo ([`Device`]): o rascunho montado por replay só serve para saber o serial
//! que o simulador escolheu para a instância. Pedidos de tipo que a especificação não conhece (POST `001`, DELETE `003`)
//! chegam por [`Hooks::answer_unknown`] e seguem o mesmo caminho.

use std::time::{SystemTime, UNIX_EPOCH};

use camazotz_sim::{
    Call, ConnectionUpgrade, HookReply, Hooks, ReplyEdit, UpgradeReply, UpgradedConnection, WriteDecision,
};

use crate::device::{Device, Outcome};

/// Nome do tipo das respostas montadas pelo modelo, no log do simulador.
const REPLY_TYPE: &str = "from_device.state";

/// Os ganchos que ligam o simulador ao modelo do dispositivo.
pub struct DeviceHooks {
    device: Device,
}

impl DeviceHooks {
    pub fn new(device: Device) -> Self {
        Self { device }
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    fn handle(&self, call: &Call<'_>) -> Outcome {
        self.device.handle(
            call.instance.unwrap_or(1),
            call.session,
            call.request,
            call.draft,
            now_ms(),
        )
    }
}

/// Relógio do host em ms desde a época.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Depois de `PUT /Network` o dispositivo derruba a sessão. A API de ganchos só fecha uma conexão quando chegam bytes
/// depois da troca de protocolo: o próximo pedido do lado central fecha a conexão sem resposta (no dispositivo real esse
/// pedido também se perde e expira), e o simulador volta a discar.
struct DropSession;

impl UpgradedConnection for DropSession {
    fn on_bytes(&mut self, input: &mut Vec<u8>) -> UpgradeReply {
        input.clear();
        UpgradeReply::close(Vec::new())
    }
}

fn drop_session() -> ConnectionUpgrade {
    ConnectionUpgrade::new("network-reconfigured", DropSession)
}

impl Hooks for DeviceHooks {
    fn on_write(&self, _call: &Call<'_>) -> WriteDecision {
        // A escrita é decidida (e guardada) pelo modelo na resposta.
        WriteDecision::Accept
    }

    fn before_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match self.handle(call) {
            Outcome::Reply(bytes) => {
                edit.replace_all(bytes);
            }
            Outcome::ReplyThenDrop(bytes) => {
                edit.replace_all(bytes).upgrade_connection(drop_session());
            }
            Outcome::Wait => {
                edit.suppress();
            }
        }
    }

    fn answer_unknown(&self, call: &Call<'_>) -> Option<HookReply> {
        match self.handle(call) {
            Outcome::Reply(bytes) => Some(HookReply::new(REPLY_TYPE, bytes)),
            Outcome::ReplyThenDrop(bytes) => Some(HookReply::new(REPLY_TYPE, bytes).upgrading(drop_session())),
            Outcome::Wait => None,
        }
    }
}
