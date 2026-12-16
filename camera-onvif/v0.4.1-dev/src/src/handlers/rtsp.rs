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

    /// Antes da resposta ao pedido `to_device.key_TEARDOWN`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 35 bytes), `field_01` (offset 35, 1 byte), `field_02` (offset 37, 17 bytes), `field_03` (offset 54, 1 byte), `field_04` (offset 55, 14 bytes), `field_05` (offset 69, 1 byte), `field_06` (offset 70, 1 byte), `field_07` (offset 71, 1 byte), `field_08` (offset 76, 5 bytes), `field_09` (offset 81, 11 bytes), `field_10` (offset 92, 32 bytes), `field_11` (offset 252, 4 bytes).
    fn to_device_key_teardown_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}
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
            _ => WriteDecision::Accept,
        }
    }

    fn before_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            "from_device.op_0x24" => self.0.to_device_key_teardown_respond(call, edit),
            _ => self.0.respond_other(call, edit),
        }
    }

    fn on_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            _ => {}
        }
    }
}
