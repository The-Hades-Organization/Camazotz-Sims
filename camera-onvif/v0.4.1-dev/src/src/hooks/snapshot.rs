//! Foto JPEG do quadro atual da câmera: `GET /axis-cgi/jpg/image.cgi` (o caminho do fabricante) e `GET /onvif/snapshot`
//! (a URI que o `GetSnapshotUri` devolve, reescrita para o endereço da própria câmera em `onvif.rs`).
//!
//! A foto é o quadro da cena no instante da grade de vídeo em que o pedido cai, desenhado pela mesma função do vídeo
//! (`video::render_view`, com o relógio quando `CAMERA_VIDEO_OSD` deixa) e no enquadramento do PTZ daquele instante
//! (`ptz.rs`): a foto mostra o que o vídeo mostra. A resolução pedida não estica a imagem: a cena é desenhada direto
//! no tamanho pedido (é procedural), e uma proporção diferente da do vídeo corta as bordas, como num sensor.
//!
//! - `resolution=<L>x<A>`: tamanho da foto (par, de 16x16 a 1920x1080); sem ele, `CAMERA_SNAPSHOT_SIZE` ou o tamanho
//!   do vídeo. Valor que não é `<L>x<A>` responde `400`.
//! - `compression=<0..100>`: como no fabricante, 0 é a menor compressão; a qualidade do JPEG é `100 - compression`
//!   (mínimo 10). Sem ele, `CAMERA_SNAPSHOT_COMPRESSION`.
//! - Os demais parâmetros (`camera`, `profile`, `squarepixel`...) são aceitos e ignorados.
//!
//! A senha do Digest é a do app analítico (`CAMERA_ANALYTIC_PASSWORD`, senão `CAMERA_ONVIF_PASSWORD`); sem as duas,
//! a foto sai sem autenticação.
//!
//! Ajustes por variável de ambiente (todas opcionais):
//!
//! | Variável | Efeito |
//! |---|---|
//! | `CAMERA_SNAPSHOT` | `0` desliga as duas rotas (respondem 404, como antes) |
//! | `CAMERA_SNAPSHOT_SIZE` | Tamanho da foto sem `resolution` (padrão: o do vídeo, `CAMERA_VIDEO_SIZE`) |
//! | `CAMERA_SNAPSHOT_COMPRESSION` | Compressão sem `compression` (padrão 30, qualidade 70) |

use std::sync::OnceLock;

use crate::hooks::alpr;
use crate::hooks::analytic::{Request, respond, unauthorized};
use crate::hooks::ptz::{Ptz, PtzSettings, epoch_now};
use crate::hooks::scene::{Scene, SceneSettings};
use crate::hooks::video::render_view;

/// Caminho da foto do fabricante.
pub const VENDOR_PATH: &str = "/axis-cgi/jpg/image.cgi";
/// Caminho da foto ONVIF (o da gravação).
pub const ONVIF_PATH: &str = "/onvif/snapshot";
const MAX_SIZE: (usize, usize) = (1920, 1080);
const MIN_SIDE: usize = 16;

struct SnapshotSettings {
    enabled: bool,
    size: Option<(usize, usize)>,
    compression: u8,
}

impl SnapshotSettings {
    fn get() -> &'static SnapshotSettings {
        static SETTINGS: OnceLock<SnapshotSettings> = OnceLock::new();
        SETTINGS.get_or_init(|| {
            let var = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
            SnapshotSettings {
                enabled: var("CAMERA_SNAPSHOT").is_none_or(|value| value.trim() != "0"),
                size: var("CAMERA_SNAPSHOT_SIZE").and_then(|text| parse_size(&text)),
                compression: var("CAMERA_SNAPSHOT_COMPRESSION")
                    .and_then(|value| value.trim().parse::<u8>().ok())
                    .map_or(30, |value| value.min(100)),
            }
        })
    }
}

/// `<L>x<A>` em lados pares, dentro dos limites.
fn parse_size(text: &str) -> Option<(usize, usize)> {
    let (width, height) = text.trim().split_once(['x', 'X'])?;
    let (width, height) = (
        width.trim().parse::<usize>().ok()?,
        height.trim().parse::<usize>().ok()?,
    );
    Some((
        width.clamp(MIN_SIDE, MAX_SIZE.0) & !1,
        height.clamp(MIN_SIDE, MAX_SIZE.1) & !1,
    ))
}

/// Qualidade do JPEG para a compressão do fabricante (0 = menor compressão).
fn quality(compression: u8) -> u8 {
    100u8.saturating_sub(compression.min(100)).max(10)
}

/// Se as rotas de foto estão ligadas (`CAMERA_SNAPSHOT`).
pub fn enabled() -> bool {
    SnapshotSettings::get().enabled
}

/// A resposta da foto, ou `None` quando o caminho não é de foto (ou a foto está desligada).
pub fn answer(instance: usize, request: &Request<'_>) -> Option<(&'static str, Vec<u8>)> {
    let settings = SnapshotSettings::get();
    if !settings.enabled || (request.path != VENDOR_PATH && request.path != ONVIF_PATH) {
        return None;
    }
    if let Some(password) = &PtzSettings::get().password
        && !request.authorized(password)
    {
        return Some(("Unauthorized", unauthorized()));
    }
    let video = SceneSettings::get();
    let size = match request.query("resolution").filter(|value| !value.is_empty()) {
        Some(text) => match parse_size(text) {
            Some(size) => size,
            None => {
                return Some((
                    "SnapshotError",
                    respond(400, "Bad Request", "text/plain", "Error: resolution=<width>x<height>\n"),
                ));
            }
        },
        None => settings.size.unwrap_or((video.width, video.height)),
    };
    let compression = request
        .query("compression")
        .and_then(|value| value.trim().parse::<u8>().ok())
        .unwrap_or(settings.compression);
    let t = video.frame_time(epoch_now());
    Some(match jpeg(Ptz::global(), instance, t, size, quality(compression)) {
        Ok(bytes) => ("Snapshot", image_reply(&bytes)),
        Err(failure) => (
            "SnapshotError",
            respond(
                500,
                "Internal Server Error",
                "text/plain",
                &format!("Error: {failure}\n"),
            ),
        ),
    })
}

/// O JPEG da câmera `instance` no instante `t`, no tamanho dado.
pub fn jpeg(
    ptz: &Ptz,
    instance: usize,
    t: f64,
    (width, height): (usize, usize),
    quality: u8,
) -> Result<Vec<u8>, String> {
    let base = Scene::new(SceneSettings::get(), instance);
    let position = ptz.position_at(instance, t);
    let view = ptz.view(&base, position, width as f64, height as f64);
    alpr::jpeg(&render_view(&view, t), quality)
}

fn image_reply(jpeg: &[u8]) -> Vec<u8> {
    let mut bytes = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n",
        jpeg.len()
    )
    .into_bytes();
    bytes.extend_from_slice(jpeg);
    bytes
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::hooks::ptz::Command;

    const T0: f64 = 1_797_000_000.0;

    fn dimensions(jpeg: &[u8]) -> (u16, u16) {
        let sof = jpeg.windows(2).position(|pair| pair == [0xff, 0xc0]).unwrap();
        let height = u16::from_be_bytes([jpeg[sof + 5], jpeg[sof + 6]]);
        let width = u16::from_be_bytes([jpeg[sof + 7], jpeg[sof + 8]]);
        (width, height)
    }

    #[test]
    fn given_a_resolution_when_capturing_then_the_jpeg_is_valid_and_has_that_size() {
        let ptz = Ptz::new(PtzSettings::default());
        for size in [(320, 240), (640, 360), (1280, 720)] {
            let started = Instant::now();
            let jpeg = jpeg(&ptz, 1, T0, size, quality(30)).unwrap();
            eprintln!(
                "snapshot {}x{}: {:?}, {} bytes",
                size.0,
                size.1,
                started.elapsed(),
                jpeg.len()
            );
            assert_eq!(&jpeg[..3], &[0xff, 0xd8, 0xff]);
            assert_eq!(&jpeg[jpeg.len() - 2..], &[0xff, 0xd9]);
            assert_eq!(dimensions(&jpeg), (size.0 as u16, size.1 as u16));
        }
    }

    #[test]
    fn given_a_zoom_when_capturing_then_the_picture_changes_and_home_matches_the_video_frame() {
        let ptz = Ptz::new(PtzSettings::default());
        let home = jpeg(&ptz, 2, T0, (640, 360), 90).unwrap();
        assert_eq!(home, jpeg(&ptz, 2, T0, (640, 360), 90).unwrap());
        ptz.command(
            2,
            T0 - 10.0,
            Command::Absolute {
                target: [None, None, Some(5000.0)],
                speed: [1.0; 3],
            },
        );
        let zoomed = jpeg(&ptz, 2, T0, (640, 360), 90).unwrap();
        assert_ne!(home, zoomed);
        // O vídeo na origem é o mesmo desenho: a cena do vídeo com o relógio.
        let base = Scene::new(SceneSettings::get(), 2);
        let view = ptz.view(&base, ptz.settings().home(), 640.0, 360.0);
        assert_eq!(
            (view.width, view.height, view.focal),
            (base.width, base.height, base.focal)
        );
    }

    #[test]
    fn given_the_query_when_parsing_then_size_and_quality_follow_the_vendor_rules() {
        assert_eq!(parse_size("1280x720"), Some((1280, 720)));
        assert_eq!(parse_size("321X241"), Some((320, 240)));
        assert_eq!(parse_size("9999x9999"), Some((1920, 1080)));
        assert_eq!(parse_size("CIF"), None);
        assert_eq!(quality(0), 100);
        assert_eq!(quality(35), 65);
        assert_eq!(quality(100), 10);
    }
}
