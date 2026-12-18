# Blender remakes of Agrippa and Octavianus

Blender (bpy) scripts that made `mods/blender-remakes` and
`mods/octavianus-female` from the extractor's glTF exports
(`sor-extract GAME OUT --no-textures`, folder `models/player`).

- `run_remake.py -- IN.gltf OUT.gltf`: high-detail rebuild on the game's
  skeleton (welds the PS2 strips, Catmull-Clark with the cage fitted so the
  surface still passes the original vertices, small/open pieces kept rigid,
  rounding clamped near other layers so clothes stay on top, two joints
  per vertex).
- `female.py -- IN.gltf OUT.gltf`: the same, then a smooth shape field
  (waist, hips, chest, slimmer arms/neck, softer jaw), a hair shell over the
  ears and a bun (head joint, head texture's hair texels).
- `face.py IN.png OUT.png`: female face paint on an Octavianus skin texture
  (any resolution of the 256 layout): thin brows, lashes, rose lips, blush.
- `render.py -- GLTF TEXDIR OUTPREFIX body|head`: Cycles preview renders.

Run with Blender's Python (`blender -b --python X.py -- ...`, or pip `bpy`
in Python 3.11; needs numpy, scipy, pillow). Then "Make detailed
models.bat" builds each mod's `hd-models` into `hd-meshes`.
The female look is drawn only with F1 > Display > Octavianus = Female
(`display.ini octavianus = female`; `sor_mod::texpack::LOOKS`).
