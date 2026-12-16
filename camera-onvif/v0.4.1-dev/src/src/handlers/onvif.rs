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

    /// Antes da resposta ao pedido `to_device.key_/onvif/device_service#GetCapabilities`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 21 bytes), `field_03` (offset 26, 1 byte), `field_04` (offset 27, 15 bytes), `field_05` (offset 42, 1 byte), `field_06` (offset 43, 28 bytes), `field_07` (offset 71, 1 byte), `field_08` (offset 72, 10 bytes), `field_09` (offset 82, 1 byte), `field_10` (offset 83, 39 bytes), `field_11` (offset 122, 1 byte), `field_12` (offset 123, 5 bytes), `field_13` (offset 128, 1 byte), `field_14` (offset 129, 8 bytes), `field_15` (offset 137, 1 byte), `field_16` (offset 138, 13 bytes), `field_17` (offset 151, 1 byte), `field_18` (offset 152, 16 bytes), `field_19` (offset 168, 1 byte), `field_20` (offset 169, 23 bytes), `field_21` (offset 192, 1 byte), `field_22` (offset 193, 71 bytes), `field_23` (offset 264, 1 byte), `field_24` (offset 265, 21 bytes), `field_25` (offset 286, 1 byte), `field_26` (offset 287, 14 bytes), `field_27` (offset 301, 1 byte), `field_28` (offset 302, 80 bytes), `field_29` (offset 382, 1 byte), `field_30` (offset 383, 13 bytes), `field_31` (offset 396, 1 byte), `field_32` (offset 397, 13 bytes), `field_33` (offset 410, 1 byte), `field_34` (offset 411, 37 bytes), `field_35` (offset 448, 1 byte), `field_36` (offset 449, 88 bytes), `field_37` (offset 537, 1 byte), `field_38` (offset 538, 165 bytes), `field_39` (offset 703, 1 byte), `field_40` (offset 704, 160 bytes), `field_41` (offset 864, 1 byte), `field_42` (offset 865, 159 bytes), `field_43` (offset 1024, 1 byte), `field_44` (offset 1025, 224 bytes), `field_45` (offset 1249, 1 byte), `field_46` (offset 1250, 141 bytes).
    fn to_device_key_onvif_device_service_getcapabilities_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {}

    /// Antes da resposta ao pedido `to_device.key_/onvif/device_service#GetDeviceInformation`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 21 bytes), `field_03` (offset 26, 1 byte), `field_04` (offset 27, 15 bytes), `field_05` (offset 42, 1 byte), `field_06` (offset 43, 28 bytes), `field_07` (offset 71, 1 byte), `field_08` (offset 72, 10 bytes), `field_09` (offset 82, 1 byte), `field_10` (offset 83, 39 bytes), `field_11` (offset 122, 1 byte), `field_12` (offset 123, 5 bytes), `field_13` (offset 128, 1 byte), `field_14` (offset 129, 8 bytes), `field_15` (offset 137, 1 byte), `field_16` (offset 138, 13 bytes), `field_17` (offset 151, 1 byte), `field_18` (offset 152, 16 bytes), `field_19` (offset 168, 1 byte), `field_20` (offset 169, 23 bytes), `field_21` (offset 192, 1 byte), `field_22` (offset 193, 76 bytes), `field_23` (offset 269, 1 byte), `field_24` (offset 270, 21 bytes), `field_25` (offset 291, 1 byte), `field_26` (offset 292, 14 bytes), `field_27` (offset 306, 1 byte), `field_28` (offset 307, 85 bytes), `field_29` (offset 392, 1 byte), `field_30` (offset 393, 12 bytes), `field_31` (offset 405, 1 byte), `field_32` (offset 406, 13 bytes), `field_33` (offset 419, 1 byte), `field_34` (offset 420, 37 bytes), `field_35` (offset 457, 1 byte), `field_36` (offset 458, 88 bytes), `field_37` (offset 546, 1 byte), `field_38` (offset 547, 165 bytes), `field_39` (offset 712, 1 byte), `field_40` (offset 713, 160 bytes), `field_41` (offset 873, 1 byte), `field_42` (offset 874, 159 bytes), `field_43` (offset 1033, 1 byte), `field_44` (offset 1034, 229 bytes), `field_45` (offset 1263, 1 byte), `field_46` (offset 1264, 88 bytes).
    fn to_device_key_onvif_device_service_getdeviceinformation_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/device_service#GetServices`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 21 bytes), `field_03` (offset 26, 1 byte), `field_04` (offset 27, 15 bytes), `field_05` (offset 42, 1 byte), `field_06` (offset 43, 28 bytes), `field_07` (offset 71, 1 byte), `field_08` (offset 72, 10 bytes), `field_09` (offset 82, 1 byte), `field_10` (offset 83, 39 bytes), `field_11` (offset 122, 1 byte), `field_12` (offset 123, 5 bytes), `field_13` (offset 128, 1 byte), `field_14` (offset 129, 8 bytes), `field_15` (offset 137, 1 byte), `field_16` (offset 138, 13 bytes), `field_17` (offset 151, 1 byte), `field_18` (offset 152, 16 bytes), `field_19` (offset 168, 1 byte), `field_20` (offset 169, 23 bytes), `field_21` (offset 192, 1 byte), `field_22` (offset 193, 67 bytes), `field_23` (offset 260, 1 byte), `field_24` (offset 261, 21 bytes), `field_25` (offset 282, 1 byte), `field_26` (offset 283, 14 bytes), `field_27` (offset 297, 1 byte), `field_28` (offset 298, 76 bytes), `field_29` (offset 374, 1 byte), `field_30` (offset 375, 13 bytes), `field_31` (offset 388, 1 byte), `field_32` (offset 389, 13 bytes), `field_33` (offset 402, 1 byte), `field_34` (offset 403, 37 bytes), `field_35` (offset 440, 1 byte), `field_36` (offset 441, 88 bytes), `field_37` (offset 529, 1 byte), `field_38` (offset 530, 165 bytes), `field_39` (offset 695, 1 byte), `field_40` (offset 696, 160 bytes), `field_41` (offset 856, 1 byte), `field_42` (offset 857, 159 bytes), `field_43` (offset 1016, 1 byte), `field_44` (offset 1017, 220 bytes), `field_45` (offset 1237, 1 byte), `field_46` (offset 1238, 157 bytes).
    fn to_device_key_onvif_device_service_getservices_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/device_service#GetSystemDateAndTime`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 21 bytes), `field_03` (offset 26, 1 byte), `field_04` (offset 27, 15 bytes), `field_05` (offset 42, 1 byte), `field_06` (offset 43, 28 bytes), `field_07` (offset 71, 1 byte), `field_08` (offset 72, 10 bytes), `field_09` (offset 82, 1 byte), `field_10` (offset 83, 39 bytes), `field_11` (offset 122, 1 byte), `field_12` (offset 123, 5 bytes), `field_13` (offset 128, 1 byte), `field_14` (offset 129, 8 bytes), `field_15` (offset 137, 1 byte), `field_16` (offset 138, 13 bytes), `field_17` (offset 151, 1 byte), `field_18` (offset 152, 16 bytes), `field_19` (offset 168, 1 byte), `field_20` (offset 169, 23 bytes), `field_21` (offset 192, 1 byte), `field_22` (offset 193, 76 bytes), `field_23` (offset 269, 1 byte), `field_24` (offset 270, 21 bytes), `field_25` (offset 291, 1 byte), `field_26` (offset 292, 14 bytes), `field_27` (offset 306, 1 byte), `field_28` (offset 307, 85 bytes), `field_29` (offset 392, 1 byte), `field_30` (offset 393, 12 bytes), `field_31` (offset 405, 1 byte), `field_32` (offset 406, 13 bytes), `field_33` (offset 419, 1 byte), `field_34` (offset 420, 37 bytes), `field_35` (offset 457, 1 byte), `field_36` (offset 458, 88 bytes), `field_37` (offset 546, 1 byte), `field_38` (offset 547, 165 bytes), `field_39` (offset 712, 1 byte), `field_40` (offset 713, 160 bytes), `field_41` (offset 873, 1 byte), `field_42` (offset 874, 159 bytes), `field_43` (offset 1033, 1 byte), `field_44` (offset 1034, 229 bytes), `field_45` (offset 1263, 1 byte), `field_46` (offset 1264, 88 bytes).
    fn to_device_key_onvif_device_service_getsystemdateandtime_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/media_service#GetProfiles`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 20 bytes), `field_03` (offset 25, 1 byte), `field_04` (offset 26, 15 bytes), `field_05` (offset 41, 1 byte), `field_06` (offset 42, 28 bytes), `field_07` (offset 70, 1 byte), `field_08` (offset 71, 10 bytes), `field_09` (offset 81, 1 byte), `field_10` (offset 82, 39 bytes), `field_11` (offset 121, 1 byte), `field_12` (offset 122, 5 bytes), `field_13` (offset 127, 1 byte), `field_14` (offset 128, 8 bytes), `field_15` (offset 136, 1 byte), `field_16` (offset 137, 13 bytes), `field_17` (offset 150, 1 byte), `field_18` (offset 151, 16 bytes), `field_19` (offset 167, 1 byte), `field_20` (offset 168, 23 bytes), `field_21` (offset 191, 1 byte), `field_22` (offset 192, 66 bytes), `field_23` (offset 258, 1 byte), `field_24` (offset 259, 21 bytes), `field_25` (offset 280, 1 byte), `field_26` (offset 281, 14 bytes), `field_27` (offset 295, 1 byte), `field_28` (offset 296, 75 bytes), `field_29` (offset 371, 1 byte), `field_30` (offset 372, 12 bytes), `field_31` (offset 384, 1 byte), `field_32` (offset 385, 13 bytes), `field_33` (offset 398, 1 byte), `field_34` (offset 399, 37 bytes), `field_35` (offset 436, 1 byte), `field_36` (offset 437, 88 bytes), `field_37` (offset 525, 1 byte), `field_38` (offset 526, 165 bytes), `field_39` (offset 691, 1 byte), `field_40` (offset 692, 160 bytes), `field_41` (offset 852, 1 byte), `field_42` (offset 853, 159 bytes), `field_43` (offset 1012, 1 byte), `field_44` (offset 1013, 220 bytes), `field_45` (offset 1233, 1 byte), `field_46` (offset 1234, 87 bytes).
    fn to_device_key_onvif_media_service_getprofiles_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/media_service#GetVideoSources`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 20 bytes), `field_03` (offset 25, 1 byte), `field_04` (offset 26, 15 bytes), `field_05` (offset 41, 1 byte), `field_06` (offset 42, 28 bytes), `field_07` (offset 70, 1 byte), `field_08` (offset 71, 10 bytes), `field_09` (offset 81, 1 byte), `field_10` (offset 82, 39 bytes), `field_11` (offset 121, 1 byte), `field_12` (offset 122, 5 bytes), `field_13` (offset 127, 1 byte), `field_14` (offset 128, 8 bytes), `field_15` (offset 136, 1 byte), `field_16` (offset 137, 13 bytes), `field_17` (offset 150, 1 byte), `field_18` (offset 151, 16 bytes), `field_19` (offset 167, 1 byte), `field_20` (offset 168, 23 bytes), `field_21` (offset 191, 1 byte), `field_22` (offset 192, 70 bytes), `field_23` (offset 262, 1 byte), `field_24` (offset 263, 21 bytes), `field_25` (offset 284, 1 byte), `field_26` (offset 285, 14 bytes), `field_27` (offset 299, 1 byte), `field_28` (offset 300, 79 bytes), `field_29` (offset 379, 1 byte), `field_30` (offset 380, 12 bytes), `field_31` (offset 392, 1 byte), `field_32` (offset 393, 13 bytes), `field_33` (offset 406, 1 byte), `field_34` (offset 407, 37 bytes), `field_35` (offset 444, 1 byte), `field_36` (offset 445, 88 bytes), `field_37` (offset 533, 1 byte), `field_38` (offset 534, 165 bytes), `field_39` (offset 699, 1 byte), `field_40` (offset 700, 160 bytes), `field_41` (offset 860, 1 byte), `field_42` (offset 861, 159 bytes), `field_43` (offset 1020, 1 byte), `field_44` (offset 1021, 224 bytes), `field_45` (offset 1245, 1 byte), `field_46` (offset 1246, 87 bytes).
    fn to_device_key_onvif_media_service_getvideosources_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/media_service#GetStreamUri`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 20 bytes), `field_03` (offset 25, 1 byte), `field_04` (offset 26, 15 bytes), `field_05` (offset 41, 1 byte), `field_06` (offset 42, 28 bytes), `field_07` (offset 70, 1 byte), `field_08` (offset 71, 10 bytes), `field_09` (offset 81, 1 byte), `field_10` (offset 82, 39 bytes), `field_11` (offset 121, 1 byte), `field_12` (offset 122, 5 bytes), `field_13` (offset 127, 1 byte), `field_14` (offset 128, 8 bytes), `field_15` (offset 136, 1 byte), `field_16` (offset 137, 13 bytes), `field_17` (offset 150, 1 byte), `field_18` (offset 151, 16 bytes), `field_19` (offset 167, 1 byte), `field_20` (offset 168, 23 bytes), `field_21` (offset 191, 1 byte), `field_22` (offset 192, 67 bytes), `field_23` (offset 259, 1 byte), `field_24` (offset 260, 21 bytes), `field_25` (offset 281, 1 byte), `field_26` (offset 282, 14 bytes), `field_27` (offset 296, 1 byte), `field_28` (offset 297, 76 bytes), `field_29` (offset 373, 1 byte), `field_30` (offset 374, 13 bytes), `field_31` (offset 387, 1 byte), `field_32` (offset 388, 13 bytes), `field_33` (offset 401, 1 byte), `field_34` (offset 402, 37 bytes), `field_35` (offset 439, 1 byte), `field_36` (offset 440, 88 bytes), `field_37` (offset 528, 1 byte), `field_38` (offset 529, 165 bytes), `field_39` (offset 694, 1 byte), `field_40` (offset 695, 160 bytes), `field_41` (offset 855, 1 byte), `field_42` (offset 856, 159 bytes), `field_43` (offset 1015, 1 byte), `field_44` (offset 1016, 221 bytes), `field_45` (offset 1237, 1 byte), `field_46` (offset 1238, 78 bytes), `field_47` (offset 1316, 1 byte), `field_48` (offset 1317, 84 bytes), `field_49` (offset 1401, 1 byte), `field_50` (offset 1402, 214 bytes).
    fn to_device_key_onvif_media_service_getstreamuri_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/media_service#GetSnapshotUri`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 20 bytes), `field_03` (offset 25, 1 byte), `field_04` (offset 26, 15 bytes), `field_05` (offset 41, 1 byte), `field_06` (offset 42, 28 bytes), `field_07` (offset 70, 1 byte), `field_08` (offset 71, 10 bytes), `field_09` (offset 81, 1 byte), `field_10` (offset 82, 39 bytes), `field_11` (offset 121, 1 byte), `field_12` (offset 122, 5 bytes), `field_13` (offset 127, 1 byte), `field_14` (offset 128, 8 bytes), `field_15` (offset 136, 1 byte), `field_16` (offset 137, 13 bytes), `field_17` (offset 150, 1 byte), `field_18` (offset 151, 16 bytes), `field_19` (offset 167, 1 byte), `field_20` (offset 168, 23 bytes), `field_21` (offset 191, 1 byte), `field_22` (offset 192, 69 bytes), `field_23` (offset 261, 1 byte), `field_24` (offset 262, 21 bytes), `field_25` (offset 283, 1 byte), `field_26` (offset 284, 14 bytes), `field_27` (offset 298, 1 byte), `field_28` (offset 299, 78 bytes), `field_29` (offset 377, 1 byte), `field_30` (offset 378, 13 bytes), `field_31` (offset 391, 1 byte), `field_32` (offset 392, 13 bytes), `field_33` (offset 405, 1 byte), `field_34` (offset 406, 37 bytes), `field_35` (offset 443, 1 byte), `field_36` (offset 444, 88 bytes), `field_37` (offset 532, 1 byte), `field_38` (offset 533, 165 bytes), `field_39` (offset 698, 1 byte), `field_40` (offset 699, 160 bytes), `field_41` (offset 859, 1 byte), `field_42` (offset 860, 159 bytes), `field_43` (offset 1019, 1 byte), `field_44` (offset 1020, 223 bytes), `field_45` (offset 1243, 1 byte), `field_46` (offset 1244, 153 bytes).
    fn to_device_key_onvif_media_service_getsnapshoturi_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/ptz_service#GetStatus`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 18 bytes), `field_03` (offset 23, 1 byte), `field_04` (offset 24, 15 bytes), `field_05` (offset 39, 1 byte), `field_06` (offset 40, 28 bytes), `field_07` (offset 68, 1 byte), `field_08` (offset 69, 10 bytes), `field_09` (offset 79, 1 byte), `field_10` (offset 80, 39 bytes), `field_11` (offset 119, 1 byte), `field_12` (offset 120, 5 bytes), `field_13` (offset 125, 1 byte), `field_14` (offset 126, 8 bytes), `field_15` (offset 134, 1 byte), `field_16` (offset 135, 13 bytes), `field_17` (offset 148, 1 byte), `field_18` (offset 149, 16 bytes), `field_19` (offset 165, 1 byte), `field_20` (offset 166, 23 bytes), `field_21` (offset 189, 1 byte), `field_22` (offset 190, 62 bytes), `field_23` (offset 252, 1 byte), `field_24` (offset 253, 21 bytes), `field_25` (offset 274, 1 byte), `field_26` (offset 275, 14 bytes), `field_27` (offset 289, 1 byte), `field_28` (offset 290, 71 bytes), `field_29` (offset 361, 1 byte), `field_30` (offset 362, 12 bytes), `field_31` (offset 374, 1 byte), `field_32` (offset 375, 13 bytes), `field_33` (offset 388, 1 byte), `field_34` (offset 389, 37 bytes), `field_35` (offset 426, 1 byte), `field_36` (offset 427, 88 bytes), `field_37` (offset 515, 1 byte), `field_38` (offset 516, 165 bytes), `field_39` (offset 681, 1 byte), `field_40` (offset 682, 160 bytes), `field_41` (offset 842, 1 byte), `field_42` (offset 843, 159 bytes), `field_43` (offset 1002, 1 byte), `field_44` (offset 1003, 218 bytes), `field_45` (offset 1221, 1 byte), `field_46` (offset 1222, 146 bytes).
    fn to_device_key_onvif_ptz_service_getstatus_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/ptz_service#ContinuousMove`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 18 bytes), `field_03` (offset 23, 1 byte), `field_04` (offset 24, 15 bytes), `field_05` (offset 39, 1 byte), `field_06` (offset 40, 28 bytes), `field_07` (offset 68, 1 byte), `field_08` (offset 69, 10 bytes), `field_09` (offset 79, 1 byte), `field_10` (offset 80, 39 bytes), `field_11` (offset 119, 1 byte), `field_12` (offset 120, 5 bytes), `field_13` (offset 125, 1 byte), `field_14` (offset 126, 8 bytes), `field_15` (offset 134, 1 byte), `field_16` (offset 135, 13 bytes), `field_17` (offset 148, 1 byte), `field_18` (offset 149, 16 bytes), `field_19` (offset 165, 1 byte), `field_20` (offset 166, 23 bytes), `field_21` (offset 189, 1 byte), `field_22` (offset 190, 67 bytes), `field_23` (offset 257, 1 byte), `field_24` (offset 258, 21 bytes), `field_25` (offset 279, 1 byte), `field_26` (offset 280, 14 bytes), `field_27` (offset 294, 1 byte), `field_28` (offset 295, 76 bytes), `field_29` (offset 371, 1 byte), `field_30` (offset 372, 13 bytes), `field_31` (offset 385, 1 byte), `field_32` (offset 386, 13 bytes), `field_33` (offset 399, 1 byte), `field_34` (offset 400, 37 bytes), `field_35` (offset 437, 1 byte), `field_36` (offset 438, 88 bytes), `field_37` (offset 526, 1 byte), `field_38` (offset 527, 165 bytes), `field_39` (offset 692, 1 byte), `field_40` (offset 693, 160 bytes), `field_41` (offset 853, 1 byte), `field_42` (offset 854, 159 bytes), `field_43` (offset 1013, 1 byte), `field_44` (offset 1014, 223 bytes), `field_45` (offset 1237, 1 byte), `field_46` (offset 1238, 120 bytes), `field_47` (offset 1358, 1 byte), `field_48` (offset 1359, 45 bytes), `field_49` (offset 1404, 1 byte), `field_50` (offset 1405, 7 bytes), `field_51` (offset 1412, 1 byte), `field_52` (offset 1413, 81 bytes).
    fn to_device_key_onvif_ptz_service_continuousmove_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/ptz_service#Stop`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 18 bytes), `field_03` (offset 23, 1 byte), `field_04` (offset 24, 15 bytes), `field_05` (offset 39, 1 byte), `field_06` (offset 40, 28 bytes), `field_07` (offset 68, 1 byte), `field_08` (offset 69, 10 bytes), `field_09` (offset 79, 1 byte), `field_10` (offset 80, 39 bytes), `field_11` (offset 119, 1 byte), `field_12` (offset 120, 5 bytes), `field_13` (offset 125, 1 byte), `field_14` (offset 126, 8 bytes), `field_15` (offset 134, 1 byte), `field_16` (offset 135, 13 bytes), `field_17` (offset 148, 1 byte), `field_18` (offset 149, 16 bytes), `field_19` (offset 165, 1 byte), `field_20` (offset 166, 23 bytes), `field_21` (offset 189, 1 byte), `field_22` (offset 190, 57 bytes), `field_23` (offset 247, 1 byte), `field_24` (offset 248, 21 bytes), `field_25` (offset 269, 1 byte), `field_26` (offset 270, 14 bytes), `field_27` (offset 284, 1 byte), `field_28` (offset 285, 66 bytes), `field_29` (offset 351, 1 byte), `field_30` (offset 352, 13 bytes), `field_31` (offset 365, 1 byte), `field_32` (offset 366, 13 bytes), `field_33` (offset 379, 1 byte), `field_34` (offset 380, 37 bytes), `field_35` (offset 417, 1 byte), `field_36` (offset 418, 88 bytes), `field_37` (offset 506, 1 byte), `field_38` (offset 507, 165 bytes), `field_39` (offset 672, 1 byte), `field_40` (offset 673, 160 bytes), `field_41` (offset 833, 1 byte), `field_42` (offset 834, 159 bytes), `field_43` (offset 993, 1 byte), `field_44` (offset 994, 213 bytes), `field_45` (offset 1207, 1 byte), `field_46` (offset 1208, 197 bytes).
    fn to_device_key_onvif_ptz_service_stop_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/imaging_service`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 22 bytes), `field_03` (offset 27, 1 byte), `field_04` (offset 28, 15 bytes), `field_05` (offset 43, 1 byte), `field_06` (offset 44, 28 bytes), `field_07` (offset 72, 1 byte), `field_08` (offset 73, 10 bytes), `field_09` (offset 83, 1 byte), `field_10` (offset 84, 39 bytes), `field_11` (offset 123, 1 byte), `field_12` (offset 124, 5 bytes), `field_13` (offset 129, 1 byte), `field_14` (offset 130, 8 bytes), `field_15` (offset 138, 1 byte), `field_16` (offset 139, 13 bytes), `field_17` (offset 152, 1 byte), `field_18` (offset 153, 16 bytes), `field_19` (offset 169, 1 byte), `field_20` (offset 170, 23 bytes), `field_21` (offset 193, 1 byte), `field_22` (offset 194, 75 bytes), `field_23` (offset 269, 1 byte), `field_24` (offset 270, 21 bytes), `field_25` (offset 291, 1 byte), `field_26` (offset 292, 14 bytes), `field_27` (offset 306, 1 byte), `field_28` (offset 307, 84 bytes), `field_29` (offset 391, 1 byte), `field_30` (offset 392, 13 bytes), `field_31` (offset 405, 1 byte), `field_32` (offset 406, 13 bytes), `field_33` (offset 419, 1 byte), `field_34` (offset 420, 37 bytes), `field_35` (offset 457, 1 byte), `field_36` (offset 458, 88 bytes), `field_37` (offset 546, 1 byte), `field_38` (offset 547, 165 bytes), `field_39` (offset 712, 1 byte), `field_40` (offset 713, 160 bytes), `field_41` (offset 873, 1 byte), `field_42` (offset 874, 159 bytes), `field_43` (offset 1033, 1 byte), `field_44` (offset 1034, 227 bytes), `field_45` (offset 1261, 1 byte), `field_46` (offset 1262, 172 bytes).
    fn to_device_key_onvif_imaging_service_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
    }

    /// Antes da resposta ao pedido `to_device.key_/onvif/device_service#NoSuchMethod`; `call.draft_field(nome)` lê o que o simulador montou.
    /// Campos do pedido: `field_00` (offset 0, 4 bytes), `field_01` (offset 4, 1 byte), `field_02` (offset 5, 21 bytes), `field_03` (offset 26, 1 byte), `field_04` (offset 27, 26 bytes), `field_05` (offset 53, 1 byte), `field_06` (offset 54, 25 bytes), `field_07` (offset 79, 1 byte), `field_08` (offset 80, 10 bytes), `field_09` (offset 90, 1 byte), `field_10` (offset 91, 28 bytes), `field_11` (offset 119, 1 byte), `field_12` (offset 120, 33 bytes), `field_13` (offset 153, 1 byte), `field_14` (offset 154, 33 bytes), `field_15` (offset 187, 1 byte), `field_16` (offset 188, 14 bytes), `field_17` (offset 202, 1 byte), `field_18` (offset 203, 26 bytes), `field_19` (offset 229, 1 byte), `field_20` (offset 230, 75 bytes), `field_21` (offset 305, 1 byte), `field_22` (offset 306, 74 bytes).
    fn to_device_key_onvif_device_service_nosuchmethod_respond(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        self.to_device_key_onvif_device_service_getcapabilities_respond(call, edit)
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
            "from_device.key_200" => match call.request_type() {
                Some("to_device.key_/onvif/device_service#GetDeviceInformation") => self.0.to_device_key_onvif_device_service_getdeviceinformation_respond(call, edit),
                Some("to_device.key_/onvif/device_service#GetServices") => self.0.to_device_key_onvif_device_service_getservices_respond(call, edit),
                Some("to_device.key_/onvif/device_service#GetSystemDateAndTime") => self.0.to_device_key_onvif_device_service_getsystemdateandtime_respond(call, edit),
                Some("to_device.key_/onvif/media_service#GetProfiles") => self.0.to_device_key_onvif_media_service_getprofiles_respond(call, edit),
                Some("to_device.key_/onvif/media_service#GetVideoSources") => self.0.to_device_key_onvif_media_service_getvideosources_respond(call, edit),
                Some("to_device.key_/onvif/media_service#GetStreamUri") => self.0.to_device_key_onvif_media_service_getstreamuri_respond(call, edit),
                Some("to_device.key_/onvif/media_service#GetSnapshotUri") => self.0.to_device_key_onvif_media_service_getsnapshoturi_respond(call, edit),
                Some("to_device.key_/onvif/ptz_service#GetStatus") => self.0.to_device_key_onvif_ptz_service_getstatus_respond(call, edit),
                Some("to_device.key_/onvif/ptz_service#ContinuousMove") => self.0.to_device_key_onvif_ptz_service_continuousmove_respond(call, edit),
                Some("to_device.key_/onvif/ptz_service#Stop") => self.0.to_device_key_onvif_ptz_service_stop_respond(call, edit),
                Some("to_device.key_/onvif/imaging_service") => self.0.to_device_key_onvif_imaging_service_respond(call, edit),
                _ => self.0.to_device_key_onvif_device_service_getcapabilities_respond(call, edit),
            },
            "from_device.key_400" => match call.request_type() {
                Some("to_device.key_/onvif/device_service#NoSuchMethod") => self.0.to_device_key_onvif_device_service_nosuchmethod_respond(call, edit),
                _ => self.0.to_device_key_onvif_device_service_getcapabilities_respond(call, edit),
            },
            _ => self.0.respond_other(call, edit),
        }
    }

    fn on_spontaneous(&self, call: &Call<'_>, edit: &mut ReplyEdit) {
        match call.message_type {
            _ => {}
        }
    }
}
