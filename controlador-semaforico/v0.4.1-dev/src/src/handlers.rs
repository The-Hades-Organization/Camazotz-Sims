//! Gerado pelo Camazotz a partir da especificação: NÃO edite (é reescrito a cada `emit simulator`).
//! O comportamento próprio do dispositivo fica no arquivo de ganchos do usuário, que implementa [`Handlers`].

#![allow(unused_variables, dead_code)]

use camazotz_sim::{Call, HookReply, Hooks, ReplyEdit, SessionClosed, SessionOpened, WriteDecision};

/// Um método por tipo de pedido (e por mensagem espontânea) da especificação; todos têm implementação padrão,
/// que não muda nada ou, numa resposta compartilhada, chama o método do primeiro pedido dela.
pub trait Handlers: Send + Sync {
    /// A sessão abriu.
    fn session_opened(&self, opened: SessionOpened) {}

    /// A sessão fechou.
    fn session_closed(&self, closed: SessionClosed<'_>) {}

    /// Um pedido que a especificação não sabe responder (tipo desconhecido, com `call.message_type` vazio, ou sem
    /// troca gravada que sirva). `Some` responde com a mensagem montada aqui, opcionalmente depois de uma espera;
    /// `None` mantém o silêncio.
    fn answer_unknown(&self, call: &Call<'_>) -> Option<HookReply> {
        None
    }

    /// Antes de uma resposta cujo tipo não tem método próprio aqui (não responde a um pedido declarado na
    /// especificação); `call.message_type` diz o tipo e `call.request` traz o pedido.
    fn respond_other(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.key_000`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 6 bytes), `field_02` (offset 7, 22 bytes), `field_03` (offset 29, 1 byte), `field_04` (offset 30, 15 bytes), `field_05` (offset 45, 1 byte), `field_06` (offset 46, 3 bytes), `field_07` (offset 49, 1 byte), `field_08` (offset 50, 41 bytes), `field_09` (offset 91, 1 byte), `field_10` (offset 92, 1 byte), `field_11` (offset 93, 1 byte), `field_12` (offset 94, 1 byte), `field_13` (offset 95, 1 byte), `field_14` (offset 96, 5 bytes), `field_15` (offset 101, 1 byte), `field_16` (offset 102, 1 byte), `field_17` (offset 103, 10 bytes), `field_18` (offset 113, 1 byte), `field_19` (offset 114, 8 bytes), `field_20` (offset 122, 1 byte), `field_21` (offset 123, 1 byte).
    fn to_device_key_000_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.key_002`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte), `field_01` (offset 1, 6 bytes), `field_02` (offset 7, 22 bytes), `field_03` (offset 29, 1 byte), `field_04` (offset 30, 15 bytes), `field_05` (offset 45, 1 byte), `field_06` (offset 46, 3 bytes), `field_07` (offset 49, 1 byte), `field_08` (offset 50, 34 bytes), `field_09` (offset 84, 1 byte), `field_10` (offset 85, 1 byte), `field_11` (offset 86, 1 byte), `field_12` (offset 87, 1 byte), `field_13` (offset 88, 1 byte), `field_14` (offset 89, 5 bytes), `field_15` (offset 94, 1 byte), `field_16` (offset 95, 4215 bytes), `field_17` (offset 4310, 1 byte), `field_18` (offset 4311, 10 bytes), `field_19` (offset 4321, 1 byte), `field_20` (offset 4322, 8 bytes), `field_21` (offset 4330, 1 byte), `field_22` (offset 4331, 1 byte).
    fn to_device_key_002_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Escrita `to_device.key_002`: devolva `WriteDecision::Reject(..)` para recusá-la.
    fn to_device_key_002_write(&self, call: &Call<'_>) -> WriteDecision {
        WriteDecision::Accept
    }

    /// Antes da resposta ao pedido `to_device.key_001`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte).
    fn to_device_key_001_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.key_003`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 1 byte).
    fn to_device_key_003_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}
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

    fn answer_unknown(&self, call: &Call<'_>) -> Option<HookReply> {
        self.0.answer_unknown(call)
    }

    fn on_write(&self, call: &Call<'_>) -> WriteDecision {
        match call.message_type {
            "to_device.key_002" => self.0.to_device_key_002_write(call),
            _ => WriteDecision::Accept,
        }
    }

    fn before_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            "from_device.key_000" => self.0.to_device_key_000_respond(call, edit),
            "from_device.key_002" => self.0.to_device_key_002_respond(call, edit),
            "from_device.key_001" => self.0.to_device_key_001_respond(call, edit),
            "from_device.key_003" => self.0.to_device_key_003_respond(call, edit),
            _ => self.0.respond_other(call, edit),
        }
    }

    fn on_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            _ => {}
        }
    }
}
