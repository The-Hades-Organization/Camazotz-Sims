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

    /// Antes da resposta ao pedido `to_device.key_get_prop`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 6 bytes), `field_02` (offset 7, 1 byte), `field_03` (offset 8, 1 byte), `field_04` (offset 9, 31 bytes), `field_05` (offset 40, 6 bytes), `field_06` (offset 130, 5 bytes).
    fn to_device_key_get_prop_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.key_set_power`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 61 bytes), `field_02` (offset 62, 1 byte).
    fn to_device_key_set_power_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_set_bright`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 58 bytes), `field_02` (offset 59, 1 byte).
    fn to_device_key_set_bright_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_set_ct_abx`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 59 bytes), `field_02` (offset 60, 1 byte).
    fn to_device_key_set_ct_abx_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_set_rgb`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 60 bytes), `field_02` (offset 61, 1 byte).
    fn to_device_key_set_rgb_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_set_hsv`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 58 bytes), `field_02` (offset 59, 1 byte).
    fn to_device_key_set_hsv_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_set_name`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 50 bytes), `field_02` (offset 51, 1 byte).
    fn to_device_key_set_name_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_toggle`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 50 bytes), `field_02` (offset 51, 1 byte).
    fn to_device_key_toggle_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_start_cf`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 77 bytes), `field_02` (offset 78, 1 byte).
    fn to_device_key_start_cf_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_stop_cf`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 41 bytes), `field_02` (offset 42, 1 byte).
    fn to_device_key_stop_cf_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_no_such_method`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 48 bytes), `field_02` (offset 49, 1 byte).
    fn to_device_key_no_such_method_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_get_prop_respond(call, edit)
    }

    /// Antes de enviar a mensagem espontânea `from_device.key_method`. Campos: `field_00` (offset 0, 28 bytes), `field_01` (offset 28, 4 bytes), `field_02` (offset 54, 3 bytes), `field_03` (offset 57, 1 byte), `field_04` (offset 90, 5 bytes).
    fn from_device_key_method_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}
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
            "from_device.key_id" => match call.request_type() {
                Some("to_device.key_set_power") => self.0.to_device_key_set_power_respond(call, edit),
                Some("to_device.key_set_bright") => self.0.to_device_key_set_bright_respond(call, edit),
                Some("to_device.key_set_ct_abx") => self.0.to_device_key_set_ct_abx_respond(call, edit),
                Some("to_device.key_set_rgb") => self.0.to_device_key_set_rgb_respond(call, edit),
                Some("to_device.key_set_hsv") => self.0.to_device_key_set_hsv_respond(call, edit),
                Some("to_device.key_set_name") => self.0.to_device_key_set_name_respond(call, edit),
                Some("to_device.key_toggle") => self.0.to_device_key_toggle_respond(call, edit),
                Some("to_device.key_start_cf") => self.0.to_device_key_start_cf_respond(call, edit),
                Some("to_device.key_stop_cf") => self.0.to_device_key_stop_cf_respond(call, edit),
                Some("to_device.key_no_such_method") => self.0.to_device_key_no_such_method_respond(call, edit),
                _ => self.0.to_device_key_get_prop_respond(call, edit),
            },
            _ => {}
        }
    }

    fn on_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            "from_device.key_method" => self.0.from_device_key_method_spontaneous(call, edit),
            _ => {}
        }
    }
}
