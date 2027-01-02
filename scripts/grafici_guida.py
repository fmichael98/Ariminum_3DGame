#!/usr/bin/env python3
"""I grafici di una guida: da un CSV dello strumento `guida` a un'immagine.

    scripts/grafici_guida.py GUIDA.csv GRAFICI.png [ALTRA.csv …]

Con più file, ognuno è una linea: per confrontare due regolazioni. Serve
matplotlib. Se accanto c'è `GUIDA.csv.fotogrammi.csv` (lo scrive `rileggi`),
in fondo c'è anche quanto sono durati i fotogrammi di chi giocava.
"""

import csv
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402

COLORS = ["#2a78d6", "#eb6834", "#1baf7a", "#eda100"]
SHOWN = [
    ("kmh", "velocità, km/h"),
    ("sterzo", "tasto o leva"),
    ("ruote", "ruote davanti, gradi"),
    ("giro", "giro dell'auto, gradi/s"),
    ("traverso", "di traverso, gradi"),
    ("rollio", "rollio, gradi"),
    ("beccheggio", "beccheggio, gradi"),
    ("lontana", "camera, metri dall'auto"),
    ("sguardo", "camera girata, gradi"),
    ("nelquadro", "auto nel quadro (1: bordo)"),
]


def read(name):
    with open(name, newline="") as file:
        rows = list(csv.DictReader(file))
    return {key: [float(row[key]) for row in rows] for key in rows[0]}


def main():
    name, out, *others = sys.argv[1:]
    drives = [(Path(one).stem, read(one)) for one in [name, *others]]
    frames = Path(f"{name}.fotogrammi.csv")
    times = read(frames) if frames.exists() and frames.read_text().count("\n") > 1 else None
    rows = (len(SHOWN) + 2 + (times is not None)) // 2 + 1
    figure, places = plt.subplots(rows, 2, figsize=(14, 2.5 * rows), layout="constrained")
    places = list(places.flat)
    for (key, words), place in zip(SHOWN, places):
        for (label, drive), color in zip(drives, COLORS):
            place.plot(drive["t"], drive[key], color=color, linewidth=1.6, label=label)
        place.set_title(words, loc="left", fontsize=10)
    road = places[len(SHOWN)]
    for (_, drive), color in zip(drives, COLORS):
        road.plot(drive["est"], drive["nord"], color=color, linewidth=1.6)
    road.set_aspect("equal", adjustable="datalim")
    road.set_title("la strada dall'alto, metri", loc="left", fontsize=10)
    used = len(SHOWN) + 1
    if times:
        places[used].plot([step / 60 for step in times["passo"]], times["ms"], color="#4a3aa7", linewidth=1)
        places[used].set_title("durata dei fotogrammi di chi giocava, ms", loc="left", fontsize=10)
        used += 1
    for place in places[:used]:
        place.grid(color="#e1e0d9", linewidth=0.6)
        place.spines[["top", "right"]].set_visible(False)
        place.tick_params(labelsize=8)
    for place in places[used:]:
        place.set_visible(False)
    if len(drives) > 1:
        places[0].legend(frameon=False, fontsize=9)
    figure.savefig(out, dpi=110)


if __name__ == "__main__":
    main()
