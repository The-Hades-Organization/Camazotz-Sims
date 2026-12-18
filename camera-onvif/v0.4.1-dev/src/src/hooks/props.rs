//! Objetos fixos da cena: prédios, postes, galhos, PMVs e semáforos. Cada objeto vira um ou mais sólidos (caixas
//! alinhadas aos eixos da via, em metros), que o vídeo (`video.rs`) pinta junto com os veículos, do mais longe para o
//! mais perto, e que a cena (`scene.rs`) usa para cortar a caixa e a placa do veículo que fica atrás deles.
//!
//! Coordenadas: `u` é o deslocamento lateral a partir do eixo da câmera (positivo à direita), `d` a distância à
//! frente da câmera e `z` a altura acima do chão, tudo em metros.
//!
//! A lista vem de `CAMERA_SCENE_PROPS` (JSON) e, com `CAMERA_SCENE_PRESET=intersection`, do conjunto pronto de uma
//! esquina (`preset`). Cada item do JSON tem `type` e os campos do tipo; posição lateral por `u` ou por `side`
//! (`left` ou `right`) e `offset` (metros além da borda do asfalto):
//!
//! | `type` | Campos (padrão) |
//! |---|---|
//! | `building` | `side`, `offset` (3.5), `from`, `to` (distâncias da frente e do fundo), `height` (12), `depth` (14), `color` (`#a89c8c`) |
//! | `pole` | `u` ou `side`/`offset` (0.6), `d`, `height` (8) |
//! | `light` | poste com braço e luminária sobre a via: `u` ou `side`/`offset` (0.6), `d`, `height` (9), `arm` (2.5) |
//! | `branch` | galhos e folhas: `u` ou `side`/`offset` (-1), `d`, `width` (5), `z` (5, base), `height` (3), `depth` (1.5), `density` (0.6) |
//! | `tree` | árvore: tronco e copa, `u` ou `side`/`offset` (1), `d`, `height` (7), `crown` (4, diâmetro da copa) |
//! | `pmv` | painel de mensagem variável: `pmv` (id no simulador de PMVs), `u` ou `side`/`offset` (0.5), `d`, `z` (5, base do painel), `width` (3), `height` (1.5) |
//! | `signal` | semáforo da via principal, voltado para a câmera: `u` ou `side`/`offset` (0.6), `d`, `height` (5.5), `arm` (3) |
//!
//! Um item com campo inválido é ignorado e avisado no log; o resto da lista vale.

use serde_json::Value;

use crate::hooks::scene::{hash, unit};

/// Como o vídeo pinta o sólido, além da cor chapada das faces.
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    Plain,
    /// Fachada com janelas nas faces visíveis.
    Facade,
    /// Folhagem: as faces ganham um pontilhado escuro.
    Foliage,
    /// Painel de LEDs na face da frente, com o conteúdo do PMV `id` no simulador de PMVs.
    PmvBoard(String),
    /// Grupo focal do semáforo da via principal: três lâmpadas na face da frente.
    SignalHead,
    /// Luminária: sempre clara.
    Lamp,
}

/// Uma caixa da cena, em metros.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    pub left: f64,
    pub right: f64,
    pub near: f64,
    pub far: f64,
    pub bottom: f64,
    pub top: f64,
    pub color: [u8; 3],
    pub look: Look,
}

/// Um objeto da cena: os sólidos dele e a distância da parte mais próxima, que ordena a pintura e diz o que fica na
/// frente de um veículo.
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub solids: Vec<Solid>,
    pub near: f64,
}

impl Prop {
    fn new(solids: Vec<Solid>) -> Self {
        let near = solids.iter().map(|solid| solid.near).fold(f64::MAX, f64::min);
        Self { solids, near }
    }
}

/// Bordas do asfalto, para posicionar pelo lado da via.
#[derive(Debug, Clone, Copy)]
pub struct Road {
    pub asphalt_left: f64,
    pub asphalt_right: f64,
}

const POLE_GRAY: [u8; 3] = [120, 122, 126];
const DARK: [u8; 3] = [34, 36, 38];
const LEAF: [u8; 3] = [46, 78, 40];
const BARK: [u8; 3] = [78, 60, 44];

// As seis faces da caixa por extenso leem melhor que três pares nas dezenas de chamadas.
#[allow(clippy::too_many_arguments)]
fn solid(left: f64, right: f64, near: f64, far: f64, bottom: f64, top: f64, color: [u8; 3], look: Look) -> Solid {
    Solid {
        left: left.min(right),
        right: left.max(right),
        near: near.min(far),
        far: near.max(far),
        bottom: bottom.min(top),
        top: bottom.max(top),
        color,
        look,
    }
}

/// Lê a lista de objetos do JSON de `CAMERA_SCENE_PROPS`.
pub fn parse(text: &str, road: Road, seed: u64) -> Result<Vec<Prop>, String> {
    let value: Value = serde_json::from_str(text).map_err(|failure| format!("invalid JSON: {failure}"))?;
    let items = value.as_array().ok_or("expected a JSON array of objects")?;
    let mut props = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match build(item, road, hash(&[seed, 90, index as u64])) {
            Ok(prop) => props.push(prop),
            Err(failure) => eprintln!("scene: CAMERA_SCENE_PROPS item {index} ignored: {failure}"),
        }
    }
    Ok(props)
}

/// Lado da via em que um objeto fica, para a direção em que ele cresce e para onde o braço aponta.
fn side_sign(item: &Value, u: f64) -> f64 {
    match item.get("side").and_then(Value::as_str) {
        Some("left") => -1.0,
        Some("right") => 1.0,
        _ if u < 0.0 => -1.0,
        _ => 1.0,
    }
}

fn number(item: &Value, key: &str, fallback: f64) -> Result<f64, String> {
    match item.get(key) {
        None | Some(Value::Null) => Ok(fallback),
        Some(value) => value
            .as_f64()
            .filter(|number| number.is_finite())
            .ok_or_else(|| format!("`{key}` must be a number")),
    }
}

fn required(item: &Value, key: &str) -> Result<f64, String> {
    item.get(key)
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("`{key}` is required"))
}

/// Posição lateral: `u` explícito ou a borda do asfalto do `side` mais `offset` para fora.
fn lateral(item: &Value, road: Road, default_offset: f64) -> Result<f64, String> {
    if let Some(u) = item.get("u") {
        return u.as_f64().ok_or_else(|| "`u` must be a number".to_owned());
    }
    let offset = number(item, "offset", default_offset)?;
    match item.get("side").and_then(Value::as_str) {
        Some("left") => Ok(road.asphalt_left - offset),
        Some("right") => Ok(road.asphalt_right + offset),
        Some(other) => Err(format!("`side` must be left or right, not {other}")),
        None => Err("`u` or `side` is required".to_owned()),
    }
}

fn color(item: &Value, fallback: [u8; 3]) -> Result<[u8; 3], String> {
    let Some(text) = item.get("color").and_then(Value::as_str) else {
        return Ok(fallback);
    };
    let hex = text.trim_start_matches('#');
    if hex.len() != 6 {
        return Err(format!("`color` must be #rrggbb, not {text}"));
    }
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).map_err(|_| format!("bad `color` {text}"));
    Ok([channel(0)?, channel(2)?, channel(4)?])
}

fn build(item: &Value, road: Road, seed: u64) -> Result<Prop, String> {
    let kind = item.get("type").and_then(Value::as_str).ok_or("`type` is required")?;
    match kind {
        "building" => {
            let side = match item.get("side").and_then(Value::as_str) {
                Some("left") => -1.0,
                Some("right") => 1.0,
                _ => return Err("`side` (left or right) is required".to_owned()),
            };
            let inner = lateral(item, road, 3.5)?;
            let depth = number(item, "depth", 14.0)?.max(1.0);
            let (from, to) = (required(item, "from")?, required(item, "to")?);
            Ok(building(
                inner,
                side,
                from,
                to,
                number(item, "height", 12.0)?,
                depth,
                color(item, [168, 156, 140])?,
            ))
        }
        "pole" => {
            let u = lateral(item, road, 0.6)?;
            Ok(pole(u, required(item, "d")?, number(item, "height", 8.0)?))
        }
        "light" => {
            let u = lateral(item, road, 0.6)?;
            let toward_road = -side_sign(item, u);
            Ok(light(
                u,
                required(item, "d")?,
                number(item, "height", 9.0)?,
                number(item, "arm", 2.5)? * toward_road,
            ))
        }
        "branch" => {
            let u = lateral(item, road, -1.0)?;
            Ok(branch(
                u,
                required(item, "d")?,
                number(item, "width", 5.0)?,
                number(item, "z", 5.0)?,
                number(item, "height", 3.0)?,
                number(item, "depth", 1.5)?,
                number(item, "density", 0.6)?,
                side_sign(item, u),
                seed,
            ))
        }
        "tree" => {
            let u = lateral(item, road, 1.0)?;
            Ok(tree(
                u,
                required(item, "d")?,
                number(item, "height", 7.0)?,
                number(item, "crown", 4.0)?,
                seed,
            ))
        }
        "pmv" => {
            let id = item
                .get("pmv")
                .and_then(Value::as_str)
                .filter(|id| !id.trim().is_empty())
                .ok_or("`pmv` (id in the PMV simulator) is required")?;
            let u = lateral(item, road, 0.5)?;
            Ok(pmv(
                id.trim(),
                u,
                required(item, "d")?,
                number(item, "z", 5.0)?,
                number(item, "width", 3.0)?,
                number(item, "height", 1.5)?,
                side_sign(item, u),
            ))
        }
        "signal" => {
            let u = lateral(item, road, 0.6)?;
            let toward_road = -side_sign(item, u);
            Ok(signal(
                u,
                required(item, "d")?,
                number(item, "height", 5.5)?,
                number(item, "arm", 3.0)? * toward_road,
            ))
        }
        other => Err(format!("unknown `type` {other}")),
    }
}

/// Prédio com a face interna em `inner`, crescendo para o lado `side` por `depth` metros.
pub fn building(inner: f64, side: f64, from: f64, to: f64, height: f64, depth: f64, color: [u8; 3]) -> Prop {
    let outer = inner + side * depth;
    Prop::new(vec![solid(
        inner,
        outer,
        from,
        to,
        0.0,
        height.max(1.0),
        color,
        Look::Facade,
    )])
}

pub fn pole(u: f64, d: f64, height: f64) -> Prop {
    Prop::new(vec![solid(
        u - 0.13,
        u + 0.13,
        d - 0.13,
        d + 0.13,
        0.0,
        height,
        POLE_GRAY,
        Look::Plain,
    )])
}

/// Poste de iluminação: o braço sai do topo `arm` metros na lateral (negativo para a esquerda).
pub fn light(u: f64, d: f64, height: f64, arm: f64) -> Prop {
    let end = u + arm;
    Prop::new(vec![
        solid(
            u - 0.13,
            u + 0.13,
            d - 0.13,
            d + 0.13,
            0.0,
            height,
            POLE_GRAY,
            Look::Plain,
        ),
        solid(
            u,
            end,
            d - 0.07,
            d + 0.07,
            height - 0.12,
            height,
            POLE_GRAY,
            Look::Plain,
        ),
        solid(
            end - 0.35,
            end + 0.35,
            d - 0.2,
            d + 0.2,
            height - 0.3,
            height - 0.12,
            [236, 232, 210],
            Look::Lamp,
        ),
    ])
}

/// Galhos que avançam sobre a via: alguns ramos e tufos de folhas sorteados pela semente. `side` é o lado do tronco
/// (de onde os ramos saem).
#[allow(clippy::too_many_arguments)]
pub fn branch(u: f64, d: f64, width: f64, z: f64, height: f64, depth: f64, density: f64, side: f64, seed: u64) -> Prop {
    let (width, height, depth) = (width.max(0.5), height.max(0.3), depth.max(0.3));
    let density = density.clamp(0.05, 1.0);
    let (u0, u1) = (u - width / 2.0, u + width / 2.0);
    let mut solids = Vec::new();
    // Ramos: barras finas da borda do tronco até o meio da copa.
    let root = if side < 0.0 { u0 } else { u1 };
    for n in 0..3u64 {
        let tip = u0 + width * (0.15 + 0.7 * unit(hash(&[seed, 1, n])));
        let level = z + height * (0.2 + 0.6 * unit(hash(&[seed, 2, n])));
        let at = d + depth * unit(hash(&[seed, 3, n]));
        solids.push(solid(
            root,
            tip,
            at - 0.05,
            at + 0.05,
            level - 0.06,
            level + 0.06,
            BARK,
            Look::Plain,
        ));
    }
    // Tufos: o número cresce com a área e com a densidade.
    let clumps = ((width * height * 3.0 * density).round() as u64).clamp(4, 160);
    for n in 0..clumps {
        let size = 0.35 + 0.5 * unit(hash(&[seed, 10, n]));
        let cu = u0 + (width - size) * unit(hash(&[seed, 11, n]));
        let cz = z + (height - size) * unit(hash(&[seed, 12, n]));
        let cd = d + (depth - size * 0.6).max(0.0) * unit(hash(&[seed, 13, n]));
        let tone = 0.8 + 0.4 * unit(hash(&[seed, 14, n]));
        let leaf = LEAF.map(|channel| (f64::from(channel) * tone).min(255.0) as u8);
        solids.push(solid(
            cu,
            cu + size,
            cd,
            cd + size * 0.6,
            cz,
            cz + size,
            leaf,
            Look::Foliage,
        ));
    }
    Prop::new(solids)
}

pub fn tree(u: f64, d: f64, height: f64, crown: f64, seed: u64) -> Prop {
    let crown = crown.max(1.0);
    let trunk_top = (height - crown * 0.8).max(1.0);
    let mut prop = branch(
        u,
        d - crown / 2.0,
        crown,
        trunk_top,
        height - trunk_top,
        crown,
        0.8,
        0.0,
        seed,
    );
    prop.solids.retain(|solid| solid.look == Look::Foliage);
    prop.solids.push(solid(
        u - 0.2,
        u + 0.2,
        d - 0.2,
        d + 0.2,
        0.0,
        trunk_top + 0.5,
        BARK,
        Look::Plain,
    ));
    Prop::new(prop.solids)
}

/// PMV em pórtico lateral: dois pés até a base do painel e o painel voltado para a câmera.
pub fn pmv(id: &str, u: f64, d: f64, z: f64, width: f64, height: f64, side: f64) -> Prop {
    let (width, height) = (width.max(0.5), height.max(0.3));
    // O painel fica todo para dentro da via a partir do pé de fora.
    let (left, right) = if side < 0.0 { (u, u + width) } else { (u - width, u) };
    let mut solids = vec![solid(
        left,
        right,
        d,
        d + 0.4,
        z,
        z + height,
        DARK,
        Look::PmvBoard(id.to_owned()),
    )];
    for foot in [left + 0.25, right - 0.25] {
        solids.push(solid(
            foot - 0.1,
            foot + 0.1,
            d + 0.1,
            d + 0.3,
            0.0,
            z,
            POLE_GRAY,
            Look::Plain,
        ));
    }
    Prop::new(solids)
}

/// Placa de trânsito: coluna e a chapa no alto. `facing` diz se a chapa olha para a câmera (fina na distância) ou
/// para o lado (fina na lateral).
pub fn sign(u: f64, d: f64, facing: bool, color: [u8; 3]) -> Prop {
    let (half_u, half_d) = if facing { (0.4, 0.03) } else { (0.03, 0.4) };
    Prop::new(vec![
        solid(u - 0.05, u + 0.05, d - 0.05, d + 0.05, 0.0, 2.2, POLE_GRAY, Look::Plain),
        solid(
            u - half_u,
            u + half_u,
            d - half_d,
            d + half_d,
            2.2,
            3.0,
            color,
            Look::Plain,
        ),
    ])
}

/// O que um objeto gravado (`recording.rs`) é.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Building,
    House,
    Light,
    Tree,
    Sign,
}

const FACADES: [[u8; 3]; 6] = [
    [196, 186, 168],
    [170, 160, 150],
    [214, 204, 184],
    [150, 156, 166],
    [188, 150, 120],
    [226, 222, 210],
];
const SIGNS: [[u8; 3]; 3] = [[200, 40, 36], [30, 80, 170], [230, 200, 40]];

/// Um objeto gravado já no referencial da câmera: centro em (`u`, `d`), `size` metros de lado (prédio e casa) ou de
/// copa (árvore), `height` de altura. `toward_road` é o lado da via (sinal da lateral) e `facing` diz se a frente do
/// objeto olha para a câmera.
#[allow(clippy::too_many_arguments)]
pub fn fixture(kind: Kind, u: f64, d: f64, size: f64, height: f64, toward_road: f64, facing: bool, seed: u64) -> Prop {
    let pick = |list: &[[u8; 3]]| list[(hash(&[seed, 1]) % list.len() as u64) as usize];
    let half = size / 2.0;
    match kind {
        Kind::Building | Kind::House => building(u - half, 1.0, d - half, d + half, height, size, pick(&FACADES)),
        Kind::Light => light(u, d, height, 1.6 * toward_road),
        Kind::Tree => tree(u, d, height, size, seed),
        Kind::Sign => sign(u, d, facing, pick(&SIGNS)),
    }
}

/// Semáforo: coluna, braço sobre a via e o grupo focal (três lâmpadas) na ponta, voltado para a câmera.
pub fn signal(u: f64, d: f64, height: f64, arm: f64) -> Prop {
    let end = u + arm;
    Prop::new(vec![
        solid(u - 0.1, u + 0.1, d - 0.1, d + 0.1, 0.0, height, POLE_GRAY, Look::Plain),
        solid(u, end, d - 0.06, d + 0.06, height - 0.1, height, POLE_GRAY, Look::Plain),
        solid(
            end - 0.2,
            end + 0.2,
            d - 0.15,
            d + 0.15,
            height - 1.3,
            height - 0.1,
            DARK,
            Look::SignalHead,
        ),
    ])
}

/// O conjunto pronto de uma esquina com a transversal em `cross_near`..`cross_far`: prédios nas quatro esquinas,
/// postes de luz, um galho sobre a pista da esquerda, o semáforo e, com `pmv_id`, um PMV na margem direita.
pub fn preset(road: Road, cross_near: f64, cross_far: f64, pmv_id: Option<&str>, seed: u64) -> Vec<Prop> {
    let (left, right) = (road.asphalt_left - 3.5, road.asphalt_right + 3.5);
    let mut props = vec![
        building(right, 1.0, 12.0, cross_near - 4.0, 14.0, 16.0, [176, 160, 138]),
        building(left, -1.0, 9.0, cross_near - 4.0, 19.0, 14.0, [150, 156, 166]),
        building(
            right,
            1.0,
            cross_far + 4.0,
            cross_far + 34.0,
            24.0,
            18.0,
            [196, 186, 170],
        ),
        building(
            left,
            -1.0,
            cross_far + 4.0,
            cross_far + 26.0,
            9.0,
            12.0,
            [164, 120, 100],
        ),
        light(road.asphalt_right + 0.6, 24.0, 9.0, -2.5),
        light(road.asphalt_left - 0.6, 36.0, 9.0, 2.5),
        pole(road.asphalt_right + 0.6, cross_near - 2.5, 7.5),
        // Copa que avança sobre as faixas que vêm para a câmera, alta o bastante para os veículos passarem embaixo:
        // tapa, em parte e de vez em quando, quem vem de longe por elas.
        branch(
            road.asphalt_left + 4.75,
            16.0,
            9.5,
            6.3,
            2.6,
            2.0,
            0.5,
            -1.0,
            hash(&[seed, 91]),
        ),
        tree(road.asphalt_left - 1.5, cross_far + 40.0, 7.0, 4.5, hash(&[seed, 92])),
        signal(road.asphalt_right + 0.6, cross_far + 1.5, 5.5, -3.5),
    ];
    if let Some(id) = pmv_id {
        props.push(pmv(id, road.asphalt_right + 0.5, 30.0, 5.0, 3.2, 1.6, 1.0));
    }
    props
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROAD: Road = Road {
        asphalt_left: -9.5,
        asphalt_right: 9.5,
    };

    #[test]
    fn every_type_parses_and_a_bad_item_is_skipped() {
        let text = r##"[
            {"type": "building", "side": "right", "from": 20, "to": 40, "height": 15, "color": "#102030"},
            {"type": "pole", "side": "left", "d": 25},
            {"type": "light", "u": 11, "d": 30},
            {"type": "branch", "side": "left", "d": 18, "density": 0.5},
            {"type": "tree", "side": "right", "d": 60},
            {"type": "pmv", "pmv": "fleet-001", "side": "right", "d": 35},
            {"type": "signal", "side": "right", "d": 50},
            {"type": "pmv", "side": "right", "d": 35},
            {"type": "rocket"}
        ]"##;
        let props = parse(text, ROAD, 1).unwrap();
        assert_eq!(props.len(), 7);
        let building = &props[0].solids[0];
        assert_eq!(
            (building.left, building.right, building.near, building.top),
            (13.0, 27.0, 20.0, 15.0)
        );
        assert_eq!(building.color, [0x10, 0x20, 0x30]);
        assert!(matches!(&props[5].solids[0].look, Look::PmvBoard(id) if id == "fleet-001"));
        // O braço do poste da direita aponta para a via (esquerda).
        let arm = &props[2].solids[1];
        assert!(arm.left < 11.0 && arm.right <= 11.0 + 1e-9);
    }

    #[test]
    fn branches_are_deterministic_and_stay_inside_their_volume() {
        let a = branch(-8.0, 20.0, 5.0, 5.0, 3.0, 1.5, 0.6, -1.0, 7);
        assert_eq!(a, branch(-8.0, 20.0, 5.0, 5.0, 3.0, 1.5, 0.6, -1.0, 7));
        assert_ne!(a, branch(-8.0, 20.0, 5.0, 5.0, 3.0, 1.5, 0.6, -1.0, 8));
        for solid in a.solids.iter().filter(|solid| solid.look == Look::Foliage) {
            assert!(solid.left >= -10.5 - 1e-9 && solid.right <= -5.5 + 1e-9);
            assert!(solid.bottom >= 5.0 - 1e-9 && solid.top <= 8.0 + 1e-9);
        }
        let nearest = a.solids.iter().map(|solid| solid.near).fold(f64::MAX, f64::min);
        assert_eq!(a.near, nearest);
        assert!((19.9..21.5).contains(&a.near));
    }

    #[test]
    fn the_preset_keeps_the_crossing_clear() {
        let props = preset(ROAD, 46.5, 53.5, Some("fleet-002"), 3);
        assert!(
            props
                .iter()
                .any(|prop| prop.solids.iter().any(|solid| solid.look == Look::SignalHead))
        );
        for solid in props.iter().flat_map(|prop| &prop.solids) {
            if solid.look == Look::Facade {
                assert!(solid.far <= 46.5 || solid.near >= 53.5, "{solid:?} blocks the crossing");
            }
        }
    }
}
