"""Shared Blender helpers for the Shadow of Rome character remakes.

Load an exported game model (glTF from sor-extract), rebuild every part at
higher detail on the game's own skeleton, optionally reshape it, and write
it back as glTF for `sor-extract --hd`.
"""
import bpy, bmesh, os, math
import numpy as np
from mathutils import Vector


def load(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    for o in list(bpy.context.scene.objects):
        if o.type == 'MESH' and not o.name.startswith('part'):
            bpy.data.objects.remove(o)
    arm = [o for o in bpy.context.scene.objects if o.type == 'ARMATURE'][0]
    parts = sorted([o for o in bpy.context.scene.objects if o.type == 'MESH'], key=lambda o: o.name)
    return arm, parts


def bones(arm):
    return {b.name: (arm.matrix_world @ b.head_local) for b in arm.data.bones}


def weights(obj):
    """(n_verts, n_groups) weight matrix and group names."""
    names = [g.name for g in obj.vertex_groups]
    W = np.zeros((len(obj.data.vertices), max(1, len(names))), np.float32)
    for v in obj.data.vertices:
        for ge in v.groups:
            W[v.index, ge.group] = ge.weight
    return W, names


def wsum(W, names, which):
    idx = [names.index(n) for n in which if n in names]
    return W[:, idx].sum(1) if idx else np.zeros(W.shape[0], np.float32)


def get_co(me):
    a = np.zeros(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get('co', a)
    return a.reshape(-1, 3)


def set_co(me, co):
    me.vertices.foreach_set('co', co.astype(np.float32).ravel())
    me.update()


def texture_path(obj, model_dir):
    m = obj.material_slots[0].material if obj.material_slots else None
    if not m:
        return None
    p = os.path.join(model_dir, m.name.split('.')[0] + '.png')
    return p if os.path.exists(p) else None


_hp_cache = {}


def highpass(path):
    """Fine detail of a texture's brightness (-1..1), for small bumps."""
    if path in _hp_cache:
        return _hp_cache[path]
    from PIL import Image, ImageFilter
    im = Image.open(path).convert('RGB')
    g = np.asarray(im.convert('L'), np.float32) / 255.0
    b = np.asarray(im.convert('L').filter(ImageFilter.GaussianBlur(3)), np.float32) / 255.0
    hp = np.clip((g - b) * 4.0, -1, 1)
    _hp_cache[path] = hp
    return hp


def vertex_uv(me):
    """Average UV per vertex (Blender convention)."""
    uvl = me.uv_layers.active.data
    n = len(me.vertices)
    acc = np.zeros((n, 2)); cnt = np.zeros(n)
    li = np.zeros(len(me.loops), np.int32); me.loops.foreach_get('vertex_index', li)
    uv = np.zeros(len(me.loops) * 2, np.float32); uvl.foreach_get('uv', uv); uv = uv.reshape(-1, 2)
    np.add.at(acc, li, uv); np.add.at(cnt, li, 1)
    return acc / np.maximum(cnt, 1)[:, None]


def tri_count(obj):
    return sum(len(p.vertices) - 2 for p in obj.data.polygons)


def weld(bm, dist):
    """Joins the triangle strips back into surfaces: vertices at the same
    place with the same texture spot are one. Different texture spots stay
    apart (a seam, or a layer lying on another, like a kilt on a tunic)."""
    uvl = bm.loops.layers.uv.active
    def key(v):
        uvs = sorted({(round(l[uvl].uv.x, 3), round(l[uvl].uv.y, 3)) for l in v.link_loops})
        return (round(v.co.x / dist), round(v.co.y / dist), round(v.co.z / dist), tuple(uvs[:1]))
    groups = {}
    for v in bm.verts:
        groups.setdefault(key(v), []).append(v)
    targetmap = {}
    for vs in groups.values():
        for v in vs[1:]:
            targetmap[v] = vs[0]
    bmesh.ops.weld_verts(bm, targetmap=targetmap)


def clean(obj, merge=0.002, rigid_faces=40, rigid_open=0.3):
    bm = bmesh.new(); bm.from_mesh(obj.data)
    weld(bm, merge)
    # Quads subdivide far more cleanly than triangles.
    bmesh.ops.join_triangles(bm, faces=bm.faces, angle_face_threshold=math.radians(40),
                             angle_shape_threshold=math.radians(40), cmp_uvs=True, cmp_materials=True)
    # Hard edges (armour rims, belt edges) stay crisp.
    cl = bm.edges.layers.float.get('crease_edge') or bm.edges.layers.float.new('crease_edge')
    for e in bm.edges:
        if len(e.link_faces) == 2 and e.calc_face_angle(0) > math.radians(75):
            e[cl] = 0.7
    # Small or mostly-open pieces (kilt panels, straps, decals lying on
    # other cloth) keep their exact shape: rounding them makes them shrink
    # under, or bulge through, the layers they sit on.
    seen = set()
    for f in bm.faces:
        if f.index in seen:
            continue
        st = [f]; seen.add(f.index); fs = []
        while st:
            g = st.pop(); fs.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h.index not in seen:
                        seen.add(h.index); st.append(h)
        es = {e for g in fs for e in g.edges}
        open_ratio = sum(1 for e in es if e.is_boundary) / len(es)
        if len(fs) < rigid_faces or open_ratio > rigid_open:
            for e in es:
                e[cl] = 1.0
    bm.to_mesh(obj.data); bm.free()


def subdivide(obj, levels, fit_iters=4):
    """Catmull-Clark `levels` times, with the cage moved first so that the
    smooth surface still passes through the original vertices (plain
    subdivision shrinks a low-poly model: thin fingers, flat chins)."""
    if levels <= 0:
        return
    me = obj.data
    orig = get_co(me).copy()
    n = len(orig)
    cage = orig.copy()
    for _ in range(fit_iters):
        set_co(me, cage)
        mod = obj.modifiers.new('fit', 'SUBSURF')
        mod.levels = levels; mod.render_levels = levels
        mod.use_limit_surface = True; mod.uv_smooth = 'NONE'
        mod.boundary_smooth = 'PRESERVE_CORNERS'; mod.use_creases = True
        dg = bpy.context.evaluated_depsgraph_get()
        arm_mods = [m for m in obj.modifiers if m.type == 'ARMATURE']
        for m in arm_mods: m.show_viewport = False
        ev = obj.evaluated_get(dg); m2 = ev.to_mesh()
        lim = get_co(m2)[:n].copy()
        ev.to_mesh_clear()
        obj.modifiers.remove(mod)
        for m in arm_mods: m.show_viewport = True
        cage = cage + 0.85 * (orig - lim)
    set_co(me, cage)
    mod = obj.modifiers.new('sub', 'SUBSURF')
    mod.levels = levels; mod.render_levels = levels
    mod.use_limit_surface = True; mod.uv_smooth = 'NONE'
    mod.boundary_smooth = 'PRESERVE_CORNERS'; mod.use_creases = True
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.modifier_move_to_index(modifier='sub', index=0)
    bpy.ops.object.modifier_apply(modifier='sub')


def detail(obj, tex, amp):
    """Small surface relief from the texture's own painted detail."""
    if not tex or amp == 0:
        return
    me = obj.data
    hp = highpass(tex)
    H, Wd = hp.shape
    uv = vertex_uv(me)
    x = np.clip((uv[:, 0] % 1.0) * Wd, 0, Wd - 1).astype(int)
    y = np.clip((1 - (uv[:, 1] % 1.0)) * H, 0, H - 1).astype(int)
    h = hp[y, x]
    nrm = np.zeros(len(me.vertices) * 3, np.float32); me.vertices.foreach_get('normal', nrm)
    co = get_co(me) + nrm.reshape(-1, 3) * (h * amp)[:, None]
    set_co(me, co)


def smooth_normals(obj):
    for p in obj.data.polygons:
        p.use_smooth = True


def remake(parts, model_dir, max_tris=19000, amp=0.25, levels=2):
    snap = snapshot(parts)
    for o in parts:
        clean(o)
        lv = levels
        while lv > 0 and tri_count(o) * 2 * (4 ** lv) > max_tris * 2:
            lv -= 1
        subdivide(o, lv)
        smooth_normals(o)
    print('layers: clamped', clamp_to_layers(parts, snap))
    for o in parts:
        o.data.update()
        detail(o, texture_path(o, model_dir), amp)


def limit_weights(parts, k=2):
    """The game skins with two joints per vertex: keep the two strongest."""
    for o in parts:
        plan = []
        for v in o.data.vertices:
            gs = sorted(((g.group, g.weight) for g in v.groups), key=lambda g: -g[1])
            plan.append((v.index, gs))
        for vi, gs in plan:
            for gi, _ in gs[k:]:
                o.vertex_groups[gi].remove([vi])
            s = sum(w for _, w in gs[:k]) or 1.0
            for gi, w in gs[:k]:
                o.vertex_groups[gi].add([vi], w / s, 'REPLACE')


def export(path, arm, parts):
    bpy.ops.object.select_all(action='DESELECT')
    arm.select_set(True)
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = arm
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=path, export_format='GLTF_SEPARATE', use_selection=True,
                              export_skins=True, export_yup=True, export_apply=False,
                              export_animations=False, export_image_format='NONE',
                              export_materials='EXPORT')


def snapshot(parts):
    """Original surfaces, for keeping layers apart after the rebuild."""
    from mathutils.bvhtree import BVHTree
    from mathutils.kdtree import KDTree
    snap = {}
    for o in parts:
        co = get_co(o.data)
        tris = [tuple(p.vertices) for p in o.data.polygons]
        bvh = BVHTree.FromPolygons([Vector(c) for c in co], tris)
        kd = KDTree(len(co))
        for i, c in enumerate(co):
            kd.insert(Vector(c), i)
        kd.balance()
        snap[o.name] = (co, bvh, kd)
    return snap


_segs = None


def set_skeleton(arm):
    """Bone segments, for telling outward from inward on a surface (the
    game's strips have no consistent winding)."""
    global _segs
    segs = []
    for b in arm.data.bones:
        h = np.array(arm.matrix_world @ b.head_local)
        if b.parent:
            segs.append((np.array(arm.matrix_world @ b.parent.head_local), h))
        segs.append((h, h + 1e-3))
    _segs = segs


def outward(v):
    v = np.asarray(v)
    best, bd = None, 1e18
    for a, b in _segs:
        ab = b - a
        t = np.clip(np.dot(v - a, ab) / max(np.dot(ab, ab), 1e-12), 0, 1)
        q = a + t * ab
        d = np.dot(v - q, v - q)
        if d < bd:
            bd, best = d, q
    o = v - best
    return Vector(o / (np.linalg.norm(o) + 1e-9))


def oriented(n, at):
    return n if n.dot(outward(at)) >= 0 else -n


def keep_layers(parts, snap, reach=4.0, gap=0.6):
    """Clothes stay on top of what they covered: a rebuilt vertex that was
    outside another part's surface (a kilt over the hips) is moved back out
    if the smoother shapes now cross."""
    from mathutils.bvhtree import BVHTree
    news = {}
    for o in parts:
        co = get_co(o.data)
        bvh = BVHTree.FromPolygons([Vector(c) for c in co], [tuple(p.vertices) for p in o.data.polygons])
        news[o.name] = (co, bvh)
    moved = 0
    for a in parts:
        co, _ = news[a.name]
        lo_a, hi_a = co.min(0) - reach, co.max(0) + reach
        oco, _, okd = snap[a.name]
        out = co.copy()
        for b in parts:
            if b is a:
                continue
            bco, bbvh = news[b.name]
            if (bco.min(0) > hi_a).any() or (bco.max(0) < lo_a).any():
                continue
            _, obvh, _ = snap[b.name]
            for i in range(len(out)):
                v = Vector(out[i])
                hit = bbvh.find_nearest(v, reach)
                if hit[0] is None:
                    continue
                p, n = hit[0], oriented(hit[1], hit[0])
                d = (v - p).dot(n)
                # Where was this spot before the rebuild?
                _, oi, _ = okd.find(v)
                ov = Vector(oco[oi])
                oh = obvh.find_nearest(ov, reach)
                if oh[0] is None:
                    continue
                d0 = (ov - oh[0]).dot(oriented(oh[1], oh[0]))
                if d0 <= 0.02:
                    continue
                want = min(d0, gap)
                if d < want:
                    out[i] = tuple(v + n * (want - d))
                    moved += 1
        set_co(a.data, out)
    return moved


def shared_offsets(parts, snap, radius=1.6, sigma=0.8):
    """Rounding moves every surface off its old flat facets. Layers lying on
    each other (kilt panels over a tunic hem) must move together, or the
    lower one pokes through: every vertex takes the average move of all
    surfaces near its old spot, whichever part they belong to."""
    from scipy.spatial import cKDTree
    base, offs, idx = [], [], []
    for o in parts:
        co = get_co(o.data)
        _, obvh, _ = snap[o.name]
        p = np.zeros_like(co)
        for i, c in enumerate(co):
            hit = obvh.find_nearest(Vector(c), 1e9)
            p[i] = hit[0] if hit[0] is not None else c
        base.append(p); offs.append(co - p); idx.append(o)
    P = np.concatenate(base); O = np.concatenate(offs)
    tree = cKDTree(P)
    for o, p in zip(idx, base):
        nb = tree.query_ball_point(p, radius)
        new = np.empty_like(p)
        for i, ids in enumerate(nb):
            ids = np.asarray(ids)
            d2 = ((P[ids] - p[i]) ** 2).sum(1)
            w = np.exp(-d2 / (2 * sigma * sigma))
            new[i] = p[i] + (O[ids] * w[:, None]).sum(0) / w.sum()
        set_co(o.data, new)



def outward_all(P):
    """Unit directions away from the nearest bone, for many points."""
    P = np.asarray(P, np.float64)
    best = np.full(len(P), 1e18); q_best = np.zeros_like(P)
    for a, b in _segs:
        ab = b - a
        t = np.clip(((P - a) @ ab) / max(ab @ ab, 1e-12), 0, 1)
        q = a + t[:, None] * ab
        d = ((P - q) ** 2).sum(1)
        m = d < best
        best[m] = d[m]; q_best[m] = q[m]
    o = P - q_best
    return o / (np.linalg.norm(o, axis=1)[:, None] + 1e-9)


def clamp_to_layers(parts, snap, reach=4.0, share=0.4):
    """Where another part lies close to this one (kilt strips between tunic
    strips, leg wraps on legs), the rounded surface may only leave its old
    place by a share of that distance: the two can then never swap which is
    in front. Away from other layers the rounding is untouched."""
    clamped = 0
    for o in parts:
        co = get_co(o.data).astype(np.float64)
        _, obvh, _ = snap[o.name]
        lo, hi = co.min(0) - reach, co.max(0) + reach
        others = [snap[b.name][1] for b in parts if b is not o and not ((snap[b.name][0].min(0) > hi).any() or (snap[b.name][0].max(0) < lo).any())]
        P = np.zeros_like(co); N = np.zeros_like(co); G = np.full(len(co), np.inf)
        for i, c in enumerate(co):
            h = obvh.find_nearest(Vector(c), 1e9)
            P[i] = h[0]; N[i] = h[1]
            for ob in others:
                hh = ob.find_nearest(h[0], reach)
                if hh[0] is not None and hh[3] < G[i]:
                    G[i] = hh[3]
        out = outward_all(P)
        N *= np.sign((N * out).sum(1) + 1e-12)[:, None]
        t = ((co - P) * N).sum(1)
        lim = share * G
        excess = np.where(np.abs(t) > lim, t - np.sign(t) * lim, 0.0)
        clamped += int((excess != 0).sum())
        set_co(o.data, co - N * excess[:, None])
    return clamped
