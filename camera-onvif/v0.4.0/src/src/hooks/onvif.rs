//! O comportamento próprio do dispositivo. Este arquivo é seu: `emit simulator` não o sobrescreve.
//! Sobrescreva em `impl Handlers for Behavior` só o que quiser mudar; o resto segue a especificação.

use crate::handlers::onvif::Handlers;

/// Estado próprio do dispositivo fica aqui (atrás de `Mutex` ou átomos: a mesma instância atende todas as
/// sessões).
#[derive(Default)]
pub struct Behavior;

impl Handlers for Behavior {
    // Exemplo (ajuste ao tipo que quiser):
    //
    // fn to_device_key_onvif_device_service_getcapabilities_respond(&self, call: &camazotz_sim::Call<'_>, edit: &mut camazotz_sim::ReplyEdit) {
    //     if let Some(bytes) = call.draft_field("campo") {
    //         edit.set_field("campo", bytes.to_vec());
    //     }
    // }
}
