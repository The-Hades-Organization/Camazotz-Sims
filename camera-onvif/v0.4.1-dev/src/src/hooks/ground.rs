//! Chão desenhado a partir da rede da gravação (`recording.rs`): faixas, cruzamentos, calçadas e pinturas no
//! desenho real das ruas, no lugar da via reta sintética.
//!
//! O fundo (`video::background`) pergunta, pixel a pixel, o que há no ponto do chão; a resposta vem de uma grade
//! montada uma vez por câmera com os trechos de faixa e os cruzamentos em volta dela.

/// Uma faixa da rede: a linha do meio (em metros da rede, no sentido de quem dirige) e o que a pintura precisa.
#[derive(Clone, Debug)]
pub struct NetLane {
    pub shape: Vec<(f64, f64)>,
    pub width: f64,
    /// Posição contada da direita de quem dirige: 0 é a faixa da direita.
    pub index: usize,
    pub count: usize,
    /// Há o sentido contrário colado do lado esquerdo.
    pub opposite: bool,
    /// Termina num semáforo: leva faixa de pedestres e linha de retenção.
    pub signal: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Network {
    pub lanes: Vec<NetLane>,
    /// Contorno de cada cruzamento.
    pub junctions: Vec<Vec<(f64, f64)>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Asphalt,
    Sidewalk,
    Off,
}

/// O que há num ponto do chão: a superfície e quanto do pixel as linhas brancas e amarelas cobrem (0 a 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub surface: Surface,
    pub white: f64,
    pub yellow: f64,
}

const SIDEWALK_M: f64 = 3.5;
const CELL_M: f64 = 3.0;
/// Folga nas emendas das curvas, para não abrir fresta entre dois trechos da mesma faixa.
const JOINT_M: f64 = 0.25;
/// Tracejado das divisas: 3 m pintados a cada 10 m, contínuo nos últimos metros antes do cruzamento.
const DASH_M: f64 = 3.0;
const DASH_PERIOD_M: f64 = 10.0;
const SOLID_BEFORE_END_M: f64 = 15.0;

struct Segment {
    lane: usize,
    from: (f64, f64),
    direction: (f64, f64),
    length: f64,
    /// Distância do começo da faixa até `from`.
    start: f64,
}

enum Item {
    Segment(usize),
    Junction(usize),
}

/// Contorno de um cruzamento com os cantos da caixa que o envolve.
type Outline = (Vec<(f64, f64)>, (f64, f64), (f64, f64));

pub struct Ground {
    origin: (f64, f64),
    columns: usize,
    rows: usize,
    cells: Vec<Vec<Item>>,
    segments: Vec<Segment>,
    lanes: Vec<(NetLane, f64)>,
    /// Contorno de cada cruzamento e a caixa que o envolve, testada antes do contorno.
    junctions: Vec<Outline>,
}

impl std::fmt::Debug for Ground {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Ground")
            .field("lanes", &self.lanes.len())
            .field("junctions", &self.junctions.len())
            .finish_non_exhaustive()
    }
}

impl Ground {
    /// A grade do chão num raio de `radius` metros de (`x`, `y`); `None` quando a rede não tem faixa ali.
    pub fn around(network: &Network, x: f64, y: f64, radius: f64) -> Option<Ground> {
        let near = |point: &(f64, f64)| (point.0 - x).abs() <= radius && (point.1 - y).abs() <= radius;
        let columns = (2.0 * radius / CELL_M).ceil() as usize;
        let mut ground = Ground {
            origin: (x - radius, y - radius),
            columns,
            rows: columns,
            cells: (0..columns * columns).map(|_| Vec::new()).collect(),
            segments: Vec::new(),
            lanes: Vec::new(),
            junctions: Vec::new(),
        };
        for lane in &network.lanes {
            if lane.shape.len() < 2 || !lane.shape.iter().any(near) {
                continue;
            }
            let number = ground.lanes.len();
            let mut start = 0.0;
            let reach = lane.width / 2.0 + SIDEWALK_M;
            for pair in lane.shape.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                let length = (to.0 - from.0).hypot(to.1 - from.1);
                if length < 1e-6 {
                    continue;
                }
                let segment = ground.segments.len();
                ground.segments.push(Segment {
                    lane: number,
                    from,
                    direction: ((to.0 - from.0) / length, (to.1 - from.1) / length),
                    length,
                    start,
                });
                ground.file_along(from, to, reach, segment);
                start += length;
            }
            ground.lanes.push((lane.clone(), start));
        }
        for polygon in &network.junctions {
            if polygon.len() < 3 || !polygon.iter().any(near) {
                continue;
            }
            let number = ground.junctions.len();
            let low = polygon
                .iter()
                .fold((f64::MAX, f64::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
            let high = polygon
                .iter()
                .fold((f64::MIN, f64::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
            ground.file(low, high, || Item::Junction(number));
            ground.junctions.push((polygon.clone(), low, high));
        }
        (!ground.lanes.is_empty()).then_some(ground)
    }

    /// Põe o trecho só nas células que ficam a até `reach` metros dele (a caixa de um trecho em diagonal pega
    /// muitas células que ele nem toca).
    fn file_along(&mut self, from: (f64, f64), to: (f64, f64), reach: f64, segment: usize) {
        let column = |x: f64| ((x - self.origin.0) / CELL_M).floor().max(0.0) as usize;
        let row = |y: f64| ((y - self.origin.1) / CELL_M).floor().max(0.0) as usize;
        let (c0, c1) = (
            column(from.0.min(to.0) - reach),
            column(from.0.max(to.0) + reach).min(self.columns - 1),
        );
        let (r0, r1) = (
            row(from.1.min(to.1) - reach),
            row(from.1.max(to.1) + reach).min(self.rows - 1),
        );
        let limit = reach + CELL_M * std::f64::consts::FRAC_1_SQRT_2;
        for r in r0..=r1 {
            for c in c0..=c1 {
                let center = (
                    self.origin.0 + (c as f64 + 0.5) * CELL_M,
                    self.origin.1 + (r as f64 + 0.5) * CELL_M,
                );
                if distance_to_segment(center, from, to) <= limit {
                    self.cells[r * self.columns + c].push(Item::Segment(segment));
                }
            }
        }
    }

    fn file(&mut self, low: (f64, f64), high: (f64, f64), item: impl Fn() -> Item) {
        let column = |x: f64| ((x - self.origin.0) / CELL_M).floor();
        let row = |y: f64| ((y - self.origin.1) / CELL_M).floor();
        let last_column = self.columns as f64 - 1.0;
        let last_row = self.rows as f64 - 1.0;
        let (c0, c1) = (column(low.0).max(0.0), column(high.0).min(last_column));
        let (r0, r1) = (row(low.1).max(0.0), row(high.1).min(last_row));
        if c0 > c1 || r0 > r1 {
            return;
        }
        for r in r0 as usize..=r1 as usize {
            for c in c0 as usize..=c1 as usize {
                self.cells[r * self.columns + c].push(item());
            }
        }
    }

    /// O chão no ponto (`x`, `y`) da rede, com as linhas na largura de um pixel de `pixel_m` metros.
    pub fn at(&self, x: f64, y: f64, pixel_m: f64) -> Spot {
        let mut spot = Spot {
            surface: Surface::Off,
            white: 0.0,
            yellow: 0.0,
        };
        let column = ((x - self.origin.0) / CELL_M).floor();
        let row = ((y - self.origin.1) / CELL_M).floor();
        if column < 0.0 || row < 0.0 || column >= self.columns as f64 || row >= self.rows as f64 {
            return spot;
        }
        for item in &self.cells[row as usize * self.columns + column as usize] {
            match *item {
                Item::Junction(number) => {
                    let (polygon, low, high) = &self.junctions[number];
                    let boxed = x >= low.0 && x <= high.0 && y >= low.1 && y <= high.1;
                    if boxed && inside(polygon, (x, y)) {
                        spot.surface = Surface::Asphalt;
                    }
                }
                Item::Segment(number) => self.lane_spot(&self.segments[number], (x, y), pixel_m, &mut spot),
            }
        }
        spot
    }

    fn lane_spot(&self, segment: &Segment, point: (f64, f64), pixel_m: f64, spot: &mut Spot) {
        let (dx, dy) = (point.0 - segment.from.0, point.1 - segment.from.1);
        let along = dx * segment.direction.0 + dy * segment.direction.1;
        if along < -JOINT_M || along > segment.length + JOINT_M {
            return;
        }
        // Positiva à direita de quem dirige.
        let lateral = dx * segment.direction.1 - dy * segment.direction.0;
        let (lane, lane_length) = &self.lanes[segment.lane];
        let half = lane.width / 2.0;
        if lateral.abs() > half {
            let outer_right = lateral > half && lane.index == 0;
            let outer_left = lateral < -half && lane.index + 1 == lane.count && !lane.opposite;
            if (outer_right || outer_left) && lateral.abs() <= half + SIDEWALK_M && spot.surface == Surface::Off {
                spot.surface = Surface::Sidewalk;
            }
            return;
        }
        spot.surface = Surface::Asphalt;
        let s = segment.start + along.clamp(0.0, segment.length);
        let (white, yellow) = lane_paint(lane, *lane_length, lateral, s, pixel_m);
        spot.white = spot.white.max(white);
        spot.yellow = spot.yellow.max(yellow);
    }
}

/// Linhas de uma faixa no ponto a `lateral` metros do meio dela e `s` metros do começo: bordas, divisas
/// tracejadas, a divisa amarela com o sentido contrário e, antes de semáforo, a faixa de pedestres e a retenção.
fn lane_paint(lane: &NetLane, length: f64, lateral: f64, s: f64, pixel_m: f64) -> (f64, f64) {
    let half = lane.width / 2.0;
    let to_end = length - s;
    if lane.signal {
        if (4.6..=5.0).contains(&to_end) {
            return (1.0, 0.0);
        }
        if (1.0..=4.0).contains(&to_end) && (lateral + half).rem_euclid(1.0) < 0.5 {
            return (1.0, 0.0);
        }
    }
    let cover = |center: f64, width: f64| {
        let (low, high) = (lateral - pixel_m / 2.0, lateral + pixel_m / 2.0);
        ((high.min(center + width) - low.max(center - width)).max(0.0) / pixel_m).min(1.0)
    };
    let dashed = to_end < SOLID_BEFORE_END_M || s.rem_euclid(DASH_PERIOD_M) < DASH_M;
    let mut white: f64 = 0.0;
    let mut yellow: f64 = 0.0;
    if lane.index == 0 {
        white = white.max(cover(half - 0.12, 0.08));
    } else if dashed {
        white = white.max(cover(half, 0.08));
    }
    if lane.index + 1 == lane.count {
        if lane.opposite {
            yellow = yellow.max(cover(-half + 0.12, 0.06));
        } else {
            white = white.max(cover(-half + 0.12, 0.08));
        }
    } else if dashed {
        white = white.max(cover(-half, 0.08));
    }
    (white, yellow)
}

fn distance_to_segment(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length2 = dx * dx + dy * dy;
    let t = if length2 == 0.0 {
        0.0
    } else {
        (((point.0 - from.0) * dx + (point.1 - from.1) * dy) / length2).clamp(0.0, 1.0)
    };
    (from.0 + dx * t - point.0).hypot(from.1 + dy * t - point.1)
}

/// Ponto dentro do polígono, pela regra do número de cruzamentos.
fn inside(polygon: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
    let mut odd = false;
    let mut previous = polygon[polygon.len() - 1];
    for &current in polygon {
        if (current.1 > y) != (previous.1 > y) {
            let crossing = current.0 + (y - current.1) * (previous.0 - current.0) / (previous.1 - current.1);
            if x < crossing {
                odd = !odd;
            }
        }
        previous = current;
    }
    odd
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Duas faixas para o norte (x de 0 a 7, de y = 0 a 100) com o sentido contrário à esquerda, terminando num
    /// semáforo, e um cruzamento quadrado logo depois.
    fn network() -> Network {
        let lane = |index: usize, x: f64| NetLane {
            shape: vec![(x, 0.0), (x, 100.0)],
            width: 3.5,
            index,
            count: 2,
            opposite: true,
            signal: true,
        };
        Network {
            lanes: vec![lane(0, 5.25), lane(1, 1.75)],
            junctions: vec![vec![(-7.0, 100.0), (7.0, 100.0), (7.0, 114.0), (-7.0, 114.0)]],
        }
    }

    #[test]
    fn lanes_and_junctions_are_asphalt_and_the_outside_is_sidewalk_then_off() {
        let ground = Ground::around(&network(), 0.0, 50.0, 120.0).expect("lanes nearby");
        assert_eq!(ground.at(3.0, 50.0, 0.05).surface, Surface::Asphalt);
        assert_eq!(ground.at(0.0, 107.0, 0.05).surface, Surface::Asphalt);
        assert_eq!(ground.at(9.0, 50.0, 0.05).surface, Surface::Sidewalk);
        assert_eq!(ground.at(12.0, 50.0, 0.05).surface, Surface::Off);
        // Do lado do sentido contrário não há calçada: ali ficaria a outra mão.
        assert_eq!(ground.at(-2.0, 50.0, 0.05).surface, Surface::Off);
        assert!(Ground::around(&network(), 1000.0, 1000.0, 50.0).is_none());
    }

    #[test]
    fn paints_the_edges_the_dashes_the_yellow_divider_and_the_stop_line() {
        let ground = Ground::around(&network(), 0.0, 50.0, 120.0).expect("lanes nearby");
        assert!(ground.at(6.88, 50.0, 0.05).white > 0.9, "borda da direita");
        assert!(
            ground.at(0.12, 50.0, 0.05).yellow > 0.9,
            "divisa com o sentido contrário"
        );
        assert!(ground.at(3.5, 51.0, 0.05).white > 0.9, "tracejado pintado");
        assert_eq!(ground.at(3.5, 55.0, 0.05).white, 0.0, "tracejado no vão");
        assert!(ground.at(3.5, 90.0, 0.05).white > 0.9, "contínuo perto do cruzamento");
        assert_eq!(ground.at(2.0, 95.2, 0.05).white, 1.0, "retenção");
        assert_eq!(ground.at(2.0, 70.0, 0.05).white, 0.0);
    }
}
