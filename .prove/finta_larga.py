#!/usr/bin/env python3
"""Una finta Rimini larga per misurare: il centro pubblico ripetuto tre volte in 8 x 9,6 km.

La mappa larga vera sta in una repo privata e qui non si prende: questa ha le
stesse misure (triangoli, celle libere, confini), non gli stessi posti.
"""
import json, struct, sys, shutil, os
import numpy as np

src, dst = sys.argv[1:3]
os.makedirs(dst, exist_ok=True)
COPIES = [(0.0, 0.0), (-3200.0, 2880.0), (1600.0, -2640.0)]
WEST, SOUTH, WIDE, HIGH = -5010, -4750, 7990, 9650


def read_glb(path):
    data = open(path, "rb").read()
    size = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20:20 + size]), bytearray(data[20 + size + 8:])


def write_glb(path, doc, blob):
    doc["buffers"][0]["byteLength"] = len(blob)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    blob += b"\0" * (-len(blob) % 4)
    with open(path, "wb") as out:
        out.write(b"glTF" + struct.pack("<II", 2, 12 + 8 + len(text) + 8 + len(blob)))
        out.write(struct.pack("<I", len(text)) + b"JSON" + text)
        out.write(struct.pack("<I", len(blob)) + b"BIN\0")
        out.write(blob)


def widen(name):
    doc, blob = read_glb(f"{src}/{name}")
    meshes, accessors, views = doc["meshes"], doc["accessors"], doc["bufferViews"]
    first = list(enumerate(doc["nodes"]))
    fresh = []
    for copy, (east, north) in enumerate(COPIES[1:], 1):
        for _, node in first:
            if "mesh" not in node:
                continue
            new = {key: value for key, value in node.items() if key != "children"}
            if node.get("name", "").startswith("albero"):
                x, y, z = node["translation"]
                new["translation"] = [x + east, y, z - north]
                fresh.append(new)
                continue
            mesh = json.loads(json.dumps(meshes[node["mesh"]]))
            primitive = mesh["primitives"][0]
            old = accessors[primitive["attributes"]["POSITION"]]
            view = views[old["bufferView"]]
            start = view.get("byteOffset", 0) + old.get("byteOffset", 0)
            stride = view.get("byteStride", 12)
            raw = np.frombuffer(bytes(blob[start:start + stride * (old["count"] - 1) + 12]), dtype=np.uint8)
            rows = np.lib.stride_tricks.as_strided(raw, (old["count"], 12), (stride, 1)).copy()
            points = rows.view("<f4").reshape(-1, 3).copy()
            if np.abs(points).max() > 3000:
                continue  # the lawn up to the horizon is there once
            points += np.array([east, 0.0, -north], dtype="<f4")
            at = len(blob)
            blob += points.astype("<f4").tobytes()
            views.append({"buffer": 0, "byteOffset": at, "byteLength": old["count"] * 12})
            accessors.append({"bufferView": len(views) - 1, "componentType": 5126, "count": old["count"],
                              "type": "VEC3", "min": points.min(0).tolist(), "max": points.max(0).tolist()})
            primitive["attributes"]["POSITION"] = len(accessors) - 1
            zone = mesh.get("extras", {}).get("zona", "")
            mesh.setdefault("extras", {})["zona"] = f"{zone}c{copy}"
            meshes.append(mesh)
            new["mesh"] = len(meshes) - 1
            fresh.append(new)
    base = len(doc["nodes"])
    doc["nodes"] += fresh
    doc["scenes"][0]["nodes"] += list(range(base, len(doc["nodes"])))
    write_glb(f"{dst}/{name}", doc, blob)
    print(name, len(meshes), "mesh", len(doc["nodes"]), "nodi", len(blob) // 1_000_000, "MB")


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
spot = [fields.index(name) for name in ("ax", "bx")], [fields.index(name) for name in ("ay", "by")]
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
        for at in spot[0]:
            value[at] = round(value[at] + east, 3)
        for at in spot[1]:
            value[at] = round(value[at] + north, 3)
        all_values.append(value)
    for floor in walk["pavimenti"]:
        line = [n + (east if at % 2 == 0 else north) for at, n in enumerate(floor["contorno"])]
        floors.append({**floor, "contorno": line})
    for quay in ground.get("banchine", []):
        quays.append([n + (east, north, 0.0)[at % 3] for at, n in enumerate(quay)])
walk["terreno"].update(x=x0, y=y0, colonne=columns, righe=rows, quote=[round(float(q), 2) for q in quote.ravel()], banchine=quays)
walk["ostacoli"]["valori"], walk["pavimenti"] = all_values, floors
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


print({key: type(value).__name__ for key, value in places.items()})
print("una strada:", json.dumps(places["strade"][0])[:300])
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
json.dump(sheet, open(f"{dst}/pacchetto.json", "w"))
for name in ("CREDITI.md", "alberi.json", "luci.json"):
    shutil.copy(f"{src}/{name}", f"{dst}/{name}")
