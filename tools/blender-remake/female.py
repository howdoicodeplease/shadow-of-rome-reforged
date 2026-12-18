"""Female Octavianus: reshapes an Octavianus outfit (bind pose, game
skeleton unchanged) and adds a Roman-style hair bun. One smooth shape field
moves every part alike, so clothes stay on top of what they covered.

Run on the ORIGINAL export, then the usual remake rounds it:
  python female.py -- IN.gltf OUT.gltf
"""
import sys, os, math
sys.path.insert(0, os.path.dirname(__file__))
import bpy, bmesh
import numpy as np
from mathutils import Vector
import sorlib


def g(x, c, s):
    return np.exp(-((x - c) ** 2) / (2 * s * s))


def ramp(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def shape_field(P, J):
    """New positions for bind-pose points P (n,3). J: joint positions."""
    x, y, z = P[:, 0].copy(), P[:, 1].copy(), P[:, 2].copy()
    hip = J['joint00']; chest = J['joint08']; neck = J['joint09']; head = J['joint10']
    sh_z = J['joint12'][2]; sh_x = abs(J['joint12'][0])
    leg_x = abs(J['joint01'][0]); knee_z = J['joint02'][2]; ank_z = J['joint03'][2]
    ay = hip[1] + 1.0  # torso axis depth
    torso = 1 - ramp(np.abs(x), sh_x + 1, sh_x + 8)  # 1 on the torso, 0 out on the arms
    # Waist in.
    wz = hip[2] + 0.45 * (chest[2] - hip[2])
    w = g(z, wz, 5.5) * torso
    x = x * (1 - 0.18 * w)
    y = ay + (y - ay) * (1 - 0.07 * w)
    # Hips and seat out.
    hz = hip[2] - 9
    h = g(z, hz, 7.5) * torso
    x = x * (1 + 0.16 * h)
    back = ramp(y - ay, -1, 3)
    seat = g(z, hz - 2, 6) * (g(x, -leg_x * 0.8, 6.5) + g(x, leg_x * 0.8, 6.5)) * back
    y = y + 2.6 * seat
    # Thighs a little fuller, calves and ankles slimmer (around each leg).
    for side in (-1, 1):
        lx = side * leg_x
        on = (np.sign(x) == side) & (z < hip[2] - 4)
        up = g(z, (hip[2] + knee_z) / 2, 10) * 0.06
        low = ramp(-z, -knee_z - 4, -knee_z + 8) * 0.08
        k = np.where(on, 1 + up - low, 1.0)
        x = np.where(on, lx + (x - lx) * k, x)
        y = np.where(on, ay + (y - ay) * k, y)
    # Chest: two soft rounded forms on the front of the torso.
    cz = chest[2] + 0.42 * (sh_z - chest[2]) + 1.0
    front = ramp(ay - y, 1, 6)
    b = (g(x, -8.0, 5.0) + g(x, 8.0, 5.0)) * g(z, cz, 4.8) * front
    y = y - 5.6 * b
    z = z + 0.6 * b
    # Slimmer rib cage.
    rib = g(z, chest[2] + 6, 9) * (1 - ramp(np.abs(x), sh_x - 6, sh_x))
    x = x * (1 - 0.08 * rib)
    # Narrower shoulders (towards the shoulder joints) and slimmer arms.
    sh = g(z, sh_z, 6) * torso * ramp(np.abs(x), 8, sh_x)
    x = x * (1 - 0.06 * sh)
    arm = ramp(np.abs(x), sh_x - 2, sh_x + 6)
    az = sh_z; ayy = J['joint12'][1]
    k = 1 - 0.12 * arm
    z = np.where(arm > 0, az + (z - az) * k, z)
    y = np.where(arm > 0, ayy + (y - ayy) * k, y)
    # Slender neck.
    nk = ramp(z, neck[2] - 6, neck[2] - 1) * (1 - ramp(z, head[2] + 2, head[2] + 6)) * (1 - ramp(np.abs(x), 7, 11))
    nay = neck[1] + 1.0
    x = x * (1 - 0.16 * nk)
    y = nay + (y - nay) * (1 - 0.1 * nk)
    # Softer, smaller face: narrower jaw and chin, slightly smaller head.
    hd = ramp(z, head[2] - 1, head[2] + 3) * (1 - ramp(np.abs(x), 14, 18))
    jaw = hd * (1 - ramp(z, J['joint21'][2] - 3, J['joint21'][2] + 1)) * ramp(head[1] - 1 - y, 0, 4)
    x = x * (1 - 0.15 * jaw)
    y = y + 0.8 * jaw * ramp(J['joint21'][1] + 2 - y, 0, 6)  # chin back a touch
    hc = np.array([0.0, head[1] + 1, J['joint21'][2]])
    s = 1 - 0.05 * hd
    x = hc[0] + (x - hc[0]) * s
    y = hc[1] + (y - hc[1]) * s
    z = hc[2] + (z - hc[2]) * s
    return np.stack([x, y, z], 1)


def hair_uv(parts, J):
    """Texture spot of the painted hair: the head-top vertices' UVs."""
    best = None
    for o in parts:
        co = sorlib.get_co(o.data)
        top = co[:, 2] > J['joint10'][2] + 15
        if top.sum() < 3:
            continue
        uv = sorlib.vertex_uv(o.data)[top]
        mat = o.material_slots[0].material if o.material_slots else None
        if best is None or top.sum() > best[0]:
            best = (top.sum(), o, uv.mean(0), uv.std(0), mat)
    return best


def add_bun(parts, J, arm):
    found = hair_uv(parts, J)
    if not found:
        print('no head found: no bun')
        return
    _, head_obj, uvc, uvs, mat = found
    co = sorlib.get_co(head_obj.data)
    headpts = co[co[:, 2] > J['joint10'][2] + 2]
    back = headpts[:, 1].max(); top = headpts[:, 2].max()
    eye_z = J['joint21'][2]
    bm = bmesh.new()
    # Low chignon at the back of the head, plus a smaller knot above it.
    for (cz, cy, r) in ((eye_z - 1.5, back - 1.6, (5.2, 3.6, 4.2)), (eye_z + 3.0, back - 2.4, (3.6, 2.6, 3.0))):
        res = bmesh.ops.create_uvsphere(bm, u_segments=24, v_segments=14, radius=1.0)
        for v in res['verts']:
            p = v.co.copy()
            # Twisted-strand look: ridges spiralling round the bun.
            ang = math.atan2(p.z, p.x)
            ridge = 1 + 0.06 * math.sin(ang * 9 + p.y * 6)
            v.co = Vector((p.x * r[0] * ridge, p.y * r[1] * ridge + cy, p.z * r[2] * ridge + cz))
    uvl = bm.loops.layers.uv.new('UVMap')
    span = np.clip(uvs * 1.2, 0.01, 0.06)
    for f in bm.faces:
        for l in f.loops:
            p = l.vert.co
            l[uvl].uv = (float(uvc[0] + span[0] * math.sin(p.x * 0.7)), float(uvc[1] + span[1] * math.cos(p.z * 0.9)))
    tmp = bpy.data.meshes.new('bun')
    bm.to_mesh(tmp); bm.free()
    bun = bpy.data.objects.new('bun', tmp)
    bpy.context.scene.collection.objects.link(bun)
    bun.data.materials.append(mat)
    vg = bun.vertex_groups.new(name='joint10')
    vg.add(list(range(len(tmp.vertices))), 1.0, 'REPLACE')
    for p in tmp.polygons:
        p.use_smooth = True
    # Into the head part, so it moves and draws with the head.
    for o in bpy.context.selected_objects:
        o.select_set(False)
    bun.select_set(True); head_obj.select_set(True)
    bpy.context.view_layer.objects.active = head_obj
    bpy.ops.object.join()
    print('bun added to', head_obj.name)


def add_hair(parts, J):
    """A Roman lady's hairstyle over the painted short hair: a smooth shell
    cast onto the skull, waved down over the ears and nape, built on its
    own clean grid (azimuth x height) so the hairline is a smooth curve."""
    from mathutils.bvhtree import BVHTree
    found = hair_uv(parts, J)
    if not found:
        return
    _, o, uvc, uvs, mat = found
    head = J['joint10']; eye_z = J['joint21'][2]
    co = sorlib.get_co(o.data)
    W, names = sorlib.weights(o)
    hv = sorlib.wsum(W, names, ['joint10', 'joint21', 'joint22']) > 0.5
    keep = {i for i in np.nonzero(hv)[0]}
    polys = [tuple(p.vertices) for p in o.data.polygons if all(v in keep for v in p.vertices)]
    bvh = BVHTree.FromPolygons([Vector(c) for c in co], polys)
    uv = sorlib.vertex_uv(o.data)
    topm = co[:, 2] > head[2] + 15
    ulo, uhi = uv[topm].min(0), uv[topm].max(0)
    c = Vector((0.0, float(head[1]) + 1.5, float(eye_z) + 2.0))

    def bottom(a):
        f = max(0.0, math.sin(a)); b = max(0.0, -math.sin(a))
        # forehead 30 deg up, over the ears -44, nape -58
        return math.radians(30 * f ** 0.8 - 44 * (1 - f) - 14 * b ** 1.5)

    NA, NE = 72, 22
    grid = []
    for i in range(NA):
        a = 2 * math.pi * i / NA  # sin(a) > 0 = towards the face (-y)
        e0 = bottom(a); row = []
        for j in range(NE + 1):
            t = j / NE
            e = e0 + (math.radians(88) - e0) * (t ** 0.85)
            d = Vector((math.cos(a) * math.cos(e), -math.sin(a) * math.cos(e), math.sin(e)))
            hit = bvh.ray_cast(c + d * 40, -d, 80)
            if hit[0] is None:
                p = c + d * 9.0
            else:
                p = hit[0]
            side = abs(math.cos(a)); back = max(0.0, -math.sin(a))
            rise = min(1.0, t / 0.22)
            thick = (0.7 + 1.5 * side + 0.6 * back) * (0.15 + 0.85 * rise ** 0.7)
            wave = 0.25 * math.sin(a * 18 + e * 5) * rise * (1 - t)
            row.append((p + d * (thick + wave), a, t))
        grid.append(row)
    me = bpy.data.meshes.new('hair')
    verts = [r[0] for row in grid for r in row]
    faces = []
    for i in range(NA):
        for j in range(NE):
            a0 = i * (NE + 1) + j; a1 = ((i + 1) % NA) * (NE + 1) + j
            faces.append((a0, a1, a1 + 1, a0 + 1))
    me.from_pydata([tuple(v) for v in verts], [], faces)
    uvl = me.uv_layers.new(name='UVMap')
    for poly in me.polygons:
        for li, vi in zip(poly.loop_indices, poly.vertices):
            _, a, t = grid[vi // (NE + 1)][vi % (NE + 1)]
            k = (math.sin(a * 4) * 0.5 + 0.5)
            uvl.data[li].uv = (ulo[0] + (uhi[0] - ulo[0]) * (0.2 + 0.6 * k), ulo[1] + (uhi[1] - ulo[1]) * (0.15 + 0.7 * t))
    for p in me.polygons:
        p.use_smooth = True
    hair = bpy.data.objects.new('hair', me)
    bpy.context.scene.collection.objects.link(hair)
    me.materials.append(mat)
    hair.vertex_groups.new(name='joint10').add(list(range(len(verts))), 1.0, 'REPLACE')
    # Normals out (the grid's winding depends on direction of travel).
    bm = bmesh.new(); bm.from_mesh(me)
    bm.normal_update(); bm.faces.ensure_lookup_table()
    f0 = bm.faces[len(bm.faces) // 2]
    if f0.normal.dot(f0.calc_center_median() - c) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    # Tuck the ears in under the hair.
    for i in range(len(co)):
        x, y, z = co[i]
        if abs(x) > 6.5 and eye_z - 7 < z < eye_z + 3 and abs(y - c.y) < 4.5 and hv[i]:
            co[i][0] = x * 0.8
    sorlib.set_co(o.data, co)
    for ob in bpy.context.selected_objects:
        ob.select_set(False)
    hair.select_set(True); o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.join()
    print('hair: %d faces on %s' % (len(faces), o.name))


def main():
    a = sys.argv[sys.argv.index('--') + 1:]
    src, out = a[0], a[1]
    arm, parts = sorlib.load(src)
    sorlib.set_skeleton(arm)
    J = {k: np.array(v) for k, v in sorlib.bones(arm).items()}
    # Round it like the remakes first: the shape then lands on the dense
    # surface (a few chest vertices cannot carry a soft curve).
    sorlib.remake(parts, os.path.dirname(src))
    for o in parts:
        co = sorlib.get_co(o.data).astype(np.float64)
        sorlib.set_co(o.data, shape_field(co, J))
    add_hair(parts, J)
    add_bun(parts, J, arm)
    parts = sorted([o for o in bpy.context.scene.objects if o.type == 'MESH'], key=lambda o: o.name)
    sorlib.limit_weights(parts)
    sorlib.export(out, arm, parts)
    print('FEMALE', src, '->', out)


main()
