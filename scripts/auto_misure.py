#!/usr/bin/env python3
"""Porta l'auto del gioco alle misure di una RAV4 5 porte del 2000.

    scripts/auto_misure.py ENTRA.glb ESCE.glb

Si usa dopo `auto.py`. Il modello da cui si parte è un poco più piccolo del
vero: qui il passo, la carreggiata, l'altezza, la lunghezza e le ruote vanno a
quelle di auto-data.net (docs/GUIDA.md). Lungo l'auto si allarga di più fra gli
assi che fuori, così le ruote restano al centro dei passaruota. Le misure sono
quelle di `crates/domain/src/car.rs`: una prova controlla che coincidano.
"""
import json
import struct
import sys

import numpy as np

#: Il modello com'esce da `auto.py`, e come deve essere: in metri.
WAS = {"half": 1.2197, "track": 1.4812, "nose": 2.033, "tail": 2.195, "tall": 1.637, "wheel": 0.3315}
IS = {"half": 1.245, "track": 1.51, "nose": 2.046, "tail": 2.204, "tall": 1.71, "wheel": 0.350}


def along(z):
    """Lungo l'auto: −z è avanti."""
    middle = z * IS["half"] / WAS["half"]
    nose = -IS["half"] + (z + WAS["half"]) * (IS["nose"] - IS["half"]) / (WAS["nose"] - WAS["half"])
    tail = IS["half"] + (z - WAS["half"]) * (IS["tail"] - IS["half"]) / (WAS["tail"] - WAS["half"])
    return np.where(z < -WAS["half"], nose, np.where(z > WAS["half"], tail, middle))


def main(source, target):
    data = open(source, "rb").read()
    size = struct.unpack_from("<I", data, 12)[0]
    doc, blob = json.loads(data[20 : 20 + size]), bytearray(data[20 + size + 8 :])

    def numbers(index):
        accessor = doc["accessors"][index]
        view = doc["bufferViews"][accessor["bufferView"]]
        assert accessor["componentType"] == 5126 and accessor["type"] == "VEC3"
        assert view.get("byteStride", 12) == 12
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        return accessor, np.frombuffer(blob, "<f4", accessor["count"] * 3, start).reshape(-1, 3)

    wide, high = IS["track"] / WAS["track"], IS["tall"] / WAS["tall"]
    wheel = IS["wheel"] / WAS["wheel"]
    for node in doc["nodes"]:
        body = node["name"] == "CORPO"
        if not body:
            x, _, z = node["translation"]
            node["translation"] = [np.sign(x) * IS["track"] / 2, IS["wheel"], np.sign(z) * IS["half"]]
        for part in doc["meshes"][node["mesh"]]["primitives"]:
            accessor, place = numbers(part["attributes"]["POSITION"])
            if body:
                if place[:, 2].min() < -WAS["nose"] - 0.01:
                    sys.exit("questo modello ha già le misure giuste")
                place[:] = np.stack([place[:, 0] * wide, place[:, 1] * high, along(place[:, 2])], 1)
                _, normal = numbers(part["attributes"]["NORMAL"])
                normal /= np.array([wide, high, 1.01], "<f4")
                normal /= np.linalg.norm(normal, axis=1, keepdims=True).clip(1e-6)
            else:
                place *= np.array([wide, wheel, wheel], "<f4")
            accessor["min"] = [float(v) for v in place.min(0)]
            accessor["max"] = [float(v) for v in place.max(0)]

    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(target, "wb") as out:
        out.write(b"glTF" + struct.pack("<II", 2, 12 + 8 + len(text) + 8 + len(blob)))
        out.write(struct.pack("<I", len(text)) + b"JSON" + text)
        out.write(struct.pack("<I", len(blob)) + b"BIN\0" + blob)


if __name__ == "__main__":
    main(*sys.argv[1:3])
