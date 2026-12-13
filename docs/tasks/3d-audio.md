# Task: 3D audio (HRTF, reverb, occlusion)

Read `AGENTS.md` first. Its rules win over anything here. The most important
rule for this task: **the game picks which sound plays and when (the sim);
3D audio only changes how it is heard (render side).** Game RAM must stay
bit-exact with 3D audio on or off.

## Status (2026-12-13)

Milestones 1-3 are implemented:

- `crates/sor-audio/src/spatial.rs`: a self-contained HRIR set generated
  from a small spherical-head model (ITD, head shadow, elevation notch,
  rear tilt), per-voice 64-tap convolution shared across voices, filter
  smoothing between ticks, and an equal-power `speakers` pan.
- `crates/sor-machine/src/sound3d.rs`: read-only hooks on
  `vol_calculator 0x228750` and `sdt_extraction 0x227210`. Positions travel
  through a host-only queue (`sor_audio::spatial::record`) and are keyed by
  the SPU voice the play command uses; nothing is written to game memory.
- `sor-audio/src/spu.rs`, `snddrv.rs`: positional voices leave the integer
  stereo bus for the 3D bus. The `Off` path is the old integer mix.
- Settings: `audio.ini` `audio_3d = off|hrtf|speakers`, F1 > Audio >
  "3D audio", `SOR_AUDIO3D` for tests. The Original effects preset turns it
  off. Default off.
- Unit tests: left/right, front-centre, silence, smooth motion, HRIR set,
  and an ignored 48-voice CPU cost test (`cargo test -p sor-audio --release
  cost_48_voices -- --ignored --nocapture`; about 1.5 ms per tick with all
  48 voices in HRTF).
- Headless arena-fight: RAM hash identical with `SOR_AUDIO3D=off` and
  `hrtf` (240 frames, 4 + 4 shots); the mix WAV with 3D off is byte-identical
  across runs, and `hrtf` changes it; `SOR_SOUND3D_TRACE=1` logged the
  expected voice directions. Listening check on the owner's headphones is
  still the one open item for milestone 3.

Still to do: reverb (milestone 4), occlusion, the controller/OS speaker
modes and the vendor SDK (milestone 5), and listening checks on the owner's
headphones.


## Goal

Sound effects come from where their source is in the world, heard through
headphones with HRTF (or through the OS spatial mixer on speakers), with room
reverb and occlusion by walls. Music, voice and movie sound stay as they are.
The **Original** preset (and 3D audio off) must give the same stereo output as
today, bit for bit.

You can stop after milestone 3 (the foundation) or go on to the full feature.

## How audio works today (read these files first)

| File | What it does |
| --- | --- |
| `crates/sor-audio/src/lib.rs` | `SoundIop`: answers the game's IOP sound RPCs on the host, mixes 48 kHz stereo once per sim tick, pushes it to `AudioOut` |
| `crates/sor-audio/src/snddrv.rs` | Capcom sound driver (`SNDDRVHD.IRX`) for effects. Server `0x77777777` queues commands; `0x30` = play SE (`fn play`): up to 0x30 slots of 16 bytes at `0x20 + slot*16`, each with a voice (`+7`), bank (`+8`), program/tone, note, slot volume (`+0xc`), pan (`+6`), flags (`+0xd`, `+0xe`). With flag `f2 & 1` the EE sends a ready-made L/R volume word at `+0`. It ends with a per-voice `vol: [l, r]` |
| `crates/sor-audio/src/spu.rs` | SPU2 voices (ADPCM, ADSR, pitch). `Spu::render` mixes every voice with its `vol[0]`/`vol[1]` straight into stereo |
| `crates/sor-audio/src/cms.rs` | CMS stream player: music, voice, movie sound (leave it alone) |
| `crates/sor-audio/src/out.rs`, `stretch.rs` | Frame queue to the device, time stretch for frame-rate dips |
| `app/reforged/src/audio.rs` | `cpal` output stream (stereo) |
| `crates/sor-machine/src/iop.rs`, `lib.rs` (~line 1894) | Creates the `SoundIop`; `hooks.rs` = call hooks on game addresses (`before`/`after`), the same mechanism `delta.rs` uses on `0x240510` |
| `crates/sor-sim/src/gen/c_snddrv.rs` | Game side (EE) driver: `classSNDDRV::se_req 0x229250` (asks for a sound, picks a voice channel), `vol_calculator 0x228750` (args `this, snd_pos, pVm, vol_mode, Pattern, flg, par`: turns the sound's world position `snd_pos` into volume and pan), `set_se_object 0x229790`, `search_free_vch 0x227050`, `se_kill 0x229210` |
| `crates/sor-sim/src/gen/c_sndsys.rs` | `classSNDSYS` (instance at `0x504cc0`): `se_call 0x22ba60`, `Loop_SE_Manager 0x22c070`, `route_se_*`, `set_listening_pos 0x22ce60` (writes `mpListen_pos` at `+0x3160`, a pointer to the listener position; mode 0 = `0x4c8b40`) |
| `/mnt/project-files/audio/` (owner's project files) | Earlier audio work: apply scripts and test WAVs |

So the position of each effect exists on the EE at `vol_calculator` time, and
the listener is `*(0x504cc0 + 0x3160)`. The IOP side only sees the final
volume/pan. 3D audio needs to tie the two together.

## Milestones

### 1. Capture positions (no sound change)

- Add `crates/sor-machine/src/sound3d.rs`: a `before` hook on
  `vol_calculator 0x228750` (and `se_req 0x229250` if needed for the voice
  channel) that reads `snd_pos` (vec4 f32) and the listener position and
  camera matrix (scene `mWv` at `0x4d3930`), and records
  `(voice channel, world pos, listener pos, tick)`. Read-only. Use the quiet
  read path (see `native_begin/end` and `quiet_reads` in `sor-machine`) so the
  reads do not count toward spin detection.
- Work out the map from EE voice channel to the IOP voice index the play
  command carries (slot byte `+7`). Log it with an env `SOR_SOUND3D_TRACE=1`.
- Pass the records to `SoundIop` through a side channel that the game can't
  observe (not through RPC replies, not in game RAM).
- Test: arena-fight scene, RAM hash identical with the hook on and off.

### 2. Spatial voices in `sor-audio` (behind a switch)

- New `crates/sor-audio/src/spatial.rs`: per voice an optional `Source3d`
  (position relative to the listener in camera space, distance). The
  `play` path keeps computing `vol` exactly as now; with 3D on, a voice that
  has a position is mixed mono (`(l + r) / 2` level) into a 3D bus instead of
  the stereo bus.
- Mixer: stereo bus (unchanged voices, music, CMS) + 3D bus rendered through
  the spatialiser, summed, then into `AudioOut`. Keep the whole thing in
  `f32` inside the new path; the off path must stay on the old integer code.
- Distance attenuation: keep the game's own volume (it already includes
  distance). Only direction comes from the 3D path at first.
- Setting: `display.ini` (or a new `audio.ini`) `audio_3d = off|hrtf|speakers`,
  F1 menu row, env `SOR_AUDIO3D`. Default off until the owner tries it.
  The effects presets: Original = off.

### 3. HRTF (foundation done here)

- Pure Rust: the `hrtf` crate (HRIR sphere, overlap-add convolution,
  interpolation between points) is the first candidate; check it is still
  maintained on crates.io. Alternatives: write a small partitioned FFT
  convolver with `rustfft` / `realfft`. An HRIR set must have a licence that
  allows shipping (e.g. MIT KEMAR, or a SOFA set with a free licence); load it
  from a file next to the exe, never commit large data without checking with
  the owner.
- Smooth direction changes (interpolate per block) to avoid clicks.
- Test: unit test that a source at +90 degrees is louder in the right ear,
  and that a source straight ahead gives equal ears. Write WAVs headless with
  the existing `wav.rs` writer for the owner to listen to.

### 4. Reverb and occlusion

- Reverb: pure-Rust FDN or `fundsp` reverb on a send bus; preset per area
  (area id is the u16 at `0x4be2e8`): small stone room, corridor, open arena.
  Keep a table in a data file so it can be tuned without code.
- Occlusion: cheap first version = ray from listener to source against level
  geometry the native renderer already has (the ray-tracing scene in
  `sor-native/src/rt/game.rs` holds the level BLAS), low-pass + gain when
  blocked. This must only read render data, never game RAM writes.

### 5. Optional SDK and OS output (features)

- **Steam Audio**: only through FFI in a new crate (e.g. `sor-audio-steam`)
  behind a Cargo feature, off by default. It contains `unsafe`, so it must be
  added to the list of allowed crates in `AGENTS.md` with the owner's OK.
  Rust bindings to check: `audionimbus`.
- **OS spatial output** (Windows Sonic / Dolby Atmos / DTS via
  `ISpatialAudioClient`): needs the `windows` crate and `unsafe`, so the same
  rule: own crate, feature, owner's OK. Until then, `speakers` mode = 5.1/7.1
  panning in pure Rust through `cpal` with a multichannel config.

## Rules for this task

- No C/C++ built. No `unsafe` outside an approved crate.
- The 3D path must not change: RPC replies, `cms` status, anything the game
  reads, the snapshot format of the sim (if `sor-audio` state is saved in
  snapshots, keep 3D state out of it or behind a version tag), or the timing
  of the sim tick.
- Music, voice, movies: untouched.
- Do not open the game window on the owner's PC; test headless.
- Commit every install (see `AGENTS.md`).

## Acceptance tests

1. `"Run scene tests.bat"`: all scenes, RAM hash identical, with
   `SOR_AUDIO3D=off` and with `hrtf`.
2. Audio off/Original bit-exact: headless run writes a WAV with 3D off before
   and after the change; files byte-identical.
3. Unit tests in `sor-audio` for the spatialiser (left/right, front, smooth
   motion, silence in = silence out) and the voice-to-position map.
4. A headless arena-fight WAV with `hrtf` for the owner to listen to on
   headphones; ask them before calling it done.
5. CPU cost: log ms per tick for the 3D path with `SOR_RENDER_STATS=1` style
   timing; target well under 1 ms per tick with 48 voices.

## Pitfalls

- The game pans and attenuates on the EE already; don't apply distance
  twice. Use the game's volume for loudness, the position for direction.
- Some effects are not positional (UI, crowd, music stingers): only voices
  with a position record go 3D; everything else stays stereo.
- The listener pointer changes with `set_listening_pos` mode (camera vs
  player). Use the camera orientation for direction, otherwise sounds swap
  sides when the camera turns.
- A voice can be reused by another sound in the same tick: key records by the
  play command, not only the voice index.
- Hooks run inside the sim: never write game memory, never allocate per voice
  per tick in a hot loop, and keep reads quiet.
- The audio device runs on its own thread; hand data over through `AudioOut`
  style queues, never lock the sim.
