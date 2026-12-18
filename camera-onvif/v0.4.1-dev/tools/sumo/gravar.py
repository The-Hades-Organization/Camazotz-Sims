#!/usr/bin/env python3
"""Grava uma simulação do SUMO num arquivo `.camrec` que o simulador de câmeras toca em laço.

O SUMO roda uma vez, aqui, e não no cluster: o arquivo leva as posições de cada veículo a cada `--passo` segundos, os
estados dos semáforos e os pontos de câmera, cada um com as faixas da rua, o cruzamento à frente e o semáforo de cada
rua. Cada câmera do simulador escolhe um ponto (`CAMERA_SCENE_RECORDING_VIEW`) e desenha o que dali se vê. A rede, os
prédios e os postes também vão no arquivo, para uma câmera que desenhe a cidade inteira; a de hoje usa os do preset.

Sem `--rede`, gera uma grade de quarteirões com semáforos (`netgenerate`). Com `--rede`, usa a rede dada (por exemplo
a que o `ms-net-clip-builder` compila ou uma do OpenStreetMap); prédios só saem na grade gerada aqui.

Uso (com o SUMO instalado, por exemplo `pip install eclipse-sumo`):

    python3 gravar.py --saida cidade.camrec --duracao 1800 --cameras 10
"""

import argparse
import json
import math
import os
import random
import shutil
import struct
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from collections import defaultdict

MAGIC = b"CAMREC1\n"

# Tipos de veículo: classe do analítico, forma no desenho, tamanho (comprimento, largura, altura) em metros, peso na
# mistura e o que o SUMO usa para dirigir.
TYPES = [
    ("hatch", "car", "hatch", (3.9, 1.72, 1.48), 26, dict(vClass="passenger", accel=2.6, decel=4.5, maxSpeed=40)),
    ("sedan", "car", "sedan", (4.6, 1.78, 1.45), 24, dict(vClass="passenger", accel=2.6, decel=4.5, maxSpeed=45)),
    ("suv", "car", "suv", (4.6, 1.85, 1.72), 16, dict(vClass="passenger", accel=2.4, decel=4.5, maxSpeed=45)),
    ("pickup", "car", "pickup", (5.3, 1.9, 1.8), 8, dict(vClass="passenger", accel=2.2, decel=4.5, maxSpeed=40)),
    ("van", "car", "van", (5.2, 2.0, 2.3), 6, dict(vClass="delivery", accel=1.8, decel=4.0, maxSpeed=35)),
    ("moto", "motorcycle", "moto", (2.1, 0.8, 1.4), 10, dict(vClass="motorcycle", accel=3.5, decel=6.0, maxSpeed=40)),
    ("bus", "bus", "bus", (12.0, 2.55, 3.2), 4, dict(vClass="bus", accel=1.2, decel=4.0, maxSpeed=25)),
    ("truck", "truck", "truck", (9.0, 2.5, 3.6), 4, dict(vClass="truck", accel=1.1, decel=4.0, maxSpeed=25)),
    ("vuc", "truck", "box", (6.5, 2.2, 3.0), 2, dict(vClass="truck", accel=1.3, decel=4.0, maxSpeed=30)),
]


def sumo_home():
    try:
        import sumo  # noqa: PLC0415

        return os.path.dirname(sumo.__file__)
    except ImportError:
        home = os.environ.get("SUMO_HOME")
        if not home:
            sys.exit("SUMO não encontrado: instale `eclipse-sumo` ou defina SUMO_HOME")
        return home


def binary(home, name):
    path = os.path.join(home, "bin", name)
    return path if os.path.exists(path) else shutil.which(name) or sys.exit(f"{name} não encontrado")


def run(command):
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"falhou: {' '.join(command)}\n{result.stdout}\n{result.stderr}")


def shape(text):
    return [tuple(float(v) for v in point.split(",")[:2]) for point in text.split()]


def offset_polyline(points, distance):
    """A polilinha deslocada `distance` metros para a esquerda do sentido dela."""
    shifted = []
    for index, (x, y) in enumerate(points):
        a = points[max(index - 1, 0)]
        b = points[min(index + 1, len(points) - 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        norm = math.hypot(dx, dy) or 1.0
        shifted.append((x - dy / norm * distance, y + dx / norm * distance))
    return shifted


def read_net(path):
    root = ET.parse(path).getroot()
    edges, lanes, junctions = {}, [], []
    lane_index = {}
    for edge in root.iter("edge"):
        if edge.get("function") == "internal":
            continue
        edge_lanes = [lane for lane in edge.iter("lane") if "pedestrian" != lane.get("allow")]
        count = len(edge_lanes)
        edges[edge.get("id")] = dict(
            id=edge.get("id"), sources=edge.get("from"), to=edge.get("to"), lanes=[], count=count,
            name=edge.get("name") or "", kind=edge.get("type") or "",
            speed=max((float(lane.get("speed", 0)) for lane in edge_lanes), default=0.0),
        )
        for position, lane in enumerate(edge_lanes):
            record = dict(
                id=lane.get("id"),
                edge=edge.get("id"),
                index=position,
                count=count,
                width=float(lane.get("width", 3.2)),
                shape=shape(lane.get("shape")),
                length=float(lane.get("length")),
            )
            lane_index[record["id"]] = len(lanes)
            lanes.append(record)
            edges[edge.get("id")]["lanes"].append(record)
    for junction in root.iter("junction"):
        if junction.get("type") == "internal" or not junction.get("shape"):
            continue
        junctions.append(
            dict(
                id=junction.get("id"),
                type=junction.get("type"),
                x=float(junction.get("x")),
                y=float(junction.get("y")),
                shape=shape(junction.get("shape")),
            )
        )
    links = defaultdict(list)
    for connection in root.iter("connection"):
        tl = connection.get("tl")
        if not tl or connection.get("from", "").startswith(":"):
            continue
        lane = f"{connection.get('from')}_{connection.get('fromLane')}"
        links[lane].append((tl, int(connection.get("linkIndex")), connection.get("dir")))
    tls_nodes = {tl.get("id") for tl in root.iter("tlLogic")}
    location = root.find("location")
    place = dict(
        offset=[float(value) for value in location.get("netOffset").split(",")],
        proj=location.get("projParameter"),
    ) if location is not None else None
    return edges, lanes, lane_index, junctions, links, tls_nodes, place


def opposite(edges):
    pairs = {}
    by_ends = {(edge["sources"], edge["to"]): name for name, edge in edges.items()}
    for name, edge in edges.items():
        pairs[name] = by_ends.get((edge["to"], edge["sources"]))
    return pairs


def write_types(path):
    with open(path, "w") as out:
        out.write("<additional>\n  <vTypeDistribution id=\"mix\">\n")
        for name, _, _, (length, width, height), weight, extra in TYPES:
            attributes = " ".join(f'{key}="{value}"' for key, value in extra.items())
            out.write(
                f'    <vType id="{name}" length="{length}" width="{width}" height="{height}" minGap="2.0" '
                f'sigma="0.5" speedDev="0.1" probability="{weight}" {attributes}/>\n'
            )
        out.write("  </vTypeDistribution>\n</additional>\n")


HIGHWAY_SPEED = 80 / 3.6
SIDEWALK = 3.5


def is_highway(edge):
    """Rodovia ou via expressa: sem prédio, casa, placa nem árvore na beira."""
    return any(word in edge["kind"] for word in ("motorway", "trunk")) or edge["speed"] >= HIGHWAY_SPEED


class Clearance:
    """Distância de um ponto até o asfalto mais próximo (faixas e cruzamentos), por uma grade de 10 m."""

    CELL = 10.0

    def __init__(self, lanes, junctions):
        self.cells = defaultdict(list)
        for lane in lanes:
            for a, b in zip(lane["shape"], lane["shape"][1:]):
                self.file(a, b, lane["width"] / 2)
        for junction in junctions:
            ring = junction["shape"]
            for a, b in zip(ring, ring[1:] + ring[:1]):
                self.file(a, b, 0.0)

    def file(self, a, b, half):
        reach = half + 30.0
        for cx in range(int((min(a[0], b[0]) - reach) // self.CELL), int((max(a[0], b[0]) + reach) // self.CELL) + 1):
            for cy in range(int((min(a[1], b[1]) - reach) // self.CELL), int((max(a[1], b[1]) + reach) // self.CELL) + 1):
                self.cells[(cx, cy)].append((a, b, half))

    def __call__(self, x, y):
        best = 30.0
        for (ax, ay), (bx, by), half in self.cells.get((int(x // self.CELL), int(y // self.CELL)), ()):
            length2 = (bx - ax) ** 2 + (by - ay) ** 2
            t = 0.0 if length2 == 0 else max(0.0, min(1.0, ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / length2))
            best = min(best, math.hypot(ax + (bx - ax) * t - x, ay + (by - ay) * t - y) - half)
        return best


def street_props(edges, junctions, rng):
    """Casas, prédios, postes, árvores e placas do lado direito de cada rua (os dois lados quando ela tem mão dupla),
    fora das rodovias e sempre a uma distância segura do asfalto. Não querem ser fiéis: só dar à imagem o que
    atrapalha o analítico de verdade."""
    lanes = [lane for edge in edges.values() for lane in edge["lanes"]]
    clear = Clearance(lanes, junctions)
    props, footprints = [], []

    def free(x, y, radius):
        return all(math.hypot(x - fx, y - fy) > radius + fr for fx, fy, fr in footprints)

    def add(kind, x, y, size, height, heading, radius):
        footprints.append((x, y, radius))
        props.append(dict(k=kind, x=round(x, 2), y=round(y, 2), s=round(size, 2), h=round(height, 1), f=round(heading, 1)))

    for edge in sorted(edges.values(), key=lambda edge: edge["id"]):
        if not edge["lanes"] or is_highway(edge):
            continue
        right = min(edge["lanes"], key=lambda lane: lane["index"])
        points = right["shape"]
        half = right["width"] / 2
        walked = 0.0
        total = sum(math.dist(a, b) for a, b in zip(points, points[1:]))
        if total < 20:
            continue
        next_light, next_tree, next_lot = rng.uniform(5, 30), rng.uniform(3, 15), rng.uniform(0, 6)
        sign_at = total - rng.uniform(12, 25) if total > 40 and rng.random() < 0.6 else None
        for (ax, ay), (bx, by) in zip(points, points[1:]):
            length = math.hypot(bx - ax, by - ay)
            if length == 0:
                continue
            ux, uy = (bx - ax) / length, (by - ay) / length
            nx, ny = uy, -ux
            heading = math.degrees(math.atan2(ux, uy)) % 360

            def at(along, out):
                return ax + ux * along + nx * out, ay + uy * along + ny * out

            for along in [i * 1.0 for i in range(int(length))]:
                here = walked + along
                if here < 8 or here > total - 8:
                    continue
                if here >= next_light:
                    x, y = at(along, half + 0.6)
                    if clear(x, y) > 0.5 and free(x, y, 0.3):
                        add("p", x, y, 0.3, rng.uniform(7.5, 9.5), heading, 0.3)
                    next_light = here + rng.uniform(28, 40)
                if here >= next_tree:
                    if rng.random() < 0.55:
                        crown = rng.uniform(3.0, 6.0)
                        x, y = at(along, half + SIDEWALK - 1.0)
                        if clear(x, y) > 1.0 and free(x, y, 0.8):
                            add("t", x, y, crown, rng.uniform(5.0, 10.0), heading, 0.8)
                    next_tree = here + rng.uniform(9, 18)
                if sign_at is not None and here >= sign_at:
                    x, y = at(along, half + 0.4)
                    if clear(x, y) > 0.3 and free(x, y, 0.3):
                        add("s", x, y, 0.8, 3.0, heading, 0.3)
                    sign_at = None
                if here >= next_lot:
                    tall = rng.random() < 0.3
                    size = rng.uniform(12, 18) if tall else rng.uniform(7, 11)
                    radius = size / 2 * 1.42
                    x, y = at(along + size / 2, half + SIDEWALK + 1.0 + radius)
                    if rng.random() > 0.15 and clear(x, y) > radius + 0.5 and free(x, y, radius):
                        height = rng.choice([12, 18, 24, 33, 45]) if tall else rng.uniform(3.5, 7.0)
                        add("b" if tall else "h", x, y, size, height * rng.uniform(0.9, 1.1), heading, radius)
                    next_lot = here + size + rng.uniform(1, 5)
            walked += length
    return props


def walk_back(points, distance):
    """O ponto a `distance` metros do fim da polilinha, voltando por ela; `None` se ela for mais curta."""
    left = distance
    for (ax, ay), (bx, by) in zip(reversed(points[:-1]), reversed(points[1:])):
        length = math.hypot(bx - ax, by - ay)
        if length >= left and length > 0:
            return bx + (ax - bx) * left / length, by + (ay - by) * left / length
        left -= length
    return None


def crossings(edges):
    """Cruzamentos de verdade: pontos onde a rede encontra três ou mais vizinhos distintos."""
    around = defaultdict(set)
    for edge in edges.values():
        around[edge["sources"]].add(edge["to"])
        around[edge["to"]].add(edge["sources"])
    return {node for node, others in around.items() if len(others) >= 3}


def pick_views(edges, junctions, tls_nodes, count, rng, street=None):
    """Pontos de câmera: sobre o eixo da rua, até 53 m antes de um cruzamento, olhando para ele; primeiro os com
    semáforo. Com `street`, só nas ruas com esse trecho no nome."""
    real = crossings(edges) | set(tls_nodes)
    candidates = []
    for edge in edges.values():
        if edge["to"] not in real or not edge["lanes"]:
            continue
        if street and street.lower() not in edge["name"].lower():
            continue
        lane = edge["lanes"][-1]
        axis = offset_polyline(lane["shape"], lane["width"] / 2)
        length = sum(math.dist(a, b) for a, b in zip(axis, axis[1:]))
        if length < 30:
            continue
        back = min(45.0 + 8.0, length - 2.0)
        x, y = walk_back(axis, back)
        bx, by = axis[-1]
        heading = math.degrees(math.atan2(bx - x, by - y)) % 360
        candidates.append(dict(
            junction=edge["to"], edge=edge["id"], x=round(x, 2), y=round(y, 2), heading=round(heading, 2),
            signal=edge["to"] in tls_nodes,
        ))
    rng.shuffle(candidates)
    candidates.sort(key=lambda candidate: not candidate.pop("signal"))
    chosen, used = [], set()
    for candidate in candidates:
        if candidate["junction"] in used:
            continue
        chosen.append(candidate)
        used.add(candidate["junction"])
        if len(chosen) == count:
            break
    for candidate in candidates:
        if len(chosen) == count:
            break
        if candidate not in chosen:
            chosen.append(candidate)
    for number, view in enumerate(chosen, 1):
        view["name"] = f"cam-{number:02d}"
    return chosen


def heading_of(points):
    (ax, ay), (bx, by) = points[-2], points[-1]
    return math.degrees(math.atan2(bx - ax, by - ay)) % 360


def turn(a, b):
    """Diferença de rumo de `a` para `b`, em graus, de -180 a 180."""
    return (b - a + 180.0) % 360.0 - 180.0


def read_header(path):
    with open(path, "rb") as source:
        if source.read(len(MAGIC)) != MAGIC:
            sys.exit(f"{path}: não é uma gravação .camrec")
        (size,) = struct.unpack("<I", source.read(4))
        return json.loads(source.read(size))


def borrowed_views(path, edges, place):
    """Os pontos de câmera de outra gravação, levados para esta rede (as duas precisam da mesma projeção), cada um
    preso à rua desta rede que passa mais perto dele no mesmo rumo."""
    other = read_header(path)
    there = other.get("location")
    if not there or not place or there["proj"] != place["proj"]:
        sys.exit(f"{path}: a rede de lá não tem a mesma projeção desta, não dá para levar as câmeras")
    shift = (place["offset"][0] - there["offset"][0], place["offset"][1] - there["offset"][1])
    views = []
    for view in other["views"]:
        x, y = view["x"] + shift[0], view["y"] + shift[1]
        best = None
        for edge in edges.values():
            if not edge["lanes"]:
                continue
            lane = edge["lanes"][-1]
            axis = offset_polyline(lane["shape"], lane["width"] / 2)
            for (ax, ay), (bx, by) in zip(axis, axis[1:]):
                length = math.hypot(bx - ax, by - ay)
                if length == 0 or abs(turn(view["heading"], math.degrees(math.atan2(bx - ax, by - ay)))) > 30:
                    continue
                along = max(0.0, min(length, ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / length))
                gap = math.hypot(ax + (bx - ax) * along / length - x, ay + (by - ay) * along / length - y)
                if best is None or gap < best[0]:
                    best = (gap, edge)
        if best is None or best[0] > 25:
            print(f"{view['name']}: nenhuma rua desta rede passa perto no mesmo rumo, câmera fora", file=sys.stderr)
            continue
        views.append(dict(
            name=view["name"], junction=best[1]["to"], edge=best[1]["id"], x=round(x, 2), y=round(y, 2),
            heading=view["heading"],
        ))
    return views


def describe_views(views, edges, junctions, signals, pairs):
    """O que a cena da câmera precisa para tocar a gravação no lugar da via sintética: faixas de cada sentido, a
    faixa de distância do cruzamento e as faixas da transversal, e o semáforo de cada rua."""
    shapes = {junction["id"]: junction["shape"] for junction in junctions}
    by_lane = {signal["lane"]: number for number, signal in enumerate(signals)}
    for view in views:
        edge = edges[view["edge"]]
        back = edges.get(pairs.get(view["edge"]) or "")
        heading = math.radians(view["heading"])
        fx, fy = math.sin(heading), math.cos(heading)
        reach = [(x - view["x"]) * fx + (y - view["y"]) * fy for x, y in shapes[view["junction"]]]
        arriving = [
            (abs(abs(turn(view["heading"], heading_of(other["lanes"][0]["shape"]))) - 90.0), other["id"])
            for other in edges.values()
            if other["to"] == view["junction"] and other["lanes"] and other["id"] != view["edge"]
        ]
        nearest = min(arriving, default=None)
        cross = edges[nearest[1]] if nearest and nearest[0] < 45.0 else None
        cross_back = edges.get(pairs.get(cross["id"]) or "") if cross else None
        view.update(
            lanes_out=edge["count"],
            lanes_in=back["count"] if back else 0,
            cross_near=round(min(reach), 2),
            cross_far=round(max(reach), 2),
            cross_lanes=(cross["count"] + (cross_back["count"] if cross_back else 0)) if cross else 0,
            signal_main=by_lane.get(f"{view['edge']}_0"),
            signal_cross=by_lane.get(f"{cross['id']}_0") if cross else None,
        )


def read_tls(path, begin, end):
    changes = defaultdict(list)
    if not os.path.exists(path):
        return changes
    for _, element in ET.iterparse(path):
        if element.tag == "tlsState":
            time = float(element.get("time"))
            changes[element.get("id")].append((time, element.get("state")))
        element.clear()
    return changes


def signal_timelines(lanes, links, tls_changes, begin, end):
    """Para cada faixa que chega num semáforo: o estado do sinal dela ao longo do tempo (G, y ou r)."""
    signals = []
    for lane in lanes:
        lane_links = links.get(lane["id"])
        if not lane_links:
            continue
        # O sinal que importa é o de seguir em frente; sem ele, o primeiro.
        tl, index, _ = next((link for link in lane_links if link[2] == "s"), lane_links[0])
        timeline = []
        previous = None
        state_at_begin = "r"
        for time, state in tls_changes.get(tl, []):
            char = state[index].lower() if index < len(state) else "r"
            char = {"g": "G", "y": "y", "u": "y", "o": "G"}.get(char, "r")
            if time <= begin:
                state_at_begin = char
                continue
            if time >= end:
                break
            if char != previous:
                timeline.append([round(time - begin, 2), char])
                previous = char
        if not timeline or timeline[0][0] > 0:
            timeline.insert(0, [0.0, state_at_begin])
        (ax, ay), (bx, by) = lane["shape"][-2], lane["shape"][-1]
        length = math.hypot(bx - ax, by - ay) or 1.0
        ux, uy = (bx - ax) / length, (by - ay) / length
        # Grupo focal na calçada à direita, logo depois da linha de retenção.
        if lane["index"] != 0:
            continue
        side = lane["width"] / 2 + 1.2
        signals.append(
            dict(
                lane=lane["id"],
                x=round(bx + uy * side, 2),
                y=round(by - ux * side, 2),
                heading=round(math.degrees(math.atan2(ux, uy)) % 360, 2),
                changes=timeline,
            )
        )
    return signals


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--saida", required=True, help="arquivo .camrec")
    parser.add_argument("--rede", help="rede SUMO (.net.xml); sem ela, gera uma grade")
    parser.add_argument("--grade", type=int, default=5, help="cruzamentos por lado da grade (5)")
    parser.add_argument("--quarteirao", type=float, default=180.0, help="comprimento do quarteirão em metros (180)")
    parser.add_argument("--faixas", type=int, default=2, help="faixas por sentido (2)")
    parser.add_argument("--duracao", type=float, default=1800.0, help="segundos gravados (1800)")
    parser.add_argument("--aquecimento", type=float, default=300.0, help="segundos antes de gravar (300)")
    parser.add_argument("--passo", type=float, default=0.5, help="segundos entre posições gravadas (0.5)")
    parser.add_argument("--chegadas", type=float, default=0.9, help="segundos entre veículos novos (0.9)")
    parser.add_argument("--cameras", type=int, default=10, help="pontos de câmera (10)")
    parser.add_argument("--rua", help="só põe câmera nas ruas com este trecho no nome")
    parser.add_argument("--cameras-de", help="usa os pontos de câmera de outra gravação (mesma projeção)")
    parser.add_argument("--semente", type=int, default=42)
    parser.add_argument("--manter", help="pasta para guardar os arquivos intermediários do SUMO")
    args = parser.parse_args()

    home = sumo_home()
    sys.path.insert(0, os.path.join(home, "tools"))
    rng = random.Random(args.semente)
    work = args.manter or tempfile.mkdtemp(prefix="camrec-")
    os.makedirs(work, exist_ok=True)
    net = args.rede
    generated = net is None
    if generated:
        net = os.path.join(work, "grade.net.xml")
        run([
            binary(home, "netgenerate"), "--grid", f"--grid.number={args.grade}",
            f"--grid.length={args.quarteirao}", f"--grid.attach-length={args.quarteirao * 0.6}",
            f"--default.lanenumber={args.faixas}", "--default.lanewidth=3.5", "--default.speed=13.89",
            "--tls.guess", "--tls.guess.threshold=0", "--no-turnarounds", f"--seed={args.semente}",
            "--junctions.corner-detail=5", "-o", net,
        ])
    types = os.path.join(work, "tipos.add.xml")
    write_types(types)
    trips = os.path.join(work, "viagens.rou.xml")
    end = args.aquecimento + args.duracao
    run([
        sys.executable, os.path.join(home, "tools", "randomTrips.py"), "-n", net, "-o", os.path.join(work, "trips.xml"),
        "-r", trips, "-b", "0", "-e", str(end), "-p", str(args.chegadas), "--fringe-factor", "20",
        "--min-distance", "300", "--seed", str(args.semente), "--validate",
        "--trip-attributes", 'type="mix" departLane="best" departSpeed="max"',
        "--additional-files", types,
    ])
    fcd = os.path.join(work, "fcd.xml")
    tls_out = os.path.join(work, "tls.xml")
    tls_add = os.path.join(work, "tls.add.xml")
    edges, lanes, lane_index, junctions, links, tls_nodes, place = read_net(net)
    with open(tls_add, "w") as out:
        out.write("<additional>\n")
        for node in sorted(tls_nodes):
            out.write(f'  <timedEvent type="SaveTLSStates" source="{node}" dest="{tls_out}"/>\n')
        out.write("</additional>\n")
    run([
        binary(home, "sumo"), "-n", net, "-r", trips, "-a", tls_add, "-b", "0", "-e", str(end),
        "--step-length", str(min(args.passo, 0.5)), "--fcd-output", fcd, "--device.fcd.begin", str(args.aquecimento),
        "--device.fcd.period", str(args.passo), "--no-step-log", "--no-warnings", "--seed", str(args.semente),
        "--time-to-teleport", "120", "--collision.action", "remove",
    ])

    # Posições: um quadro a cada `passo`, cada veículo com índice estável na gravação.
    type_names = [entry[0] for entry in TYPES]
    vehicle_index, vehicle_types = {}, []
    frames = []
    for _, element in ET.iterparse(fcd):
        if element.tag != "timestep":
            continue
        time = float(element.get("time")) - args.aquecimento
        if time < 0 or time >= args.duracao:
            element.clear()
            continue
        samples = []
        for vehicle in element.iter("vehicle"):
            name = vehicle.get("id")
            if name not in vehicle_index:
                vehicle_index[name] = len(vehicle_types)
                vehicle_types.append(type_names.index(vehicle.get("type")))
            samples.append((
                vehicle_index[name], float(vehicle.get("x")), float(vehicle.get("y")),
                float(vehicle.get("angle")), float(vehicle.get("speed")),
            ))
        frames.append(samples)
        element.clear()

    signals = signal_timelines(lanes, links, read_tls(tls_out, args.aquecimento, end), args.aquecimento, end)
    pairs = opposite(edges)
    props = street_props(edges, junctions, rng)
    if args.cameras_de:
        views = borrowed_views(args.cameras_de, edges, place)
    else:
        views = pick_views(edges, junctions, tls_nodes, args.cameras, rng, args.rua)
    describe_views(views, edges, junctions, signals, pairs)
    header = dict(
        version=1,
        step=args.passo,
        duration=args.duracao,
        salt=rng.getrandbits(48),
        types=[
            dict(name=name, label=label, body=body, length=size[0], width=size[1], height=size[2])
            for name, label, body, size, _, _ in TYPES
        ],
        vehicles=vehicle_types,
        lanes=[
            dict(
                shape=[[round(x, 2), round(y, 2)] for x, y in lane["shape"]], width=lane["width"], index=lane["index"],
                count=lane["count"], opposite=pairs.get(lane["edge"]) is not None, signal=lane["id"] in links,
            )
            for lane in lanes
        ],
        junctions=[[[round(x, 2), round(y, 2)] for x, y in junction["shape"]] for junction in junctions],
        signals=signals,
        views=views,
        location=place,
        props=props,
    )
    encoded = json.dumps(header, separators=(",", ":")).encode()
    with open(args.saida, "wb") as out:
        out.write(MAGIC)
        out.write(struct.pack("<I", len(encoded)))
        out.write(encoded)
        out.write(struct.pack("<I", len(frames)))
        for samples in frames:
            out.write(struct.pack("<I", len(samples)))
            for index, x, y, angle, speed in samples:
                out.write(struct.pack("<Iffff", index, x, y, angle, speed))
    total = sum(len(samples) for samples in frames)
    print(
        f"{args.saida}: {len(frames)} quadros de {args.passo} s, {len(vehicle_types)} veículos, "
        f"{total} posições, {len(views)} câmeras ({', '.join(view['name'] + '@' + view['junction'] for view in views)}), "
        f"{len(props)} objetos, {len(signals)} semáforos, {os.path.getsize(args.saida) / 1e6:.1f} MB"
    )
    if not args.manter:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
