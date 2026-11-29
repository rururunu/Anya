"""Repair the authored mesh and its studio-baked GLB in tandem.

Run with Blender 5.x: blender -b art/mascot/anya.blend -P art/mascot/repair_arms.py
The GLB has custom colour morph targets; rebuilding its skin buffers in place
preserves those targets, the original animation curves and all joint transforms.
"""

from collections import defaultdict
import json
from math import exp
from pathlib import Path
import struct

import bpy
import numpy as np
from mathutils import Vector


FIRST_PASS = "rounded hands 1"
VERSION = "opposable thumbs 2"
HERE = Path(__file__).resolve().parent
RUNTIME = HERE.parents[1] / "public/mascot/anya.glb"
DIGITS = ("Thumb", "Index", "Middle", "Outer")
CROSSES = (-0.094, 0.020, 0.157)


def smooth(lo, hi, value):
    t = min(1, max(0, (value - lo) / (hi - lo)))
    return t * t * (3 - 2 * t)


def mix_weights(first, second, t):
    weights = defaultdict(float)
    for name, weight in first.items():
        weights[name] += (1 - t) * weight
    for name, weight in second.items():
        weights[name] += t * weight
    return weights


def repair_vertex(co, old):
    x, y, z = co
    ax = abs(x)
    side = ".L" if x > 0 else ".R"
    parts = ("UpperArm", "Forearm", "Hand", *DIGITS)
    limb = sum(w for k, w in old.items() if k.endswith(side) and k.startswith(parts))
    delta = np.zeros(3)
    if limb < 0.0001 or z > 1.67 or z < 0.46 or ax < 0.57:
        return delta, old
    # Fingers share a continuous web. Use the grooves on the actual surface for
    # its blend lines; the rig's knuckle markers are offset from these grooves.
    hand = {"Hand" + side: 1}
    if z < 0.83:
        knuckles = [0.0, 0.0, 0.0, 0.0]
        prior = 1.0
        for i, groove in enumerate(CROSSES):
            # A narrow blend at the free ends, broad across the knuckles.
            width = 0.008 + 0.020 * smooth(0.63, 0.78, z)
            after = smooth(groove - width, groove + width, y)
            knuckles[i] = prior * (1 - after)
            prior *= after
        knuckles[3] = prior
        digits = defaultdict(float)
        for name, share in zip(DIGITS, knuckles):
            if share == 0:
                continue
            # Weight the metacarpal and both phalanges concentrically by arc
            # length so a bend does not pull a triangle toward the next finger.
            if name == "Thumb":
                base, middle, tip = 0.790, 0.741, 0.687
            else:
                base, middle, tip = 0.740, 0.674, 0.612
            first = smooth(middle - 0.034, middle + 0.034, z)
            last = 1 - smooth(tip - 0.034, tip + 0.034, z)
            finger = {
                name + side: first,
                name + "Mid" + side: max(0, 1 - first - last),
                name + "Tip" + side: last,
            }
            hand_amount = smooth(base - 0.040, base + 0.054, z)
            for k, w in mix_weights(finger, hand, hand_amount).items():
                digits[k] += share * w
        hand = dict(digits)
        # Raise the two shallow saddles and round the palm pad. This keeps a
        # continuous hand mesh with distinct finger tips and a softer thumb.
        tip_fade = 1 - smooth(0.55, 0.715, z)
        delta[2] = tip_fade * (
            0.024 * exp(-(((y - 0.020) / 0.018) ** 2)) + 0.023 * exp(-(((y - 0.157) / 0.017) ** 2))
        )
    if z < 1.02:
        pad = exp(-(((z - 0.755) / 0.162) ** 2))
        center_x = 1.16 - 0.31 * (z - 0.74)
        delta[0] = np.sign(x) * (ax - center_x) * 0.115 * pad
    # Shoulder, elbow, forearm roll and wrist form smooth bands centred on
    # their oblique joint axes, not horizontal planes through the character.
    t = smooth(-0.118, 0.114, (ax - 1.015) * 0.414 + (1.18 - z) * 0.910)
    roll = smooth(-0.145, 0.114, (ax - 1.082) * 0.332 + (0.988 - z) * 0.943)
    palm = smooth(-0.115, 0.065, (ax - 1.135) * 0.332 + (0.839 - z) * 0.943)
    forearm = mix_weights({"Forearm" + side: 1}, {"ForearmTwist" + side: 1}, roll)
    arm = mix_weights({"UpperArm" + side: 1}, forearm, t)
    arm = mix_weights(arm, hand, palm)
    # Preserve the exact shoulder seam and graded connection to the chest.
    # Both low arms are already well separated from the body in the bind mesh.
    influence = limb * (1 - smooth(1.45, 1.67, z))
    # Authored gesture correctives were sculpted on the original finger skin.
    # Keep their cage and make the strongest correction on the wrist instead.
    influence *= 0.035 + 0.19 * smooth(0.70, 0.93, z)
    weights = mix_weights(old, arm, influence)
    kept = sorted(((k, w) for k, w in weights.items() if w > 1e-7), key=lambda kw: -kw[1])[:4]
    total = sum(w for _, w in kept)
    return delta * limb, {k: w / total for k, w in kept}


def separate_digits(co, weights):
    x, y, z = co
    side = ".L" if x > 0 else ".R"
    hand_weights = sum(
        w for k, w in weights.items() if k.endswith(side) and k.startswith(("Hand", *DIGITS))
    )
    if hand_weights < 0.01 or z > 0.92:
        return np.zeros(3)
    # The buried thumb end sits behind the fleshy pad at the wrist. Translate
    # its distal lobe forward and medially, blending out around its basal joint.
    thumb = smooth(0.083, 0.166, -y) * (1 - smooth(0.687, 0.853, z))
    thumb *= 0.65 + 0.35 * (1 - smooth(1.07, 1.20, abs(x)))
    delta = np.array([-np.sign(x) * 0.073 * thumb, -0.114 * thumb, 0.012 * thumb])
    # Shape the web from both sides of the solid palm, preserving its rounded
    # tips while making the clefts visible looking across the back of the hand.
    web = exp(-(((y - 0.020) / 0.016) ** 2)) + 0.91 * exp(-(((y - 0.157) / 0.016) ** 2))
    free = 1 - smooth(0.58, 0.72, z)
    delta[2] += 0.032 * web * free
    center = 1.16 - 0.31 * (z - 0.74)
    delta[0] -= np.sign(x) * (abs(x) - center) * 0.13 * web * free
    return delta * min(1, hand_weights)


def underside_light(co, weights):
    # Static vertex shading contains the old arm/body contact shadow. Once an
    # arm is raised that shadow would appear as a dark seam across the skin.
    x, y, z = co
    arm = sum(w for k, w in weights.items() if k.startswith(("UpperArm", "Forearm")))
    inside = 1 - smooth(0.02, 0.19, abs(y))
    return 0.32 * arm * inside * smooth(0.80, 1.11, z) * (1 - smooth(1.45, 1.65, z))


def refine(co, old, first_done):
    delta, weights = (np.zeros(3), old) if first_done else repair_vertex(co, old)
    delta += separate_digits(np.asarray(co) + delta, weights)
    return delta, weights, underside_light(co, weights)


def patch_blend():
    body = bpy.data.objects["Body.001"]
    if body.get("skin_repair") == VERSION:
        return
    mesh = body.data
    groups = body.vertex_groups
    shape_keys = mesh.shape_keys.key_blocks
    first_done = body.get("skin_repair") == FIRST_PASS
    lighting = {}
    affected = 0
    for v in mesh.vertices:
        old = {groups[g.group].name: g.weight for g in v.groups}
        delta, new, light = refine(v.co, old, first_done)
        if light:
            lighting[v.index] = light
        if new is old and not any(delta):
            continue
        affected += 1
        if new is not old:
            for k in old:
                groups[k].remove([v.index])
            for k, w in new.items():
                groups[k].add([v.index], w, "REPLACE")
        if any(delta):
            target = v.co + Vector(delta)
            for key in shape_keys:
                key.data[v.index].co += Vector(delta)
            v.co = target
    base = mesh.color_attributes["Color"]
    for loop in mesh.loops:
        light = lighting.get(loop.vertex_index, 0)
        if light:
            colour = base.data[loop.index].color
            colour[:3] = [c + light * max(0, 0.55 - c) for c in colour[:3]]
    mesh.update()
    body["skin_repair"] = VERSION
    for modifier in body.modifiers:
        if modifier.type == "ARMATURE":
            modifier.use_deform_preserve_volume = True
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(HERE / "anya.blend"), compress=True)
    print("Updated Blender skin vertices", affected)


def patch_runtime():
    glb = RUNTIME.read_bytes()
    (json_length,) = struct.unpack_from("<I", glb, 12)
    doc = json.loads(glb[20 : 20 + json_length])
    if doc["asset"].get("extras", {}).get("skinRepair") == VERSION:
        return
    data = bytearray(glb[28 + json_length :])
    body = next(m for m in doc["meshes"] if m["name"] == "Body")
    primitive = body["primitives"][0]
    attrs = primitive["attributes"]
    joint_names = [doc["nodes"][i]["name"] for i in doc["skins"][0]["joints"]]

    def buffer(index):
        a = doc["accessors"][index]
        view = doc["bufferViews"][a["bufferView"]]
        width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[a["type"]]
        dtype = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]]
        assert "byteStride" not in view
        return np.frombuffer(
            data,
            dtype,
            offset=view.get("byteOffset", 0) + a.get("byteOffset", 0),
            count=a["count"] * width,
        ).reshape(-1, width)

    points, normals = buffer(attrs["POSITION"]), buffer(attrs["NORMAL"])
    joints, weights = buffer(attrs["JOINTS_0"]), buffer(attrs["WEIGHTS_0"])
    changed = np.zeros(len(points), dtype=bool)
    first_done = doc["asset"].get("extras", {}).get("skinRepair") == FIRST_PASS
    colours = buffer(attrs["COLOR_0"])
    for i, (x, h, z) in enumerate(points):
        old = {joint_names[int(j)]: float(w) for j, w in zip(joints[i], weights[i]) if w > 0}
        delta, new, light = refine((x, -z, h), old, first_done)
        if light:
            base = colours[i, :3].astype(float)
            colours[i, :3] = np.rint(base + light * np.maximum(0, 0.55 * 65535 - base)).astype(
                colours.dtype
            )
        if new is old and not any(delta):
            continue
        if new is not old:
            joints[i] = 0
            weights[i] = 0
            for slot, (name, weight) in enumerate(new.items()):
                joints[i, slot] = joint_names.index(name)
                weights[i, slot] = weight
        if any(delta):
            points[i] += (delta[0], delta[2], -delta[1])
            changed[i] = True
    # Keep the baked normals across the face and body, and recompute the
    # rounded hand normals on the original triangle topology.
    triangles = buffer(primitive["indices"]).reshape(-1, 3)
    xyz = points[triangles]
    fn = np.cross(xyz[:, 1] - xyz[:, 0], xyz[:, 2] - xyz[:, 0])
    vn = np.zeros_like(points)
    for slot in range(3):
        np.add.at(vn, triangles[:, slot], fn)
    lengths = np.linalg.norm(vn, axis=1)
    changed &= lengths > 1e-8
    normals[changed] = vn[changed] / lengths[changed, None]
    a = doc["accessors"][attrs["POSITION"]]
    a["min"], a["max"] = points.min(axis=0).tolist(), points.max(axis=0).tolist()
    assert np.allclose(weights.sum(axis=1), 1, atol=1e-5)
    doc["asset"].setdefault("extras", {})["skinRepair"] = VERSION
    encoded = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
    encoded += b" " * (-len(encoded) % 4)
    result = (
        struct.pack("<4sII", b"glTF", 2, 28 + len(encoded) + len(data))
        + struct.pack("<I4s", len(encoded), b"JSON")
        + encoded
        + struct.pack("<I4s", len(data), b"BIN\0")
        + data
    )
    stage = RUNTIME.with_suffix(".glb.tmp")
    stage.write_bytes(result)
    try:
        stage.replace(RUNTIME)
    except PermissionError:
        # Windows dev servers may share the file for writing but not renaming.
        RUNTIME.write_bytes(result)
        stage.unlink()
    print("Rounded runtime hand vertices", int(changed.sum()))


patch_runtime()
patch_blend()
