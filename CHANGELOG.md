# Changelog

What changed for players in each public version. Newest first.

## 0.2.3 (1 January 2027)

**Fixed**
- With a frame rate cap on (F1: Frame rate cap), loading a save or changing area could leave the game standing still for minutes, most often where a movie follows.
- The game could freeze for good at a movie while it waited for the movie's data. It now keeps going until the data is there, and skips a movie whose data never comes.
- Online, 0.2.3 and 0.2.2 can play together.

## 0.2.2 (31 December 2026)

**Fixed**
- Starting a New Game without closing the program first could make your next save overwrite the playthrough you had played or loaded before. A New Game now always gets a save file of its own.
- With ray tracing on DirectX 12 the game could close with an error about "shader-visible descriptors" (its list of pictures and buffers for the graphics card had run full). The list is now four times as long, and the game uses it far more sparingly.
- Everyone in an online game needs 0.2.2: it can't play with 0.2.1 or older.

## 0.2.1 (26 December 2026)

**Fixed**
- When Octavianus was in disguise, guards never got suspicious and looked round, because Guards notice you (Gradually) and the shorter Guard sight settings hid the first look from them. That could leave a guard in a doorway facing ahead for good, with no way past him. In a disguise, guards now behave as in the original.
- **Guards notice you** and **Guards alert others** (F1 > Game > Story) now switch at once, without restarting the game.
- Everyone in an online game needs 0.2.1: it can't play with 0.2.0.

## 0.2.0 (24 December 2026)

**New ways to play** (title menu > More Modes; each can be hidden in F1 > Extras > Extra modes)
- **Boss Rush**: every boss of the story in a row, against the clock, with best times for each difficulty.
- **Arena Maker**: build your own arena fights (place, fighters, weapons, crates, catapults, waves, weather, how it is won), try them at once, play them alone or with up to 3 friends, and share them as small files.
- **Team Fights**: Red against Blue, 1 to 4 players on one PC or online, with computer gladiators filling the empty places.
- **Weekly Challenge**: one set solo fight a week, the same for everyone. Scores stay on your PC.
- **Gladiator's Trial** can now also be played online, and its ability cards have icons and work with the mouse.

**Octavianus's stealth missions** (F1 > Game > Story; each has the original behaviour as a choice)
- Guards take about a second to be sure they see you, with a mark over them that fills up (Guards notice you).
- Only the guard who saw you knows. He shouts, and tells the guards he meets; the others keep their rounds (Guards alert others).
- A hint shows the key or button that drops what you hold (Drop prompt).
- Guard sight can be shortened, and the mini map's cones show what guards really see.

**Controls**
- New default keys: **Ctrl** crouch, **Shift** walk, **Tab** lock on, **G** drop. They were Tab, Ctrl, Shift and the right arrow. Your own changes are kept; keys still on the old defaults move over once. Change them in F1 > Controls.
- Tutorials and messages name the keys or buttons of the device you use (F1: Message wording).

**Graphics**
- With ray tracing on, levels are lit by real lights (sun, moon, sky, fires, lamps) instead of the light painted into the PS2 levels, and night areas are moonlit (F1: Light sources).
- People keep their detailed model at any distance (F1: People in the distance), and crowds in streets and squares are 3D (F1: Street crowds).
- A new sky with deep, slowly moving clouds, a real sun, moon and stars (F1: Sky > Modern; the game's painted skies stay the default). It replaces Physical and Blend.
- Realistic smoke over fires, blood that lies and dries on the real ground, round 3D wall candles, and rain and wet ground in the town too.
- Sharp text, button icons, weapon and item pictures, and a HUD drawn at your screen's own size with DLSS, FSR or XeSS on.
- A pause menu drawn at your screen's resolution (F1: Pause menu).
- The Strength rows of the game's own screen effects work, from 0 to 200%.
- In-game cutscenes can fill the whole screen (F1: Cutscenes); the black bars stay the default.
- New, off unless you turn them on: Depth of field, Focus blur, Drifting mist, a modern Film grain, Even frame pacing, and 3D walls and ground in the story's areas.
- **Game step: Every frame** (F1 > Frame rate; experimental, off): characters, animation and the camera move at your frame rate instead of 60 times a second. Hits and timers stay at 60.

**Loading and smoothness**
- Changing area keeps the last picture up until the next place is ready, instead of a black screen. The loading card only shows when a load takes over 2 seconds.
- Game files, textures, detailed models and shaders are read and prepared in the background while you play.
- The steady stutter from reading music off the disk is gone, and so are the short stops when turning the camera.
- Less work per picture for the game, ray tracing, crowds and the HUD, spread over more processor cores. A large slowdown on Vulkan with ray tracing is gone.
- Less video memory, and textures of places left behind are let go.

**Fixed**
- The first save of a new player no longer gets stuck (already in 0.1.1).
- Starting the game, or quitting to the title, no longer overwrites the chapter 1 checkpoint.
- The old picture could stay on screen after an area change on slow PCs while the game played on.
- "Gifts from the stands" could freeze any arena wave run, and Continue after a Game Over there went to the start of the story.
- "You Failed!" shows again when Octavianus is caught or falls, and is no longer squashed to 4:3. The Game Over wipe had a black bar.
- The arena camera could end up behind a wall and show black.
- Loading a saved spot could turn the life bar, sea and fire grey.
- The forest stream no longer disappears with the Clean effects (the Water ripples row is gone), and forest ground has no hard joins.
- With ray tracing: mirror-like stone floors, black street crowds, dark ends of the Senate halls, missing beams and railings, brightness changing as the camera turns, white specks and streaks on skin, ripples on walls.
- A dark square that came and went on the town's ground, colour steps in glows, fog and dark skin, and thin lines across characters in the cell.
- Blood, dust and smoke in the wrong colours, and a skin-coloured patch in Octavianus' hair.
- Black tutorial headings and thin grey subtitles with an upscaler on, and two garbled captions in the forest movie.
- The detailed 3D crowd appeared outside the Colosseum, on tents and distant roofs.
- On DirectX 12, memory use kept growing the longer you played.
- Quitting counted as a fall for the "Fall in battle" achievement.
- Online: games of 3 and 4 players crashed or dropped out, games could drift apart, the host could crash when a friend left, starting could hang on a hidden difficulty screen, and Quit now takes everyone back to the lobby.

**Changed**
- Everyone in an online game needs 0.2.0: it can't play with 0.1.x.
- F1 rows that only brought PS2 picture faults back are gone: 3D renderer, HUD and menus, Texture source, Texture edges, Shadow overlap, Screen effects, and the "PS2 way" choice for Movies. Style choices (original textures, HUD look, 4:3) stay.
- The zip now includes the DirectX shader compiler (ray tracing on DirectX 12 did not work without it unless the Windows SDK was installed) and the AMD FSR 4 / 3.1 and Intel XeSS libraries (both fell back to FSR 1).
- Fixes for Steam Deck and Proton, with a guide: [STEAM-DECK.md](docs/STEAM-DECK.md). Not tried on a real Deck yet.

## 0.1.1 (22 December 2026)

- Fixed: a new player with no saves got stuck at the game's first save.

## 0.1.0 (21 December 2026)

- First public release.
