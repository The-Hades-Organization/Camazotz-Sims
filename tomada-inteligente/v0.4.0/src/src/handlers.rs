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

    /// Antes da resposta ao pedido `to_device.op_0x90`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 2 bytes), `field_01` (offset 2, 2 bytes), `field_02` (offset 4, 2 bytes), `field_03` (offset 6, 2 bytes), `field_04` (offset 8, 1 byte), `field_05` (offset 9, 1 byte), `field_06` (offset 10, 1 byte), `field_07` (offset 11, 21 bytes), `field_08` (offset 82, 1 byte).
    fn to_device_op_0x90_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.op_0x80`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 2 bytes), `field_01` (offset 2, 2 bytes), `field_02` (offset 4, 2 bytes), `field_03` (offset 6, 4 bytes), `field_04` (offset 10, 1 byte), `field_05` (offset 11, 21 bytes), `field_06` (offset 219, 1 byte).
    fn to_device_op_0x80_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.op_0xc0`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 2 bytes), `field_01` (offset 2, 2 bytes), `field_02` (offset 4, 6 bytes), `field_03` (offset 10, 1 byte), `field_04` (offset 11, 11 bytes), `field_05` (offset 22, 3 bytes), `field_06` (offset 25, 1 byte), `field_07` (offset 26, 1 byte), `field_08` (offset 30, 2 bytes).
    fn to_device_op_0xc0_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.op_0xa0`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 2 bytes), `field_01` (offset 2, 2 bytes), `field_02` (offset 4, 6 bytes), `field_03` (offset 10, 1 byte), `field_04` (offset 11, 24 bytes).
    fn to_device_op_0xa0_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}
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
            "from_device.op_0x90" => self.0.to_device_op_0x90_respond(call, edit),
            "from_device.op_0x80" => self.0.to_device_op_0x80_respond(call, edit),
            "from_device.op_0xc0" => self.0.to_device_op_0xc0_respond(call, edit),
            "from_device.op_0xa0" => self.0.to_device_op_0xa0_respond(call, edit),
            _ => {}
        }
    }

    fn on_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            _ => {}
        }
    }
}
