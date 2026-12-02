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

    /// Antes da resposta ao pedido `to_device.t01`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 48 bytes).
    fn to_device_t01_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.t02`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 49 bytes).
    fn to_device_t02_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_t01_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.t03`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 49 bytes).
    fn to_device_t03_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.t04`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 51 bytes).
    fn to_device_t04_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_t01_respond(call, edit)
    }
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
            "from_device.t05" => self.0.to_device_t03_respond(call, edit),
            "from_device.t01" => match call.request_type() {
                Some("to_device.t02") => self.0.to_device_t02_respond(call, edit),
                Some("to_device.t04") => self.0.to_device_t04_respond(call, edit),
                _ => self.0.to_device_t01_respond(call, edit),
            },
            "from_device.t02" => match call.request_type() {
                Some("to_device.t02") => self.0.to_device_t02_respond(call, edit),
                Some("to_device.t03") => self.0.to_device_t03_respond(call, edit),
                _ => self.0.to_device_t01_respond(call, edit),
            },
            "from_device.t03" => match call.request_type() {
                Some("to_device.t03") => self.0.to_device_t03_respond(call, edit),
                _ => self.0.to_device_t01_respond(call, edit),
            },
            "from_device.t04" => match call.request_type() {
                Some("to_device.t02") => self.0.to_device_t02_respond(call, edit),
                Some("to_device.t04") => self.0.to_device_t04_respond(call, edit),
                _ => self.0.to_device_t01_respond(call, edit),
            },
            _ => {}
        }
    }

    fn on_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            _ => {}
        }
    }
}
