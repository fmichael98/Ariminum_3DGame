#!/usr/bin/env python3
"""Una finta Rimini larga, per misurare: il centro ripetuto in 8 x 9,6 km.

La mappa larga vera sta in una repo privata e qui non si prende: questa ha le stesse misure (14 milioni di triangoli,
oltre 1 GB di citta.glb con ogni numero scritto per davvero, 60 mila alberi), non gli stessi posti.

Uso: finta_larga.py CARTELLA-DEL-PACCHETTO CARTELLA-DI-USCITA
"""
import hashlib, json, os, shutil, struct, sys
import numpy as np

src, dst = sys.argv[1:3]
os.makedirs(dst, exist_ok=True)
WEST, SOUTH, WIDE, HIGH = -5010, -4750, 7990, 9650
TRIANGLES, TREES = 14_000_000, 60_000
COPIES = [(0.0, 0.0), (-3200.0, 2880.0), (1600.0, -2640.0)]
SIZE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
BYTES = {5121: 1, 5123: 2, 5125: 4, 5126: 4}


def read_glb(path):
    data = open(path, "rb").read()
    size = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20:20 + size]), bytearray(memoryview(data)[20 + size + 8:])


def write_glb(path, doc, blob):
    blob += b"\0" * (-len(blob) % 4)
    doc["buffers"][0]["byteLength"] = len(blob)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(path, "wb") as out:
        out.write(b"glTF" + struct.pack("<II", 2, 12 + 8 + len(text) + 8 + len(blob)))
        out.write(struct.pack("<I", len(text)) + b"JSON" + text)
        out.write(struct.pack("<I", len(blob)) + b"BIN\0")
        out.write(blob)


def is_tree(node):
    return node.get("name", "").startswith("albero")


def widen(name):
    doc, blob = read_glb(f"{src}/{name}")
    meshes, accessors, views = doc["meshes"], doc["accessors"], doc["bufferViews"]
    first = [node for node in doc["nodes"] if "mesh" in node]
    fresh = []

    def again(index, move=None):
        """The same numbers written once more, as a map that is really as large would have them."""
        old = accessors[index]
        view = views[old["bufferView"]]
        wide = SIZE[old["type"]] * BYTES[old["componentType"]]
        start = view.get("byteOffset", 0) + old.get("byteOffset", 0)
        stride = view.get("byteStride", wide)
        raw = np.frombuffer(bytes(memoryview(blob)[start:start + stride * (old["count"] - 1) + wide]), dtype=np.uint8)
        rows = np.lib.stride_tricks.as_strided(raw, (old["count"], wide), (stride, 1)).copy()
        new = {key: value for key, value in old.items() if key != "byteOffset"}
        if move is not None:
            points = rows.view("<f4").reshape(-1, 3) + np.array(move, dtype="<f4")
            new.update(min=points.min(0).tolist(), max=points.max(0).tolist())
            rows = points
        blob.extend(b"\0" * (-len(blob) % 4))
        fresh_view = {"buffer": 0, "byteOffset": len(blob), "byteLength": old["count"] * wide}
        if "target" in view:
            fresh_view["target"] = view["target"]
        blob.extend(rows.tobytes())
        views.append(fresh_view)
        new["bufferView"] = len(views) - 1
        accessors.append(new)
        return len(accessors) - 1

    whole = 0
    for node in first:
        if not is_tree(node):
            whole += accessors[meshes[node["mesh"]]["primitives"][0]["indices"]]["count"] // 3
    for copy, (east, north) in enumerate(COPIES[1:], 1):
        for node in first:
            if is_tree(node):
                continue
            mesh = meshes[node["mesh"]]
            primitive = mesh["primitives"][0]
            place = accessors[primitive["attributes"]["POSITION"]]
            if max(map(abs, place["min"] + place["max"])) > 3000:
                continue  # the lawn up to the horizon is there once
            if whole >= TRIANGLES:
                break
            whole += accessors[primitive["indices"]]["count"] // 3
            mesh = json.loads(json.dumps(mesh))
            primitive = mesh["primitives"][0]
            for what, at in primitive["attributes"].items():
                primitive["attributes"][what] = again(at, [east, 0.0, -north] if what == "POSITION" else None)
            primitive["indices"] = again(primitive["indices"])
            zone = mesh.get("extras", {}).get("zona", "")
            mesh.setdefault("extras", {})["zona"] = f"{zone}c{copy}"
            meshes.append(mesh)
            new = {key: value for key, value in node.items() if key != "children"}
            new["mesh"] = len(meshes) - 1
            fresh.append(new)
    trees = [node for node in first if is_tree(node)]
    chance = np.random.default_rng(7)  # the same in the two files
    for many in range(len(trees), TREES):
        node = trees[many % len(trees)]
        east, north = COPIES[many % len(COPIES)]
        aside = chance.uniform(-40, 40, 2)
        x, y, z = node["translation"]
        new = {key: value for key, value in node.items() if key != "children"}
        new["translation"] = [x + east + float(aside[0]), y, z - north + float(aside[1])]
        fresh.append(new)
    base = len(doc["nodes"])
    doc["nodes"] += fresh
    doc["scenes"][0]["nodes"] += list(range(base, len(doc["nodes"])))
    write_glb(f"{dst}/{name}", doc, blob)
    print(name, whole, "triangoli", len(meshes), "mesh", len(doc["nodes"]), "nodi", len(blob) // 1_000_000, "MB")


widen("citta.glb")
widen("alberi_lontani.glb")

walk = json.load(open(f"{src}/camminabile.json"))
ground = walk["terreno"]
step = ground["lato"]
old = np.array(ground["quote"], dtype=np.float32).reshape(ground["righe"], ground["colonne"])
columns, rows = int(WIDE // step) + 2, int(HIGH // step) + 2
quote = np.full((rows, columns), 3.0, dtype=np.float32)
free = walk["liberi"]
side = free["lato"]
cells = np.array([[c == "1" for c in row] for row in free["celle"]])
open_ = np.ones((int(HIGH / side), int(WIDE / side)), dtype=bool)
x0, y0 = ground["x"] - round((ground["x"] - WEST) / step) * step, ground["y"] - round((ground["y"] - SOUTH) / step) * step
fx, fy = free["x"] - round((free["x"] - WEST) / side) * side, free["y"] - round((free["y"] - SOUTH) / side) * side
fields, values = walk["ostacoli"]["campi"], walk["ostacoli"]["valori"]
across, along = [fields.index(name) for name in ("ax", "bx")], [fields.index(name) for name in ("ay", "by")]
all_values, floors, quays = list(values), list(walk["pavimenti"]), list(ground.get("banchine", []))
for copy, (east, north) in enumerate(COPIES):
    column, row = round((ground["x"] + east - x0) / step), round((ground["y"] + north - y0) / step)
    quote[row:row + old.shape[0], column:column + old.shape[1]] = old
    column, row = round((free["x"] + east - fx) / side), round((free["y"] + north - fy) / side)
    open_[row:row + cells.shape[0], column:column + cells.shape[1]] = cells
    if copy == 0:
        continue
    for value in values:
        value = list(value)
        for at in across:
            value[at] = round(value[at] + east, 3)
        for at in along:
            value[at] = round(value[at] + north, 3)
        all_values.append(value)
    for floor in walk["pavimenti"]:
        line = [n + (east if at % 2 == 0 else north) for at, n in enumerate(floor["contorno"])]
        floors.append({**floor, "contorno": line})
    for quay in ground.get("banchine", []):
        quays.append([n + (east, north, 0.0)[at % 3] for at, n in enumerate(quay)])
ground.update(x=x0, y=y0, colonne=columns, righe=rows, quote=[round(float(q), 2) for q in quote.ravel()], banchine=quays)
walk["ostacoli"].update(valori=all_values, quanti=len(all_values))
walk["pavimenti"] = floors
free.update(x=fx, y=fy, celle=["".join("1" if c else "0" for c in row) for row in open_])
free["righe"], free["colonne"] = open_.shape
json.dump(walk, open(f"{dst}/camminabile.json", "w"), separators=(",", ":"))

places = json.load(open(f"{src}/luoghi.json"))


def moved(thing, east, north):
    if isinstance(thing, dict):
        out = {key: moved(value, east, north) for key, value in thing.items()}
        if isinstance(thing.get("x"), (int, float)) and isinstance(thing.get("y"), (int, float)):
            out["x"], out["y"] = thing["x"] + east, thing["y"] + north
        return out
    if isinstance(thing, list):
        if thing and isinstance(thing[0], (int, float)):
            return [n + (east if at % 2 == 0 else north) for at, n in enumerate(thing)]
        return [moved(value, east, north) for value in thing]
    return thing


spots, streets = list(places["luoghi"]), list(places["strade"])
for copy, (east, north) in enumerate(COPIES[1:], 1):
    for place in places["luoghi"]:
        place = moved(place, east, north)
        place["nome"] += f" {copy + 1}"
        spots.append(place)
    streets += [moved(street, east, north) for street in places["strade"]]
places["luoghi"], places["strade"] = spots, streets
places["confini"] = {"ovest": WEST, "sud": SOUTH, "est": WEST + WIDE, "nord": SOUTH + HIGH}
json.dump(places, open(f"{dst}/luoghi.json", "w"))

sheet = json.load(open(f"{src}/pacchetto.json"))
sheet["commit"] = "finta-larga"
for line in sheet["file"]:
    path = f"{dst}/{line['nome']}"
    if not os.path.exists(path):
        shutil.copy(f"{src}/{line['nome']}", path)
    with open(path, "rb") as file:
        line["sha256"] = hashlib.file_digest(file, "sha256").hexdigest()
    line["byte"] = os.path.getsize(path)
json.dump(sheet, open(f"{dst}/pacchetto.json", "w"))
