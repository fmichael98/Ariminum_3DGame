#!/usr/bin/env python3
"""Costruisce le armi viste in prima persona (`assets/armi/*.glb`): forme, usura
e mani inguantate, tutto da qui. Armi nostre: non copiano nessun modello vero.

    pip install bpy scikit-image pillow      (Blender come libreria di Python)
    scripts/armi.py USCITA [corso|pigna] [--guarda CARTELLA] [--misura 2048]

Le misure sono quelle del gioco (`client/src/models.rs`): metri, canna verso
−Z, su +Y, destra +X, origine sopra l'impugnatura. Ogni arma esce in due nodi:
`CORPO` (con le mani) e `CARICATORE` (che esce ricaricando); la lente e il
punto rosso li aggiunge il gioco. Colore, ruvidità, metallo e
rilievo sono cotti in un solo foglio per arma.
"""
import io
import json
import math
import struct
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector, noise
from PIL import Image
from skimage import measure

# --- attrezzi -----------------------------------------------------------------


def b(p):
    """Dalle misure del gioco a quelle di Blender (Z in su)."""
    return (p[0], -p[2], p[1])


def mesh(name, verts, faces, mat, smooth=False):
    data = bpy.data.meshes.new(name)
    data.from_pydata([b(v) for v in verts], [], faces)
    data.validate()
    data.materials.append(MATS[mat])
    thing = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(thing)
    recalc(thing)
    for face in data.polygons:
        face.use_smooth = smooth
    return thing


def recalc(thing):
    import bmesh
    form = bmesh.new()
    form.from_mesh(thing.data)
    bmesh.ops.remove_doubles(form, verts=form.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(form, faces=form.faces)
    form.to_mesh(thing.data)
    form.free()


def apply(thing):
    """I modificatori diventano forma."""
    graph = bpy.context.evaluated_depsgraph_get()
    done = bpy.data.meshes.new_from_object(thing.evaluated_get(graph), depsgraph=graph)
    thing.modifiers.clear()
    old, thing.data = thing.data, done
    bpy.data.meshes.remove(old)
    return thing


def bevel(thing, width, segments=2, angle=32):
    if width <= 0:
        return thing
    mod = thing.modifiers.new("smusso", "BEVEL")
    mod.width, mod.segments = width, segments
    mod.limit_method, mod.angle_limit = "ANGLE", math.radians(angle)
    mod.harden_normals = False
    return apply(thing)


def cut(thing, *tools, keep=False):
    for tool in tools:
        mod = thing.modifiers.new("taglio", "BOOLEAN")
        mod.operation, mod.solver, mod.object = "DIFFERENCE", "EXACT", tool
        apply(thing)
        if not keep:
            bpy.data.objects.remove(tool)
    return thing


def ring_solid(rings, mat, name="p", smooth=False, caps=True):
    """Anelli di punti con lo stesso numero di vertici, uniti."""
    count = len(rings[0])
    verts = [p for ring in rings for p in ring]
    faces = []
    for r in range(len(rings) - 1):
        for i in range(count):
            j = (i + 1) % count
            faces.append((r * count + i, r * count + j, (r + 1) * count + j, (r + 1) * count + i))
    if caps:
        faces.append(tuple(range(count)))
        faces.append(tuple(range((len(rings) - 1) * count, len(rings) * count)))
    return mesh(name, verts, faces, mat, smooth)


def side(outline, x0, x1, mat, soft=0.0012, segments=2):
    """Una sagoma vista di lato, (z, y), resa spessa lungo X."""
    rings = [[(x, y, z) for z, y in outline] for x in (x0, x1)]
    return bevel(ring_solid(rings, mat), soft, segments)


def along(section, z0, z1, mat, soft=0.001, ends=None):
    """Una sezione (x, y) tirata lungo Z; `ends` rimpicciolisce il fondo."""
    k, cx, cy = ends or (1, 0, 0)
    far = [(cx + (x - cx) * k, cy + (y - cy) * k) for x, y in section]
    rings = [[(x, y, z0) for x, y in section], [(x, y, z1) for x, y in far]]
    return bevel(ring_solid(rings, mat), soft)


def box(centre, size, mat, soft=0.0008, turn=0.0):
    """Una scatola; `turn` la gira attorno a X (radianti)."""
    hx, hy, hz = (s / 2 for s in size)
    s, c = math.sin(turn), math.cos(turn)
    outline = [(-hz, -hy), (hz, -hy), (hz, hy), (-hz, hy)]
    outline = [(centre[2] + z * c - y * s, centre[1] + z * s + y * c) for z, y in outline]
    return side(outline, centre[0] - hx, centre[0] + hx, mat, soft)


def lathe(profile, x, y, mat, sides=40, soft=0.0, flat=False, axis="z"):
    """Un profilo (posizione, raggio) girato attorno a un asse."""
    rings = []
    for at, r in profile:
        ring = []
        for i in range(sides):
            a = math.tau * (i + 0.5) / sides
            u, v = math.cos(a) * r, math.sin(a) * r
            ring.append({"z": (x + u, y + v, at), "x": (at, x + u, y + v), "y": (x + u, at, y + v)}[axis])
        rings.append(ring)
    return bevel(ring_solid(rings, mat, smooth=not flat), soft)


def screw(x, y, z, r, out, mat="acciaio", hexed=True):
    """La testa di una vite sul fianco, con la sua sede."""
    way = 1 if x > 0 else -1
    head = lathe([(x - way * 0.002, r), (x + way * out * 0.7, r), (x + way * out, r * 0.82)], y, z, mat, 20, axis="x")
    if hexed:
        inside = lathe([(x + way * out * 0.25, r * 0.5), (x + way * (out + 0.002), r * 0.5)], y, z, mat, 6, flat=True, axis="x")
        cut(head, inside)
    return head


def octagon(w, h, c, cy=0.0):
    """Un rettangolo con gli angoli tagliati, (x, y)."""
    x, y = w / 2, h / 2
    return [(x, cy - y + c), (x, cy + y - c), (x - c, cy + y), (c - x, cy + y),
            (-x, cy + y - c), (-x, cy - y + c), (c - x, cy - y), (x - c, cy - y)]


# --- materie ------------------------------------------------------------------

MATS = {}


def material(name, colour, metal, rough, wear=None, grain=(900, 0.1), bump=0.15, spots=0.25, cloth=False):
    """Una materia con usura agli spigoli e sporco, da cuocere."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")

    def node(kind, **values):
        made = nodes.new(kind)
        for key, value in values.items():
            if key.startswith("in_"):
                made.inputs[int(key[3:]) if key[3:].isdigit() else key[3:]].default_value = value
            else:
                setattr(made, key, value)
        return made

    def math_node(op, a, c, clamp=False):
        made = node("ShaderNodeMath", operation=op, use_clamp=clamp)
        for at, v in enumerate((a, c)):
            if isinstance(v, (int, float)):
                made.inputs[at].default_value = v
            else:
                links.new(v, made.inputs[at])
        return made.outputs[0]

    place = node("ShaderNodeTexCoord").outputs["Object"]

    def cloud(scale, detail=4.0, rough_=0.6):
        made = node("ShaderNodeTexNoise", in_Scale=scale, in_Detail=detail, in_Roughness=rough_)
        links.new(place, made.inputs["Vector"])
        return made.outputs[0]

    def mix(part, one, other):
        made = node("ShaderNodeMix", data_type="RGBA")
        links.new(part, made.inputs[0]) if not isinstance(part, float) else setattr(made.inputs[0], "default_value", part)
        for at, v in ((6, one), (7, other)):
            if isinstance(v, tuple):
                made.inputs[at].default_value = (*v, 1)
            else:
                links.new(v, made.inputs[at])
        return made.outputs[2]

    wide, fine = cloud(38, 5), cloud(grain[0], 3)
    dark = tuple(c * (1 - spots) for c in colour)
    light = tuple(min(1, c * (1 + spots * 0.7)) for c in colour)
    paint = mix(math_node("MULTIPLY_ADD", wide, 1.0), dark, light)
    roughness = math_node("ADD", rough - 0.16, math_node("MULTIPLY", wide, 0.32))
    metallic = None
    if wear:
        worn, amount = wear
        edge = node("ShaderNodeBevel", samples=12, in_Radius=0.0011)
        geo = node("ShaderNodeNewGeometry")
        dot = node("ShaderNodeVectorMath", operation="DOT_PRODUCT")
        links.new(edge.outputs[0], dot.inputs[0])
        links.new(geo.outputs["Normal"], dot.inputs[1])
        sharp = math_node("MULTIPLY", math_node("SUBTRACT", 1.0, dot.outputs["Value"]), 9.0, True)
        patchy = math_node("MULTIPLY", math_node("SUBTRACT", cloud(120, 6, 0.7), 0.42), 5.0, True)
        part = math_node("MULTIPLY", math_node("MULTIPLY", sharp, patchy), amount, True)
        # Graffi lunghi e sottili.
        stretched = node("ShaderNodeMapping", in_Scale=(60, 700, 700))
        stretched.inputs["Rotation"].default_value = (0.3, 0.2, 1.4)
        links.new(place, stretched.inputs["Vector"])
        lines = node("ShaderNodeTexNoise", in_Scale=1.0, in_Detail=2.0)
        links.new(stretched.outputs[0], lines.inputs["Vector"])
        scratch = math_node("MULTIPLY", math_node("SUBTRACT", lines.outputs[0], 0.69), 6.0, True)
        part = math_node("MAXIMUM", part, math_node("MULTIPLY", scratch, amount * 0.35))
        paint = mix(part, paint, worn)
        roughness = math_node("SUBTRACT", roughness, math_node("MULTIPLY", part, 0.12))
        metallic = math_node("ADD", metal, math_node("MULTIPLY", part, (0.9 if metal > 0.4 else 0.0) - metal * (metal > 0.4)))
    # Nelle fessure, lo sporco.
    ao = node("ShaderNodeAmbientOcclusion", samples=12, in_Distance=0.012)
    crevice = math_node("POWER", ao.outputs["AO"], 1.6)
    paint = mix(crevice, tuple(c * 0.28 for c in colour), paint)
    if cloth:
        wave = node("ShaderNodeTexWave", in_Scale=300, in_Distortion=1.5, bands_direction="DIAGONAL")
        links.new(place, wave.inputs["Vector"])
        height = math_node("ADD", math_node("MULTIPLY", wave.outputs[1], 0.16), fine)
    else:
        height = fine
    relief = node("ShaderNodeBump", in_Strength=bump, in_Distance=0.0006)
    links.new(height, relief.inputs["Height"])
    links.new(relief.outputs[0], shader.inputs["Normal"])
    links.new(paint, shader.inputs["Base Color"])
    links.new(roughness, shader.inputs["Roughness"])
    if metallic is None:
        shader.inputs["Metallic"].default_value = metal
    else:
        links.new(metallic, shader.inputs["Metallic"])
    MATS[name] = mat


def materials():
    material("acciaio", (0.045, 0.047, 0.053), 0.75, 0.42, ((0.42, 0.42, 0.43), 0.9), (1400, 0.1), 0.05)
    material("brunito", (0.022, 0.023, 0.027), 0.7, 0.36, ((0.36, 0.36, 0.38), 1.0), (1400, 0.1), 0.04)
    material("lucido", (0.42, 0.41, 0.39), 0.95, 0.3, ((0.7, 0.69, 0.67), 0.4), (1400, 0.1), 0.05)
    material("bronzo", (0.42, 0.24, 0.1), 0.95, 0.32, ((0.75, 0.5, 0.27), 0.5), (1400, 0.1), 0.05)
    material("polimero", (0.024, 0.025, 0.028), 0.0, 0.56, ((0.075, 0.076, 0.08), 0.7), (1700, 0.1), 0.28)
    material("sabbia", (0.23, 0.165, 0.098), 0.0, 0.62, ((0.38, 0.3, 0.2), 0.8), (1700, 0.1), 0.26)
    material("gomma", (0.014, 0.014, 0.015), 0.0, 0.8, None, (1100, 0.1), 0.35)
    material("ottone", (0.55, 0.33, 0.1), 1.0, 0.26, None, (900, 0.1), 0.02)
    material("vernice", (0.3, 0.85, 0.2), 0.0, 0.5, None)
    material("guanto", (0.040, 0.041, 0.043), 0.0, 0.8, None, (1300, 0.1), 0.7, 0.3, True)
    material("nocche", (0.019, 0.02, 0.022), 0.0, 0.45, ((0.09, 0.09, 0.095), 0.8), (1500, 0.1), 0.15)
    material("manica", (0.075, 0.083, 0.05), 0.0, 0.92, None, (1000, 0.1), 0.9, 0.35, True)


# --- mani ---------------------------------------------------------------------


def smin(a, c, k):
    h = np.clip(0.5 + 0.5 * (c - a) / k, 0, 1)
    return c * (1 - h) + a * h - k * h * (1 - h)


def capsule(p, a, c, ra, rb):
    a, c = np.asarray(a, float), np.asarray(c, float)
    ac = c - a
    h = np.clip(((p - a) @ ac) / (ac @ ac), 0, 1)
    return np.linalg.norm(p - a - h[..., None] * ac, axis=-1) - (ra + (rb - ra) * h)


def solid_from(field, low, high, step, mat, name):
    axes = [np.arange(low[i], high[i] + step, step) for i in range(3)]
    grid = np.stack(np.meshgrid(*axes, indexing="ij"), -1).astype(np.float32)
    values = field(grid)
    verts, faces, _, _ = measure.marching_cubes(values, 0.0, spacing=(step,) * 3)
    verts += np.asarray(low)
    thing = mesh(name, verts.tolist(), faces.tolist(), mat, True)
    soften = thing.modifiers.new("liscio", "SMOOTH")
    soften.factor, soften.iterations = 0.5, 3
    return apply(thing)


def light_on(thing, faces):
    """Meno triangoli, dove non servono."""
    mod = thing.modifiers.new("meno", "DECIMATE")
    mod.ratio = min(1.0, faces / max(1, len(thing.data.polygons)))
    apply(thing)
    for face in thing.data.polygons:
        face.use_smooth = True
    return thing


def hand(knuckles, back, wrist, elbow, bends, thumb):
    """Una mano inguantata che stringe.

    `knuckles`: dove sono le quattro nocche (dall'indice al mignolo).
    `bends`: per ogni dito, le due giunture e la punta. `thumb`: i suoi tre
    punti. `wrist` ed `elbow`: dove va il braccio. `back`: da che parte è il
    dorso. Tutto nelle misure dell'arma.
    """
    back = np.asarray(back, float)
    back /= np.linalg.norm(back)
    knuckles = [np.asarray(k, float) for k in knuckles]
    wrist, elbow = np.asarray(wrist, float), np.asarray(elbow, float)
    radii = [0.0098, 0.0102, 0.0098, 0.0088]
    arm = (elbow - wrist) / np.linalg.norm(elbow - wrist)

    def glove(p):
        d = np.full(p.shape[:-1], 1.0, np.float32)
        # Il dorso: dal polso a ogni nocca.
        palm = None
        for k, r in zip(knuckles, radii):
            part = capsule(p, k - back * 0.004, wrist - back * 0.002, r + 0.0022, 0.017)
            palm = part if palm is None else smin(palm, part, 0.012)
        ball = capsule(p, np.asarray(thumb[0]), wrist - back * 0.006, 0.0145, 0.016)
        palm = smin(palm, ball, 0.014)
        fingers = None
        for k, joints, r in zip(knuckles, bends, radii):
            points = [k] + [np.asarray(j, float) for j in joints]
            one = None
            for at in range(3):
                big, small = r * (1.0 - 0.07 * at), r * (0.93 - 0.08 * at)
                part = capsule(p, points[at], points[at + 1], big, small)
                # La stoffa si gonfia sulle giunture.
                part = np.minimum(part, capsule(p, points[at], points[at] + 1e-4, big * 1.07, big * 1.07))
                one = part if one is None else smin(one, part, 0.0035)
            # Una cucitura attorno a ogni falange.
            for at in (0, 1):
                middle = points[at] * 0.45 + points[at + 1] * 0.55
                line = points[at + 1] - points[at]
                line = line / np.linalg.norm(line)
                near = np.abs((p - middle) @ line)
                one = one + 0.0006 * np.exp(-(near / 0.0009) ** 2)
            fingers = one if fingers is None else np.minimum(fingers, one)
        t = [np.asarray(q, float) for q in thumb]
        big = smin(capsule(p, t[0], t[1], 0.0132, 0.0112), capsule(p, t[1], t[2], 0.0112, 0.0092), 0.004)
        fingers = smin(fingers, big, 0.0018)
        d = smin(palm, fingers, 0.006)
        # Il polsino con la fascetta.
        cuff = capsule(p, wrist, wrist + arm * 0.05, 0.0275, 0.0315)
        d = smin(d, cuff, 0.016)
        reach = (p - wrist) @ arm
        strap = np.exp(-(((reach - 0.022) / 0.0085) ** 6))
        d = d - 0.0022 * strap
        lip = np.exp(-(((reach - 0.052) / 0.003) ** 2))
        d = d - 0.002 * lip
        # Pieghe della stoffa.
        q = p * 1000
        folds = np.sin(q[..., 0] * 0.21 + np.sin(q[..., 1] * 0.17) * 2) * np.sin(q[..., 2] * 0.19 + 1) * np.sin(q[..., 1] * 0.23)
        return (d + folds * 0.00045).astype(np.float32)

    points = np.array(knuckles + [np.asarray(j) for f in bends for j in f] + [np.asarray(q) for q in thumb] + [wrist, wrist + arm * 0.055])
    low, high = points.min(0) - 0.036, points.max(0) + 0.036
    out = light_on(solid_from(glove, low, high, 0.00115, "guanto", "guanto"), 15000)
    parts = [out]
    # Le placche sulle nocche e sulle dita, che seguono il guanto.
    across = knuckles[0] - knuckles[3]
    across /= np.linalg.norm(across)
    ahead = np.cross(across, back)
    if ahead @ (knuckles[1] - wrist) < 0:
        ahead = -ahead

    def plates(p):
        base = glove(p)
        shell = np.maximum(base - 0.0032, -(base + 0.002))
        shape = np.full(p.shape[:-1], 1.0, np.float32)
        for k, r in zip(knuckles, radii):
            q = p - (k + back * (r + 0.001) - ahead * 0.004)
            u, v, w = q @ across, q @ ahead, q @ back
            shape = np.minimum(shape, np.maximum(np.maximum(np.abs(u) - 0.0076, np.abs(v) - 0.0125), np.abs(w) - 0.011))
        middle = sum(knuckles) / 4 * 0.52 + wrist * 0.48 + back * 0.012
        q = p - middle
        u, v, w = q @ across, q @ ahead, q @ back
        shape = np.minimum(shape, np.maximum(np.maximum(np.abs(u) - 0.017 - v * 0.15, np.abs(v) - 0.011), np.abs(w) - 0.02))
        for f, k, r in zip(bends, knuckles, radii):
            a, c = k, np.asarray(f[0], float)
            line = (c - a) / np.linalg.norm(c - a)
            q = p - (a * 0.42 + c * 0.58)
            up = back - line * (back @ line)
            up /= np.linalg.norm(up)
            wide = np.cross(line, up)
            shape = np.minimum(shape, np.maximum(np.maximum(np.abs(q @ wide) - r * 0.62, np.abs(q @ line) - 0.0075), np.maximum(-(q @ up), np.abs(q @ up) - 0.02)))
        return np.maximum(shell, shape + 0.0012).astype(np.float32)

    span = np.array(knuckles + [np.asarray(f[0]) for f in bends] + [wrist])
    parts.append(light_on(solid_from(plates, span.min(0) - 0.024, span.max(0) + 0.024, 0.00095, "nocche", "placche"), 6000))

    # La manica, con le pieghe che girano attorno al braccio.
    start = wrist + arm * 0.036
    length = np.linalg.norm(elbow - start)
    u = np.cross(arm, [0, 1, 0.2])
    u /= np.linalg.norm(u)
    v = np.cross(arm, u)
    rings, count, turns = [], 96, 64
    for i in range(count + 1):
        t = i / count
        s = t * length
        ring = []
        for j in range(turns):
            a = math.tau * j / turns
            r = 0.0375 + 0.021 * t ** 0.8
            deep = min(1.0, s / 0.02)
            # Pieghe a caso, più lunghe attorno al braccio che lungo.
            here = Vector((math.cos(a) * 1.5, math.sin(a) * 1.5, s * 34 + 0.9 * math.sin(a)))
            r += deep * 0.0062 * noise.noise(here + Vector((7.3, elbow[0] * 9, 0)))
            ridge = 1 - abs(noise.noise(here * 1.7 + Vector((0, 3.1, 9.2)))) * 2
            r += deep * 0.0016 * max(0.0, ridge) ** 2
            if s < 0.012:
                r += 0.0012
            elif s < 0.0145:
                r -= 0.0012
            p = start + arm * s + (u * math.cos(a) + v * math.sin(a)) * r
            ring.append(tuple(p))
        rings.append(ring)
    # L'orlo rientra verso il guanto.
    lip = [tuple(start + arm * 0.004 + (u * math.cos(math.tau * j / turns) + v * math.sin(math.tau * j / turns)) * 0.028) for j in range(turns)]
    parts.append(ring_solid([lip] + rings, "manica", smooth=True, caps=False))
    return parts


# --- il fucile ----------------------------------------------------------------


def rail(z0, z1, y, mat="brunito"):
    """La slitta: base e denti."""
    base = along([(0.0085, y - 0.004), (0.0085, y), (-0.0085, y), (-0.0085, y - 0.004)], z0, z1, mat, 0.0004)
    parts = [base]
    tooth = [(0.0085, y - 0.0005), (0.0106, y + 0.0018), (0.0106, y + 0.003), (0.0088, y + 0.0048),
             (-0.0088, y + 0.0048), (-0.0106, y + 0.003), (-0.0106, y + 0.0018), (-0.0085, y - 0.0005)]
    step = 0.0101
    for i in range(int((z0 - z1) / step)):
        z = z0 - 0.0014 - i * step
        parts.append(along(tooth, z, z - 0.0053, mat, 0.0004))
    return parts


def corso():
    axis = 0.030
    parts = []
    # Castello superiore, con la finestra e l'otturatore dentro.
    upper = along(octagon(0.041, 0.047, 0.009, 0.0335), 0.074, -0.196, "acciaio", 0.0011)
    cut(upper, box((0.021, 0.0355, -0.078), (0.02, 0.0165, 0.066), "acciaio", 0.0025))
    for x in (-0.0208, 0.0208):
        cut(upper, box((x, 0.0205, -0.05), (0.0022, 0.0022, 0.21), "acciaio", 0))
        cut(upper, box((x, 0.050, -0.15), (0.003, 0.004, 0.06), "acciaio", 0.0006, 0.0))
    for i in range(4):
        cut(upper, box((0.0215, 0.0365, 0.018 + i * 0.0095), (0.004, 0.021, 0.0042), "acciaio", 0, 0.5))
        cut(upper, box((-0.0215, 0.0365, 0.018 + i * 0.0095), (0.004, 0.021, 0.0042), "acciaio", 0, 0.5))
    parts.append(bevel(upper, 0.0005, 1, 45))
    bolt = lathe([(-0.047, 0.0085), (-0.108, 0.0085)], 0.0055, 0.0355, "lucido", 28)
    cut(bolt, box((0.014, 0.0385, -0.07), (0.01, 0.004, 0.03), "lucido", 0))
    parts += [bolt, box((0.009, 0.0355, -0.104), (0.011, 0.013, 0.006), "brunito", 0.0008)]
    # Il deflettore dei bossoli e lo sportello aperto.
    parts.append(side([(-0.040, 0.0265), (-0.026, 0.030), (-0.026, 0.043), (-0.040, 0.047)], 0.018, 0.0275, "acciaio", 0.002))
    parts.append(box((0.0232, 0.0232, -0.078), (0.0022, 0.0085, 0.064), "brunito", 0.0006))
    parts.append(lathe([(-0.047, 0.0016), (-0.109, 0.0016)], 0.0222, 0.0272, "lucido", 12))
    # Manetta d'armamento a sinistra, nella sua guida.
    slot = box((-0.0212, 0.045, -0.105), (0.006, 0.0058, 0.10), "brunito", 0.001)
    parts.append(slot)
    parts.append(side([(-0.072, 0.0415), (-0.066, 0.0485), (-0.082, 0.0485), (-0.086, 0.0415)], -0.045, -0.022, "acciaio", 0.0018))
    for i in range(4):
        parts.append(box((-0.0445 + i * 0.0032, 0.0490, -0.0755), (0.0014, 0.0016, 0.012), "acciaio", 0.0004))
    # Castello inferiore con il pozzetto svasato.
    lower = side([(0.078, 0.016), (0.079, -0.006), (0.066, -0.020), (0.02, -0.0245), (-0.034, -0.0265), (-0.0395, -0.069),
                  (-0.044, -0.0745), (-0.122, -0.0765), (-0.127, -0.071), (-0.1255, -0.030), (-0.131, -0.012), (-0.131, 0.016)],
                 -0.0185, 0.0185, "polimero", 0.0032, 3)
    cut(lower, side([(-0.0475, -0.02), (-0.0475, -0.09), (-0.1185, -0.09), (-0.1185, -0.02)], -0.0142, 0.0142, "polimero", 0.001))
    for x in (-0.0187, 0.0187):
        cut(lower, side([(-0.052, -0.034), (-0.055, -0.063), (-0.079, -0.065), (-0.079, -0.034)], x - 0.0009, x + 0.0009, "polimero", 0))
        cut(lower, side([(-0.085, -0.034), (-0.085, -0.065), (-0.112, -0.067), (-0.114, -0.034)], x - 0.0009, x + 0.0009, "polimero", 0))
        cut(lower, side([(0.012, -0.002), (0.008, -0.017), (-0.022, -0.019), (-0.026, -0.002)], x - 0.0007, x + 0.0007, "polimero", 0))
    parts.append(bevel(lower, 0.0004, 1, 50))
    lip = side([(-0.040, -0.0735), (-0.041, -0.0795), (-0.125, -0.0815), (-0.127, -0.0755)], -0.0205, 0.0205, "polimero", 0.0015)
    cut(lip, side([(-0.0475, -0.06), (-0.0475, -0.09), (-0.1185, -0.09), (-0.1185, -0.06)], -0.0146, 0.0146, "polimero", 0))
    parts.append(lip)
    for x in (-0.0188, 0.0188):
        for y, z, r in [(0.0085, 0.064, 0.0042), (0.0045, -0.121, 0.0042), (-0.0065, 0.030, 0.003), (-0.0105, -0.004, 0.003)]:
            parts.append(screw(x, y, z, r, 0.0011))
    # Selettore, sgancio del caricatore, sgancio dell'otturatore.
    for x in (-1, 1):
        parts.append(lathe([(x * 0.018, 0.0062), (x * 0.0212, 0.0062)], -0.0045, 0.048, "brunito", 24, 0.0005, axis="x"))
        parts.append(side([(0.050, -0.0085), (0.046, 0.0005), (0.022, 0.0035), (0.021, -0.0005)], x * 0.0205 - 0.0014, x * 0.0205 + 0.0014, "brunito", 0.0008))
    parts.append(lathe([(0.018, 0.0052), (0.0215, 0.0052)], -0.0165, -0.040, "brunito", 24, 0.0006, axis="x"))
    parts.append(side([(-0.030, 0.008), (-0.030, -0.018), (-0.038, -0.022), (-0.043, -0.006), (-0.041, 0.008)], -0.0225, -0.0185, "brunito", 0.001))
    # Grilletto e guardia.
    guard = side([(0.040, -0.020), (0.036, -0.056), (0.026, -0.0635), (-0.028, -0.0645), (-0.040, -0.058), (-0.0405, -0.022)], -0.0065, 0.0065, "polimero", 0.002)
    cut(guard, side([(0.0335, -0.016), (0.0305, -0.0535), (0.023, -0.0585), (-0.026, -0.0595), (-0.0355, -0.054), (-0.036, -0.016)], -0.02, 0.02, "polimero", 0.002))
    parts.append(guard)
    parts.append(side([(0.008, -0.022), (0.0045, -0.034), (0.0055, -0.044), (0.0125, -0.0525), (0.0085, -0.0535), (0.0005, -0.0455), (-0.0015, -0.034), (-0.002, -0.022)], -0.0035, 0.0035, "brunito", 0.0011))
    # Impugnatura: sezioni ovali, con le scanalature delle dita.
    rings = []
    for i in range(29):
        t = i / 28
        y = -0.017 - 0.113 * t
        z = 0.052 + 0.043 * t + 0.004 * math.sin(t * 3)
        deep = 0.0235 + 0.0012 * math.sin(t * math.tau * 2.4 + 0.6) + (0.004 * (1 - t) ** 3) + 0.0022 * t ** 4
        wide = 0.0150 + 0.0016 * math.sin(t * math.pi) + 0.0018 * t ** 5
        ring = []
        for j in range(40):
            a = math.tau * j / 40
            c, s = math.cos(a), math.sin(a)
            k = (abs(c) ** 2.6 + abs(s) ** 2.6) ** (-1 / 2.6)
            x, d = s * k * wide, c * k * deep
            # Zigrinatura sui fianchi.
            if 0.2 < t < 0.88 and abs(s) > 0.55:
                x += math.copysign(0.00045 * (1 if (i + j) % 2 else -1), x)
            ring.append((x, y - 0.012 * d / 0.024 * 0.35, z + d))
        rings.append(ring)
    parts.append(ring_solid(rings, "sabbia", smooth=True))
    parts.append(side([(0.071, -0.1275), (0.075, -0.1345), (0.119, -0.1435), (0.122, -0.137)], -0.0155, 0.0155, "polimero", 0.002))
    parts.append(side([(0.094, -0.006), (0.099, -0.026), (0.078, -0.036), (0.066, -0.012)], -0.0125, 0.0125, "sabbia", 0.004, 3))
    # Tubo del calcio, ghiera, calciolo scheletrico.
    parts.append(lathe([(0.072, 0.0165), (0.074, 0.0195), (0.084, 0.0195), (0.086, 0.0165)], 0, 0.028, "acciaio", 12, 0.0006, True))
    tube = [(0.084, 0.0142)]
    for i in range(5):
        z = 0.094 + i * 0.012
        tube += [(z, 0.0142), (z + 0.001, 0.0131), (z + 0.004, 0.0131), (z + 0.005, 0.0142)]
    parts.append(lathe(tube + [(0.2, 0.0142)], 0, 0.028, "brunito", 32))
    stock = side([(0.286, 0.054), (0.290, -0.074), (0.262, -0.0755), (0.176, -0.012), (0.146, 0.000), (0.138, 0.012), (0.138, 0.046), (0.15, 0.052)], -0.0165, 0.0165, "sabbia", 0.0035, 3)
    cut(stock, side([(0.272, 0.004), (0.274, -0.056), (0.262, -0.0575), (0.196, -0.008), (0.196, 0.004)], -0.03, 0.03, "sabbia", 0.003))
    for x in (-0.0168, 0.0168):
        cut(stock, side([(0.265, 0.042), (0.265, 0.034), (0.168, 0.034), (0.162, 0.042)], x - 0.001, x + 0.001, "sabbia", 0))
        cut(stock, side([(0.265, 0.027), (0.265, 0.019), (0.180, 0.019), (0.174, 0.027)], x - 0.001, x + 0.001, "sabbia", 0))
    parts.append(bevel(stock, 0.0004, 1, 50))
    parts.append(lathe([(-0.018, 0.0075), (0.018, 0.0075)], 0.012, 0.153, "acciaio", 24, 0.001, axis="x"))
    pad = side([(0.302, 0.055), (0.306, -0.077), (0.288, -0.0765), (0.284, 0.055)], -0.0185, 0.0185, "gomma", 0.004, 3)
    for i in range(9):
        cut(pad, box((0, 0.043 - i * 0.0135, 0.3052 + i * 0.0004), (0.05, 0.0045, 0.006), "gomma", 0))
    parts.append(pad)
    # Paramano: otto lati, fessure oblique vere, la canna si vede dentro.
    def skin(w, h, c):
        return octagon(w, h, c, 0.0315)
    guard = along(skin(0.0535, 0.0545, 0.0145), -0.197, -0.462, "sabbia", 0.0016, (0.93, 0, 0.034))
    cut(guard, along(skin(0.045, 0.046, 0.012), -0.19, -0.47, "sabbia", 0, (0.93, 0, 0.034)))
    for i in range(6):
        z = -0.232 - i * 0.0375
        slant = side([(z, 0.0385), (z - 0.022, 0.0385), (z - 0.014, 0.0245), (z + 0.008, 0.0245)], -0.05, 0.05, "sabbia", 0.0022)
        cut(guard, slant)
        cut(guard, box((0, 0.004, z - 0.008), (0.011, 0.02, 0.022), "sabbia", 0.002))
    parts.append(bevel(guard, 0.0006, 2, 40))
    front = along(skin(0.0515, 0.0525, 0.0145), -0.4615, -0.470, "acciaio", 0.0012)
    cut(front, lathe([(-0.44, 0.0165), (-0.49, 0.0165)], 0, axis, "acciaio", 32))
    back_ring = along(skin(0.0555, 0.0565, 0.0145), -0.1955, -0.2075, "acciaio", 0.0012)
    parts += [front, back_ring]
    for x in (-0.0268, 0.0268):
        for z in (-0.2155, -0.4495):
            parts.append(screw(x * (0.985 if z > -0.3 else 0.925), 0.0315, z, 0.0036, 0.001))
    # Canna, presa di gas, freno di bocca con tre finestre.
    parts.append(lathe([(-0.19, 0.0125), (-0.30, 0.0125), (-0.305, 0.0095), (-0.575, 0.0088)], 0, axis, "brunito", 32))
    parts.append(lathe([(-0.21, 0.0042), (-0.482, 0.0042)], 0, axis + 0.0175, "acciaio", 16))
    block = along(octagon(0.021, 0.036, 0.005, axis + 0.0065), -0.472, -0.497, "brunito", 0.0012)
    parts.append(block)
    parts.append(lathe([(-0.496, 0.0062), (-0.505, 0.0062), (-0.507, 0.005)], 0, axis + 0.0165, "acciaio", 20))
    brake = lathe([(-0.565, 0.0118), (-0.569, 0.0138), (-0.578, 0.0138), (-0.581, 0.0124), (-0.585, 0.0138), (-0.644, 0.0138), (-0.650, 0.0120)], 0, axis, "brunito", 40)
    cut(brake, lathe([(-0.583, 0.0062), (-0.66, 0.0062)], 0, axis, "brunito", 24))
    for i in range(3):
        cut(brake, side([(-0.5935 - i * 0.0172, axis + 0.0075), (-0.6035 - i * 0.0172, axis + 0.0075), (-0.6065 - i * 0.0172, axis - 0.0075), (-0.5965 - i * 0.0172, axis - 0.0075)], -0.03, 0.03, "brunito", 0.0014))
    parts.append(bevel(brake, 0.0004, 1, 45))
    # La slitta per tutta la lunghezza.
    parts += rail(0.066, -0.452, 0.0605)
    # Il mirino: una finestrella di vetro aperta, su una base bassa. Niente
    # tubo: attorno si continua a vedere la strada.
    sight, zc = 0.094, -0.058
    base = side([(zc + 0.024, 0.0655), (zc + 0.024, 0.0735), (zc + 0.020, 0.0765), (zc - 0.010, 0.0775), (zc - 0.022, 0.0775), (zc - 0.024, 0.0745), (zc - 0.024, 0.0655)], -0.0138, 0.0138, "polimero", 0.0016)
    cut(base, box((0, 0.0785, zc + 0.004), (0.017, 0.004, 0.022), "polimero", 0.001))
    parts.append(bevel(base, 0.0004, 1, 50))
    parts.append(box((0, 0.0632, zc), (0.0275, 0.006, 0.042), "acciaio", 0.0013))
    # Da qui parte il punto rosso.
    parts.append(lathe([(zc + 0.009, 0.0024), (zc + 0.001, 0.0024), (zc - 0.001, 0.0018)], 0, 0.0785, "lucido", 16, 0.0003))
    frame = along(octagon(0.0345, 0.0325, 0.0062, sight), zc - 0.0145, zc - 0.0205, "acciaio", 0.0011)
    cut(frame, along(octagon(0.0300, 0.0275, 0.0048, sight), zc - 0.01, zc - 0.025, "acciaio", 0))
    parts.append(bevel(frame, 0.0004, 1, 45))
    for x in (-1, 1):
        # Le guance che tengono il telaio.
        parts.append(side([(zc - 0.0150, 0.0745), (zc - 0.0150, 0.0905), (zc - 0.0100, 0.0835), (zc + 0.0060, 0.0775), (zc + 0.0060, 0.0745)], x * 0.0149 - 0.0011, x * 0.0149 + 0.0011, "acciaio", 0.0007))
        parts.append(screw(x * 0.0138, 0.0700, zc + 0.017, 0.0024, 0.0009))
    parts.append(lathe([(0.0136, 0.0052), (0.0172, 0.0052), (0.0180, 0.0044)], 0.0710, zc - 0.002, "brunito", 20, 0.0005, True, axis="x"))
    parts.append(lathe([(-0.0215, 0.0040), (-0.0136, 0.0040)], 0.0640, zc - 0.006, "brunito", 6, 0.0005, True, axis="x"))
    # La torcia a sinistra: corpo, testa a merli, lente, attacco.
    x, y = -0.0405, 0.036
    lamp = [(-0.345, 0.0085), (-0.347, 0.0098), (-0.358, 0.0098), (-0.359, 0.0088), (-0.361, 0.0098), (-0.398, 0.0098), (-0.402, 0.0112), (-0.408, 0.0136), (-0.430, 0.0138)]
    torch = lathe(lamp, x, y, "brunito", 36)
    cut(torch, lathe([(-0.4245, 0.0115), (-0.44, 0.0122)], x, y, "brunito", 32))
    parts.append(torch)
    parts.append(lathe([(-0.4235, 0.0114), (-0.4250, 0.0114)], x, y, "lucido", 32))
    parts.append(lathe([(-0.343, 0.0068), (-0.3455, 0.0078)], x, y, "gomma", 24))
    parts.append(side([(-0.370, y - 0.011), (-0.370, y + 0.011), (-0.392, y + 0.011), (-0.392, y - 0.011)], -0.0385, -0.0245, "acciaio", 0.0025))
    parts.append(screw(-0.0518, y, -0.381, 0.0035, 0.001))

    # Le mani: la destra sull'impugnatura, la sinistra su quella davanti.
    parts += right_on_grip((0.0, -0.066, 0.079), 0.0155, 0.0235, (0.145, -0.235, 0.44))
    parts += grip_ahead(-0.335)
    parts += left_on_grip((0.0, -0.046, -0.330), 0.0140, 0.0170, (-0.215, -0.300, 0.10))

    # Caricatore da sessanta: stretto dove entra, largo il doppio sotto (quattro
    # file di colpi), curvo, con le nervature.
    def curve(t):
        a = 0.30 * t
        return -0.083 - 0.047 * t * t - 0.004 * t, -0.034 - 0.192 * t, a
    def outline(grow, t0=0.0, t1=1.0, steps=14):
        ahead, behind = [], []
        for i in range(steps + 1):
            t = t0 + (t1 - t0) * i / steps
            z, y, a = curve(t)
            half = 0.0318 + grow
            ahead.append((z - half * math.cos(a), y - half * math.sin(a) * 0.35))
            behind.append((z + half * math.cos(a), y + half * math.sin(a) * 0.35))
        return ahead + behind[::-1]
    mag = [side(outline(0, 0.0, 0.30), -0.0128, 0.0128, "polimero", 0.0015, 2)]
    magazine = side(outline(0.0008, 0.235, 1.06), -0.0212, 0.0212, "polimero", 0.0034, 3)
    for x in (-0.0215, 0.0215):
        for k in range(2):
            z0 = -0.012 + k * 0.024
            lane = []
            for i in range(11):
                z, y, a = curve(0.26 + 0.62 * i / 10)
                lane.append((z + z0 - 0.0065, y))
            lane += [(z + 0.013, y) for z, y in lane[::-1]]
            cut(magazine, side(lane, x - 0.0011, x + 0.0011, "polimero", 0))
    mag.append(bevel(magazine, 0.0004, 1, 50))
    for i in range(4):
        t = 0.34 + i * 0.175
        z, y, a = curve(t)
        mag.append(box((0, y, z), (0.0440, 0.0042, 0.0672), "polimero", 0.001, 0.3 * a))
    z, y, a = curve(1.06)
    mag.append(box((0, y - 0.004, z), (0.0465, 0.013, 0.076), "gomma", 0.0028, a * 0.35))
    for i, (x, dy) in enumerate(((0.004, 0.004), (-0.004, -0.0015))):
        shell = [(-0.061, 0.0004), (-0.0612, 0.0046), (-0.0625, 0.0046), (-0.0632, 0.0038), (-0.0642, 0.0047), (-0.092, 0.0044), (-0.096, 0.0032), (-0.101, 0.0032)]
        mag.append(lathe(shell, x, -0.0345 + dy + 0.004, "ottone", 24))
        mag.append(lathe([(-0.1005, 0.0031), (-0.107, 0.0024), (-0.113, 0.0006)], x, -0.0345 + dy + 0.004, "bronzo", 24))
    return parts, mag


def right_on_grip(at, half, deep, elbow):
    """La mano che impugna: il palmo dietro e a destra, le dita che girano davanti."""
    x, y, z = at
    knuckles, bends = [], []
    lean = 0.36
    for i in range(4):
        low = y + 0.030 - i * 0.0205
        zc = z + (y - low) * lean + 0.002
        r = 0.0098
        # La nocca sul fianco destro, davanti.
        k = (x + half + r + 0.004, low + 0.004, zc - deep * 0.62)
        if i == 0:
            # L'indice disteso lungo il castello, sopra il grilletto.
            knuckles.append((x + half + r + 0.004, low + 0.007, zc - deep * 0.45))
            bends.append([(x + half + r + 0.0045, low + 0.014, zc - deep - 0.022), (x + half + r + 0.0025, low + 0.0155, zc - deep - 0.046), (x + half + r - 0.001, low + 0.0145, zc - deep - 0.066)])
            continue
        knuckles.append(k)
        bends.append([(x + half * 0.72, low, zc - deep - r - 0.006), (x - half - r * 0.65, low - 0.002, zc - deep * 0.72), (x - half - r * 0.85, low - 0.003, zc - deep * 0.72 + 0.021)])
    wrist = (x + half * 0.55 + 0.010, y - 0.006, z + deep + 0.050)
    thumb = [(x - 0.001, y + 0.030, z + deep + 0.010), (x - half - 0.0125, y + 0.036, z - deep * 0.15), (x - half - 0.0125, y + 0.033, z - deep * 0.15 - 0.034)]
    return hand(knuckles, (0.93, 0.12, 0.35), wrist, elbow, bends, thumb)


def left_on_grip(at, half, deep, elbow):
    """La mano sinistra sull'impugnatura davanti, tutte e quattro le dita attorno.

    È la destra vista allo specchio: chi tiene l'arma ne vede il dorso e le
    nocche, a sinistra, e non può scambiarla per l'altra. Il pollice passa
    dietro e finisce dall'altra parte.
    """
    x, y, z = at
    knuckles, bends = [], []
    lean, r = 0.16, 0.0098
    for i in range(4):
        low = y + 0.031 - i * 0.0202
        zc = z + (y - low) * lean
        short = [0.0, 0.0, 0.001, 0.004][i]
        knuckles.append((x - half - r - 0.0045, low + 0.004, zc - deep * 0.50))
        bends.append([(x - half * 0.80, low, zc - deep - r - 0.0055), (x + half + r * 0.55, low - 0.002, zc - deep * 0.80 + short), (x + half + r * 0.85, low - 0.003, zc - deep * 0.55 + 0.018)])
    wrist = (x - half - 0.021, y - 0.022, z + deep + 0.052)
    thumb = [(x - 0.004, y + 0.022, z + deep + 0.013), (x + half + 0.010, y + 0.027, z + deep * 0.35), (x + half + 0.0125, y + 0.024, z - deep * 0.55 - 0.012)]
    return hand(knuckles, (-0.95, 0.10, 0.28), wrist, elbow, bends, thumb)


def grip_ahead(z):
    """L'impugnatura verticale sotto il paramano, sulla sua slitta."""
    parts = [box((0, 0.0015, z), (0.024, 0.0075, 0.062), "acciaio", 0.0012)]
    parts.append(box((0, -0.0045, z), (0.0285, 0.0075, 0.046), "polimero", 0.0018))
    rings = []
    for i in range(27):
        t = i / 26
        y, zc = -0.006 - 0.084 * t, z + 0.013 * t
        wide = 0.0135 + 0.0014 * math.sin(t * math.pi) + 0.0016 * t ** 6 - (0.004 if i == 26 else 0)
        deep = 0.0165 + 0.0011 * math.sin(t * math.tau * 2.1 + 0.4) + 0.002 * t ** 6 - (0.004 if i == 26 else 0)
        ring = []
        for j in range(36):
            c, s = math.cos(math.tau * j / 36), math.sin(math.tau * j / 36)
            k = (abs(c) ** 2.5 + abs(s) ** 2.5) ** (-1 / 2.5)
            ring.append((s * k * wide, y, zc + c * k * deep))
        rings.append(ring)
    parts.append(ring_solid(rings, "polimero", smooth=True))
    return parts


# --- la pistola ---------------------------------------------------------------


def pigna():
    parts = []
    axis = 0.0205
    # Carrello: spalle tagliate, intagli obliqui davanti e dietro, finestra.
    section = [(0.0132, 0.0065), (0.0132, 0.0285), (0.0088, 0.0372), (-0.0088, 0.0372), (-0.0132, 0.0285), (-0.0132, 0.0065)]
    slide = along(section, 0.030, -0.166, "acciaio", 0.0011)
    cut(slide, side([(-0.030, 0.0275), (-0.030, 0.05), (-0.072, 0.05), (-0.072, 0.0275)], -0.0075, 0.03, "acciaio", 0.001))
    for x in (-0.0136, 0.0136):
        for i in range(7):
            z = 0.021 - i * 0.0058
            cut(slide, side([(z, 0.0085), (z + 0.0050, 0.0300), (z + 0.0022, 0.0300), (z - 0.0028, 0.0085)], x - 0.0011, x + 0.0011, "acciaio", 0))
        for i in range(4):
            z = -0.137 - i * 0.0058
            cut(slide, side([(z, 0.0085), (z + 0.0050, 0.0300), (z + 0.0022, 0.0300), (z - 0.0028, 0.0085)], x - 0.0011, x + 0.0011, "acciaio", 0))
        cut(slide, box((x, 0.0125, -0.085), (0.0014, 0.0012, 0.09), "acciaio", 0))
    # Una finestra di alleggerimento sul dorso, sopra la canna.
    cut(slide, side([(-0.090, 0.0315), (-0.090, 0.05), (-0.122, 0.05), (-0.122, 0.0315)], -0.0042, 0.0042, "acciaio", 0.0016))
    cut(slide, lathe([(-0.15, 0.0078), (-0.18, 0.0078)], 0, axis, "acciaio", 32))
    parts.append(bevel(slide, 0.0004, 1, 45))
    parts.append(lathe([(-0.025, 0.0077), (-0.074, 0.0077), (-0.075, 0.0068), (-0.176, 0.0068), (-0.1785, 0.0058)], 0, axis, "bronzo", 32))
    cut(parts[-1], lathe([(-0.168, 0.0046), (-0.19, 0.0046)], 0, axis, "brunito", 24))
    parts.append(box((0.0015, 0.0305, -0.0515), (0.0125, 0.0085, 0.041), "bronzo", 0.0015))
    parts.append(box((0.0128, 0.0245, -0.0345), (0.0016, 0.0042, 0.018), "brunito", 0.0005))
    parts.append(lathe([(-0.150, 0.0052), (-0.1675, 0.0052), (-0.169, 0.0042)], 0, 0.0075, "brunito", 24))
    # Cane.
    parts.append(side([(0.030, 0.0125), (0.039, 0.0195), (0.041, 0.0275), (0.036, 0.0285), (0.029, 0.0205)], -0.0038, 0.0038, "brunito", 0.0012))
    # Fusto con slitta davanti.
    frame_ = side([(0.034, 0.0075), (0.040, 0.0015), (0.040, -0.006), (0.030, -0.013), (-0.018, -0.0145), (-0.058, -0.0135), (-0.066, -0.009), (-0.150, -0.0075), (-0.156, -0.004), (-0.156, 0.0075)],
                  -0.0126, 0.0126, "polimero", 0.0022, 3)
    for i in range(4):
        cut(frame_, box((0, -0.0095, -0.095 - i * 0.0135), (0.05, 0.0042, 0.0055), "polimero", 0.0005))
    for x in (-0.0127, 0.0127):
        cut(frame_, side([(-0.066, 0.003), (-0.070, -0.004), (-0.148, -0.0035), (-0.150, 0.003)], x - 0.0007, x + 0.0007, "polimero", 0))
        for y, z in ((-0.0035, 0.012), (-0.0045, -0.024)):
            parts.append(screw(x, y, z, 0.0023, 0.0006, "brunito", False))
    parts.append(bevel(frame_, 0.0003, 1, 50))
    # Leva del carrello e sicura.
    for x in (-1, 1):
        lever = side([(-0.012, 0.0035), (-0.012, -0.0015), (-0.044, -0.0025), (-0.046, 0.0015), (-0.036, 0.0052)], x * 0.0134 - 0.0012, x * 0.0134 + 0.0012, "brunito", 0.0007)
        parts.append(lever)
        parts.append(side([(0.026, 0.0045), (0.024, -0.0015), (0.006, -0.0005), (0.005, 0.0042)], x * 0.0136 - 0.0013, x * 0.0136 + 0.0013, "brunito", 0.0007))
        for i in range(4):
            parts.append(box((x * 0.0149, 0.0018, 0.0085 + i * 0.0035), (0.0008, 0.0045, 0.0014), "brunito", 0.0002))
    # Impugnatura con zigrinatura a rombi.
    rings = []
    for i in range(41):
        t = i / 40
        y = -0.006 - 0.099 * t
        z = 0.0125 + 0.0205 * t + 0.0028 * math.sin(t * 3.0)
        deep = 0.0245 + 0.0035 * (1 - t) ** 4 + 0.0012 * math.sin(t * 9) + 0.0018 * t ** 3
        wide = 0.0142 + 0.0011 * math.sin(t * math.pi) + 0.0012 * t ** 6
        ring = []
        for j in range(56):
            a = math.tau * j / 56
            c, s = math.cos(a), math.sin(a)
            k = (abs(c) ** 2.8 + abs(s) ** 2.8) ** (-1 / 2.8)
            x, d = s * k * wide, c * k * deep
            if 0.16 < t < 0.9 and (abs(s) > 0.5 or c < -0.7 or c > 0.7):
                bump = 0.0004 * (1 if (i + j) % 2 else -1)
                x += bump * s
                d += bump * c
            ring.append((x, y - d * 0.12, z + d))
        rings.append(ring)
    parts.append(ring_solid(rings, "polimero", smooth=True))
    # Guardia, un anello vero, e grilletto con la sicura.
    guard = side([(-0.010, -0.010), (-0.012, -0.040), (-0.020, -0.0475), (-0.054, -0.0475), (-0.0655, -0.040), (-0.0705, -0.018), (-0.066, -0.008)], -0.0055, 0.0055, "polimero", 0.0018)
    cut(guard, side([(-0.0145, -0.004), (-0.0160, -0.0385), (-0.0220, -0.0432), (-0.0525, -0.0432), (-0.0610, -0.0375), (-0.0655, -0.017), (-0.0620, -0.004)], -0.02, 0.02, "polimero", 0.002))
    parts.append(guard)
    parts.append(side([(-0.0235, -0.012), (-0.0265, -0.024), (-0.0255, -0.031), (-0.0315, -0.0385), (-0.0355, -0.037), (-0.0315, -0.030), (-0.0325, -0.022), (-0.0335, -0.012)], -0.0034, 0.0034, "brunito", 0.0011))
    parts.append(lathe([(-0.0165, 0.0042), (-0.013, 0.0042)], -0.0165, -0.0095, "brunito", 20, 0.0006, axis="x"))
    # Mire: tacca dietro, tallone davanti, tre punti.
    sight = 0.0445
    rear = side([(0.027, 0.0365), (0.024, 0.0455), (0.0165, 0.0458), (0.013, 0.0365)], -0.0105, 0.0105, "brunito", 0.0008)
    cut(rear, box((0, 0.0462, 0.02), (0.0072, 0.0075, 0.04), "brunito", 0))
    parts.append(rear)
    parts.append(side([(-0.148, 0.0365), (-0.1505, sight), (-0.1555, sight), (-0.158, 0.0365)], -0.0018, 0.0018, "brunito", 0.0005))
    for x in (-0.0068, 0.0068):
        parts.append(lathe([(0.0250, 0.0011), (0.0262, 0.0011)], x, 0.0424, "vernice", 16))
    parts.append(lathe([(-0.1494, 0.001), (-0.1486, 0.001)], 0, 0.0425, "vernice", 16))

    parts += right_on_grip((0.0, -0.050, 0.0215), 0.0145, 0.0245, (0.15, -0.20, 0.40))
    parts += left_over()

    mag = [side([(0.050, -0.096), (0.057, -0.1165), (0.050, -0.1205), (-0.002, -0.1245), (-0.006, -0.119), (-0.002, -0.100)], -0.0148, 0.0148, "gomma", 0.0024, 3)]
    mag.append(side([(0.036, -0.02), (0.054, -0.108), (0.008, -0.112), (-0.006, -0.02)], -0.0105, 0.0105, "acciaio", 0.002))
    for x in (-1, 1):
        for i in range(5):
            mag.append(lathe([(x * 0.0098, 0.0021), (x * 0.0107, 0.0021)], -0.038 - i * 0.014, 0.018 + i * 0.003, "ottone", 14, axis="x"))
    return parts, mag


def left_over():
    """La mano che aiuta: le sue dita sopra quelle della destra, il pollice avanti."""
    knuckles, bends = [], []
    for i in range(4):
        y = -0.034 - i * 0.0198
        z = -0.0125 + (-0.034 - y) * 0.30
        knuckles.append((-0.0345 + i * 0.001, y + 0.002, z - 0.006))
        bends.append([(-0.0105, y - 0.001, z - 0.0315 + i * 0.002), (0.0195, y - 0.003, z - 0.0285 + i * 0.002), (0.0385, y - 0.004, z - 0.010 + i * 0.002)])
    wrist = (-0.050, -0.060, 0.070)
    thumb = [(-0.0305, -0.022, 0.036), (-0.0275, 0.0005, 0.004), (-0.0265, 0.0065, -0.030)]
    return hand(knuckles, (-0.94, 0.02, 0.05), wrist, (-0.205, -0.225, 0.37), bends, thumb)


# --- cottura ------------------------------------------------------------------


def join(parts, name):
    bpy.ops.object.select_all(action="DESELECT")
    for part in parts:
        part.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    whole = bpy.context.view_layer.objects.active
    whole.name = whole.data.name = name
    return whole


def triangles(thing):
    thing.data.calc_loop_triangles()
    return len(thing.data.loop_triangles)


def flat_faces(thing):
    """Lisci gli smussi e i tondi, netti gli spigoli."""
    bpy.context.view_layer.objects.active = thing
    bpy.ops.object.select_all(action="DESELECT")
    thing.select_set(True)
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(38))
    mod = thing.modifiers.new("pesate", "WEIGHTED_NORMAL")
    mod.keep_sharp = True
    apply(thing)
    tri = thing.modifiers.new("tri", "TRIANGULATE")
    tri.keep_custom_normals = True
    apply(thing)


def bake(things, folder, name, size):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.bake.margin = 6
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.select_set(True)
    bpy.context.view_layer.objects.active = things[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.0018, area_weight=0.2)
    bpy.ops.object.mode_set(mode="OBJECT")
    used = {m for t in things for m in t.data.materials}

    def one(kind, samples, change=None, plain=True):
        picture = bpy.data.images.new(f"{name}_{kind}", size, size, alpha=False, is_data=plain)
        undo = []
        for mat in used:
            tree = mat.node_tree
            target = tree.nodes.new("ShaderNodeTexImage")
            target.image = picture
            tree.nodes.active = target
            undo.append((tree, target))
        scene.cycles.samples = samples
        if change is None:
            bpy.ops.object.bake(type="NORMAL")
        else:
            back = []
            for mat in used:
                tree = mat.node_tree
                shader = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
                out = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL")
                glow = tree.nodes.new("ShaderNodeEmission")
                socket = shader.inputs[change]
                if socket.is_linked:
                    tree.links.new(socket.links[0].from_socket, glow.inputs[0])
                else:
                    v = socket.default_value
                    glow.inputs[0].default_value = tuple(v) if hasattr(v, "__len__") else (v, v, v, 1)
                tree.links.new(glow.outputs[0], out.inputs[0])
                back.append((tree, glow, shader, out))
            bpy.ops.object.bake(type="EMIT")
            for tree, glow, shader, out in back:
                tree.links.new(shader.outputs[0], out.inputs[0])
                tree.nodes.remove(glow)
        for tree, target in undo:
            tree.nodes.remove(target)
        values = np.empty(size * size * 4, np.float32)
        picture.pixels.foreach_get(values)
        return values.reshape(size, size, 4)

    colour = one("colore", 24, "Base Color", False)
    rough = one("ruvido", 6, "Roughness")
    metal = one("metallo", 6, "Metallic")
    normal = one("rilievo", 8)
    orm = np.ones_like(colour)
    orm[..., 1], orm[..., 2] = rough[..., 0], metal[..., 0]

    def keep(values, kind, data):
        picture = bpy.data.images.new(f"{name}_{kind}_finito", size, size, alpha=False, is_data=data)
        picture.pixels.foreach_set(np.ascontiguousarray(values, np.float32).ravel())
        picture.file_format = "PNG"
        path = str(folder / f"{name}_{kind}.png")
        picture.filepath_raw = path
        picture.save()
        return picture

    pictures = keep(colour, "colore", False), keep(orm, "orm", True), keep(normal, "rilievo", True)
    done = bpy.data.materials.new(f"{name}_cotto")
    done.use_nodes = True
    nodes, links = done.node_tree.nodes, done.node_tree.links
    shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    sheets = []
    for picture in pictures:
        sheet = nodes.new("ShaderNodeTexImage")
        sheet.image = picture
        sheets.append(sheet)
    links.new(sheets[0].outputs[0], shader.inputs["Base Color"])
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(sheets[1].outputs[0], split.inputs[0])
    links.new(split.outputs[1], shader.inputs["Roughness"])
    links.new(split.outputs[2], shader.inputs["Metallic"])
    relief = nodes.new("ShaderNodeNormalMap")
    links.new(sheets[2].outputs[0], relief.inputs["Color"])
    links.new(relief.outputs[0], shader.inputs["Normal"])
    for thing in things:
        thing.data.materials.clear()
        thing.data.materials.append(done)


def look(folder, name, views, size=(1400, 800), samples=40):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = size
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.6, 0.7, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.7
    scene.world = world
    lights = []
    for at, power in (((0.8, 1.2, 0.6), 22), ((-1.0, 0.8, -0.8), 14), ((0.2, 0.6, 1.4), 9)):
        lamp = bpy.data.lights.new("l", "AREA")
        lamp.energy, lamp.size = power, 0.5
        thing = bpy.data.objects.new("l", lamp)
        thing.location = b(at)
        thing.rotation_euler = (Vector(b((0, 0, -0.15))) - Vector(b(at))).to_track_quat("-Z", "Y").to_euler()
        bpy.context.collection.objects.link(thing)
        lights.append(thing)
    camera = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    camera.data.clip_start = 0.005
    bpy.context.collection.objects.link(camera)
    scene.camera = camera
    for at, (eye, target, lens) in enumerate(views):
        camera.location = b(eye)
        camera.rotation_euler = (Vector(b(target)) - Vector(b(eye))).to_track_quat("-Z", "Y").to_euler()
        camera.data.lens = lens
        scene.render.filepath = str(folder / f"{name}-{at}.png")
        bpy.ops.render.render(write_still=True)
    for thing in [*lights, camera]:
        bpy.data.objects.remove(thing)


def lighten(path):
    """I fogli da PNG a JPEG: un quarto del peso, e a occhio sono uguali."""
    data = path.read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    head = json.loads(data[20:20 + size])
    body = data[20 + size + 8:]
    # Blender numera le forme: il gioco le cerca col nome del nodo.
    for node in head["nodes"]:
        head["meshes"][node["mesh"]]["name"] = node["name"]
    pictures = {picture["bufferView"]: picture for picture in head.get("images", [])}
    out = bytearray()
    for at, view in enumerate(head["bufferViews"]):
        start = view.get("byteOffset", 0)
        piece = body[start:start + view["byteLength"]]
        if at in pictures and pictures[at]["mimeType"] == "image/png":
            kept = io.BytesIO()
            Image.open(io.BytesIO(piece)).convert("RGB").save(kept, "JPEG", quality=93, subsampling=0)
            piece, pictures[at]["mimeType"] = kept.getvalue(), "image/jpeg"
        out += bytes(-len(out) % 4)
        view["byteOffset"], view["byteLength"] = len(out), len(piece)
        out += piece
    out += bytes(-len(out) % 4)
    head["buffers"] = [{"byteLength": len(out)}]
    text = json.dumps(head, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(out)
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, total) + struct.pack("<II", len(text), 0x4E4F534A) + text
                     + struct.pack("<II", len(out), 0x004E4942) + bytes(out))


VIEWS = {
    "corso": [((0.0, 0.094, 0.17), (0, 0.094, -0.5), 24), ((0.95, 0.12, -0.17), (0, -0.02, -0.17), 34), ((-0.16, 0.13, 0.30), (-0.02, 0.01, -0.35), 26), ((-0.55, 0.12, -0.45), (0, 0, -0.2), 30), ((0.30, -0.28, -0.55), (0, -0.02, -0.25), 34)],
    "pigna": [((0.42, 0.05, -0.06), (0, -0.035, -0.05), 34), ((-0.10, 0.13, 0.32), (0.0, -0.01, -0.15), 30), ((-0.3, 0.05, -0.2), (0, -0.03, -0.02), 30)],
}


def main():
    args = sys.argv[1:]
    out = Path(args[0]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    chosen = [a for a in args[1:] if a in VIEWS] or list(VIEWS)
    size = int(args[args.index("--misura") + 1]) if "--misura" in args else 2048
    looked = Path(args[args.index("--guarda") + 1]).resolve() if "--guarda" in args else None
    for name in chosen:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        MATS.clear()
        materials()
        parts, mag = {"corso": corso, "pigna": pigna}[name]()
        body, magazine = join(parts, "CORPO"), join(mag, "CARICATORE")
        for thing in (body, magazine):
            flat_faces(thing)
        print(f"{name}: corpo {triangles(body)}, caricatore {triangles(magazine)} triangoli", flush=True)
        if looked and "--crudo" in args:
            looked.mkdir(parents=True, exist_ok=True)
            look(looked, name, VIEWS[name], samples=24)
            continue
        work = looked or out
        work.mkdir(parents=True, exist_ok=True)
        bake([body, magazine], work, name, size)
        if looked:
            look(looked, name, VIEWS[name])
        bpy.ops.object.select_all(action="SELECT")
        bpy.ops.export_scene.gltf(filepath=str(out / f"{name}.glb"), export_format="GLB", export_yup=True, export_tangents=True,
                                  export_materials="EXPORT", export_image_format="AUTO", export_animations=False)
        lighten(out / f"{name}.glb")


if __name__ == "__main__":
    main()
