//! Offline asset extraction from the installed game files (`game/IMAGE0`).
//!
//! Textures come out as PNGs named `<id>.png`, `id` being the hash the
//! running game gives the decoded texture, so a PNG edited here and put in
//! a mod's `textures/` folder replaces it in game (see `sor-mod` texpack).

pub mod oim;
pub mod pack;
pub mod textures;
pub mod model;
pub mod models;
pub mod gltf;
pub mod fullscreen;
pub mod import;
pub mod swap;
pub mod hdmesh;
pub mod crowd;
pub mod street;
pub mod hdauto;
pub mod humanoid;

use std::path::Path;

/// What to export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct What {
    pub textures: bool,
    pub models: bool,
}

/// Counts of what [`export_all`] wrote.
#[derive(Debug, Clone, Copy, Default)]
pub struct Done {
    pub textures: usize,
    pub models: usize,
}

/// Exports from the installed `game` folder into `out` (`textures/`,
/// `models/`, `README.txt`). `progress(stage, done, total)`.
pub fn export_all(game: &Path, out: &Path, what: What, progress: &mut dyn FnMut(&str, usize, usize)) -> Result<Done, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut done = Done::default();
    if what.textures {
        let found = textures::scan(game, &mut |d, t| progress("Reading the game files", d, t))?;
        done.textures = textures::export(&found, out, &mut |d, t| progress("Writing textures", d, t))?;
        fullscreen::write(&found, &out.join("textures"))?;
    }
    if what.models {
        done.models = models::export(game, out, &mut |d, t| progress("Writing models", d, t))?;
    }
    std::fs::write(out.join("README.txt"), README).map_err(|e| e.to_string())?;
    Ok(done)
}

const README: &str = "Shadow of Rome: Reforged - extracted game assets
=================================================

Made on this PC from your own installed game files (the game folder's
game\\IMAGE0). Everything here is the game's own art: keep it for your own
modding, do not share it.

textures\\
  Every texture in the game as a PNG, sorted:
    ui\\                 menus, HUD, briefings, loading pictures, maps
    levels\\stageNN\\areaNNN\\   the textures of one area (\\objects = its props);
                       _shared = used by several areas of that stage,
                       levels\\_shared = used in more than one stage
    enemies-and-npcs\\   people (gladiators, soldiers, citizens)
    weapons-and-armour\\ weapons, shields, helmets, armour pieces, hair
    player\\             the playable characters (and their colour sets)
  Each PNG is named by its texture id, the one the game gives it when it
  draws it. To replace a texture: copy the PNG into a mod's textures folder
  (mods\\<your mod>\\textures\\, any sub-folders), edit or upscale it (any
  size; 2x or 4x adds detail) and keep the name. Anything after the 16
  hex digits is ignored, so 1a2b3c4d5e6f7a8b_gate.png works too. You can
  add _normal, _roughness, _metal, _ao and _height maps beside it.
  index.csv lists every place each texture is used (file, original path,
  picture number, palette). fullscreen.csv lists the full-screen pictures.

models\\
  Every model as glTF 2.0 (.gltf + .bin + its textures), sorted the same
  way. Characters come with their skeleton and skin weights in the bind
  pose; levels with their vertex lighting as COLOR_0. Open them in Blender
  (File > Import > glTF 2.0). The textures beside each model are the same
  id-named PNGs, so an edited texture goes into a mod as above.
  index.csv lists every model, where it comes from and which copies are
  the same.

  To swap a model: edit it in Blender and export it as glTF 2.0 (.glb or
  .gltf) into mods\\<your mod>\\models\\ under the same folder and name the
  export gave it, for example
    mods\\my-mod\\models\\enemies-and-npcs\\ch05\\ch05.glb
  (a mod folder needs a mod.toml with at least: [mod] name = \"My mod\").
  The game builds its own files from it at start (cached afterwards) and
  replaces the model everywhere it is used. Rules:
    - keep the skeleton: same bones (joint00, joint01, ...), not moved;
      weights are free (the game blends the two strongest per vertex)
    - keep the objects named part00, part01, ...: a part you delete from
      the file stays as it was in the game
    - materials must use one of the model's own textures (the PNG names);
      repaint them with a texture mod as above
    - mesh, UVs and normals are free, and you can add detail; face shapes
      (expressions) follow the nearest original vertex
  mods\\mods-log.txt says what was swapped, or why not.

Making this again: in the game, Options (F1) > Game > Modding > Export
textures and models, or run \"Shadow of Rome.exe\" --extract.
";
