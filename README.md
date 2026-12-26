# Shadow of Rome: Reforged

A native PC port of *Shadow of Rome* (PS2, 2005), rebuilt in Rust from a
decompilation: the game's own logic is ported function by function from the
decompiled PAL release (`SLES_529.50`) and checked against the original code. Around it sits a new
PC engine: renderer (Vulkan and DirectX 12), input, audio, saves and
settings.

**No game content is included.** You need your own copy of the game (the PAL
disc, SLES-52950) as an `.iso` disc image.

> **Work in progress.** It plays, but it is not finished. Expect bugs; please
> report them on the Issues page (press the ` key in game to save a bug report).

![The launcher](docs/images/launcher.png)

## Just want to play?

1. Download the latest **`ShadowOfRome-Reforged-...-windows-x64.zip`** from
   the [Releases page](../../releases/latest).
2. Unzip it into its own folder (for example `C:\Games\Shadow of Rome`).
   Keep all its files together.
3. Run **`Shadow of Rome.exe`**. The launcher opens.
4. Click **Install from disc image** and pick your `.iso`. It is checked
   against the retail disc and copied into the `game` folder, so you can
   delete the `.iso` afterwards.
5. Press **Play**. Press **F1** in game for every setting.

You need Windows 10 or 11 (64-bit), a graphics card with Vulkan 1.3 or
DirectX 12, and about 5 GB of free space. DLSS needs an NVIDIA RTX card;
everything else works on any vendor. If Windows says `VCRUNTIME140.dll` or `MSVCP140.dll` is
missing, install Microsoft's
[Visual C++ Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe).
If Windows shows "Windows protected your PC", click **More info**, then
**Run anyway**: the exe is not signed.

## Contents

- [Getting started](#getting-started)
- [What's new](#whats-new)
- [Settings (F1) in depth](#settings-f1-in-depth)
- [Mods](#mods)
- [Modding API](#modding-api)
- [Building from source](#building-from-source)
- [Legal](#legal)
- [Quick start (again)](#quick-start-again)

## Getting started

**You need:** Windows 10/11 64-bit, a
GPU with Vulkan 1.3 or DirectX 12, and a disc image (`.iso`) of the PAL
release **SLES-52950** made from your own disc. About 5 GB free.

1. Download the zip from the [Releases page](../../releases/latest), unzip
   it anywhere and keep its files together.
2. Run **`Shadow of Rome.exe`**. The launcher opens.
3. Click **Install from disc image** and pick your `.iso`. It is checked
   against the retail disc and copied into `game\`. After that the `.iso` is
   no longer needed.
4. Choose your settings and press **Play**.

Everything not in the launcher is in the game: press **F1**.

| Key | Does |
| --- | --- |
| F1 | Settings menu (every PC feature has an on/off switch here) |
| Ctrl, Shift, Tab, E, G | Crouch, walk, lock on, grab, drop (all keys: F1 > Controls) |
| F5 / F6 | Save / load anywhere |
| F7 | Performance overlay |
| F9 | Widescreen on/off |
| F11 | Fullscreen / windowed |
| ` (backquote) | Save a bug report |

If the game crashes, `crash-log.txt` in the game folder says why.

**Online co-op** needs the same version of Reforged on every PC. It works by IP address: the host's game asks the router to
open port **7777 (TCP and UDP)** by UPnP. If the router has UPnP off, forward
that port to the host's PC by hand. Joining through Steam's relay (for
routers that let nothing in) also needs `steam_api64.dll` next to the exe,
which the zip does not include (Valve's terms).

## What's new

Changes in each version: [CHANGELOG.md](CHANGELOG.md).

Every addition can be switched off in F1, so the game can still be played
exactly as the original.

**Graphics**
- Native PC renderer on Vulkan or DirectX 12, at any resolution.
- Widescreen and ultrawide (16:9 to 32:9) with HUD placement, FOV and 16:9
  title and menu screens.
- High frame rates (cap up to 1000 fps) with in-between frames; the game
  logic still runs at its original 60 Hz. Experimental: movement, animation
  and camera at your frame rate (F1: Game step).
- Anti-aliasing and upscaling: TAA, NVIDIA DLSS, AMD
  FSR, Intel XeSS. (DLSS frame generation is not in the zip: build it
  yourself with NVIDIA's Streamline SDK.)
- Optional ray tracing and path tracing, PBR materials, reflections, ambient
  occlusion, dynamic fire and torch lights, tone mapping and HDR. With ray
  tracing on, real lights replace the light painted into the PS2 levels.
- Optional depth of field, focus blur, drifting mist, a modern sky, and 3D
  walls and ground.
- Native shadows, water, blood, smoke, particles and every screen effect, each with
  its own switch.
- Extras: cloth physics, 3D crowd, footprints, dust, wet surfaces, parallax
  floors, draw-distance option, persistent bodies, crisp HD text.
- Optional AI-enhanced textures, HD movies and 16:9 menu art, generated on
  your own PC from your own copy.

**More modes** (title menu > More Modes; each can be hidden in F1 > Extras)

| Mode | Players | What it is |
| --- | --- | --- |
| Endless Arena | 1 | Waves of gladiators that never end |
| Gladiator's Trial | 1-4, here or online | Endless waves; pick an ability after each one |
| Boss Rush | 1 | Every boss of the story in a row, against the clock |
| Weekly Challenge | 1 | One set fight a week, the same for everyone |
| Arena Maker | 1-4, here or online | Build, play and share your own arena fights |
| Team Fights | 1-4, here or online | Red against Blue; computer fighters fill the empty places |
| Survive Together and versus | 2-4, here or online | Co-op waves, or fight each other |
| Chapter Select | 1 | Play a chapter you have reached again |

**Gameplay and comfort**
- Save anywhere, save backups, PCSX2 save import.
- Difficulty levels (Story, Nightmare, Insane, Shadow of Rome, Custom).
- Optional parry, mini map with guard vision cones, travel map, skip
  Octavianus missions, co-op mode.
- Stealth guards who take a moment to notice you and have to tell each other
  (or the original's, in F1).
- Fast loading; changing area keeps the picture up instead of a black screen.

**Controls, audio, accessibility**
- Controller presets, dead zones, DualSense and Xbox haptics, gyro, pressure
  buttons, keyboard prompts.
- Audio device choice and volume mix, DualSense speaker crowd.
- Subtitle size and background, colour-blind filters.
- VR through OpenXR (experimental).

## Settings (F1) in depth

<!-- settings:begin -->

Every row of the in-game settings menu (**F1**), tab by tab, with the
game's own description. "Default" is what a fresh install starts with.
Every row can be found with the search box at the top of the menu.

<!-- Generated from the menu's code: cargo test -p reforged settings_reference -- --ignored -->

- [Game](#game-tab)
- [Display](#display-tab)
- [Audio](#audio-tab)
- [Keyboard](#keyboard-tab)
- [Controller](#controller-tab)
- [Extras](#extras-tab)
- [Advanced](#advanced-tab)
- [Cheats](#cheats-tab)

### Game tab

**Quick setup**

- **Setup** (default: Custom; choices: Custom / Original / Performance / Remastered / Ray traced / Max): Custom: your own mix. Pick a setup to set everything at once. One pick sets the graphics, loading and menu options and the extras together; every row can still be changed on its own afterwards (the setup then shows Custom). Window, resolution, controls, audio, difficulty and accessibility are left as they are.

**Game options**

- **Subtitles**: Subtitles in cutscenes and conversations (the game's own setting, saved with your game).
- **Subtitle size** (default: Original; choices: Original / Large (125%) / Larger (150%) / Largest (175%)): Makes subtitles in movies and cutscenes bigger. They grow from where the game puts them and stay on screen. Conversations in a message box keep their size (the box is a fixed picture). Original is the game's size.
- **Subtitle background** (default: Off (original); choices: Off (original) / Light / Dark / Solid): A see-through dark band behind subtitles in movies and cutscenes, so they are easy to read on bright pictures. It fades in and out with the text. Off is the original game (no band).
- **Tutorial messages**: The tutorial messages that explain the controls as you play (the game's own setting).
- **Violence**: On: enemies can be cut into pieces and the pieces used as weapons (the game's own setting).
- **Blood**: Blood on, off, or green (the game's own setting).

**Story**

- **Octavianus missions** (default: Play; choices: Play / Skip): Play: the original game. Skip: Octavianus's stealth missions are skipped; the three rows below choose whether their cutscenes still play, whether a recap card tells what he learns, and whether the Fortune Coins they hold are added. Progress, saves and chapters stay as if the mission was played.
- **  Skipped: cutscenes** (default: Skip; choices: Skip / Watch): Watch: a skipped mission's opening, middle and closing cutscenes still play, only the sneaking is skipped. Skip: straight to the end of the mission.
- **  Skipped: recap card** (default: On; choices: On / Off): After a skipped mission, a 16:9 card sums up what Octavianus saw and learned. Press Enter, Space or Cross to go on.
- **  Skipped: Fortune Coins** (default: Add; choices: Add / Lose): Add: the Fortune Coins a skipped mission holds (on the ground, in breakable objects and on guards) go into Octavianus's purse, as if he had picked them all up. Lose: no coins, like an unplayed mission.
- **Guard sight** (default: Original; choices: Original / Reduced / Short): How far and how wide the guards in Octavianus's stealth missions see you. Original: as the game has it. Reduced: three quarters as far and a little narrower. Short: half as far and narrower. A guard still notices you right beside it, and walls block its view as before. While Octavianus wears a disguise they see as in the original. Takes effect at once; the mini map's cones follow. Other enemies are not changed.
- **Guards notice you** (default: Gradually; choices: Gradually / Instantly): Gradually: a guard in Octavianus's stealth missions who sees you takes about a second to be sure, less when you are close or running, more when you crouch. A mark over him fills while he looks and empties when you get out of sight; red means he raises the alarm. In a disguise the guards behave as in the original: they get suspicious first and look round. Instantly: the original game, alarm at first sight.
- **Guards alert others** (default: By shouting; choices: By shouting / All at once): By shouting: only the guard who saw you knows. He shouts, and guards who can hear him join in (12 metres in the open, 6 through walls); after that he tells whoever he comes near. The others keep their rounds. All at once: the original game, every guard in the area knows where you are the moment one of them sees you.
- **Drop prompt** (default: On; choices: On / Off): Shows the key or controller button that drops what Octavianus holds, under his item box while he holds something. Off: the original game, which never says.

**Maps**

- **Travel map** (default: In game; choices: In game / Original): In game: the game's own map of Rome is drawn over the scene, with no map screen or fade; pick a place, or press Back, Start or Esc to stay where you are. Original: the game's own map screen.
- **Travel map in the hub** (default: On; choices: On / Off): On: hold Select (or press the travel map key, M) anywhere outdoors in the hub to open the travel map; a quick tap of Select still does what it did. Not indoors, in missions or during scenes. Needs Travel map: In game.
- **Mini map** (default: Off; choices: Off / Stealth missions / Always): A round map in the top right corner with you in the middle, the guards around you and what each guard can see, worked out from the game's own guard AI: its view cone, the half circle right in front of it where it notices you even from the side, and (faint ring) how far it hears. Pale = calm, orange = getting suspicious, red = alert; up is where the camera looks. Walls also block a guard's view, which the map does not show. Stealth missions: only where guards follow the stealth rules (Octavianus's missions). Always: whenever you play. Off: the original game.
- **  Mini map size** (default: Medium; choices: Medium / Large / Small): How big the mini map is on screen.
- **  Mini map zoom** (default: Normal; choices: Normal / Far / Near): How far the mini map reaches: Near about 15 m, Normal about 25 m, Far about 40 m from you to the edge.

**Loading**

- **Texture pack loading** (default: Background; choices: Background / Wait): Background reads the texture packs' files while the game keeps running: a texture shows as the game's own for a moment and then sharpens, and loading into an area never freezes the game. Wait has each draw wait for its files, as before (freezes of several seconds when a new area appears).
- **Skip opening movie** (default: Off; choices: Off / On): At start, goes straight to the title menu without the opening movie (it still plays on the title screen when you leave it alone). From the next start.
- **Loading screen facts** (default: On; choices: On / Off): While the game loads for more than a moment (starting a game, a slow area change), shows a painting of ancient Rome and a short historical fact instead of a still or black screen. Off: no card, loading looks as before.

**Region and speed**

- **Language** (default: English; choices: English / Français / Deutsch / Español / Italiano): The game's text and speech language, from the next start.

**Difficulty**

- **Extra difficulty levels** (default: Story to Shadow of Rome, and Custom; choices: Story to Shadow of Rome, and Custom / The game's own only): Adds Story, Nightmare, Insane, Shadow of Rome (Insane with twice the enemies) and Custom to the game's difficulty select, and shows Easy and Extreme from the start. The game's own levels play exactly as on the PS2.

**Custom difficulty**

- **Built on** (default: Normal; choices: Normal / Hard / Extreme / Easy): The game level Custom starts from: its enemy numbers, timings and records. Used from the next new game.
- **Enemy tactics** (default: As on Normal; choices: As on Normal / As on Hard / As on Extreme / As on Easy): How the enemies fight: the level their tactics are written for.
- **Damage you take**: Damage enemies, traps and falls do to you, on top of the base level's.
- **Damage you deal**: Damage you do to enemies, on top of the base level's.
- **Enemy health**: How much punishment enemies can take. 200% takes twice the blows.
- **Crowd (salvo) gain**: How fast the crowd's cheering (and salvos) builds up.
- **Weapon durability**: How long weapons and shields last before they break.
- **Food healing**: Life restored by food.
- **Enemy numbers**: How many enemies each fight sends at you. 200% doubles every ordinary enemy (bosses and story characters stay single). 100% is the game's own.

**Saves**

- **Save location** (default: Beside the game; choices: Beside the game / Saved Games): Saves go to the game folder's saves. From the next start.
- **Choose a folder**: Pick any folder for your saves, such as a cloud-synced one.
- **Backups kept** (default: 10; choices: 10 / 20 / None / 5): Earlier copies of your saves kept in the save folder's backups.
- **Save folder**: Opens the game folder's saves in Explorer.

**Modding**

- **Export textures and models**: Every texture as a PNG named by its texture-pack id, and every model as glTF, sorted into UI, levels, enemies and NPCs, weapons and armour, and player, straight from the game files (no playing through). Goes to the game folder's extracted; takes about a minute.
- **Exported files**: Opens the game folder's extracted in Explorer.
- **Import as** (default: Agrippa; choices: Agrippa / Octavianus): Who the next imported model replaces: Agrippa or Octavianus (the enemies and NPCs are being looked up in the game files).
- **Import character model**: Pick any rigged human model (.glb, .gltf or .vrm, e.g. from Mixamo, VRoid or Sketchfab). It takes the character's place with its own textures, follows the game's animations and fights exactly as before (hits come from the game's skeleton). It is saved as a new mod and shown at once; switch back under Display > Characters.
- **Mod to pack** (default: None): Zips the chosen mod folder with install notes into the game folder's packed-mods, ready to share. Nothing is uploaded. Mods made from the game's own files carry its artwork: your call where you share them.
- **Pack a mod**: Zips the chosen mod folder with install notes into the game folder's packed-mods, ready to share. Nothing is uploaded. Mods made from the game's own files carry its artwork: your call where you share them.

### Display tab

**Graphics preset**

- **Setup** (default: Custom; choices: Custom / Original / Performance / Remastered / Ray traced / Max): Custom: your own mix. Pick a setup to set everything at once. One pick sets the graphics, loading and menu options and the extras together; every row can still be changed on its own afterwards (the setup then shows Custom). Window, resolution, controls, audio, difficulty and accessibility are left as they are.
- **Graphics style** (default: Custom; choices: Custom / Full Remake / Original): Original: the PS2 picture, every enhancement off. Full Remake: every enhancement on: remastered textures, the PC renderer and HUD, ray tracing and fire lights, materials and detailed models, the 3D crowd, cloth, foliage, embers, the PC title screen and HD movies. Changing any row they set makes it Custom.
- **Remake quality** (default: Custom; choices: Custom / High / Very High / Low / Medium): How much of the costly work the Full Remake does. Low: no ray tracing. Medium: ray-traced shadows, fog, fire lights. High: full ray tracing, longer draw distance, more bodies and blood. Very High: path tracing and the longest draw distance. Picking one turns the Full Remake on.

**Screen**

- **Display mode** (default: Borderless; choices: Borderless / Windowed / Fullscreen): Borderless covers the screen and switches away instantly. F11 also cycles modes.
- **Resolution** (default: Desktop (1920 × 1080)): Borderless and Windowed use the desktop resolution.
- **Aspect ratio** (default: Match screen; choices: Match screen / 16:9 / 16:10 / 21:9 / 32:9 / Original 4:3): Wide shapes show more to the sides, for 16:9, 16:10 and ultrawide screens. Match screen follows the window. F9 switches to 4:3 and back.
- **HUD position** (default: Screen edges; choices: Screen edges / 16:9 area / Original 4:3): Where the HUD sits on a wide picture: at the screen's edges, within a 16:9 area in the middle, or where the PS2 put it.
- **Field of view** (default: Original; choices: Original / 105% / 110% / 115% / 120% / 125% / 130%): How much of the scene the camera shows. Only the picture changes; the game's own camera is not touched.
- **Cutscenes** (default: Black bars; choices: Black bars / Fill screen / Original 4:3): Black bars keeps the game's bars above and below in-game cutscenes. Fill screen shows them on the whole screen, as the movies are: the camera is a little closer, so a strip at each side is cut off. Original 4:3 has bars all round.

**Frame rate**

- **Performance overlay** (default: Off; choices: Off / FPS only / Compact / Full): Top left. FPS only: frames per second and frame time. Compact adds the 1% low (the slowest frames) and CPU and GPU time. Full adds where each frame's time goes, which renderer and graphics API are drawing, and how much of the picture the native renderer draws. F7 also cycles.
- **Frame-time graph** (default: Off; choices: Off / On): A graph of the last 240 frame times, with lines at 60 and 30 fps. Spikes are stutters.
- **Frame rate cap** (default: No cap; choices: No cap, 30 fps, 40 fps ... 420 fps): Most frames shown a second (0 = no cap). The game itself always runs at 60; frames in between are drawn from the newest camera. With G-Sync/FreeSync, set it a few fps under the screen's refresh rate.
- **VSync** (default: Off; choices: Off / On / Fast (no tearing, no wait)): Off shows each frame at once (lowest delay, may tear). On waits for the screen. Fast never tears and never waits: the newest frame is shown at each refresh.
- **In-between frames** (default: On; choices: On / Off): Adds frames between the game's 60 a second, on top of the game's own: characters, level and camera are moved to the moment shown, the HUD stays as the game drew it. The frame rate goes above 60 as far as your GPU allows (Frame rate cap limits it). The game itself always runs at 60, exactly as before.
- **Frame timing** (default: Free; choices: Free / Fit): Free: like other PC games, every frame shown is drawn for its own moment, one after another as fast as your PC allows, and none waits for room between the game's frames. The picture is about one game frame (17 ms) behind the game. Fit: the game's frame is shown at once and in-between frames are only added where they fit before the next one (the old way).
- **Keep game speed** (default: On; choices: On / Off): On: when your GPU can't draw 60 frames a second, the game itself still runs at full speed and the frames it can't keep up with are skipped, like other PC games. Off: the game slows down with the GPU, as the PS2 did.
- **Even frame pacing** (default: Off; choices: Off / On): On: pictures come evenly spaced, each a fixed time after its moment in the game, so motion feels steady even when the graphics card takes a few ms more or less for some of them; the picture is about 4 ms later. Off: each picture is shown as soon as it is ready (a little sooner, less even). Only with VSync off.
- **Game step (experimental)** (default: 60 a second; choices: 60 a second / Every frame): Every frame: each picture shows movement, turning, animation and the camera where the game has them at that very moment, with your newest input, however many frames a second your PC draws. Enemy choices, hits, combos and timers still happen 60 times a second, so the game keeps its speed. Takes more processor time. Needs the PC 3D renderer. If your graphics card has no time to spare, the game shows its own 60 pictures a second until it has. 60 a second: as before.
- **Frame generation** (default: Off; choices: Off / 2x / 3x / 4x): NVIDIA DLSS frame generation: the GPU adds 1 to 3 made-up frames after each real one, for a much higher frame rate on RTX 40 and 50 cards. Turns TAA on (it needs motion vectors) and VSync off, and replaces In-between frames while on. Needs NVIDIA's Streamline files next to the exe (sl.*.dll, nvngx_dlssg.dll) and takes effect at the next start.

**Anti-aliasing**

- **Anti-aliasing** (default: Off; choices: Off / TAA / DLSS / AMD FSR / Intel XeSS / FSR 1 (built-in)): Smooths jagged edges and shimmer on characters and levels by blending each frame with the last ones (the HUD and text stay sharp). TAA works on any GPU at your screen's resolution. DLSS (NVIDIA AI; needs an RTX GPU and a build with DLSS), AMD FSR (FSR 4 on Radeon GPUs that have it, FSR 3.1 on any other GPU including Steam Deck), Intel XeSS (best on Intel Arc, also runs on other GPUs) and the built-in FSR 1 (any GPU) can also draw the 3D at a lower resolution and upscale it: see Upscaling. Off shows the original picture.
- **Upscaling** (default: Native (with DLSS, FSR or XeSS)): With DLSS or FSR: the resolution the 3D is drawn at before it is upscaled to your screen. Lower is faster; Native draws at full resolution (DLSS: DLAA, the sharpest). Menus always use your screen's resolution.
- **Sharpening**: Gives back fine detail after anti-aliasing (TAA, DLSS or FSR), which blends frames and softens the picture a little. 0% is off; around 50% suits most screens; higher looks crisper but can add halos on edges. The HUD and text are never sharpened.

**Ray tracing**

- **Ray tracing** (default: Off; choices: Off / Shadows / Medium / High / Ultra): Ray-traced lighting on characters and levels, drawn over the game's own light. Shadows: characters cast real shadows. Medium adds ambient occlusion. High adds bounce light, reflections and PBR highlights. Ultra traces at full resolution. Needs a GPU with ray tracing; the game itself is unchanged.
- **Reflections** (default: Auto (Off); choices: Auto (Off) / Off / Screen-space / Ray-traced): Reflections on water, wet ground and shiny armour and weapons. Ray-traced shows what is really there, also things off screen; Screen-space reuses what is on screen (cheaper, and works on any GPU, but reflections fade at the edges of the picture). Ray-traced uses screen-space on a GPU without ray tracing. Auto follows Ray tracing (on from High). Off keeps the original look; the Original style turns it off.
- **Ambient occlusion** (default: Auto (Off); choices: Auto (Off) / Off / Screen-space / Ray-traced): Soft contact shadows where things meet: in corners, under ledges, around feet and under characters. Ray-traced is the most accurate; Screen-space works on any GPU. Ray-traced uses screen-space on a GPU without ray tracing. Auto follows Ray tracing (on from Medium). Off keeps the original look; the Original style turns it off.
- **Ray tracing style** (default: Faithful): Faithful keeps the game's own lighting look: only characters cast shadows and nothing gets darker than the original. Full lets levels and props cast shadows too, removes that floor and doubles the bounce light: more real, less like the original, and it can get dark indoors. Only matters with Ray tracing on.

**Fire and lights**

- **Dynamic lights** (default: Off): Turns the game's own light sources, and every fire, torch and brazier the game drew without a light, into real lights: they flicker and throw soft shadows of characters (and, with the Full style, of levels and props) that move with the flames, and at night the moon lights the ground and casts shadows. Strong adds more firelight. Needs Ray tracing on (any level). Off keeps the game's lighting; the Original effects preset turns it off.
- **Fire flicker** (default: Off): Campfires, torches and braziers flicker: their light pulses and sways with the flames, in Dynamic lights and in Path tracing (needs one of them on to be seen). Off keeps fires steady; the Original effects preset turns it off.
- **Fire embers** (default: On; choices: On / Off): Glowing embers rise from campfires, torches and braziers, drift and cool from orange to red. Works with or without ray tracing. Off shows the game's fires as they were; the Original effects preset turns it off.
- **Lamp and fire brightness** (default: 100%): With dynamic lights: how brightly candles, wall lamps, torches and fires light the room around them. 100% is tuned so a candle lights the wall it hangs on and a camp fire lights the camp; lower it for darker, moodier rooms, raise it for stronger firelight.
- **Light sources** (default: Off): Where the light comes from with ray tracing or path tracing on. Visible: from the sun, sky, moon, flames, lamps, candles and windows of the place (a few soft lamps stay in corners none of them reaches), with darker nights, the arena crowd standing in the same sun and shade as the stands, and (path tracing) every light of a place on at once, wherever you walk. Before: extra lamps nobody can see fill in some rooms and nights, and only the 32 lights that matter most around you are on.
- **Fire area lights** (default: Off): With path tracing, fires (campfires, torches, braziers) light the scene as glowing balls the size of their flames, so the shadows they cast are soft and widen away from the object, like real firelight. Off: each fire is a single point with hard-edged shadows, as before.

**Path tracing**

- **Path tracing** (default: Off; choices: Off / On): Lights the 3D with path tracing: the sun, torches and other lights cast real shadows from everything, light bounces between surfaces and shiny parts get traced reflections. It replaces the game's own lighting, so it looks less like the original. Needs a GPU with ray tracing; heavy. Turning it on sets anti-aliasing to DLSS and upscaling to Performance: with anti-aliasing Off or TAA it traces every pixel of the full screen, about 4x slower. Off keeps the original lighting.
- **Ray Reconstruction** (default: Off): Uses NVIDIA DLSS Ray Reconstruction to clean up the path tracer's noise: sharper, steadier light than the built-in denoiser. Needs an RTX GPU, a recent driver and a build with DLSS; otherwise the built-in denoiser is used. Only matters with Path tracing on.
- **Radiance cache** (default: Off): Path tracing keeps a cache of the light bouncing around the world (a SHaRC-style hash grid). On: bounce light also carries light from every further bounce, so rooms and shaded corners fill with light more like the real thing, and most bounce rays take the cached light instead of tracing on, which is faster. Off: one or two bounces as before. Only matters with Path tracing on.
- **Blue-noise sampling** (default: Off): Path tracing spreads its first random choices per pixel (bounce and reflection directions, which light to sample, soft-shadow jitter) as blue noise across the screen and over frames, instead of plain random. The light is the same on average; the leftover noise is finer and evenly spread, so the denoiser gets a cleaner, steadier picture. Off: plain random. Only matters with Path tracing on and Ray Reconstruction off: Ray Reconstruction always gets plain random (it kept the blue noise as slanted ripples on walls).
- **Reflection path reuse** (default: Off): Path tracing lets each glossy reflection (polished metal, wet stone, armour) reuse the reflected paths it found last frame, re-weighted for this frame's view (ReSTIR path reuse). Same reflections on average with less flicker and noise, for a small cost (a few more textures read and written). Mirror-like surfaces are left as they are. Off: each frame's reflection rays alone. Only matters with Path tracing on.
- **Bounce light rays** (default: Half per frame): Path tracing: how many pixels trace new bounce-light rays each frame. Half per frame: alternate pixels each frame, the others keep the bounce light they found last frame (re-weighted for this frame, ReSTIR), which costs about half of the bounce-light rays and looks the same when still; moving lights catch up one frame later. Every pixel: new rays everywhere every frame. Only matters with Path tracing on.
- **Skin subsurface scattering** (default: Off): Path tracing lets light soak into skin and come out a little further on: for each skin pixel it traces short rays to nearby points on the surface, with red travelling furthest, as in real skin. Shadow edges on faces and arms turn soft and warm (light shining through thin parts like ears is not done yet). On: real skin's distances. Strong: three times further, which shows more at the game's camera distances. Needs the skin maps of the material pack (mods\pbr-materials). With regular ray tracing (path tracing off) skin gets the same soft, warm shadow edges from the traced shadows, and is shaded as rough skin, never as metal. Off: skin lit like any other surface.

**Materials**

- **Parallax surfaces** (default: Off; choices: Off / Low / Medium / High): Gives floors and walls real depth: sand, stone and brick show relief that shifts with the camera (parallax occlusion mapping). Uses a texture pack's height maps, or reads them from the textures. Native renderer only; the Original effects preset turns it off.
- **3D walls and ground** (default: Off; choices: Off / On): Joints between stones, planks and cobbles become real shapes instead of a trick of the texture: they stand out at edges and corners and catch light and shadow, with ray tracing too. Replaces Parallax surfaces where it draws. Only the picture changes: walking and hits stay the same. Rough stone, brick and rock go deep; plaster, wood and marble only a little. Works in the areas of the story. Costs memory and some speed.
- **Material shading** (default: Off; choices: Off / On): Shades characters, weapons, floors and walls with full materials: bumps from normal maps, soft light through skin (subsurface scattering), shine on metal, leather and stone, and darker cracks. Needs the material pack (for now made with the developer tool Make materials.bat) and the Vulkan or DX12 renderer. Off draws them exactly as the game does; the Original effects preset turns it off.
- **Eye and teeth gloss** (default: Off): Wet, sharp highlights on eyes and a soft sheen on teeth, where the material pack marks them (eye and teeth boxes in mods\pbr-materials\materials.txt). Part of Material shading: needs it on.
- **Skin sweat** (default: Off): A damp sheen on skin that catches the light, stronger on Heavy. Part of Material shading: needs it on.
- **Blood on skin** (default: Off): Wet, dark red blood spreads over a fighter's skin as they lose life, the player and enemies alike, stronger on Heavy. Only the picture changes. Part of Material shading: needs it on.
- **Strand hair** (default: Off): Hair gets fine strands and the two shiny highlights real hair has, running the way the hair is painted. Only the picture changes. Part of Material shading: needs it on.

**Characters**

- **Detailed models** (default: Off; choices: Off / On): Draws the high-detail versions of characters and props that mods bring (remade models in a mod's hd-models folder, built with sor-extract --hd) in place of the game's own. Only the picture changes: the game loads, animates and plays with its original models. Native renderer only.
- **Agrippa** (default: Original): Draws Agrippa as a model you imported (Game > Modding > Import character model; any rigged human model: glTF, GLB or VRM), fitted to the game's skeleton, in every outfit. Original is the game's Agrippa. Only the picture changes: animations, hits and gameplay stay the game's. Native renderer only.
- **Octavianus** (default: Male; choices: Male / Female): Female draws Octavianus as a woman in every outfit: a remade figure and face on the same skeleton and animations, with a Roman hairstyle (mods\octavianus-female). Male is the game's Octavianus. Models you imported (Game > Modding > Import character model) follow. Only the picture changes; the story, voice and gameplay stay as they are. Native renderer only.
- **Cloth physics** (default: On; choices: On / Off): Kilts, tunic hems, skirts and robes swing and sway with the character's movement and a light breeze instead of moving stiffly with the hips. Only the picture changes: the game's animation, hits and saves are exactly as before. Native renderer only. Off draws them exactly as the game does; the Original effects preset turns it off.
- **Detailed crowd** (default: On; choices: On / Off): The arena stands fill with animated 3D spectators (the game's own townsfolk) in place of the flat crowd pictures on screen: they sway, look around and cheer, pump their fists or clap as the crowd meter fills. Only the picture changes: the game plays exactly as before. Native renderer only; heavier on the graphics card (about a million extra triangles in a full arena). Off draws the crowd exactly as the game does; the Original effects preset turns it off.
- **Street crowds** (default: 3D; choices: 3D / Flat): The crowds in streets and squares, such as the Forum at night. 3D: real people stand where the game has flat cut-outs and crude folded figures. They are the game's own townspeople and legionaries, in the same clothes as the people in front of them; they shift their weight and look around, and are lit like everyone else, with ray tracing too. Only the picture changes: the game plays exactly as before. Costs some graphics card time in a full square. Flat: the crowd as the game draws it; the Original effects preset picks this.
- **Crowd in ray tracing** (default: Off): How the detailed crowd's spectators take part in ray tracing and path tracing (their shadows, bounce light and reflections). Full traces every spectator in their exact pose, rebuilt every frame: the most exact, and very heavy on the processor with a full arena. Instanced traces each spectator as the nearest of a few shared canned poses, placed like a copy: far faster, and only their shadows can be a beat behind their movement. Off leaves the crowd out of the rays. The crowd you see on screen is the same in all three.
- **Persistent bodies** (default: Off; choices: Off / Keep 8 / Keep 16 / Keep 32 / Keep 64 / Keep 128): Defeated enemies stay on the ground instead of fading away, up to this many (oldest go first; cleared when you leave the area). Only the picture changes: the game still removes them, so spawns, AI and saves are exactly as before. Native renderer only; held weapons stay with the body, blood and dropped weapons are not kept yet.

**Light and colour**

- **Tone mapping** (default: Off; choices: Off / Filmic (AgX) / ACES): A film-like response to light on the 3D: bright skies, fire and sun roll off smoothly instead of clipping to flat white, and colours keep their hue in highlights. Filmic (AgX) is soft and natural; ACES has more contrast and punch. Midtones keep the game's brightness; the HUD and text are left alone. Off shows the picture exactly as before. Needs the Vulkan or Direct3D 12 renderer.
- **Auto exposure** (default: Off): With tone mapping: the picture's brightness eases towards what the scene needs, like an eye or camera adjusting when you walk from a dark cell into the sun (about a second). Kept within limits, so the game's own lighting still sets the mood.
- **HDR** (default: Off; choices: Off / HDR10 (with the native window) / scRGB (with the native window)): HDR output for an HDR display (turn HDR on in Windows display settings): highlights go brighter than white, up to your display's peak. HDR10 suits most displays and works with frame generation; scRGB is the same picture in 16-bit. Takes effect once the game presents through its own Vulkan / Direct3D 12 window, which is being finished now; until then the picture stays SDR.
- **HDR brightness** (default: 200 nits): With HDR: how bright white menus, text and the game's normal brightness are, in nits. Raise it in a bright room, lower it in the dark. Highlights above that use the rest of your display's range.

**Atmosphere**

- **Fog and light shafts** (default: Off; choices: Off / Light / Medium / Heavy): Atmosphere on the 3D: haze that thickens with distance and hangs low near the ground, lit by the sky's colour and glowing around the sun, plus light shafts from bright sky around the sun. Light is a faint haze, Heavy a misty day. The game's own fog is kept. Needs the Vulkan or Direct3D 12 renderer.
- **Drifting mist** (default: Off; choices: Off / On): In the few places where the game has mist, it hangs in the world as slow drifting banks: thin around you, thicker with distance, lying low, with things standing in it. Elsewhere it does nothing. Separate from the game's own Mist under Game effects, which slides a flat pattern over the screen. Needs the Vulkan or Direct3D 12 renderer.
- **Sky** (default: Original; choices: Original / Modern): Modern replaces the painted skies: clouds with real depth that drift slowly by, a sun or moon where the light comes from, and stars at night. Every place keeps its own mood and time of day, and the hills and towns in front of the sky stay. The first time you see a sky its clouds are made in the background for a few seconds, then kept. Original is the game's painted sky. Needs the Vulkan or Direct3D 12 renderer.
- **Volumetric light** (default: Off; choices: Off / Light / Medium / Heavy): Sunlit fog that shadows fall through: light shafts from behind pillars, walls and people, haze that hangs near the ground. With ray tracing on the shadows in the fog are ray traced; otherwise they come from the screen. Light is subtle, Heavy a misty morning. Needs the Vulkan or Direct3D 12 renderer.
- **Cloud shadows** (default: Off; choices: Off / On): Slow-moving shadows of clouds drifting over the ground and walls outdoors, and the same clouds dimming the light in the fog. Needs the Vulkan or Direct3D 12 renderer.

**Camera**

- **Motion blur** (default: Off; choices: Off / Low / High): Modern motion blur on the 3D, like a film camera's shutter: every pixel blurs along its own motion, so turning the camera smears the world and a swinging sword, arm or running fighter blurs along its own path, while still things stay sharp. The blur is the same length at any frame rate (in-between frames at high fps included). Low is a short shutter, High a longer one. Camera cuts are never blurred. The HUD stays sharp. Off in the Original style. Separate from the game's own blur effect. Needs the Vulkan or Direct3D 12 renderer.
- **Depth of field** (default: Off; choices: Off / Low / High): A real lens's blur on the far distance: bright spots open into soft discs, and nearer things keep clean edges. It starts and ends where the game's designers set it for each area. Low is gentle; High is wider and also softens what is right in front of the camera. Your character, enemies near you and the HUD stay sharp. Separate from the game's own Depth of field under Effects. Needs the Vulkan or Direct3D 12 renderer.
- **Focus blur** (default: Off; choices: Off / On): In the places where the game focuses on one spot (parts of the villas and some scenes), what lies behind it goes softly out of focus, with the same lens blur as Depth of field. Elsewhere it does nothing. Separate from the game's own Focus blur under Game effects. Needs the Vulkan or Direct3D 12 renderer.
- **Lens glare** (default: Off; choices: Off / Low / High): Glare from a real lens: faint coloured ghosts mirrored across the screen and a soft halo from the brightest spots (sun, fire, bright sky). Separate from the game's own lens flare effect. Needs the Vulkan or Direct3D 12 renderer.
- **Chromatic aberration** (default: Off; choices: Off / Low / High): Colour fringes that grow towards the edges of the screen, as a real lens splits red and blue slightly. The middle of the screen stays sharp. Needs the Vulkan or Direct3D 12 renderer.
- **Vignette** (default: Off; choices: Off / Low / High): Corners slightly darker than the middle, as a real lens shades them, drawing the eye to the centre. Needs the Vulkan or Direct3D 12 renderer.

**World**

- **Textures** (default: Remastered; choices: Remastered / Original / Enhanced): Remastered draws every texture 4x sharper, upscaled on your PC by a model trained on game textures (for now made with the developer tool Enhance.bat, option 3). Enhanced is the first upscale (Real-ESRGAN), made by the launcher's Generate enhanced textures extra. Textures the chosen set lacks fall back to the next one. Original is the game's own; the Original effects preset sets it back.
- **Draw distance** (default: 2x; choices: 2x / 3x / 4x / Original / 1.5x): Keeps characters and objects in full detail further away, and draws models and level parts that the game would drop in the distance. 2x doubles every distance. Only the picture changes: the game, its AI and saves run exactly as before. Original uses the PS2's distances; the Original effects preset sets it back.
- **People in the distance** (default: Full detail; choices: Full detail / Original): Full detail keeps everyone in their detailed model however far away they stand. The PS2 swapped people for a simple version with about a third of the detail from 7 metres on, which shows on a sharp screen. Only the picture changes. Online, everyone uses the host's choice. Original is the PS2's swap (further away with Draw distance above Original); the Original effects preset sets it back.
- **Foliage wind and grass** (default: On; choices: On / Off): Trees, bushes and vines sway in a gusting breeze, and grass tufts grow out of the grass patches on the ground and sway with it. Only the picture changes: the game plays exactly as before. Native renderer only. Off draws the plants exactly as the game does; the Original effects preset turns it off.
- **Blood on the ground** (default: Keep 256; choices: Keep 256 / Keep 512 / Original (64) / Keep 128): How many pools of blood stay on floors and walls before the oldest fades. The PS2 game keeps 64. Only the picture changes, but fades come later, so later random rolls differ from the original. Original keeps the game exactly as it was.
- **Blood look** (default: Realistic; choices: Realistic / Original): Realistic: blood on the ground lies on the real surface (over bumps in the sand, down steps, on slopes) instead of flat squares floating over it, with rounded liquid edges. Fresh blood is wet and glossy dark red and catches the light; it dries to a matte brown over a few minutes. Original: the game's own flat splats. Only the picture changes. Needs the Vulkan or Direct3D 12 renderer.
- **Smoke look** (default: Realistic; choices: Realistic / Original): Realistic: the smoke over fires is a soft cloud with depth. It glows orange near the flames, darkens as it rises, takes the light of the sun or moon, and fades softly where it meets walls, the ground and people. Original: the game's own flat puffs. The flames stay the same. Only the picture changes. Needs the Vulkan or Direct3D 12 renderer.
- **Footprints in sand** (default: Off; choices: Off / On): Feet press prints into sand as people walk and run, and a body that falls leaves its outline. Prints fade after about a minute and a half. Only the picture changes; the game is the same. Needs the Vulkan or Direct3D 12 renderer.
- **Dust** (default: Off; choices: Off / On): Puffs of dust kicked up by running steps, hard landings and falls, in the colour of the ground and lit by the sun. Only the picture changes. Needs the Vulkan or Direct3D 12 renderer.
- **Wet surfaces** (default: Off; choices: Off / Damp / Puddles / Rain): Wet ground: Damp makes stone, marble and sand darker and glossy, Puddles adds standing water that mirrors the scene and the sky, Rain adds ripples on top. Reflections come from the screen (and ray tracing, when on). Needs the Vulkan or Direct3D 12 renderer.

**Effects**

- **Preset** (default: Clean; choices: Clean / Original / Modern / Remake): Sets every effect at once. Clean: all off. Original: as the game drew them. Modern: sharp new versions where there are some. Remake: the Full Remake's look, none of the game's old full-screen filters (the remake's own tone mapping, glare, fog and motion blur replace them), only heat shimmer kept.
- **Afterimage trail** (default: Off; choices: Off / Modern (coming) / Original): The faint ghost that trails behind moving characters. Off gives a sharp picture in motion.
- **Strength**: How strong afterimage trail is: 100% is the game's own, 0% none, 200% double.
- **Glow** (default: Off; choices: Off / Modern / Original): The soft glow streaked around bright lights and skies (the game's directional glow).
- **Strength**: How strong glow is: 100% is the game's own, 0% none, 200% double.
- **Depth fog** (default: Off; choices: Off / Modern (coming) / Original): The coloured fog that fades distant parts of a place.
- **Strength**: How strong depth fog is: 100% is the game's own, 0% none, 200% double.
- **Depth of field** (default: Off; choices: Off / Modern (coming) / Original): The blur on things far from (or very near) the camera.
- **Strength**: How strong depth of field is: 100% is the game's own, 0% none, 200% double.
- **Edge smoothing** (default: Off; choices: Off / Modern / Original): The PS2's edge anti-aliasing. Softens the whole picture and leaves faint lines at high resolution.
- **Strength**: How strong edge smoothing is: 100% is the game's own, 0% none, 200% double.
- **Film grain** (default: Off; choices: Off / Modern / Original): The fine moving noise laid over the picture. Modern is a film-like grain of the same size on every screen; Original is the PS2's repeating tile.
- **Strength**: How strong film grain is: 100% is the game's own, 0% none, 200% double.
- **Colour grading** (default: Off; choices: Off / Modern / Original): The game's colour tint. Off shows the colours untouched.
- **Strength**: How strong colour grading is: 100% is the game's own, 0% none, 200% double.
- **Haze** (default: Off; choices: Off / Modern (coming) / Original): The sand haze, dust and fog over the arenas and other outdoor places.
- **Strength**: How strong haze is: 100% is the game's own, 0% none, 200% double.
- **Light rays** (default: Off; choices: Off / Modern (coming) / Original): The sun's shafts of light over the sky.
- **Strength**: How strong light rays is: 100% is the game's own, 0% none, 200% double.
- **Lens flare** (default: Off; choices: Off / Modern (coming) / Original): The coloured rings and hexagons when looking towards the sun.
- **Strength**: How strong lens flare is: 100% is the game's own, 0% none, 200% double.

**Game effects**

- **Focus blur** (default: Off; choices: Off / On): The blur around the edges that pulls your eye to one spot, in some scenes and places.
- **Heat shimmer** (default: Off; choices: Off / On): The wavy shimmer over fires and hot air.
- **Glare** (default: Off; choices: Off / On): The bright streaks and star points around lights and shiny surfaces.
- **Bright glow** (default: Off; choices: Off / On): The strong glow some places put around their brightest parts.
- **Mist** (default: Off; choices: Off / On): The drifting mist laid over the picture in some places.
- **Gamma curve** (default: Off; choices: Off / On): The brightness curve some places apply to the picture.

### Audio tab

**Output**

- **Output device** (default: Automatic; choices: Automatic / System default): Automatic uses your system's default output but never a controller's speaker or headset jack, so plugging in a pad does not move the sound. Playing on: nothing (no device found).

**Volume**

- **Master volume**: Everything the game plays.
- **Music**: The music.
- **Sound effects**: Hits, footsteps, weapons, the crowd and other effects.
- **Voices and ambience**: Spoken lines and the arena's streamed ambience.
- **Movies**: Sound of the full-motion movies.

**3D audio**

- **3D audio** (default: Off (original stereo); choices: Off (original stereo) / HRTF (headphones) / Speakers (stereo pan)): Places effects around you where the game puts them: HRTF is binaural, for headphones (sounds to your left, right, above, behind); Speakers is a plain left/right pan. Music, speech, movies and effects without a position stay exactly as they were. Off is the original stereo mix, bit for bit.
- **Smooth sound** (default: On; choices: On / Off): Resamples sound effects and speech to 48 kHz with a smooth cubic curve instead of a straight-line blend: less grain and hiss on the game's low-rate sounds. Off: the plain blend.

**Controller speaker**

- **Arena crowd** (default: Off; choices: Off / Crowd on controller / Crowd on both): Plays the arena crowd's cheers and boos from the DualSense's own speaker (or headphones plugged into it), Astro Bot style: on the controller only, or on both. Needs the DualSense on USB; over Bluetooth the crowd stays on your speakers. Only what you hear changes.
- **Controller speaker volume**: How loud the controller speaker plays.

### Keyboard tab

**Character**

- **Controls for** (default: Agrippa; choices: Agrippa / Octavianus (as Agrippa) / Chariot (as Agrippa)): Each character has their own buttons; in the game they switch by themselves. Left / right to see and change another's. Square + Cross: get attention.

**Mouse**

- **Camera** (default: Orbit; choices: Orbit / First person / Original): Orbit lets the mouse swing the camera freely around your fighter. First person puts the camera at your fighter's eyes with the body, arms, weapon and shield still there (works in VR too). Original keeps the game's own follow camera.
- **Mouse camera** (default: Direct; choices: Direct / Like a stick): Direct turns the camera by how far the mouse moves, as in PC games. Like a stick drives the right stick.
- **Mouse sensitivity**: How fast the mouse turns the camera (click in the game to use the mouse).
- **Invert mouse look** (default: Off; choices: Off / On): Moving the mouse up looks down.

**Movement and camera**

- **Move forward**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Move back**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Move left**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Move right**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Walk (hold)**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Camera up**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Camera down**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Camera left**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Camera right**: Enter or click to change; Delete clears. A key used elsewhere moves here.

**Buttons**

- **Main weapon attack**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Search / pick up**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Sub-weapon attack**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Throw weapon / back**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Guard**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Lock-on**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Crouch**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **First-person view**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Unused**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Centre camera**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Pause**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Map**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Drop helmet**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Peek: look down**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Drop sub-weapon**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Drop main weapon**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Switch lock-on target**: Enter or click to change; Delete clears. A key used elsewhere moves here.
- **Travel map (in the hub)**: Enter or click to change; Delete clears. A key used elsewhere moves here.

**Lock-on and crouch**

- **Lock-on** (default: Hold; choices: Hold / Toggle): Hold: lock on while the lock-on button is held. Toggle: press once to lock on, again to let go.
- **Lock-on marker** (default: PC marker; choices: PC marker / Off): A marker over the enemy you are locked on to: the PC one, the game's own icon, or both.
- **Lock-on marker size** (default: Small; choices: Small / Medium / Large): How big the PC lock-on wreath is: Small, Medium or Large (the first size it had).
- **Enemy health on marker** (default: Bar; choices: Bar / Ring / Off): The locked-on enemy's health on the wreath: Bar (a bar the ribbon is tied over), Ring (a ring inside the wreath, filling up from the ribbon) or Off. Health just lost shows pale for a moment.
- **Crouch** (default: Hold; choices: Hold / Toggle): Hold: crouch while the crouch button is held. Toggle: press once to crouch, again to stand up.

**Layout**

- **Keyboard and mouse layout** (default: Modern; choices: Modern / FPS-style): A whole layout for keyboard and mouse. Changing any single key makes it Custom.
- **Default keys**: Put every key, mouse button and mouse setting back to the default.

### Controller tab

**Character**

- **Controls for** (default: Agrippa; choices: Agrippa / Octavianus (as Agrippa) / Chariot (as Agrippa)): Each character has their own buttons; in the game they switch by themselves. Left / right to see and change another's. Square + Cross: get attention.

**Camera**

- **Camera up / down**: Reverse flips the camera's up / down on the right stick and the mouse (the game's own setting).
- **Camera left / right**: Reverse flips the camera's left / right on the right stick and the mouse (the game's own setting).
- **Auto camera**: On: the camera swings behind you by itself as you move (the game's own setting). The orbit camera on the Keyboard page never does.

**Lock-on and crouch**

- **Lock-on** (default: Hold; choices: Hold / Toggle): Hold: lock on while the lock-on button is held. Toggle: press once to lock on, again to let go.
- **Auto lock**: On: the game locks on to the nearest enemy by itself (the game's own setting).
- **Lock-on marker** (default: PC marker; choices: PC marker / Off): A marker over the enemy you are locked on to: the PC one, the game's own icon, or both.
- **Lock-on marker size** (default: Small; choices: Small / Medium / Large): How big the PC lock-on wreath is: Small, Medium or Large (the first size it had).
- **Enemy health on marker** (default: Bar; choices: Bar / Ring / Off): The locked-on enemy's health on the wreath: Bar (a bar the ribbon is tied over), Ring (a ring inside the wreath, filling up from the ribbon) or Off. Health just lost shows pale for a moment.
- **Crouch** (default: Hold; choices: Hold / Toggle): Hold: crouch while the crouch button is held. Toggle: press once to crouch, again to stand up.

**Local co-op**

- **Second player** (default: Off; choices: Off / Press Start to join): A second controller joins as player 2 when you press its Start (Options), right in the fight. Made for arena fights; story levels are experimental. Off plays exactly as the original.
- **Co-op on the title menu** (default: On; choices: On / Off): Adds a Co-op line under the title's own menu: Story Together, Survive Together (endless arena waves) and Fight Each Other. Off shows the original title.
- **Co-op camera** (default: Shared; choices: Shared / Split screen): Shared: one camera frames all players (the original game's camera, moved to their middle). Split screen: every local player gets their own part of the screen, side by side for 2 players and quarters for 3 or 4, each following the game's camera from where that player stands. Online play always uses its own screen per PC.
- **Co-op kills after each level** (default: On; choices: On / Off): In a co-op run, a card at the end of every level shows each player's kills (and the run's total).
- **Co-op armour colours** (default: On; choices: On / Original): Each co-op player's armour in the colour they pick on the co-op seat screen (Up / Down there). Original keeps everyone in the game's own colours.
- **Co-op name tags** (default: On; choices: On / Off): P1..P4 floating over each co-op player, in their colour, so you can tell who is who.

**Online co-op**

- **Host an online game** (default: Start): Opens your game to a friend on another PC: they join as player 2, wherever you are (title or mid-story). Friends on the internet need your internet address and the port open on your router (TCP and UDP). Experimental.
- **Host's address** (default: Enter to type): The host's address: an IP like 203.0.113.5 (or 192.168.1.20 at home), with :port if it is not the one below. Enter to type it.
- **Join that game** (default: Join): Joins the host's game as player 2. Your own game is kept and comes back when you leave; nothing is saved to your PC while in theirs.
- **Your name** (default: Player): Shown to the other player (and in chat). Enter to type it.
- **Port** (default: 7777; choices: 7777, 7778, 7779 ... 7817): The port a host opens (and a friend joins on, unless the address says another). Left / right, or Enter to type it.
- **Open port on router** (default: Automatic (UPnP); choices: Automatic (UPnP) / Off): While you are in an online lobby or game, ask your router to open the port by itself (UPnP), and close it again when you leave. Off: forward the port yourself (TCP and UDP).
- **Leave the online game** (default: Leave): Leaves the online game (or stops hosting). A friend goes back to their own game.

**Layout**

- **Controller layout** (default: Original; choices: Original / Modern / Claw grip / Action / FPS-style): A whole button layout for the controller. Changing any single button makes it Custom.
- **Keyboard and mouse layout** (default: Modern; choices: Modern / FPS-style): A whole layout for keyboard and mouse. Changing any single key makes it Custom.

**Sticks**

- **Left stick dead zone** (default: 15%; choices: 15%, 16%, 17% ... 55%): How far the stick moves before it counts.
- **Left stick full tilt at** (default: 95%; choices: 95% / 96% / 97% / 98% / 99% / 100%): How far the stick goes before it reads fully pushed.
- **Left stick dead zone shape** (default: Radial; choices: Radial / Axial): Radial is smooth in every direction; axial makes straight lines easier.
- **Left stick response** (default: Linear; choices: Linear / Smooth / Precise / Aggressive / Custom (1.70)): Linear follows the stick; Smooth and Precise give finer control near the centre; Aggressive moves sooner.
- **Left stick anti-dead zone** (default: 0%; choices: 0%, 1%, 2% ... 40%): The smallest output once the stick counts, to skip past the game's own dead zone.
- **Right stick dead zone** (default: 15%; choices: 15%, 16%, 17% ... 55%): How far the stick moves before it counts.
- **Right stick full tilt at** (default: 95%; choices: 95% / 96% / 97% / 98% / 99% / 100%): How far the stick goes before it reads fully pushed.
- **Right stick dead zone shape** (default: Radial; choices: Radial / Axial): Radial is smooth in every direction; axial makes straight lines easier.
- **Right stick response** (default: Linear; choices: Linear / Smooth / Precise / Aggressive / Custom (1.70)): How the camera speed follows the stick.
- **Right stick anti-dead zone** (default: 0%; choices: 0%, 1%, 2% ... 40%): The smallest output once the stick counts.

**Triggers and buttons**

- **L2 press point** (default: 25%; choices: 25%, 26%, 27% ... 65%): How far the left trigger goes before it counts as pressed.
- **R2 press point** (default: 25%; choices: 25%, 26%, 27% ... 65%): How far the right trigger goes before it counts as pressed.
- **Analog pressure** (default: Off; choices: Off / On): Pass trigger pressure to the game like the PS2's pressure-sensitive buttons. The game never reads it, so you will not feel a difference.
- **Hold to mash (assist)** (default: Off; choices: Off / On): Holding a face button repeats it. Changes the game's timing.

**Vibration and haptics**

- **Vibration strength** (default: 100%; choices: 100%, 101%, 102% ... 140%): The game's own rumble. 100% is as the game asks.
- **Adaptive triggers** (default: On; choices: On / Off): DualSense: resistance on the triggers by what they do (weapon, guard, lock-on), heavier for heavier weapons, and the attack trigger pushes back against your finger when a hit lands.
- **Trigger effect strength** (default: 70%; choices: 70%, 71%, 72% ... 100%): How strong the adaptive and impulse trigger effects are.
- **Impulse triggers** (default: On; choices: On / Off): Xbox One and Series controllers: the triggers kick when you hit or block.
- **HD haptics** (default: On; choices: On / Off): DualSense on a USB cable: textured haptics per weapon and hit instead of plain rumble.
- **Footstep haptics** (default: On; choices: On / Off): Feel every step, different on sand, stone, grass and leaves, water and wood. Best on a DualSense over USB; other controllers get a light tap.
- **Footstep strength** (default: 70%; choices: 70%, 71%, 72% ... 100%): How strong the footsteps feel.
- **Lightbar** (default: Health; choices: Health / Off / Gold): DualSense and DualShock 4 lightbar colour.

**Gyro aim**

- **Gyro aim** (default: Off; choices: Off / On / While touching the touchpad / Paused while touching the touchpad): Turn the camera by turning the controller (DualSense and DualShock 4).
- **Gyro sensitivity** (default: 2.0x; choices: 2.0x, 2.1x, 2.2x ... 6.0x): Camera degrees for each degree you turn the controller.
- **Gyro vertical sensitivity** (default: 1.0x; choices: 1.0x / 1.1x / 1.2x / 1.3x / 1.4x / 1.5x / 1.6x / 1.7x / 1.8x / 1.9x / 2.0x): Up and down speed compared with left and right.
- **Invert gyro left / right** (default: Off; choices: Off / On)
- **Invert gyro up / down** (default: Off; choices: Off / On)
- **Gyro turn axis** (default: Player space; choices: Player space / Local): Player space turns around gravity, so it works however you hold the controller. Local uses the controller's own axis.
- **Gyro smoothing** (default: 6; choices: 6, 7, 8 ... 20): Smooths only very slow motion, so fine aiming is steady and fast turns have no lag.

**Buttons**

- **Main weapon attack**: Select, then press a button. Two buttons trade places when you reuse one.
- **Search / pick up**: Select, then press a button. Two buttons trade places when you reuse one.
- **Sub-weapon attack**: Select, then press a button. Two buttons trade places when you reuse one.
- **Throw weapon / back**: Select, then press a button. Two buttons trade places when you reuse one.
- **Guard**: Select, then press a button. Two buttons trade places when you reuse one.
- **Lock-on**: Select, then press a button. Two buttons trade places when you reuse one.
- **Crouch**: Select, then press a button. Two buttons trade places when you reuse one.
- **First-person view**: Select, then press a button. Two buttons trade places when you reuse one.
- **Unused**: Select, then press a button. Two buttons trade places when you reuse one.
- **Centre camera**: Select, then press a button. Two buttons trade places when you reuse one.
- **Pause**: Select, then press a button. Two buttons trade places when you reuse one.
- **Map**: Select, then press a button. Two buttons trade places when you reuse one.
- **Drop helmet**: Select, then press a button. Two buttons trade places when you reuse one.
- **Peek: look down**: Select, then press a button. Two buttons trade places when you reuse one.
- **Drop sub-weapon**: Select, then press a button. Two buttons trade places when you reuse one.
- **Drop main weapon**: Select, then press a button. Two buttons trade places when you reuse one.
- **Default controller**: Put every controller button and stick setting back to the default.

### Extras tab

**Comfort and accessibility**

- **Screen shake** (default: 100% (original)): How much the picture shakes on big hits, falls and gates. 100% is the original game; 0% turns the shake off. Only the picture moves less: the game plays the same.
- **Colour filter** (default: Off; choices: Off / Red-weak (protanopia) / Green-weak (deuteranopia) / Blue-weak (tritanopia) / Greyscale): Shifts colours so they are easier to tell apart with colour blindness (red-weak, green-weak or blue-weak), HUD included. Off is the original picture.
- **Colour filter strength** (default: 100%): How strongly the colour filter shifts colours.
- **When the game is in the background** (default: Keep playing; choices: Keep playing / Mute / Pause and mute): What happens when you switch to another window: keep playing (the original behaviour), mute the sound, or pause the game and mute it until you come back.
- **HUD size** (default: 100%; choices: 100% / 105% / 110% / 115% / 120% / 125% / 130% / 135% / 140% / 145% / 150%): Makes the health bars, crowd meter and other HUD pieces smaller or bigger around their corners. 100% is the original size. Pieces in the middle (text boxes, menus) keep their size. Works with widescreen on (F1 > Display).

**HUD and crosshair**

- **Hudless mode** (default: Off; choices: Off / On): Hides the health bars, crowd meter, weapon and other HUD while you play, for a clean, cinematic picture. Menus and the pause screen still show. Needs F1 > Display > HUD and menus: Native (the HUD on its own layer). Off is the original game.
- **Crosshair** (default: Off; choices: Off / Dot / Cross / Circle): Draws a small crosshair in the middle of the screen while you play (not in menus or photo mode), handy for aiming the bow and spears. Off is the original game.
- **Crosshair colour** (default: White; choices: White / Green / Red / Yellow / Cyan): The crosshair's colour (it always has a thin dark edge so it shows on bright sand).
- **Crosshair size** (default: Medium; choices: Medium / Large / Small): How big the crosshair is (it scales with the window).

**Combat**

- **Parry** (default: Off; choices: Off / Generous / Normal / Strict): Press guard just as a blow lands to parry it: the blow is knocked back and the attacker staggers, open to your counter, and your weapon or shield takes no wear. Heavy blows that would break your guard are knocked back too; unblockable attacks still get through. Holding guard is the normal block. Generous gives 0.2 s, Normal 0.13 s, Strict 0.08 s; pressing again too soon after a miss does nothing (no mashing). Off is the original game.

**Photo mode**

- **Open photo mode (P)** (default: Open): Freezes the game and lets you fly the camera around to take pictures. Mouse or right stick: look; WASD / left stick: move; Q / E or triggers: down / up; Shift: faster; 1-5: looks; H: HUD; Enter, Print Screen or Cross / A: take the picture; Esc, P or Circle / B: back to the game. A free camera needs the PC 3D renderer; otherwise the picture is frozen as the game drew it.
- **Hide the HUD in photo mode** (default: On; choices: On / Off): Leaves the health bars and other HUD out of photos (when the HUD has its own layer: native HUD on).
- **Photo look** (default: Natural; choices: Natural / Vivid / Noir / Faded / Warm): The colour look photo mode starts with (1-5 in photo mode change it).
- **Print Screen saves a screenshot** (default: On; choices: On / Off): Print Screen saves the picture as a PNG in the screenshots folder beside the game, at any time.
- **Screenshots folder** (default: Open): Opens the folder screenshots and photos go to.

**Achievements and stats**

- **Achievement pop-ups** (default: On; choices: On / Off): A short note in the corner when you earn an achievement. Achievements and stats are kept on this PC (achievements.ini beside the game) and never change the game.
- **Time played** (default: 0 h 00 min): Lifetime total on this PC (achievements.ini beside the game).
- **Enemies defeated** (default: 0): Lifetime total on this PC (achievements.ini beside the game).
- **Salvos earned** (default: 0): Lifetime total on this PC (achievements.ini beside the game).
- **Damage taken** (default: 0): Lifetime total on this PC (achievements.ini beside the game).
- **Missions finished** (default: 0): Lifetime total on this PC (achievements.ini beside the game).
- **Falls in battle** (default: 0): Lifetime total on this PC (achievements.ini beside the game).
- **Food eaten** (default: 0): Lifetime total on this PC (achievements.ini beside the game).
- **Birds brought down** (default: 0): Lifetime total on this PC (achievements.ini beside the game).
- **Photos taken** (default: 0): Lifetime total on this PC (achievements.ini beside the game).

**Achievements**

- **First Blood** (default: 0 / 1): Defeat your first enemy.
- **Gladiator** (default: 0 / 100): Defeat 100 enemies.
- **Champion of the Colosseum** (default: 0 / 500): Defeat 500 enemies.
- **Legend of Rome** (default: 0 / 2000): Defeat 2,000 enemies.
- **Crowd Pleaser** (default: 0 / 10000): Earn 10,000 Salvos.
- **Darling of the Mob** (default: 0 / 100000): Earn 100,000 Salvos.
- **Augury** (default: 0 / 10): Bring down 10 birds.
- **Feast** (default: 0 / 25): Eat 25 pieces of food.
- **Victor** (default: 0 / 1): Finish a mission.
- **Veteran** (default: 0 / 10): Finish 10 missions.
- **Campaigner** (default: 0 / 40): Finish 40 missions.
- **Nightmare of Rome** (default: 0 / 1): Finish a mission on Nightmare or harder.
- **Thumbs Down** (default: 0 / 1): Fall in battle.
- **Painter of Battles** (default: 0 / 1): Take a picture in photo mode.
- **Marathon** (default: 0 / 10): Play for 10 hours.

**Chapter select**

- **Keep chapter checkpoints** (default: On; choices: On / Off): When a chapter begins the game keeps a checkpoint of it (in the snapshots\chapters folder) and unlocks it in the chapter select for the difficulty you are playing and every easier one. Off: no checkpoints are kept and nothing new unlocks (the ones you have stay). The game itself plays the same either way.
- **Chapter** (default: No chapters reached yet): Any chapter you have reached on this PC. Playing one puts you back at that chapter's start, with the weapons and progress you had then.
- **Difficulty** (default: -): The difficulty to replay the chapter on. A chapter opens on the difficulty you reached it on and every easier one: reach it on Hard and it replays on Story, Easy, Normal or Hard. As saved: a checkpoint kept before unlocks existed, played on the difficulty inside it (reach the chapter again to open the others). Enemies already standing when the checkpoint was kept keep their old strength; everything after follows the new difficulty.
- **Play this chapter** (default: Start): Plays the chosen chapter from its start. The run you are in is left as it was saved, and the next save of the replayed chapter goes to a new save file, so it never overwrites the playthrough it came from.

**Extra modes**

- **Tutorial boxes in arena modes** (default: Off; choices: Off / On): The first arena's how-to-play boxes (attack, pick up weapons, throw...) that the story shows in its first fight. Off (default): Endless Arena, Survive Together and the other wave modes start without them. On: they show as in the story. The story itself always shows them (the game's own Tutorial messages option still applies there).
- **Endless Arena on the title** (default: On; choices: On / Off): Adds Endless Arena to the title menu's More Modes screen: you alone in the first arena against waves of gladiators that never end, one more each wave, until you fall. Your best wave is kept. Off: the entry is gone (the co-op modes stay under their own F1 switch).
- **Weekly Challenge on the title** (default: On; choices: On / Off): Adds Weekly Challenge to the title menu's More Modes screen: one set fight a week, on your own. Which arena, who you face, what you carry and the special rule come from the date, so everyone has the same fight, always on Normal, and a new one starts every Monday. One life a try, as many tries as you like. Your best score and medal are kept on this PC; nothing is sent anywhere. Off: the entry is gone and the game is untouched.
- **Chapter select on the title** (default: On; choices: On / Off): Adds Chapter Select to the title menu's More Modes screen, the same list and difficulty choice as the rows above. Off: only here in F1.
- **Boss Rush on the title** (default: On; choices: On / Off): Adds Boss Rush to the title menu's More Modes screen: you alone against every boss of the story in a row, from Barca to Antonius, against the clock. You start each fight with full life; fall and you face the same boss again while your total keeps counting. Loads and the pause menu do not count. Your best times are kept for each difficulty. Off: the entry is gone and the game is untouched.
- **Gladiator's Trial on the title** (default: On; choices: On / Off): Adds Gladiator's Trial to the title menu's More Modes screen: endless arena waves, alone or with up to 3 friends (here or online), and after each cleared wave every player picks one of three abilities (Flaming Blade, Triple Shot, Iron Skin and more), with a rare pick every 5th. Your best wave is kept. Off: the entry is gone and the game is untouched.
- **Arena Maker on the title** (default: On; choices: On / Off): Adds Arena Maker to the title menu's More Modes screen: pick one of the game's arenas, put in fighters, weapons, crates and catapults, set the waves, the weather and how it is won, try it at once, and play it alone or with up to 3 friends. Arenas are small files in the arenas folder that you can share. Off: the entry is gone and the game is untouched.
- **Team Fights on the title** (default: On; choices: On / Off): Adds Team Fights to the title menu's More Modes screen: Red against Blue in one of the game's arenas. 1 to 4 players each pick a side, computer gladiators fill the empty places (1 to 6 fighters a side), and the first team to win 3 rounds takes the match. Off: the entry is gone and the game is untouched.
- **Wave runs move between arenas** (default: On; choices: On / Off): Endless Arena, Survive Together and Gladiator's Trial: every 3 cleared waves the fight moves on to another of the game's arenas, in a new shuffled order each run, and that arena's own opening fight is the next wave. Off: the whole run stays in the first arena.
- **Wave runs have weather** (default: On; choices: On / Off): Wave runs roll the weather for each arena: clear, rain or snow. Rain makes the sand slippery (your steps slide on a little), snow slows every step. Drawn falling over the arena by the PC renderer. Off: always clear.
- **Wave modifiers** (default: On; choices: On / Off): From wave 3 each wave can bring a twist, more of them the longer you last: twice the gladiators, glass bones (every hit hurts more), gifts from the stands (weapons thrown in), brittle steel, burning blades (every blow sets fire) or starting at half life. Shown under the wave number. Off: plain waves.

**Benchmark**

- **Run the benchmark** (default: Run): Plays 30 seconds from your quick save (F5) with no input, the same every time, and reports the average frame rate and the 1% lows, to compare settings. The game goes back to where it was afterwards.
- **Last result** (default: Not run yet): The latest benchmark result (all results are in benchmarks.txt beside the game).

**VR headset**

- **VR (restart the game)** (default: Auto (when SteamVR is running); choices: Auto (when SteamVR is running) / Off / On (SteamVR / OpenXR)): Auto (default) starts VR by itself when SteamVR (or another VR runtime) is already running with a headset when the game starts, and plays flat otherwise (it never starts SteamVR for you). On always tries VR. Plays in a VR headset through SteamVR (or any OpenXR runtime): the game in 3D with your head moving the camera, the HUD on a panel in front of you, and menus and movies on a big screen. Start SteamVR and turn the headset on first; the window keeps showing the game. Needs the PC 3D renderer (F1 > Display > 3D renderer: PC); scenes it cannot draw again yet show on the big screen. Off is the original game. Takes effect when the game starts again.
- **VR world scale** (default: Life size; choices: Life size / You are bigger / You are smaller): How big the world feels: life size, or as if you were bigger or smaller (how far the view moves when you move your head).
- **VR follows the camera's tilt** (default: Off; choices: Off / On): Off (comfortable): the view stays level and only your head tilts it. On: the game camera's own up and down tilt is kept as well.
- **VR foveated rendering** (default: Eye-tracked; choices: Eye-tracked / Fixed (centre) / Off): Draws the whole view at a lower resolution and a sharp inset where you look, so the GPU does less work. Eye-tracked follows your eyes when the headset tracks them (Steam Frame) and stays in the middle otherwise; Fixed always keeps the sharp part in the middle. Off draws everything at full resolution.
- **VR turning** (default: Smooth; choices: Smooth / Snap 30° / Snap 45°): How the right stick turns you in VR: smoothly, or in quick 30 or 45 degree steps (more comfortable if smooth turning makes you queasy). Needs the Orbit or First person camera.
- **VR motion gestures** (default: On; choices: On / Off): On: raise your left hand in front of you to guard (shield up), swing your right hand to attack, swing either hand while guarding to parry (Parry row sets the timing; Off = no parry). Off: buttons only. Buttons: right trigger attack, right grip pick up, A sub-weapon, B throw, left grip guard, left trigger lock-on, left stick move, right stick turn.
- **VR physical sword** (default: On; choices: On / Off): On: your sword and arms follow your real hands, and a blow lands where the blade actually touches, as hard as you swing it (a slow swing does about half the damage, a fast one up to 1.6 times). Swinging no longer plays an attack animation; the trigger still does the game's own attacks, and their blade follows your hand too. Each swing hits each enemy once. Off: the original attack animations (with VR motion gestures on, a swing plays one).
- **VR body** (default: Hands only; choices: Hands only / Full body): Hands only: like most VR games, your body is hidden and only your hands (with your sword and shield) are shown, exactly where your controllers are. Full body: Agrippa's whole body stays, and his arms reach for your hands as far as they can. Your shadow follows what is shown.
- **VR grab and throw** (default: On; choices: On / Off): On: squeeze a grip near a loose weapon, shield, helmet or body part lying around to pick it up in that hand, and let go mid-swing to throw it; it flies, bounces and lands where it falls. Just for fun: thrown things do no damage yet. Off: the original (pick things up with the button).
- **Recentre the view (Home)** (default: Recentre): Makes the way you face now the game camera's forward, at the height your head is now. The Home key does the same while you play.

### Advanced tab

**Loading**

- **Seamless area travel** (default: On; choices: On / Off): Going from one area to the next keeps the picture on screen until the new area is ready: no wipe, no black Now Loading screen, no fade. The game runs exactly the same steps, just without showing or waiting for them. Off shows the original wipe and loading screen (Fast area transitions still shortens the wait).
- **Screen fades** (default: Instant; choices: Instant / Original): Instant: the black fades and wipes between screens (title, menus, options, areas) finish at once, and where the screen would sit black the last picture stays instead. Screens move on sooner. Original: the PS2's fades and wipes.
- **Fast area transitions** (default: On; choices: On / Off): Skips the black screen between areas: the PS2 kept it up about two seconds while the music faded out. The game runs exactly the same ticks, just without waiting. Off keeps the original pause.
- **Fast loading (decompression)** (default: On; choices: On / Off): Unpacks the game's data at PC speed instead of running the PS2 routine step by step: the same data, loads about ten times quicker. Off loads at the original speed.
- **Skip warning and logo** (default: On; choices: On / Off): At start, goes past the content warning and the Capcom logo. Off shows them as the PS2 did. From the next start.
- **Loading and saving messages** (default: Hidden; choices: Hidden / Shown): Hidden: loading a save, the start-up save check and saving go by with no "Do not close the game or switch off your PC" boxes. Shown: those boxes appear, as on the PS2. Errors and questions always show.

**Cutscenes and saves**

- **Skip cutscenes** (default: Every scene; choices: Every scene / Original rules): Every scene: hold Start or Esc to skip any cutscene. Original: only where the game allows.
- **More than 10 saves** (default: On; choices: On / Off): The PS2 game keeps ten saves. On: when a new game finds all ten used, the save played longest ago moves to the shelf folder and Load Game lists the shelf too (loading one swaps it back in). Off: the game asks which save to overwrite, as on the PS2.

**Menus and screens**

- **Menu buttons** (default: New; choices: New / Old (original)): Every game menu and prompt: New = A confirms, B goes back. Old = the original (A or B confirms, Y goes back). These pages: A select, B back, LB / RB tabs.
- **Game's Options screen** (default: These settings; choices: These settings / Original): Options in the title and pause menus: open these settings (their Game page) or the original Options screen.
- **Menus and HUD** (default: True shape; choices: True shape / Stretched): True shape keeps the HUD, menus and movies as the game drew them, with bars beside 4:3 screens. Stretched fills the screen.
- **Menu screens** (default: 16:9 pictures; choices: 16:9 pictures / Fill screen / Original 4:3): 16:9 pictures draws the title, menus, briefings and other 2D screens from 16:9 versions of their pictures (wide-art folder, or a mod's), so they fill the screen like the game; screens without one use Fill screen. Fill screen keeps them their shape in the middle with the sides carrying on their edges softly. Original 4:3 shows black bars at the sides.
- **Title screen** (default: Modern 16:9; choices: Modern 16:9 / Original): Modern 16:9 draws the title screen at your screen's resolution: the picture fills a wide screen from the first frame, "Shadow of Rome" is drawn as sharp metal letters, and the menu lines are spaced so they never overlap. Original shows the game's own title (its 4:3 picture and sprite menu).
- **Pause menu** (default: Modern; choices: Modern / Original): Modern draws the pause menu at your screen's resolution, in the same style as these settings. Every line does what it always did. Original shows the game's own menu.
- **Movies** (default: HD; choices: HD / Original): HD plays the upscaled movies the launcher's Upscale movies extra made (the original where a movie has none yet). Original plays the game's own movies, decoded straight to the graphics card and drawn smoothly at your resolution.
- **Text** (default: Crisp; choices: Crisp / Original): Crisp redraws the game's text with a sharp font at any size, in messages, on the HUD and in the game's pictures. F8 also switches.
- **Button icons** (default: Your device; choices: Your device / Original PS2): Your device shows sharp icons for what you are playing with: PlayStation, Xbox or Nintendo buttons, or your keys and mouse. Original PS2 shows the game's own button pictures whatever you play with.
- **Item pictures** (default: Sharp; choices: Sharp / Original PS2): Sharp gives the small pictures on the HUD clean edges: the weapons, shields, food and other things you hold, and with the Modern HUD style the coin (drawn anew) and Octavianus's item box. The pictures stay the same. Original PS2 shows the game's own, or your texture set's.
- **Message wording** (default: Your device; choices: Your device / Original PS2): Your device makes tutorials and hints name the keys or controller buttons you are playing with (the RB button, the G key), and puts a few spelling slips in the English text right. Original PS2 keeps the game's own words. English only.
- **HUD style** (default: Modern; choices: Modern / Exact): Modern draws the arena's crowd meter in code, sharp at any size: it shows the crowd's true excitement (the game's own bar jitters a few pixels every frame), moves smoothly, glows as the crowd nears its peak, pulses when it is full and rolls the salvo total up with a +N for each new salvo. Exact keeps the game's own HUD pictures.

**Game speed**

- **Game speed (PAL/NTSC)** (default: 60 Hz (NTSC); choices: 60 Hz (NTSC) / 50 Hz (PAL)): The game's own speed, not your screen's refresh rate: 60 Hz is the smooth mode, 50 Hz the original European speed. From the next start. Frames shown a second follow Frame rate cap, VSync and In-between frames.
- **Delta time** (default: On; choices: On / Off): Below 60 fps the game keeps its real speed: it runs every 60 Hz step it owes, so gravity, timers, AI and the camera all behave exactly as at 60. Off: the game slows down instead, as on the PS2. Above 60 fps, see In-between frames.

**Renderer**

- **Renderer** (default: Native; choices: Native / PS2 path): Native: the new PC renderer draws characters, levels, effects, HUD and movies. PS2 path: everything through the PS2 graphics translation. From the next start.
- **Graphics API** (default: Automatic; choices: Automatic / Vulkan / DirectX 12): DirectX 12 and Vulkan give the same pictures; VR and frame generation use Vulkan. Automatic lets the system choose. From the next start.
- **Debug tools** (default: Off; choices: Off / On): F2 debug panel (level select, draw inspector, views, cheats), F3 pause, F4 step a frame, F10 views, F12 draw list. From the next start.
- **Meshlets** (default: On; choices: On / Off): On splits big level pieces into small clusters of 64 triangles and lets the GPU skip the ones that are off screen, so less is drawn. Off draws every piece whole. The picture is the same either way. Vulkan only; Direct3D 12 always draws whole pieces.
- **Texture compression** (default: On; choices: On / Off): On keeps texture packs (Enhanced/Remastered colours and material maps) BC7-compressed in video memory: a quarter of the size, the way PC games ship their textures, very hard to tell apart. A texture's first use draws it uncompressed for a moment while it is compressed in the background; the copy is kept in the texture-cache folder (up to 3 GB), so later visits load it straight away. Off keeps the packs exact, using four times the video memory. Vulkan and Direct3D 12.

**Ray tracing tuning**

- **Opacity micromaps** (default: Off): Ray tracing marks which parts of see-through models (hair, banners, crowd cards, grates) are solid or empty, once per model, so the graphics card skips them itself instead of asking the shader for the texture at every hit. Same picture, faster rays. Needs Vulkan and a card that supports it (for example NVIDIA RTX 40 and 50 series); elsewhere it does nothing. Off: every hit on those models is checked in the shader, as before.
- **Dynamic light shadows** (default: Off): How dynamic lights (fires, torches) trace their shadows. Fast: one pixel in four traces its shadow rays and the pixels around it on the same surface share the result (edges still trace their own), about four times cheaper. Full: every pixel traces its own, the most exact.

**Look and sound**

- **Letters for PC wording** (default: Whole font; choices: Whole font / List only): Where the game's messages are reworded for the PC (save folder instead of memory card, keyboard keys instead of PS2 buttons), the new words may use every letter of the game's font. List only uses just the letters that message list already contains, so some messages keep their PS2 wording (how the port worked before). Applies to messages loaded after the change.
- **Reverb** (default: PS2; choices: PS2 / Off / Modern): Room echo in the places the PS2 game had it (stone halls, caves). Modern: a smooth stereo reverb, sound effects included, music kept dry. PS2: the console's own reverb, on what it was used for (music, voices, ambience). Off: dry, as this port sounded before.
- **Music timing** (default: Game frames; choices: Game frames / Real time): Real time plays the game's music tracks on the sound card's own clock, straight from the game files: the same notes, loops and volume, but never stretched when frames run slow and not cut off while an area loads. Speech stays timed by the game, so lip-sync is unchanged. Game frames makes the music once per game frame, as the PS2 did.

### Cheats tab

**The game's own (Secrets of Rome)**

- **Demi-god** (default: Off; choices: Off / On): You take no damage at all. The original unlocks it with gold ranks on every Extreme event; here it is always there. Code: Up, Up, Down, Down, L1, R1, L1, R1.
- **Instant kills** (default: Off; choices: Off / On): Every hit kills, yours and theirs alike: one blow downs an enemy, and one blow downs you. The game's own cheat (gold ranks on every Extreme event). Code: R1, R1, L1, L1, Up, Down, Up, Down.
- **Juggernaut** (default: Off; choices: Off / On): No guard holds: every attack gets through a block, for everyone. The game's own cheat (silver ranks on every Extreme event). Code: Left, Left, Right, Right, R2, R2, L2, L2.
- **Unbreakable weapons** (default: Off; choices: Off / On): Weapons and shields never wear out or break. The game's own cheat (silver ranks on every Extreme event). Code: L2, R2, L2, R2, Down, Up, Down, Up.
- **Invisible opponents** (default: Off; choices: Off / On): Enemies are not drawn: fight by their shadows, sounds and the lock-on. The game's own cheat (an extra option for bronze ranks on every Extreme gladiator event). Code: L1, L2, R1, R2, Left, Up, Right, Down.
- **Opponent vitality gauge** (default: Off; choices: Off / On): Shows the life of the enemy you are locked on to, above their head. The game's own extra option. Code: Right, Down, Left, Up, L1, L1, R1, R1.

**Just for fun**

- **One-hit kills** (default: Off; choices: Off / On): Any hit on an enemy kills it, but you take damage as usual (unlike Instant kills). Code: R2, L2, R2, L2, Down, Up, Up, Up.
- **Vampire** (default: Off; choices: Off / On): Every wound you deal to an enemy heals you by 30% of the damage. In co-op it heals every player. Code: Down, Down, Left, Left, L2, L1, R1, R2.
- **Crowd always roaring** (default: Off; choices: Off / On): The arena crowd meter fills up at once and keeps filling, so the crowd throws you weapons and food all fight long. Code: Up, L1, Up, R1, Up, L2, Up, R2.
- **Double enemies** (default: Off; choices: Off / On): Twice as many enemies in every fight (bosses and story characters stay single; at most 16 up at once). Starts with the next room or fight. Code: L2, L2, R2, R2, Down, Down, Up, Up.
- **Disco armour** (default: Off; choices: Off / On): Agrippa's armour cycles through the colours of the rainbow. Only the picture changes. Code: Left, Right, Left, Right, L1, L2, R2, R1.
- **Game speed** (default: Normal; choices: Normal / Slow motion (half speed) / Fast (1.5x)): Slow motion runs the whole game at half speed, Fast at one and a half; menus keep their speed. The code steps through the speeds. Code: Right, Right, Right, R1, R1, R1, Up, Down.

**Cheats settings**

- **Cheats on the title menu** (default: On; choices: On / Off): Adds a Cheats line under the title's menu that opens this page.
- **Button codes** (default: On; choices: On / Off): Lets the button codes switch cheats: press a code's eight buttons in a row (within five seconds), on the title, in a menu or while playing. Each row's help shows its code. The keys bound to those buttons work too (on Xbox pads L1 / R1 / L2 / R2 are LB / RB / LT / RT).
- **Turn every cheat off** (default: All off): Back to the game as it plays without cheats. Online co-op always plays with every cheat off.

<!-- settings:end -->

## Mods

Mods live in the `mods\` folder next to the game, one folder per mod.

| File | What it is |
| --- | --- |
| `mods\<mod>\` | A mod. Drop the folder in. |
| `mods\load-order.txt` | One mod per line, loaded top to bottom; the lower one wins a conflict. Put `-` in front of a line to turn a mod off. |
| `mods\mods.ini` | All mods on/off, plus each mod's own settings. |
| `mods\mods-log.txt` | What loaded, what each mod replaces, conflicts and errors. |

Mods that change gameplay are marked `[changes gameplay]` in the log. A broken
mod is skipped and the game still starts. With mods turned off the game runs
exactly as without the mod system.

Mods that come with the project (made on your PC, never shipped with game
data): `enhanced-textures`, `remastered-textures`, `pbr-materials`,
`widescreen-pictures`, `hd-auto`, `blender-remakes`, and the sample
`gladiators-blessing`.

## Modding API

Full guide: [docs/MODDING.md](docs/MODDING.md). A mod is a folder with a
`mod.toml`, and can do any of these:

| Kind | How |
| --- | --- |
| Replace game files | Put the file at `files/IMAGE0/0123.bin`. Files are found by the game's own file number (asset ID): IMAGE0 = stages, characters, menus, text, sound; IMAGE1 = movies; IMAGE2 = music and voice. |
| Texture packs | PNG replacements matched by texture content, with optional `_normal`, `_roughness`, `_metal`, `_ao`, `_height` maps. |
| Model swaps | Edit an exported glTF in Blender and drop it in `models/`. |
| Scripts | WebAssembly hooks before or after any game function, by name or address. They can read and change arguments, results and game memory. Sandboxed: no file, network or clock access, and a per-call instruction budget. |
| Memory patches | Set a value at a game address once at boot or every tick, no script needed. |

```toml
[mod]
name = "My Mod"
version = "1.0.0"
gameplay = false

[script]
wasm = "my_mod.wasm"

[[hook]]
function = "classTASK::manager"   # runs once per game tick
after = "after_tick"
```

Tools for mod authors:
- **Export textures and models** (launcher extra): every texture as PNG and
  every model as glTF, into `extracted\`.
- **`sor-modtool`**: list and extract game files by asset ID, unpack and
  rebuild packs, find functions to hook, start a new mod.
- **`mods-sdk/`**: Rust bindings for scripts (`sor-mod-api`) and a sample
  mod. F1 > Game > Modding imports character models and packs a mod for sharing.

## Building from source

Needs Rust (MSVC toolchain) and the Visual Studio C++ build tools. Run
**`Build.bat`**: it builds `Shadow of Rome.exe` and
`Shadow of Rome (debug).exe` (debug tools on F2, full backtraces). Details:
[docs/BUILDING.md](docs/BUILDING.md).

Contributors and AI agents: read [AGENTS.md](AGENTS.md) first (rules,
workspace map, how to test, how to prove the game logic is still bit-exact,
TODO list).

## Legal

Code: MIT or Apache-2.0, your choice ([LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE)). Third-party notices:
[docs/release/THIRD-PARTY-NOTICES.md](docs/release/THIRD-PARTY-NOTICES.md).

The MIT/Apache licence covers this project's own code. The game logic
translated from the decompiled game (`crates/sor-sim`, mainly
`crates/sor-sim/src/gen`) is derived from Capcom's code and is not
licensed by this project.

Shadow of Rome is © CAPCOM. This project is not affiliated with or endorsed by
Capcom or Sony, and contains no game data: no disc files, textures, models,
sound or movies. Players install the game from their own disc.

## Quick start (again)

1. Download the zip from the [Releases page](../../releases/latest) and unzip it
   into its own folder.
2. Run **`Shadow of Rome.exe`**, click **Install from disc image** and pick
   your own `.iso` of the PAL release (SLES-52950).
3. Press **Play**. **F1** opens the settings, **F5 / F6** save and load
   anywhere, **F11** switches fullscreen.

If something goes wrong, `crash-log.txt` in the game folder says why. Bug
reports are welcome on the Issues page.
