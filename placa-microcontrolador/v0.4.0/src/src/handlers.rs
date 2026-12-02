//! Gerado pelo Camazotz a partir da especificação: NÃO edite (é reescrito a cada `emit simulator`).
//! O comportamento próprio do dispositivo fica no arquivo de ganchos do usuário, que implementa [`Handlers`].

#![allow(unused_variables, dead_code)]

use camazotz_sim::{Call, Hooks, ReplyEdit, SessionClosed, SessionOpened, WriteDecision};

/// Um método por tipo de pedido (e por mensagem espontânea) da especificação; todos têm implementação padrão,
/// que não muda nada ou, numa resposta compartilhada, chama o método do primeiro pedido dela.
pub trait Handlers: Send + Sync {
    /// A sessão abriu.
    fn session_opened(&self, opened: SessionOpened) {}

    /// A sessão fechou.
    fn session_closed(&self, closed: SessionClosed<'_>) {}

    /// Antes da resposta ao pedido `to_device.op_0xf0`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 1 byte), `field_02` (offset 122, 1 byte).
    fn to_device_op_0xf0_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes de enviar a mensagem espontânea `from_device.op_0xf0`. Campos: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 1 byte), `field_02` (offset 194, 1 byte).
    fn from_device_op_0xf0_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes de enviar a mensagem espontânea `from_device.op_0x90`. Campos: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 2 bytes).
    fn from_device_op_0x90_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}
}

/// Liga um [`Handlers`] aos ganchos do simulador, despachando pelo `id` do tipo da mensagem.
pub struct Dispatch<H>(H);

impl<H: Handlers> Dispatch<H> {
    pub fn new(handlers: H) -> Self {
        Self(handlers)
    }
}

impl<H: Handlers> Hooks for Dispatch<H> {
    fn session_opened(&self, opened: SessionOpened) {
        self.0.session_opened(opened);
    }

    fn session_closed(&self, closed: SessionClosed<'_>) {
        self.0.session_closed(closed);
    }

    fn on_write(&self, call: &Call<'_>) -> WriteDecision {
        match call.message_type {
            _ => WriteDecision::Accept,
        }
    }

    fn before_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            "from_device.op_0xf0" => self.0.to_device_op_0xf0_respond(call, edit),
            _ => {}
        }
    }

    fn on_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            "from_device.op_0xf0" => self.0.from_device_op_0xf0_spontaneous(call, edit),
            "from_device.op_0x90" => self.0.from_device_op_0x90_spontaneous(call, edit),
            _ => {}
        }
    }
}
