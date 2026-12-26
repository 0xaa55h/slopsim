#!/usr/bin/env python3
"""Turns railway track from OpenStreetMap into track the game can load.

    python3 -I tools/osm/import_station.py jihlava raw.json tests/data/jihlava.json

The first word is one of PLACES. raw.json is what the query of that name in tools/osm gives. OpenStreetMap has broken lines, whose switches
branch off at an angle. The game wants arcs that join smoothly, so the lines are smoothed as if they
were rails that resist bending, and every switch is moved to where its curve begins.
"""
import collections
import json
import math
import sys

import numpy as np

# The middle of the map, what is taken around it (west, north, east, south, in metres), and the stations there.
PLACES = {
    "jihlava": ((49.4145045, 15.5993887), (-1150.0, -1760.0, 1420.0, 1150.0), {"Jihlava": (49.4145045, 15.5993887)}),
    "jihlava_mesto": ((49.40922, 15.59142), (-2040.0, -2040.0, 2040.0, 2040.0), {
        "Jihlava": (49.4145045, 15.5993887), "Jihlava město": (49.4039392, 15.5834521),
        "Jihlava-Staré Hory": (49.4102852, 15.5680811)}),
    # From Židenice, where the yard of Maloměřice begins, to the line to Modřice.
    "brno": ((49.18184, 16.6214), (-3060.0, -3060.0, 3060.0, 3060.0), {
        "Brno hlavní nádraží": (49.1906657, 16.6132569), "Brno dolní nádraží": (49.1823804, 16.61548),
        "Brno-Židenice": (49.2041455, 16.6361052), "Brno-Horní Heršpice": (49.167415, 16.606795),
        "Brno-Černovice": (49.1889828, 16.6312375)}),
}
SWITCH_RADIUS = 200.0
STEP = 8.0
STIFFNESS = 2.0e4  # bends shorter than about the fourth root of this many metres are smoothed away
TOLERANCE = 0.05   # metres between the smoothed line and the arcs
LEAST_BRANCH = 12.0  # metres of a branch before it may do anything but bend away
KEEP_APART = 4.0   # metres between switches and signals


def angle_between(a, b):
    return math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1])


def unit(v):
    return v / np.linalg.norm(v)


class Graph:
    """Points joined by track. A switch knows the one neighbour behind it and the two ahead."""

    def __init__(self):
        self.at, self.next, self.kind, self.free = {}, collections.defaultdict(list), {}, set()
        self.switches, self.signals, self.new_id = {}, {}, -1
        self.branching = set()  # joints of more than two tracks, also while one is taken off for a moment

    def join(self, a, b, kind):
        self.next[a].append(b)
        self.next[b].append(a)
        self.kind[frozenset((a, b))] = kind

    def part(self, a, b):
        self.next[a].remove(b)
        self.next[b].remove(a)
        return self.kind.pop(frozenset((a, b)))

    def replace(self, node, old, new):
        if node in self.switches:
            back, ahead = self.switches[node]
            self.switches[node] = (new if back == old else back, [new if n == old else n for n in ahead])

    def add(self, position):
        self.at[self.new_id] = np.array(position, float)
        self.new_id -= 1
        return self.new_id + 1

    def insert(self, a, b, position):
        """Puts a point between two that are joined."""
        kind = self.part(a, b)
        new = self.add(position)
        self.join(a, new, kind)
        self.join(new, b, kind)
        self.replace(a, b, new)
        self.replace(b, a, new)
        return new

    def drop(self, node):
        """Takes a plain point out of a line."""
        a, b = self.next[node]
        if b in self.next[a]:
            return False
        kind = self.part(node, a)
        self.part(node, b)
        self.join(a, b, kind)
        self.replace(a, node, b)
        self.replace(b, node, a)
        self.remove(node)
        return True

    def remove(self, node):
        for other in list(self.next[node]):
            self.part(node, other)
        del self.at[node], self.next[node]
        self.signals.pop(node, None)

    def is_key(self, node):
        return len(self.next[node]) != 2 or node in self.signals or node in self.switches or node in self.branching

    def distance(self, a, b):
        return float(np.linalg.norm(self.at[a] - self.at[b]))

    def walk(self, start, first, upto):
        """Points from a joint along one of its tracks as (id, metres), up to the next key or past a distance."""
        way, before, now, length = [(start, 0.0)], start, first, self.distance(start, first)
        while True:
            way.append((now, length))
            if length >= upto or self.is_key(now):
                return way
            following = next(n for n in self.next[now] if n != before)
            length += self.distance(now, following)
            before, now = now, following

    def along(self, start, first, metres):
        """The place this far along a track, or its next key if that is nearer."""
        way = self.walk(start, first, metres)
        for (a, before), (b, after) in zip(way, way[1:]):
            if after >= metres:
                return self.at[a] + (self.at[b] - self.at[a]) * (metres - before) / (after - before)
        return self.at[way[-1][0]]


def read(path, middle):
    elements = json.load(open(path))["elements"]
    nodes = {}
    for e in elements:
        if e["type"] == "node" and (e["id"] not in nodes or "tags" in e):
            nodes[e["id"]] = e
    lat, lon = middle
    east = 111320.0 * math.cos(math.radians(lat))

    def place(i):
        at = (nodes[i]["lat"], nodes[i]["lon"]) if isinstance(i, int) else i
        return np.array([(at[1] - lon) * east, -(at[0] - lat) * 111230.0])

    ways = [e for e in elements if e["type"] == "way"]
    return nodes, ways, place


def build_graph(nodes, ways, place, box):
    g, directions = Graph(), {}
    for way in ways:
        tags = way.get("tags", {})
        if tags.get("railway") != "rail":
            continue
        kind = (tags.get("electrified") == "contact_line", tags.get("service") in ("spur", "yard"))
        for i, node in enumerate(way["nodes"]):
            directions.setdefault(node, (way["nodes"][max(i - 1, 0)], way["nodes"][min(i + 1, len(way["nodes"]) - 1)]))
        for a, b in zip(way["nodes"], way["nodes"][1:]):
            west, north, right, south = box
            if all(west < p[0] < right and north < p[1] < south for p in (place(a), place(b))):
                g.at[a], g.at[b] = place(a), place(b)
                g.join(a, b, kind)
    # Only what trains can reach from the station.
    pieces, seen = [], set()
    for start in list(g.at):
        if start in seen:
            continue
        piece, stack = set(), [start]
        while stack:
            node = stack.pop()
            if node not in piece:
                piece.add(node)
                stack += g.next[node]
        seen |= piece
        pieces.append(piece)
    main = max(pieces, key=len)
    for node in list(g.at):
        if node not in main:
            g.remove(node)
    for node in list(g.at):
        if node in g.at and len(g.next[node]) == 1:
            way = g.walk(node, g.next[node][0], 12.0)
            if way[-1][1] < 12.0 and len(g.next[way[-1][0]]) > 2 and not turns_back(g, way[-1][0], way[-2][0]):
                for i, _ in way[:-1]:
                    g.remove(i)
    for node in g.at:
        if signal := signal_of(nodes.get(node, {}).get("tags", {})):
            a, b = directions[node]
            kind, name, forward = signal
            heading = unit(place(b) - place(a)) * (1 if forward else -1)
            if len(g.next[node]) == 2:
                g.signals[node] = (kind, name, heading)
    return g


def turns_back(g, node, without):
    """Whether trains could only go on through a joint by reversing if one of its tracks was gone."""
    ways = [unit(g.along(node, n, 12.0) - g.at[node]) for n in g.next[node] if n != without]
    return all(a @ b > 0 for a in ways for b in ways)


def signal_of(tags):
    if tags.get("railway") != "signal":
        return None
    get = lambda key: tags.get("railway:signal:" + key)
    kinds = {"entry": "Entry", "exit": "Exit", "intermediate": "Route", "block": "Block"}
    if get("main") or get("combined"):
        kind = kinds.get(get("main:function") or get("combined:function"))
    else:
        kind = "Distant" if get("distant") else "Shunting" if get("shunting") else None
    return kind and (kind, tags.get("ref", ""), get("direction") != "backward")


def tidy(g):
    """Points close together only add noise."""
    for node in list(g.at):
        if node in g.at and not g.is_key(node) and min(g.distance(node, n) for n in g.next[node]) < 2.5:
            g.drop(node)


def split_crossings(g):
    """Where four tracks meet, the game gets two switches back to back, which allow the same ways."""
    g.branching = {n for n in g.at if len(g.next[n]) > 2}
    for node in [n for n in g.at if len(g.next[n]) == 4]:
        ways = [(n, unit(g.along(node, n, 12.0) - g.at[node])) for n in list(g.next[node])]
        here = [(n, d) for n, d in ways if d @ ways[0][1] > 0]
        there = [(n, d) for n, d in ways if d @ ways[0][1] <= 0]
        axis = unit(sum(d for _, d in here) - sum(d for _, d in there))
        middle, ends = g.at[node], []
        for side, sign in ((here, 1), (there, -1)):
            new = g.add(middle + axis * sign * 3.0)
            firsts = []
            for n, _ in side:
                kind = g.part(node, n)
                before = node
                while not g.is_key(n) and np.linalg.norm(g.at[n] - middle) < 15.0:
                    following = next(m for m in g.next[n])
                    kind = g.part(n, following)
                    g.remove(n)
                    before, n = n, following
                g.replace(n, before, new)
                g.join(new, n, kind)
                g.free.add(frozenset((new, n)))
                firsts.append(n)
            ends.append((new, firsts))
        (a, on), (b, back) = ends
        g.join(a, b, g.kind[frozenset((a, on[0]))])
        g.free.add(frozenset((a, b)))
        g.switches[a], g.switches[b] = (b, on), (a, back)
        g.remove(node)


def find_switches(g):
    for node in [n for n in g.at if len(g.next[n]) == 3 and n not in g.switches]:
        ways = {n: unit(g.along(node, n, 12.0) - g.at[node]) for n in g.next[node]}
        a, b = min(((a, b) for a in ways for b in ways if a < b), key=lambda p: ways[p[0]] @ ways[p[1]])
        branch = next(n for n in ways if n not in (a, b))
        back, main = (a, b) if ways[a] @ ways[branch] < ways[b] @ ways[branch] else (b, a)
        g.switches[node] = (back, [main, branch])


def move_switches(g):
    """The point where the lines meet is the middle of a switch's curve. It has to begin before that."""
    for node in list(g.switches):
        back, (main, branch) = g.switches[node]
        if frozenset((node, branch)) in g.free:
            continue
        ahead = unit(g.along(node, main, 15.0) - g.along(node, back, 15.0))
        near, far = g.along(node, branch, 8.0), g.along(node, branch, 26.0)
        if np.linalg.norm(far - near) < 4.0:
            near = g.at[node]
        away = unit(far - near)
        turn = abs(angle_between(ahead, away))
        if not 0.01 < turn < 0.6:
            continue
        side = np.array([-ahead[1], ahead[0]])
        offset = near - g.at[node]
        meets = offset @ ahead - (offset @ side) * (away @ ahead) / (away @ side)
        tangent = SWITCH_RADIUS * math.tan(turn / 2)
        begins = min(max(meets - tangent, -35.0), 10.0)
        if abs(begins) < 1.5:
            continue
        way = g.walk(node, back if begins < 0 else main, abs(begins) + KEEP_APART)
        metres = min(abs(begins), way[-1][1] - KEEP_APART)
        if metres < 1.5:
            continue
        a, b, position = next(((a, b, g.at[a] + (g.at[b] - g.at[a]) * (metres - s) / (t - s))
                               for (a, s), (b, t) in zip(way, way[1:]) if t >= metres))
        del g.switches[node]
        g.branching.discard(node)
        moved = g.insert(a, b, position)
        kind, first, before = g.part(node, branch), branch, node
        # Nor may the branch turn back to a point beside where it begins now.
        is_near = lambda n: np.linalg.norm(g.at[n] - position) < tangent * 1.8 or (g.at[n] - position) @ ahead < LEAST_BRANCH
        while not g.is_key(first) and is_near(first):
            following = g.next[first][0]
            kind = g.part(first, following)
            g.remove(first)
            before, first = first, following
        g.replace(first, before, moved)
        g.join(moved, first, kind)
        g.free.add(frozenset((moved, first)))
        # Whichever way it went, the point it came from is now on the main track.
        toward = next(n for n in g.next[moved] if n != first and (g.at[n] - position) @ ahead > 0)
        behind = next(n for n in g.next[moved] if n not in (first, toward))
        g.switches[moved] = (behind, [toward, first])


def solve(rows, columns, values, right, near):
    """Conjugate gradients, as only neighbours pull at each other and a whole matrix would not fit into memory."""
    count = len(right)
    scale = np.bincount(rows, weights=np.where(rows == columns, values, 0.0), minlength=count)
    solved = np.empty_like(right)
    for axis in range(right.shape[1]):
        apply = lambda x: np.bincount(rows, weights=values * x[columns], minlength=count)
        x = near[:, axis].copy()
        rest = right[:, axis] - apply(x)
        step = rest / scale
        way, size = step, rest @ step
        for _ in range(100 * count):
            if np.abs(step).max() < 1e-9:
                break
            pushed = apply(way)
            x += way * (size / (way @ pushed))
            rest -= pushed * (size / (way @ pushed))
            step = rest / scale
            size, before = rest @ step, size
            way = step + way * (size / before)
        else:
            raise ArithmeticError("the line does not settle")
        solved[:, axis] = x
    return solved


def smooth(g):
    """The line that bends least while staying near the given one. Returns the headings."""
    weight = {n: 1.0 for n in g.at}
    for edge in list(g.kind):
        a, b = edge
        count = round(g.distance(a, b) / STEP)
        is_free = edge in g.free
        start, end = g.at[a], g.at[b]
        for i in range(1, count):
            a = g.insert(a, b, start + (end - start) * i / count)
            weight[a] = 0.0 if is_free else 1.0
    for node in g.switches:
        weight[node] = 0.3
    index = {n: i for i, n in enumerate(g.at)}
    count = len(index)
    given = np.array([g.at[n] for n in index])
    right, rows, columns, values = np.zeros((count, 2)), [], [], []

    def add(at, part):
        rows.append(np.repeat(at, len(at)))
        columns.append(np.tile(at, len(at)))
        values.append(np.ravel(part))

    for node, i in index.items():
        ends = 20.0 if len(g.next[node]) == 1 else 1.0
        pull = weight[node] * ends * sum(g.distance(node, n) for n in g.next[node]) / 2
        add([i], [pull])
        right[i] += pull * given[i]

    def bends():
        for node in g.at:
            if node in g.switches:
                back, ahead = g.switches[node]
                assert sorted(g.next[node]) == sorted([back, *ahead]), node
                yield from ((back, node, n) for n in ahead)
            elif len(g.next[node]) == 2:
                yield g.next[node][0], node, g.next[node][1]
            else:
                assert len(g.next[node]) == 1, node

    for a, b, c in bends():
        before, after = g.distance(a, b), g.distance(b, c)
        middle = (before + after) / 2
        at = [index[a], index[b], index[c]]
        row = np.array([1 / before, -1 / before - 1 / after, 1 / after]) / middle
        add(at, STIFFNESS * middle * np.outer(row, row))
    solved = solve(*map(np.concatenate, (rows, columns, values)), right, given)
    moved = np.linalg.norm(solved - given, axis=1)
    known = np.array([weight[n] for n in index]) == 1.0
    print(f"{count} points, moved by {moved[known].mean():.2f} m on average, {moved[known].max():.2f} m at most")
    for node, i in index.items():
        g.at[node] = solved[i]

    headings = collections.defaultdict(lambda: np.zeros(2))
    for a, b, c in bends():
        before, after = g.distance(a, b), g.distance(b, c)
        tangent = ((g.at[b] - g.at[a]) / before * after + (g.at[c] - g.at[b]) / after * before) / (before + after)
        # Points along the way it is first seen; the two of a switch agree.
        headings[b] += unit(tangent)
    for node in g.at:
        if len(g.next[node]) == 1:
            n = g.next[node][0]
            chord = unit(g.at[n] - g.at[node])
            if n not in headings:
                headings[node] = chord
                continue
            there = unit(headings[n]) * (1 if headings[n] @ chord > 0 else -1)
            headings[node] = 2 * (there @ chord) * chord - there  # the same arc, seen from its other end
    return {n: unit(h) for n, h in headings.items()}


def arc(start, heading, end):
    """The arc that leaves along a heading and reaches a point: (x, z, heading, length, curvature)."""
    offset = end - start
    ahead = offset @ [math.cos(heading), math.sin(heading)]
    side = offset @ [-math.sin(heading), math.cos(heading)]
    curvature = 2 * side / (offset @ offset)
    if ahead <= 0:
        return None
    length = ahead if abs(curvature) < 1e-6 else 2 * math.atan2(side, ahead) / curvature
    return (*start, heading, length, 0.0 if abs(curvature) < 1e-6 else curvature)


def two_arcs(start, leaving, end, arriving):
    """Two arcs that meet smoothly, like TrackPlanner.TwoArcs."""
    offset = end - start
    along = offset @ (leaving + arriving)
    turn = 2 * (1 - leaving @ arriving)
    square = offset @ offset
    reach = square / (2 * along) if turn < 1e-9 else (-along + math.sqrt(along * along + turn * square)) / turn
    middle = (start + end + (leaving - arriving) * reach) / 2
    first = arc(start, math.atan2(leaving[1], leaving[0]), middle)
    if first is None:
        return None
    second = arc(middle, first[2] + first[3] * first[4], end)
    if second is None:
        return None
    if abs(first[4] - second[4]) < 2e-5:
        whole = arc(start, first[2], end)
        if whole:
            return [whole]
    return [first, second]


def distance_to(curves, point):
    best = math.inf
    for x, z, heading, length, curvature in curves:
        offset = point - np.array([x, z])
        if curvature == 0:
            along = min(max(offset @ [math.cos(heading), math.sin(heading)], 0), length)
            near = np.array([math.cos(heading), math.sin(heading)]) * along
            best = min(best, float(np.linalg.norm(offset - near)))
        else:
            centre = np.array([-math.sin(heading), math.cos(heading)]) / curvature
            best = min(best, abs(float(np.linalg.norm(offset - centre)) - 1 / abs(curvature)))
    return best


def is_near(g, outline):
    """Whether a platform lies along the track, and not under a bridge."""
    at = np.array(list(g.at.values()))
    beside = [np.linalg.norm(at - p, axis=1).min() < 8.0 for p in outline]
    # The far side of a wide one is further away.
    return sum(beside) >= 0.4 * len(beside)


def fit(g, headings):
    """Runs of arcs from key to key, as long as they stay on the line."""
    joints, segments, number = [], [], {}

    def joint(node):
        if node not in number:
            number[node] = len(joints)
            heading = headings[node]
            joints.append([*g.at[node], math.atan2(heading[1], heading[0])])
        return number[node]

    done = set()
    for start in [n for n in g.at if g.is_key(n)]:
        for first in g.next[start]:
            if (start, first) in done:
                continue
            line = [n for n, _ in g.walk(start, first, math.inf)]
            done |= {(start, first), (line[-1], line[-2])}
            wired, wooden = g.kind[frozenset(line[:2])]
            i = 0
            while i < len(line) - 1:
                best = None
                for j in range(i + 1, len(line)):
                    a, b = g.at[line[i]], g.at[line[j]]
                    leave, arrive = headings[line[i]], headings[line[j]]
                    leave = leave if leave @ (g.at[line[i + 1]] - a) > 0 else -leave
                    arrive = arrive if arrive @ (b - g.at[line[j - 1]]) > 0 else -arrive
                    curves = two_arcs(a, leave, b, arrive)
                    fits = curves and all(distance_to(curves, g.at[n]) < TOLERANCE for n in line[i + 1:j])
                    if fits or best is None and curves:
                        best = (j, curves)
                    elif j - i > 4 and not fits and j - best[0] > 6:
                        break
                j, curves = best
                at = joint(line[i])
                for k, curve in enumerate(curves):
                    if k == len(curves) - 1:
                        to = joint(line[j])
                    else:
                        x, z, heading, length, curvature = curves[k + 1]
                        joints.append([x, z, heading])
                        to = len(joints) - 1
                    segments.append([at, to, *curve, int(wired), int(wooden)])
                    at = to
                i = j
    return joints, segments, number


def main():
    middle, box, stations = PLACES[sys.argv[1]]
    nodes, ways, place = read(sys.argv[2], middle)
    stations = {name: place(at) for name, at in stations.items()}
    g = build_graph(nodes, ways, place, box)
    print(f"{len(g.at)} points, {sum(len(n) > 2 for n in g.next.values())} switches, {len(g.signals)} signals")
    tidy(g)
    split_crossings(g)
    find_switches(g)
    move_switches(g)
    headings = smooth(g)
    joints, segments, number = fit(g, headings)

    signals = []
    for node, (kind, name, heading) in g.signals.items():
        signals.append([number[node], bool(headings[node] @ heading > 0), kind, name])
    is_closed = lambda way: way["nodes"][0] == way["nodes"][-1]
    outline = lambda way: [[round(float(c), 2) for c in place(n)] for n in way["nodes"][:-1 if is_closed(way) else None]]
    platforms, buildings, tracks = [], [], {}
    for way in ways:
        tags = way.get("tags", {})
        if tags.get("railway:track_ref"):
            line = [place(n) for n in way["nodes"]]
            lengths = [float(np.linalg.norm(b - a)) for a, b in zip(line, line[1:])]
            left, i = sum(lengths) / 2, 0
            while left > lengths[i]:
                left, i = left - lengths[i], i + 1
            middle = line[i] + (line[i + 1] - line[i]) * left / lengths[i]
            # Every station counts its tracks from one.
            away, station = min((float(np.linalg.norm(middle - at)), name) for name, at in stations.items())
            key = station, tags["railway:track_ref"]
            if away < tracks.get(key, [800])[0]:
                tracks[key] = [away, *(round(float(c), 2) for c in middle)]
        if tags.get("railway") == "platform":
            # Trams have some as well.
            if not is_near(g, [place(n) for n in way["nodes"]]):
                continue
            platforms.append({"ref": tags.get("ref", ""), "roof": tags.get("shelter") == "yes", "outline": outline(way)})
        elif "building" in tags:
            levels = tags.get("building:levels", "")
            buildings.append({"id": way["id"], "kind": tags["building"], "levels": int(levels) if levels.isdigit() else 0, "outline": outline(way)})
    exact = lambda row: [round(float(v), 8) if isinstance(v, float) else v for v in row]
    result = {
        "source": "OpenStreetMap contributors, ODbL, https://www.openstreetmap.org/copyright",
        "joints": [exact(map(float, j)) for j in joints], "segments": [exact(s) for s in segments],
        "signals": signals, "stations": [[name, *map(float, at.round(2))] for name, at in stations.items()],
        "tracks": [[ref, *at] for (_, ref), (_, *at) in tracks.items()], "platforms": platforms, "buildings": buildings,
    }
    with open(sys.argv[3], "w") as file:
        file.write("{\n" + ",\n".join(f'"{k}": ' + (json.dumps(v) if isinstance(v, str) else "[\n" + ",\n".join(
            json.dumps(row, separators=(",", ":"), ensure_ascii=False) for row in v) + "\n]") for k, v in result.items()) + "\n}\n")
    radii = [1 / abs(s[6]) for s in segments if s[6]]
    print(f"{len(joints)} joints, {len(segments)} segments, {sum(s[5] for s in segments) / 1000:.1f} km, "
          f"{len(signals)} signals, {len(platforms)} platforms, {len(buildings)} buildings")
    print("radius under 100, 150, 190 m:", *(sum(r < limit for r in radii) for limit in (100, 150, 190)), f"least {min(radii):.0f} m")


if __name__ == "__main__":
    main()
