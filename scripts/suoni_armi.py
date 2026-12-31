#!/usr/bin/env python3
"""I suoni delle mani sulle armi, da registrazioni libere.

    pip install numpy scipy
    scripts/suoni_armi.py assets/suoni

Parte dai colpi e dai passi di Kenney («Impact Sounds», CC0) che sono già in
`assets/suoni`: ne prende l'attacco, toglie il ferro che risuona, li accorda e
li mette in fila come i gesti veri. Scrive `vuoto`, `caricatore_fuori`,
`caricatore_dentro` e `cambio_arma`, tre volte ciascuno.
"""
import sys
import wave
from pathlib import Path

import numpy as np
from scipy.signal import butter, resample_poly, sosfilt

RATE = 44_100


def read(path):
    with wave.open(str(path)) as file:
        data = np.frombuffer(file.readframes(file.getnframes()), "<i2").astype(float) / 32768
        data = data.reshape(-1, file.getnchannels()).mean(1)
        rate = file.getframerate()
    data = data if rate == RATE else resample_poly(data, RATE, rate)
    start = np.argmax(np.abs(data) > 0.08 * np.abs(data).max())
    return data[max(0, start - 40):] / np.abs(data).max()


def band(sound, low, high):
    return sosfilt(butter(2, [low, high], "bandpass", fs=RATE, output="sos"), sound)


def tap(sound, pitch, lasts, low, high):
    """Solo il colpo: più acuto o più grave, e che muore subito."""
    at = np.arange(0, min(len(sound) - 1, int(RATE * lasts * 7 * pitch)), pitch)
    out = np.interp(at, np.arange(len(sound)), sound)
    time = np.arange(len(out)) / RATE
    out = band(out * np.exp(-time / lasts), low, high)
    return out / max(1e-9, np.abs(out).max())


def rub(rng, lasts, low, high, knots=7):
    """Stoffa e plastica che scorrono: fruscio con una mano dentro."""
    count = int(RATE * lasts)
    shape = np.interp(np.linspace(0, 1, count), np.linspace(0, 1, knots), np.r_[0, rng.uniform(0.35, 1, knots - 2), 0])
    out = band(rng.normal(size=count), low, high) * shape ** 1.5
    return out / np.abs(out).max()


def row(*parts):
    """In fila: (quando, quanto forte, che cosa)."""
    out = np.zeros(int(RATE * (max(when + len(sound) / RATE for when, _, sound in parts) + 0.03)))
    for when, loud, sound in parts:
        at = int(when * RATE)
        out[at:at + len(sound)] += loud * sound
    out[-400:] *= np.linspace(1, 0, 400)
    return out


def write(path, sound, peak):
    sound = np.tanh(sound / np.abs(sound).max() * 1.1)
    data = (sound / np.abs(sound).max() * peak * 32767).astype("<i2")
    with wave.open(str(path), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(data.tobytes())


def main():
    folder = Path(sys.argv[1])
    iron = [read(folder / f"colpo_ferro_{i}.wav") for i in range(1, 6)]
    wood = [read(folder / f"colpo_legno_{i}.wav") for i in range(1, 6)]
    for take in range(3):
        rng = np.random.default_rng(40 + take)
        near = lambda value, by=0.05: value * rng.uniform(1 - by, 1 + by)
        one, two, soft = iron[take], iron[(take + 2) % 5], wood[take]
        # A vuoto: il cane che batte, secco e piccolo.
        write(folder / f"vuoto_{take + 1}.wav", row(
            (0, 1.0, tap(one, near(1.7), 0.006, 700, 5200)),
            (near(0.017), 0.45, tap(soft, near(1.9), 0.010, 300, 2600))), 0.42)
        # Fuori: lo sgancio, poi il caricatore che scivola via.
        write(folder / f"caricatore_fuori_{take + 1}.wav", row(
            (0, 0.8, tap(two, near(1.35), 0.007, 500, 4200)),
            (0.035, 0.38, rub(rng, near(0.17), 500, 3000)),
            (near(0.17), 0.75, tap(soft, near(1.15), 0.022, 140, 1700))), 0.55)
        # Dentro: il palmo che lo spinge, lo scatto, e l'otturatore: indietro, avanti.
        write(folder / f"caricatore_dentro_{take + 1}.wav", row(
            (0, 1.0, tap(soft, near(0.95), 0.030, 90, 1500)),
            (0.012, 0.65, tap(one, near(1.1), 0.009, 450, 3800)),
            (near(0.20), 0.22, rub(rng, 0.07, 900, 4200, 5)),
            (near(0.23), 0.55, tap(two, near(1.25), 0.010, 500, 4300)),
            (near(0.315), 0.95, tap(one, near(0.95), 0.013, 260, 3600)),
            (near(0.318), 0.70, tap(soft, near(1.0), 0.020, 110, 1300))), 0.75)
        # Un'altra arma: la stoffa, e la mano che la prende.
        write(folder / f"cambio_arma_{take + 1}.wav", row(
            (0, 0.50, rub(rng, near(0.24), 350, 2600)),
            (near(0.17), 0.90, tap(soft, near(1.1), 0.024, 120, 1500)),
            (near(0.19), 0.30, tap(two, near(1.2), 0.008, 600, 3800))), 0.5)


if __name__ == "__main__":
    main()
