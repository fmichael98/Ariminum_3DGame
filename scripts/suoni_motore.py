#!/usr/bin/env python3
"""Costruisce le voci del motore (`assets/suoni/motore/`).

    pip install numpy scipy
    scripts/suoni_motore.py ENGINE_SIM STUNTRALLY3 TRIGGER_RALLY USCITA [--prova CARTELLA]

I primi tre sono cloni delle repo da cui vengono i suoni:

- `github.com/ange-yaghi/engine-sim` (MIT): le risposte all'impulso di
  scarichi, con cui si fa `rombo`: gli scoppi di quattro cilindri, fatti qui,
  che passano da uno scarico vero;
- `github.com/stuntrally/stuntrally3`, `data/sounds/engines` (CryHam, CC BY
  4.0): `boxer` e `sei`, suonati a metà velocità, dove sono un rombo e non un
  ronzio;
- Trigger Rally, `data/sounds/engine.wav` (Iwan «qubodup» Gabovitch, GPL): una
  registrazione, `registrato`.

Ogni file è un giro che si chiude su se stesso, un canale, 22050 campioni al
secondo. A che giri è fatto lo sa `crates/client/src/engine.rs`. Con `--prova`
scrive anche un'accelerazione per voce, per ascoltarle senza il gioco.
"""
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, fftconvolve, resample_poly, sosfiltfilt

RATE = 22050
#: Forza media di ogni giro: sono tutti uguali, e il gioco li abbassa.
LOUD = 0.15
ROMBO = [800, 1250, 1900, 2700, 3700]


def read(path):
    rate, data = wavfile.read(path)
    data = data.astype(float)
    if data.ndim > 1:
        data = data.mean(1)
    return rate, data / np.abs(data).max()


def band(sound, low, high, rate=RATE):
    if low:
        sound = sosfiltfilt(butter(2, low, "high", fs=rate, output="sos"), sound)
    if high:
        sound = sosfiltfilt(butter(2, high, "low", fs=rate, output="sos"), sound)
    return sound


def even(sound):
    sound = sound - sound.mean()
    sound = sound * LOUD / np.sqrt((sound ** 2).mean())
    # I picchi si piegano, non si tagliano.
    return np.where(np.abs(sound) > 0.6, np.sign(sound) * (0.6 + 0.35 * np.tanh((np.abs(sound) - 0.6) / 0.35)), sound)


def closed(sound, period, seconds):
    """Un tratto di giri interi che finisce dove comincia."""
    blend = int(0.06 * RATE)
    base = int(0.2 * RATE)
    head = sound[base:base + blend * 3]
    best = (-2, 0)
    for turns in range(int(seconds / period), 0, -1):
        middle = base + int(turns * period * RATE)
        if middle + len(head) + 40 > len(sound):
            continue
        for at in range(middle - 25, middle + 26):
            tail = sound[at:at + len(head)]
            like = np.dot(head, tail) / (np.linalg.norm(head) * np.linalg.norm(tail) + 1e-9)
            best = max(best, (like, at))
        if best[0] > 0.93:
            break
    end = best[1]
    loop = sound[base:end].copy()
    part = np.linspace(0, 1, blend)
    # Dove i due si somigliano si sommano piano, dove no a pari forza.
    keep = np.sqrt(part) if best[0] < 0.5 else part
    drop = np.sqrt(1 - part) if best[0] < 0.5 else 1 - part
    loop[:blend] = loop[:blend] * keep + sound[end:end + blend] * drop
    return loop


def pipe(folder, number):
    rate, data = read(folder / f"assets/sound-library/smooth/smooth_{number:02}.wav")
    data = resample_poly(data, RATE, rate)[: int(0.35 * RATE)]
    data *= np.linspace(1, 0, len(data)) ** 0.5
    return data / np.sqrt((data ** 2).sum())


def rombo(revs, pipes, rng):
    """Quattro cilindri: ogni scoppio è una spinta di gas, mai uguale."""
    gap = 30.0 / revs
    firings = int(np.ceil(2.4 / gap / 4)) * 4
    count = int(round(firings * gap * RATE))
    flow = np.zeros(count)
    habits = [(rng.uniform(-0.03, 0.03), rng.uniform(0.86, 1.0)) for _ in range(4)]
    rise, fall = 0.0016, min(0.011, gap * 0.42)
    time = np.arange(int(min(gap * 3, 0.08) * RATE)) / RATE
    shape = (1 - np.exp(-time / rise)) * np.exp(-time / fall)
    # Più va veloce più gli scoppi sono diseguali: a pari distanza e forza, e
    # così vicini, non sono più scoppi ma una nota.
    quick = (revs - ROMBO[0]) / (ROMBO[-1] - ROMBO[0])
    for one in range(firings):
        late, strong = habits[one % 4]
        at = int((one + late + rng.normal(0, 0.012 + 0.045 * quick)) * gap * RATE)
        place = (at + np.arange(len(shape))) % count
        flow[place] += shape * strong * rng.normal(1, 0.07 + 0.17 * quick)
    change = np.gradient(flow) * RATE * 0.0016
    noise = band(rng.normal(0, 1, count * 3), 60, 1800)[count:2 * count]
    struck = change + noise * flow * (0.16 + 0.26 * quick)
    out = np.zeros(count)
    for weight, tube in pipes:
        whole = fftconvolve(np.tile(struck, 3), tube)[count:2 * count]
        out += weight * whole / np.sqrt((whole ** 2).mean())
    # Leggero: niente di stridulo, e i bassi restano.
    out = band(np.tile(out, 3), 32, 520 + revs * 0.09)[count:2 * count]
    return out


def write(folder, name, sound):
    wavfile.write(folder / name, RATE, (np.clip(even(sound), -1, 1) * 32767).astype(np.int16))


def main():
    sim, stunt, trigger, out = map(Path, sys.argv[1:5])
    out.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(268)
    tubes = [(1.0, pipe(sim, 35)), (0.55, pipe(sim, 23)), (0.35, pipe(sim, 34))]
    voices = {"rombo": [], "registrato": [], "boxer": [], "sei": []}
    for index, revs in enumerate(ROMBO, 1):
        write(out, f"rombo_{index}.wav", rombo(revs, tubes, rng))
        voices["rombo"].append(revs)
    for name, stem, picked in (("boxer", "su-low", (2, 3, 4, 6, 8)), ("sei", "b-i6r", (2, 3, 4, 6, 7))):
        for index, number in enumerate(picked, 1):
            rate, data = read(stunt / f"data/sounds/engines/{stem}-{number}.wav")
            assert rate == 2 * RATE
            # Letti come se fossero a metà campioni: un'ottava più giù.
            revs = number * 500
            data = band(data, 28, 700 + revs * 0.12)
            write(out, f"{name}_{index}.wav", closed(data, 120 / revs, 2.4))
            voices[name].append(revs)
    rate, data = read(trigger / "data/sounds/engine.wav")
    data = band(resample_poly(data, RATE, rate), 30, 1100)
    write(out, "registrato_1.wav", closed(data, 1 / 84.0, 3.4))
    voices["registrato"] = [2520]
    for name, revs in voices.items():
        print(name, revs)
    if "--prova" in sys.argv:
        folder = Path(sys.argv[sys.argv.index("--prova") + 1])
        folder.mkdir(parents=True, exist_ok=True)
        for name, revs in voices.items():
            write(folder, f"{name}.wav", drive(out, name, revs))


def drive(out, name, made):
    """Fermo, a fondo fino in terza, rilascio, ripresa dolce."""
    loops = [read(out / f"{name}_{index}.wav")[1] for index in range(1, len(made) + 1)]
    step = RATE // 100
    keys = [(0, 800, 0), (1.5, 800, 0), (1.7, 1300, 1), (4.2, 3500, 1), (4.35, 2100, 0.3), (6.7, 3500, 1), (6.85, 2500, 0.3), (9.5, 3500, 1), (9.7, 3300, 0), (12, 1700, 0), (12.2, 1700, 0.4), (15, 2300, 0.4), (15.3, 2100, 0), (18, 800, 0), (19.5, 800, 0)]
    times, revs, gas = map(np.array, zip(*keys))
    places = np.zeros(len(loops))
    parts = []
    for at in np.arange(0, times[-1], 0.01):
        now, push = np.interp(at, times, revs), np.interp(at, times, gas)
        share = shares(now, made)
        bend = 0.8 if len(made) == 1 else 1.0
        piece = np.zeros(step)
        for index, loop in enumerate(loops):
            pitch = (now / made[index]) ** bend
            where = (places[index] + np.arange(step) * pitch) % len(loop)
            low = where.astype(int)
            piece += share[index] * (loop[low] + (loop[(low + 1) % len(loop)] - loop[low]) * (where - low))
            places[index] = (places[index] + step * pitch) % len(loop)
        parts.append(piece * (0.5 + 0.35 * push + 0.15 * now / 3600))
    return np.concatenate(parts)


def shares(revs, made):
    out = np.zeros(len(made))
    over = max([index for index, one in enumerate(made) if one <= revs], default=0)
    if over == len(made) - 1:
        out[over] = 1
        return out
    part = np.clip(np.log(revs / made[over]) / np.log(made[over + 1] / made[over]), 0, 1) * np.pi / 2
    out[over], out[over + 1] = np.cos(part), np.sin(part)
    return out


if __name__ == "__main__":
    main()
