//! Modern PC extras (F1 > Extras), kept in `extras.ini` beside
//! `display.ini`: comfort and accessibility (screen shake, colour
//! filters, what happens when the window is in the background), photo
//! mode, screenshots, achievements, benchmark, chapter select and HUD
//! size.
//!
//! Every row defaults to the original game: shake 100%, no filter, the
//! game keeps running in the background (as before), HUD 100%.
//! The settings menu shows [`ROWS`] in order; actions (open photo mode,
//! run the benchmark...) are handed to the game through
//! [`Modern::take_action`].

use std::path::{Path, PathBuf};

/// What a row holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Header,
    Choice(&'static [&'static str]),
    Toggle,
    /// Percent slider, `min`..`max` (0..1 = 0-100%), in `step`s.
    Percent {
        min: f32,
        max: f32,
        step: f32,
    },
    /// A button: Enter / click runs it.
    Action(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    HComfort,
    Shake,
    Filter,
    FilterStrength,
    Background,
    HudScale,
    HHud,
    Hudless,
    Crosshair,
    CrosshairColour,
    CrosshairSize,
    HCombat,
    Parry,
    HPhoto,
    PhotoOpen,
    PhotoHud,
    PhotoLook,
    Screenshots,
    OpenShots,
    HAchievements,
    Popups,
    ShowStats,
    HChapters,
    ChapterSave,
    Chapter,
    ChapterLevel,
    ChapterGo,
    HModes,
    EndlessTitle,
    WeeklyTitle,
    ArenaTips,
    ChapterTitle,
    BossRushTitle,
    TrialTitle,
    MakerTitle,
    TeamsTitle,
    MixPlaces,
    MixWeather,
    MixMods,
    HBenchmark,
    BenchRun,
    BenchLast,
    HVr,
    Vr,
    VrScale,
    VrPitch,
    VrGestures,
    VrSword,
    VrProps,
    VrBody,
    VrTurn,
    VrFovea,
    VrRecenter,
    SubSize,
    SubBack,
}

/// Something the game does for a row's button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Photo,
    OpenShots,
    Stats,
    /// Chapter (index into `chapters`) and the difficulty to replay it
    /// on (None: as the checkpoint was kept).
    Chapter(usize, Option<sor_machine::difficulty::Level>),
    Benchmark,
    VrRecenter,
}

pub struct Row {
    pub id: Id,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
}

pub const FILTERS: &[&str] = &[
    "Off",
    "Red-weak (protanopia)",
    "Green-weak (deuteranopia)",
    "Blue-weak (tritanopia)",
    "Greyscale",
];
pub const BACKGROUND: &[&str] = &["Keep playing", "Mute", "Pause and mute"];
pub const LOOKS: &[&str] = &["Natural", "Vivid", "Noir", "Faded", "Warm"];
const POPUPS: &[&str] = &["Off", "On"];
pub const CROSSHAIRS: &[&str] = &["Off", "Dot", "Cross", "Circle"];
pub const CROSSHAIR_COLOURS: &[&str] = &["White", "Green", "Red", "Yellow", "Cyan"];
pub const CROSSHAIR_SIZES: &[&str] = &["Small", "Medium", "Large"];
pub const VR_MODES: &[&str] = &["Off", "On (SteamVR / OpenXR)", "Auto (when SteamVR is running)"];
const VR_MODE_KEYS: [&str; 3] = ["off", "on", "auto"];
/// Foveated rendering in VR.
pub const VR_FOVEAS: &[&str] = &["Off", "Eye-tracked", "Fixed (centre)"];
const VR_FOVEA_KEYS: [&str; 3] = ["off", "eye", "fixed"];
/// World scale: game units per metre of head movement for each choice.
pub const VR_SCALES: &[&str] = &["Life size", "You are bigger", "You are smaller"];
/// VR turning on the right stick, and the snap step in degrees (0 smooth).
pub const VR_BODIES: &[&str] = &["Hands only", "Full body"];
pub const VR_TURNS: &[&str] = &["Smooth", "Snap 30\u{b0}", "Snap 45\u{b0}"];
const VR_TURN_KEYS: [&str; 3] = ["smooth", "snap30", "snap45"];
const VR_SNAP_DEG: [f32; 3] = [0.0, 30.0, 45.0];
pub const VR_UNITS: [f32; 3] = [100.0, 150.0, 70.0];
/// Parry timing (index = sor_machine::parry::Timing).
pub const PARRY: &[&str] = &["Off", "Generous", "Normal", "Strict"];
/// Subtitle size choices and their percent (`sor_machine::subtitles`).
pub const SUB_SIZES: &[&str] = &["Original", "Large (125%)", "Larger (150%)", "Largest (175%)"];
pub const SUB_PERCENT: [u32; 4] = [100, 125, 150, 175];
/// Subtitle background choices (`sor_machine::subtitles::BACKGROUND_ALPHA`).
pub const SUB_BACKS: &[&str] = &["Off (original)", "Light", "Dark", "Solid"];
const SUB_BACK_KEYS: [&str; 4] = ["off", "light", "dark", "solid"];
/// Rows shown in the Game tab beside the game's own Subtitles row, not in
/// Extras (still kept in `extras.ini`).
pub const IN_GAME_TAB: &[Id] = &[Id::SubSize, Id::SubBack];

fn pick(list: &[&str], v: &str) -> u8 {
    list.iter().position(|l| l.eq_ignore_ascii_case(v)).unwrap_or(0) as u8
}

/// Photo looks: saturation, contrast, brightness, vignette.
pub const LOOK_VALUES: [[f32; 4]; 5] = [
    [1.0, 1.0, 0.0, 0.0],
    [1.35, 1.12, 0.0, 0.25],
    [0.0, 1.3, 0.0, 0.5],
    [0.6, 0.85, 0.04, 0.2],
    [1.1, 1.05, 0.02, 0.3],
];

pub const ROWS: &[Row] = &[
    Row { id: Id::HComfort, label: "Comfort and accessibility", help: "", kind: Kind::Header },
    Row { id: Id::Shake, label: "Screen shake", help: "How much the picture shakes on big hits, falls and gates. 100% is the original game; 0% turns the shake off. Only the picture moves less: the game plays the same.", kind: Kind::Percent { min: 0.0, max: 1.0, step: 0.05 } },
    Row { id: Id::Filter, label: "Colour filter", help: "Shifts colours so they are easier to tell apart with colour blindness (red-weak, green-weak or blue-weak), HUD included. Off is the original picture.", kind: Kind::Choice(FILTERS) },
    Row { id: Id::FilterStrength, label: "Colour filter strength", help: "How strongly the colour filter shifts colours.", kind: Kind::Percent { min: 0.1, max: 1.0, step: 0.05 } },
    Row { id: Id::Background, label: "When the game is in the background", help: "What happens when you switch to another window: keep playing (the original behaviour), mute the sound, or pause the game and mute it until you come back.", kind: Kind::Choice(BACKGROUND) },
    Row { id: Id::HudScale, label: "HUD size", help: "Makes the health bars, crowd meter and other HUD pieces smaller or bigger around their corners. 100% is the original size. Pieces in the middle (text boxes, menus) keep their size. Works with widescreen on (F1 > Display).", kind: Kind::Percent { min: 0.6, max: 1.5, step: 0.05 } },
    Row { id: Id::HHud, label: "HUD and crosshair", help: "", kind: Kind::Header },
    Row { id: Id::Hudless, label: "Hudless mode", help: "Hides the health bars, crowd meter, weapon and other HUD while you play, for a clean, cinematic picture. Menus and the pause screen still show. Needs F1 > Display > HUD and menus: Native (the HUD on its own layer). Off is the original game.", kind: Kind::Toggle },
    Row { id: Id::Crosshair, label: "Crosshair", help: "Draws a small crosshair in the middle of the screen while you play (not in menus or photo mode), handy for aiming the bow and spears. Off is the original game.", kind: Kind::Choice(CROSSHAIRS) },
    Row { id: Id::CrosshairColour, label: "Crosshair colour", help: "The crosshair's colour (it always has a thin dark edge so it shows on bright sand).", kind: Kind::Choice(CROSSHAIR_COLOURS) },
    Row { id: Id::CrosshairSize, label: "Crosshair size", help: "How big the crosshair is (it scales with the window).", kind: Kind::Choice(CROSSHAIR_SIZES) },
    Row { id: Id::HCombat, label: "Combat", help: "", kind: Kind::Header },
    Row { id: Id::Parry, label: "Parry", help: "Press guard just as a blow lands to parry it: the blow is knocked back and the attacker staggers, open to your counter, and your weapon or shield takes no wear. Heavy blows that would break your guard are knocked back too; unblockable attacks still get through. Holding guard is the normal block. Generous gives 0.2 s, Normal 0.13 s, Strict 0.08 s; pressing again too soon after a miss does nothing (no mashing). Off is the original game.", kind: Kind::Choice(PARRY) },
    Row { id: Id::HPhoto, label: "Photo mode", help: "", kind: Kind::Header },
    Row { id: Id::PhotoOpen, label: "Open photo mode (P)", help: "Freezes the game and lets you fly the camera around to take pictures. Mouse or right stick: look; WASD / left stick: move; Q / E or triggers: down / up; Shift: faster; 1-5: looks; H: HUD; Enter, Print Screen or Cross / A: take the picture; Esc, P or Circle / B: back to the game. A free camera needs the PC 3D renderer; otherwise the picture is frozen as the game drew it.", kind: Kind::Action("Open") },
    Row { id: Id::PhotoHud, label: "Hide the HUD in photo mode", help: "Leaves the health bars and other HUD out of photos (when the HUD has its own layer: native HUD on).", kind: Kind::Toggle },
    Row { id: Id::PhotoLook, label: "Photo look", help: "The colour look photo mode starts with (1-5 in photo mode change it).", kind: Kind::Choice(LOOKS) },
    Row { id: Id::Screenshots, label: "Print Screen saves a screenshot", help: "Print Screen saves the picture as a PNG in the screenshots folder beside the game, at any time.", kind: Kind::Toggle },
    Row { id: Id::OpenShots, label: "Screenshots folder", help: "Opens the folder screenshots and photos go to.", kind: Kind::Action("Open") },
    Row { id: Id::HAchievements, label: "Achievements and stats", help: "", kind: Kind::Header },
    Row { id: Id::Popups, label: "Achievement pop-ups", help: "A short note in the corner when you earn an achievement. Achievements and stats are kept on this PC (achievements.ini beside the game) and never change the game.", kind: Kind::Choice(POPUPS) },
    Row { id: Id::ShowStats, label: "Achievements and lifetime stats", help: "Shows what you have earned and your totals.", kind: Kind::Action("Show") },
    Row { id: Id::HChapters, label: "Chapter select", help: "", kind: Kind::Header },
    Row { id: Id::ChapterSave, label: "Keep chapter checkpoints", help: "When a chapter begins the game keeps a checkpoint of it (in the snapshots\\chapters folder) and unlocks it in the chapter select for the difficulty you are playing and every easier one. Off: no checkpoints are kept and nothing new unlocks (the ones you have stay). The game itself plays the same either way.", kind: Kind::Toggle },
    Row { id: Id::Chapter, label: "Chapter", help: "Any chapter you have reached on this PC. Playing one puts you back at that chapter's start, with the weapons and progress you had then.", kind: Kind::Choice(&[]) },
    Row { id: Id::ChapterLevel, label: "Difficulty", help: "The difficulty to replay the chapter on. A chapter opens on the difficulty you reached it on and every easier one: reach it on Hard and it replays on Story, Easy, Normal or Hard. As saved: a checkpoint kept before unlocks existed, played on the difficulty inside it (reach the chapter again to open the others). Enemies already standing when the checkpoint was kept keep their old strength; everything after follows the new difficulty.", kind: Kind::Choice(&[]) },
    Row { id: Id::ChapterGo, label: "Play this chapter", help: "Plays the chosen chapter from its start. The run you are in is left as it was saved, and the next save of the replayed chapter goes to a new save file, so it never overwrites the playthrough it came from.", kind: Kind::Action("Start") },
    Row { id: Id::HModes, label: "Extra modes", help: "", kind: Kind::Header },
    Row { id: Id::ArenaTips, label: "Tutorial boxes in arena modes", help: "The first arena's how-to-play boxes (attack, pick up weapons, throw...) that the story shows in its first fight. Off (default): Endless Arena, Survive Together and the other wave modes start without them. On: they show as in the story. The story itself always shows them (the game's own Tutorial messages option still applies there).", kind: Kind::Toggle },
    Row { id: Id::EndlessTitle, label: "Endless Arena on the title", help: "Adds Endless Arena to the title menu's More Modes screen: you alone in the first arena against waves of gladiators that never end, one more each wave, until you fall. Your best wave is kept. Off: the entry is gone (the co-op modes stay under their own F1 switch).", kind: Kind::Toggle },
    Row { id: Id::WeeklyTitle, label: "Weekly Challenge on the title", help: "Adds Weekly Challenge to the title menu's More Modes screen: one set fight a week, on your own. Which arena, who you face, what you carry and the special rule come from the date, so everyone has the same fight, always on Normal, and a new one starts every Monday. One life a try, as many tries as you like. Your best score and medal are kept on this PC; nothing is sent anywhere. Off: the entry is gone and the game is untouched.", kind: Kind::Toggle },
    Row { id: Id::ChapterTitle, label: "Chapter select on the title", help: "Adds Chapter Select to the title menu's More Modes screen, the same list and difficulty choice as the rows above. Off: only here in F1.", kind: Kind::Toggle },
    Row { id: Id::BossRushTitle, label: "Boss Rush on the title", help: "Adds Boss Rush to the title menu's More Modes screen: you alone against every boss of the story in a row, from Barca to Antonius, against the clock. You start each fight with full life; fall and you face the same boss again while your total keeps counting. Loads and the pause menu do not count. Your best times are kept for each difficulty. Off: the entry is gone and the game is untouched.", kind: Kind::Toggle },
    Row { id: Id::TrialTitle, label: "Gladiator's Trial on the title", help: "Adds Gladiator's Trial to the title menu's More Modes screen: endless arena waves, alone or with up to 3 friends (here or online), and after each cleared wave every player picks one of three abilities (Flaming Blade, Triple Shot, Iron Skin and more), with a rare pick every 5th. Your best wave is kept. Off: the entry is gone and the game is untouched.", kind: Kind::Toggle },
    Row { id: Id::MakerTitle, label: "Arena Maker on the title", help: "Adds Arena Maker to the title menu's More Modes screen: pick one of the game's arenas, put in fighters, weapons, crates and catapults, set the waves, the weather and how it is won, try it at once, and play it alone or with up to 3 friends. Arenas are small files in the arenas folder that you can share. Off: the entry is gone and the game is untouched.", kind: Kind::Toggle },
    Row { id: Id::TeamsTitle, label: "Team Fights on the title", help: "Adds Team Fights to the title menu's More Modes screen: Red against Blue in one of the game's arenas. 1 to 4 players each pick a side, computer gladiators fill the empty places (1 to 6 fighters a side), and the first team to win 3 rounds takes the match. Off: the entry is gone and the game is untouched.", kind: Kind::Toggle },
    Row { id: Id::MixPlaces, label: "Wave runs move between arenas", help: "Endless Arena, Survive Together and Gladiator's Trial: every 3 cleared waves the fight moves on to another of the game's arenas, in a new shuffled order each run, and that arena's own opening fight is the next wave. Off: the whole run stays in the first arena.", kind: Kind::Toggle },
    Row { id: Id::MixWeather, label: "Wave runs have weather", help: "Wave runs roll the weather for each arena: clear, rain or snow. Rain makes the sand slippery (your steps slide on a little), snow slows every step. Drawn falling over the arena by the PC renderer. Off: always clear.", kind: Kind::Toggle },
    Row { id: Id::MixMods, label: "Wave modifiers", help: "From wave 3 each wave can bring a twist, more of them the longer you last: twice the gladiators, glass bones (every hit hurts more), gifts from the stands (weapons thrown in), brittle steel, burning blades (every blow sets fire) or starting at half life. Shown under the wave number. Off: plain waves.", kind: Kind::Toggle },
    Row { id: Id::HBenchmark, label: "Benchmark", help: "", kind: Kind::Header },
    Row { id: Id::BenchRun, label: "Run the benchmark", help: "Plays 30 seconds from your quick save (F5) with no input, the same every time, and reports the average frame rate and the 1% lows, to compare settings. The game goes back to where it was afterwards.", kind: Kind::Action("Run") },
    Row { id: Id::BenchLast, label: "Last result", help: "The latest benchmark result (all results are in benchmarks.txt beside the game).", kind: Kind::Choice(&[]) },
    Row { id: Id::HVr, label: "VR headset", help: "", kind: Kind::Header },
    Row { id: Id::Vr, label: "VR (restart the game)", help: "Auto (default) starts VR by itself when SteamVR (or another VR runtime) is already running with a headset when the game starts, and plays flat otherwise (it never starts SteamVR for you). On always tries VR. Plays in a VR headset through SteamVR (or any OpenXR runtime): the game in 3D with your head moving the camera, the HUD on a panel in front of you, and menus and movies on a big screen. Start SteamVR and turn the headset on first; the window keeps showing the game. Needs the PC 3D renderer (F1 > Display > 3D renderer: PC); scenes it cannot draw again yet show on the big screen. Off is the original game. Takes effect when the game starts again.", kind: Kind::Choice(VR_MODES) },
    Row { id: Id::VrScale, label: "VR world scale", help: "How big the world feels: life size, or as if you were bigger or smaller (how far the view moves when you move your head).", kind: Kind::Choice(VR_SCALES) },
    Row { id: Id::VrPitch, label: "VR follows the camera's tilt", help: "Off (comfortable): the view stays level and only your head tilts it. On: the game camera's own up and down tilt is kept as well.", kind: Kind::Toggle },
    Row { id: Id::VrFovea, label: "VR foveated rendering", help: "Draws the whole view at a lower resolution and a sharp inset where you look, so the GPU does less work. Eye-tracked follows your eyes when the headset tracks them (Steam Frame) and stays in the middle otherwise; Fixed always keeps the sharp part in the middle. Off draws everything at full resolution.", kind: Kind::Choice(VR_FOVEAS) },
    Row { id: Id::VrTurn, label: "VR turning", help: "How the right stick turns you in VR: smoothly, or in quick 30 or 45 degree steps (more comfortable if smooth turning makes you queasy). Needs the Orbit or First person camera.", kind: Kind::Choice(VR_TURNS) },
    Row { id: Id::VrGestures, label: "VR motion gestures", help: "On: raise your left hand in front of you to guard (shield up), swing your right hand to attack, swing either hand while guarding to parry (Parry row sets the timing; Off = no parry). Off: buttons only. Buttons: right trigger attack, right grip pick up, A sub-weapon, B throw, left grip guard, left trigger lock-on, left stick move, right stick turn.", kind: Kind::Toggle },
    Row { id: Id::VrSword, label: "VR physical sword", help: "On: your sword and arms follow your real hands, and a blow lands where the blade actually touches, as hard as you swing it (a slow swing does about half the damage, a fast one up to 1.6 times). Swinging no longer plays an attack animation; the trigger still does the game's own attacks, and their blade follows your hand too. Each swing hits each enemy once. Off: the original attack animations (with VR motion gestures on, a swing plays one).", kind: Kind::Toggle },
    Row { id: Id::VrBody, label: "VR body", help: "Hands only: like most VR games, your body is hidden and only your hands (with your sword and shield) are shown, exactly where your controllers are. Full body: Agrippa's whole body stays, and his arms reach for your hands as far as they can. Your shadow follows what is shown.", kind: Kind::Choice(VR_BODIES) },
    Row { id: Id::VrProps, label: "VR grab and throw", help: "On: squeeze a grip near a loose weapon, shield, helmet or body part lying around to pick it up in that hand, and let go mid-swing to throw it; it flies, bounces and lands where it falls. Just for fun: thrown things do no damage yet. Off: the original (pick things up with the button).", kind: Kind::Toggle },
    Row { id: Id::SubSize, label: "Subtitle size", help: "Makes subtitles in movies and cutscenes bigger. They grow from where the game puts them and stay on screen. Conversations in a message box keep their size (the box is a fixed picture). Original is the game's size.", kind: Kind::Choice(SUB_SIZES) },
    Row { id: Id::SubBack, label: "Subtitle background", help: "A see-through dark band behind subtitles in movies and cutscenes, so they are easy to read on bright pictures. It fades in and out with the text. Off is the original game (no band).", kind: Kind::Choice(SUB_BACKS) },
    Row { id: Id::VrRecenter, label: "Recentre the view (Home)", help: "Makes the way you face now the game camera's forward, at the height your head is now. The Home key does the same while you play.", kind: Kind::Action("Recentre") },
];

/// Rows still being built (left out of the menu until they work).
const PENDING: &[Id] = &[Id::ShowStats];

/// Whether the menu shows the row.
pub fn shown(id: Id) -> bool {
    !PENDING.contains(&id)
}

pub fn row(id: Id) -> &'static Row {
    ROWS.iter().find(|r| r.id == id).expect("row")
}

/// The extras settings.
#[derive(Debug, Clone)]
pub struct Modern {
    /// Screen shake, percent (100 = original).
    pub shake: u32,
    /// Colour filter (index into [`FILTERS`]) and strength 0..1.
    pub filter: u8,
    pub filter_strength: f32,
    /// Background: 0 keep playing, 1 mute, 2 pause and mute.
    pub background: u8,
    /// HUD size, 1.0 = original.
    pub hud_scale: f32,
    pub photo_hud_hidden: bool,
    /// No HUD while playing.
    pub hudless: bool,
    /// Crosshair style (index into [`CROSSHAIRS`], 0 off), colour, size.
    pub crosshair: u8,
    pub crosshair_colour: u8,
    pub crosshair_size: u8,
    pub photo_look: u8,
    pub screenshot_key: bool,
    pub popups: bool,
    /// Parry timing (index into [`PARRY`], 0 = off).
    pub parry: u8,
    /// Chapter picked in the menu (index into `chapters`).
    pub chapter: usize,
    /// Chapters reached in the saves (filled by the game), with names.
    pub chapters: Vec<(u8, String)>,
    /// Per entry of `chapters`: the difficulties it is open on, easiest
    /// first (filled by the game, `crate::chapter_unlocks`).
    pub chapter_levels: Vec<Vec<Option<sor_machine::difficulty::Level>>>,
    /// Difficulty picked for the chapter (index into its levels).
    pub chapter_level: usize,
    /// Keep chapter checkpoints and unlocks.
    pub chapter_save: bool,
    /// Endless Arena and Chapter Select on the title's More Modes screen.
    pub endless_title: bool,
    pub chapter_title: bool,
    /// Boss Rush on the title's More Modes screen.
    pub boss_rush_title: bool,
    /// Weekly Challenge on the title's More Modes screen.
    pub weekly_title: bool,
    /// Gladiator's Trial on the title's More Modes screen.
    pub trial_title: bool,
    /// Arena Maker.
    pub maker_title: bool,
    /// Team Fights on the title's More Modes screen.
    pub team_fights_title: bool,
    /// Wave runs: move between arenas, weather, wave modifiers.
    pub mix_places: bool,
    pub mix_weather: bool,
    pub mix_mods: bool,
    /// The first arena's tutorial boxes in the wave modes.
    pub arena_tips: bool,
    /// Latest benchmark line.
    pub bench_last: String,
    /// VR headset (OpenXR) at start, world scale (index into
    /// [`VR_SCALES`]; `vr_units` overrides it), keep the camera's tilt.
    /// [`VR_MODES`]: 0 off, 1 on, 2 auto.
    pub vr: u8,
    /// [`VR_FOVEAS`] index.
    pub vr_fovea: u8,
    pub vr_scale: u8,
    pub vr_units: Option<f32>,
    pub vr_pitch: bool,
    pub vr_gestures: bool,
    /// VR physical sword (and arms), VR grab and throw.
    pub vr_sword: bool,
    pub vr_props: bool,
    /// 0 hands only, 1 full body.
    pub vr_body: u8,
    /// Turns the drawn sword about its blade (degrees, extras.ini only).
    pub vr_sword_roll: f32,
    /// [`VR_TURNS`] index.
    pub vr_turn: u8,
    /// Subtitle size and background (indices into [`SUB_SIZES`],
    /// [`SUB_BACKS`]; 0 = original).
    pub sub_size: u8,
    pub sub_back: u8,
    action: Option<Action>,
    /// No extras.ini yet: the first start (the game shows the graphics
    /// presets once the title is up).
    pub first_run: bool,
    path: PathBuf,
}

impl Default for Modern {
    fn default() -> Self {
        Modern {
            shake: 100,
            filter: 0,
            filter_strength: 1.0,
            background: 0,
            hud_scale: 1.0,
            photo_hud_hidden: true,
            hudless: false,
            crosshair: 0,
            crosshair_colour: 0,
            crosshair_size: 1,
            photo_look: 0,
            screenshot_key: true,
            popups: true,
            parry: 0,
            chapter: 0,
            chapters: Vec::new(),
            chapter_levels: Vec::new(),
            chapter_level: usize::MAX,
            chapter_save: true,
            endless_title: true,
            chapter_title: true,
            boss_rush_title: true,
            weekly_title: true,
            trial_title: true,
            maker_title: true,
            team_fights_title: true,
            mix_places: true,
            mix_weather: true,
            mix_mods: true,
            arena_tips: false,
            bench_last: String::new(),
            vr: 2,
            vr_fovea: 1,
            vr_scale: 0,
            vr_units: None,
            vr_pitch: false,
            vr_gestures: true,
            vr_sword: true,
            vr_props: true,
            vr_body: 0,
            vr_sword_roll: 0.0,
            vr_turn: 0,
            sub_size: 0,
            sub_back: 0,
            action: None,
            first_run: false,
            path: PathBuf::new(),
        }
    }
}

impl Modern {
    /// Reads `extras.ini` in `dir` (defaults when there is none).
    pub fn load(dir: &Path) -> Modern {
        let path = dir.join("extras.ini");
        let mut m = std::fs::read_to_string(&path)
            .map(|t| Modern::parse(&t))
            .unwrap_or_default();
        m.first_run = !path.exists();
        m.path = path;
        m
    }

    pub fn parse(text: &str) -> Modern {
        let mut m = Modern::default();
        let on = |v: &str| {
            !matches!(
                v.to_ascii_lowercase().as_str(),
                "off" | "false" | "0" | "no"
            )
        };
        let pct = |v: &str| {
            v.trim_end_matches('%')
                .trim()
                .parse::<f32>()
                .ok()
                .map(|p| p / 100.0)
        };
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "screen_shake" => {
                    m.shake = pct(v).map_or(100, |p| (p * 100.0).round().clamp(0.0, 100.0) as u32)
                }
                "colour_filter" => {
                    m.filter = sor_render::access::COLOUR_FILTERS
                        .iter()
                        .position(|&n| n == v.to_ascii_lowercase())
                        .unwrap_or(0) as u8;
                }
                "colour_filter_strength" => {
                    m.filter_strength = pct(v).unwrap_or(1.0).clamp(0.1, 1.0)
                }
                "background" => {
                    m.background = match v.to_ascii_lowercase().as_str() {
                        "mute" => 1,
                        "pause" => 2,
                        _ => 0,
                    }
                }
                "hud_size" => m.hud_scale = pct(v).unwrap_or(1.0).clamp(0.6, 1.5),
                "photo_hide_hud" => m.photo_hud_hidden = on(v),
                "hudless" => m.hudless = on(v),
                "crosshair" => m.crosshair = pick(CROSSHAIRS, v),
                "crosshair_colour" => m.crosshair_colour = pick(CROSSHAIR_COLOURS, v),
                "crosshair_size" => m.crosshair_size = pick(CROSSHAIR_SIZES, v),
                "photo_look" => {
                    m.photo_look = LOOKS
                        .iter()
                        .position(|l| l.eq_ignore_ascii_case(v))
                        .unwrap_or(0) as u8
                }
                "print_screen" => m.screenshot_key = on(v),
                "achievement_popups" => m.popups = on(v),
                "vr" => {
                    m.vr = match v.to_ascii_lowercase().as_str() {
                        "auto" => 2,
                        x if on(x) => 1,
                        _ => 0,
                    }
                }
                "vr_foveated" => m.vr_fovea = VR_FOVEA_KEYS.iter().position(|x| x.eq_ignore_ascii_case(v)).unwrap_or(1) as u8,
                "vr_world_scale" => m.vr_scale = ["life", "bigger", "smaller"].iter().position(|x| x.eq_ignore_ascii_case(v)).unwrap_or(0) as u8,
                "vr_units_per_metre" => m.vr_units = v.parse::<f32>().ok().filter(|u| u.is_finite() && *u > 0.0),
                "vr_follow_tilt" => m.vr_pitch = on(v),
                "vr_gestures" => m.vr_gestures = on(v),
                "vr_physical_sword" => m.vr_sword = on(v),
                "vr_grab_throw" => m.vr_props = on(v),
                "vr_body" => m.vr_body = u8::from(v.eq_ignore_ascii_case("full")),
                "vr_sword_roll" => m.vr_sword_roll = v.parse::<f32>().ok().filter(|r| r.is_finite()).unwrap_or(0.0),
                "vr_turn" => m.vr_turn = VR_TURN_KEYS.iter().position(|x| x.eq_ignore_ascii_case(v)).unwrap_or(0) as u8,
                "parry" => m.parry = pick(PARRY, v),
                "chapter_checkpoints" => m.chapter_save = on(v),
                "endless_arena_title" => m.endless_title = on(v),
                "chapter_select_title" => m.chapter_title = on(v),
                "boss_rush_title" => m.boss_rush_title = on(v),
                "weekly_challenge_title" => m.weekly_title = on(v),
                "gladiators_trial_title" => m.trial_title = on(v),
                "arena_maker_title" => m.maker_title = on(v),
                "team_fights_title" => m.team_fights_title = on(v),
                "wave_runs_move" => m.mix_places = on(v),
                "wave_runs_weather" => m.mix_weather = on(v),
                "wave_modifiers" => m.mix_mods = on(v),
                "arena_mode_tutorial" => m.arena_tips = on(v),
                "subtitle_size" => {
                    let p = v.trim_end_matches('%').trim().parse::<u32>().unwrap_or(100);
                    m.sub_size = SUB_PERCENT.iter().position(|&x| x == p).unwrap_or(0) as u8;
                }
                "subtitle_background" => m.sub_back = SUB_BACK_KEYS.iter().position(|x| x.eq_ignore_ascii_case(v)).unwrap_or(0) as u8,
                _ => {}
            }
        }
        m
    }

    pub fn to_ini(&self) -> String {
        let oo = |b: bool| if b { "on" } else { "off" };
        format!(
            "# Shadow of Rome Reforged extras (F1 > Extras). Delete this file for the original game.\n\
             # screen shake in percent: 100 = original, 0 = none\n\
             screen_shake = {}\n\
             # colour filter: off, protanopia, deuteranopia, tritanopia, greyscale\n\
             colour_filter = {}\n\
             colour_filter_strength = {:.0}\n\
             # in the background: keep (original), mute, pause\n\
             background = {}\n\
             # HUD size in percent (100 = original)\n\
             hud_size = {:.0}\n\
             # no HUD while playing (needs the native HUD)\n\
             hudless = {}\n\
             # crosshair: off, dot, cross, circle\n\
             crosshair = {}\n\
             crosshair_colour = {}\n\
             crosshair_size = {}\n\
             photo_hide_hud = {}\n\
             photo_look = {}\n\
             # Print Screen saves a PNG in screenshots\\\n\
             print_screen = {}\n\
             achievement_popups = {}\n\
             # VR headset through SteamVR / OpenXR: off, on, auto (when SteamVR runs; next start)\n\
             vr = {}\n\
             # VR world scale: life, bigger (you), smaller (you); vr_units_per_metre = N overrides\n\
             vr_world_scale = {}\n\
             {}\
             # keep the game camera's up and down tilt in VR (off: level)\n\
             vr_follow_tilt = {}\n\
             # VR motion gestures: shield up guards, swings attack / parry (off: buttons only)\n\
             vr_gestures = {}\n\
             # VR physical sword: the blade and arms follow your hands, blows land where it touches (off: attack animations)\n\
             vr_physical_sword = {}\n\
             # turn the drawn sword about its blade, degrees (if it sits wrong in your hand)\n\
             vr_sword_roll = {}\n\
             # VR body: hands (body hidden, hands where the controllers are) or full (arms reach for your hands)\n\
             vr_body = {}\n\
             # VR grab and throw loose weapons, shields and body parts with the grips\n\
             vr_grab_throw = {}\n\
             # VR turning on the right stick: smooth, snap30, snap45\n\
             vr_turn = {}\n\
             # VR foveated rendering: off, eye (eye-tracked, centre without eye tracking), fixed\n\
             vr_foveated = {}\n\
             # parry: off (original), generous, normal, strict\n\
             parry = {}\n\
             # subtitles in movies and cutscenes: size 100 (original), 125, 150, 175; background off, light, dark, solid\n\
             subtitle_size = {}\n\
             subtitle_background = {}\n\
             # chapter checkpoints + unlocks; Endless Arena / Chapter Select on the title's More Modes screen\n\
             chapter_checkpoints = {}\n\
             endless_arena_title = {}\n\
             chapter_select_title = {}\n\
             # Boss Rush (every boss in a row, against the clock) on the title's More Modes screen\n\
             boss_rush_title = {}\n\
             # Weekly Challenge (one set fight a week, solo) on the title's More Modes screen\n\
             weekly_challenge_title = {}\n\
             # Gladiator's Trial (waves with ability picks, solo or co-op) on the title's More Modes screen\n\
             gladiators_trial_title = {}\n\
             # Arena Maker (make, play and share arenas) on the title's More Modes screen\n\
             arena_maker_title = {}\n\
             team_fights_title = {}\n\
             # Wave runs (Endless Arena, Survive Together, Gladiator's Trial): move between arenas every 3 waves, rain/snow, wave modifiers\n\
             wave_runs_move = {}\n\
             wave_runs_weather = {}\n\
             wave_modifiers = {}\n\
             # the first arena's tutorial boxes in the wave modes (off: skipped)\n\
             arena_mode_tutorial = {}\n",
            self.shake,
            sor_render::access::COLOUR_FILTERS[self.filter as usize % sor_render::access::COLOUR_FILTERS.len()],
            self.filter_strength * 100.0,
            ["keep", "mute", "pause"][self.background.min(2) as usize],
            self.hud_scale * 100.0,
            oo(self.hudless),
            CROSSHAIRS[self.crosshair.min(3) as usize].to_ascii_lowercase(),
            CROSSHAIR_COLOURS[self.crosshair_colour.min(4) as usize].to_ascii_lowercase(),
            CROSSHAIR_SIZES[self.crosshair_size.min(2) as usize].to_ascii_lowercase(),
            oo(self.photo_hud_hidden),
            LOOKS[self.photo_look.min(4) as usize].to_ascii_lowercase(),
            oo(self.screenshot_key),
            oo(self.popups),
            VR_MODE_KEYS[self.vr.min(2) as usize],
            ["life", "bigger", "smaller"][self.vr_scale.min(2) as usize],
            self.vr_units.map_or(String::new(), |u| format!("vr_units_per_metre = {u}\n")),
            oo(self.vr_pitch),
            oo(self.vr_gestures),
            oo(self.vr_sword),
            self.vr_sword_roll,
            ["hands", "full"][self.vr_body.min(1) as usize],
            oo(self.vr_props),
            VR_TURN_KEYS[self.vr_turn.min(2) as usize],
            VR_FOVEA_KEYS[self.vr_fovea.min(2) as usize],
            PARRY[self.parry.min(3) as usize].to_ascii_lowercase(),
            SUB_PERCENT[self.sub_size.min(3) as usize],
            SUB_BACK_KEYS[self.sub_back.min(3) as usize],
            oo(self.chapter_save),
            oo(self.endless_title),
            oo(self.chapter_title),
            oo(self.boss_rush_title),
            oo(self.weekly_title),
            oo(self.trial_title),
            oo(self.maker_title),
            oo(self.team_fights_title),
            oo(self.mix_places),
            oo(self.mix_weather),
            oo(self.mix_mods),
            oo(self.arena_tips),
        )
    }

    pub fn save(&self) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        if let Err(e) = std::fs::write(&self.path, self.to_ini()) {
            eprintln!("reforged: {}: {e}", self.path.display());
        }
    }

    /// The button pressed in the menu, once.
    pub fn take_action(&mut self) -> Option<Action> {
        self.action.take()
    }

    /// The row's value: a choice's index, 0 / 1 for a toggle, the number
    /// for a slider.
    pub fn get(&self, id: Id) -> f32 {
        let b = |x: bool| x as u8 as f32;
        match id {
            Id::Shake => self.shake as f32 / 100.0,
            Id::Filter => self.filter as f32,
            Id::FilterStrength => self.filter_strength,
            Id::Background => self.background as f32,
            Id::HudScale => self.hud_scale,
            Id::PhotoHud => b(self.photo_hud_hidden),
            Id::Hudless => b(self.hudless),
            Id::Crosshair => self.crosshair as f32,
            Id::CrosshairColour => self.crosshair_colour as f32,
            Id::CrosshairSize => self.crosshair_size as f32,
            Id::PhotoLook => self.photo_look as f32,
            Id::Screenshots => b(self.screenshot_key),
            Id::Popups => b(self.popups),
            Id::Parry => self.parry as f32,
            Id::Chapter => self.chapter as f32,
            Id::ChapterLevel => self.level_index() as f32,
            Id::ChapterSave => b(self.chapter_save),
            Id::EndlessTitle => b(self.endless_title),
            Id::ChapterTitle => b(self.chapter_title),
            Id::BossRushTitle => b(self.boss_rush_title),
            Id::WeeklyTitle => b(self.weekly_title),
            Id::TrialTitle => b(self.trial_title),
            Id::MakerTitle => b(self.maker_title),
            Id::TeamsTitle => b(self.team_fights_title),
            Id::MixPlaces => b(self.mix_places),
            Id::MixWeather => b(self.mix_weather),
            Id::MixMods => b(self.mix_mods),
            Id::ArenaTips => b(self.arena_tips),
            Id::Vr => self.vr as f32,
            Id::VrFovea => self.vr_fovea as f32,
            Id::VrScale => self.vr_scale as f32,
            Id::VrTurn => self.vr_turn as f32,
            Id::VrPitch => b(self.vr_pitch),
            Id::VrGestures => b(self.vr_gestures),
            Id::VrSword => b(self.vr_sword),
            Id::VrProps => b(self.vr_props),
            Id::VrBody => self.vr_body as f32,
            Id::SubSize => self.sub_size as f32,
            Id::SubBack => self.sub_back as f32,
            _ => 0.0,
        }
    }

    /// Steps a row: `dir` -1 / 1 for choices and sliders, 0 for Enter.
    pub fn step(&mut self, id: Id, dir: i32) {
        let cyc = |i: usize, n: usize| -> usize {
            if n == 0 {
                return 0;
            }
            let d = if dir == 0 { 1 } else { dir };
            (i as i32 + d).rem_euclid(n as i32) as usize
        };
        match row(id).kind {
            Kind::Header => {}
            Kind::Action(_) => {
                if dir == 0 {
                    self.action = match id {
                        Id::PhotoOpen => Some(Action::Photo),
                        Id::OpenShots => Some(Action::OpenShots),
                        Id::ShowStats => Some(Action::Stats),
                        Id::ChapterGo if !self.chapters.is_empty() => {
                            Some(Action::Chapter(self.chapter, self.picked_level()))
                        }
                        Id::BenchRun => Some(Action::Benchmark),
                        Id::VrRecenter => Some(Action::VrRecenter),
                        _ => None,
                    };
                }
            }
            Kind::Toggle => self.set(id, 1.0 - self.get(id)),
            Kind::Choice(c) => {
                let n = if id == Id::Chapter {
                    self.chapters.len()
                } else if id == Id::ChapterLevel {
                    self.levels().len()
                } else {
                    c.len()
                };
                self.set(id, cyc(self.get(id) as usize, n) as f32);
            }
            Kind::Percent { min, max, step } => {
                if dir != 0 {
                    let v = ((self.get(id) + step * dir as f32) / step).round() * step;
                    self.set(id, v.clamp(min, max));
                }
            }
        }
    }

    pub fn set(&mut self, id: Id, v: f32) {
        let on = v >= 0.5;
        let i = v.round().max(0.0) as usize;
        match id {
            Id::Shake => self.shake = (v * 100.0).round().clamp(0.0, 100.0) as u32,
            Id::Filter => self.filter = i.min(FILTERS.len() - 1) as u8,
            Id::FilterStrength => self.filter_strength = v.clamp(0.1, 1.0),
            Id::Background => self.background = i.min(2) as u8,
            Id::HudScale => self.hud_scale = v.clamp(0.6, 1.5),
            Id::PhotoHud => self.photo_hud_hidden = on,
            Id::Hudless => self.hudless = on,
            Id::Crosshair => self.crosshair = i.min(CROSSHAIRS.len() - 1) as u8,
            Id::CrosshairColour => self.crosshair_colour = i.min(CROSSHAIR_COLOURS.len() - 1) as u8,
            Id::CrosshairSize => self.crosshair_size = i.min(CROSSHAIR_SIZES.len() - 1) as u8,
            Id::PhotoLook => self.photo_look = i.min(LOOKS.len() - 1) as u8,
            Id::Screenshots => self.screenshot_key = on,
            Id::Popups => self.popups = on,
            Id::Parry => self.parry = i.min(PARRY.len() - 1) as u8,
            Id::Chapter => {
                self.chapter = i.min(self.chapters.len().saturating_sub(1));
                // A new chapter: its hardest open difficulty.
                self.chapter_level = usize::MAX;
            }
            Id::ChapterLevel => self.chapter_level = i.min(self.levels().len().saturating_sub(1)),
            Id::ChapterSave => self.chapter_save = on,
            Id::EndlessTitle => self.endless_title = on,
            Id::ChapterTitle => self.chapter_title = on,
            Id::BossRushTitle => self.boss_rush_title = on,
            Id::WeeklyTitle => self.weekly_title = on,
            Id::TrialTitle => self.trial_title = on,
            Id::MakerTitle => self.maker_title = on,
            Id::TeamsTitle => self.team_fights_title = on,
            Id::MixPlaces => self.mix_places = on,
            Id::MixWeather => self.mix_weather = on,
            Id::MixMods => self.mix_mods = on,
            Id::ArenaTips => self.arena_tips = on,
            Id::Vr => self.vr = i.min(2) as u8,
            Id::VrFovea => self.vr_fovea = i.min(2) as u8,
            Id::VrTurn => self.vr_turn = i.min(VR_TURNS.len() - 1) as u8,
            Id::VrScale => {
                self.vr_scale = i.min(VR_SCALES.len() - 1) as u8;
                self.vr_units = None;
            }
            Id::VrPitch => self.vr_pitch = on,
            Id::VrGestures => self.vr_gestures = on,
            Id::VrSword => self.vr_sword = on,
            Id::VrProps => self.vr_props = on,
            Id::VrBody => self.vr_body = i.min(VR_BODIES.len() - 1) as u8,
            Id::SubSize => self.sub_size = i.min(SUB_SIZES.len() - 1) as u8,
            Id::SubBack => self.sub_back = i.min(SUB_BACKS.len() - 1) as u8,
            _ => {}
        }
    }

    /// The row's value as shown.
    pub fn text(&self, id: Id) -> String {
        match (id, row(id).kind) {
            (Id::Chapter, _) => match self.chapters.get(self.chapter) {
                Some((_, n)) => n.clone(),
                None => "No chapters reached yet".into(),
            },
            (Id::ChapterLevel, _) => match self.levels().get(self.level_index()) {
                Some(l) => crate::chapter_unlocks::level_label(*l).into(),
                None => "-".into(),
            },
            (Id::BenchLast, _) => {
                if self.bench_last.is_empty() {
                    "Not run yet".into()
                } else {
                    self.bench_last.clone()
                }
            }
            (Id::Shake, _) if self.shake == 100 => "100% (original)".into(),
            (Id::Shake, _) if self.shake == 0 => "Off".into(),
            (Id::VrScale, _) if self.vr_units.is_some() => format!("{} units per metre (extras.ini)", self.vr_units.unwrap_or(100.0)),
            (_, Kind::Header) => String::new(),
            (_, Kind::Action(a)) => a.into(),
            (_, Kind::Toggle) => if self.get(id) >= 0.5 { "On" } else { "Off" }.into(),
            (_, Kind::Choice(c)) => c.get(self.get(id) as usize).copied().unwrap_or("").into(),
            (_, Kind::Percent { .. }) => format!("{:.0}%", self.get(id) * 100.0),
        }
    }

    /// Rows that do nothing with the current settings (shown dimmed).
    pub fn greyed(&self, id: Id) -> bool {
        match id {
            Id::FilterStrength => self.filter == 0,
            Id::CrosshairColour | Id::CrosshairSize => self.crosshair == 0,
            Id::Chapter | Id::ChapterLevel | Id::ChapterGo => self.chapters.is_empty(),
            Id::VrScale | Id::VrPitch | Id::VrGestures | Id::VrSword | Id::VrProps | Id::VrBody | Id::VrTurn | Id::VrFovea | Id::VrRecenter => self.vr == 0,
            _ => false,
        }
    }

    /// The open difficulties of the chapter picked in the menu.
    pub fn levels(&self) -> &[Option<sor_machine::difficulty::Level>] {
        self.chapter_levels.get(self.chapter).map_or(&[], |v| v.as_slice())
    }

    /// The picked difficulty's index (the hardest open one until one is
    /// picked).
    fn level_index(&self) -> usize {
        self.chapter_level.min(self.levels().len().saturating_sub(1))
    }

    /// The difficulty to replay the picked chapter on.
    pub fn picked_level(&self) -> Option<sor_machine::difficulty::Level> {
        self.levels().get(self.level_index()).copied().flatten()
    }

    /// VR snap-turn step in degrees (0: smooth turning).
    pub fn vr_snap_degrees(&self) -> f32 {
        VR_SNAP_DEG[self.vr_turn.min(2) as usize]
    }

    /// Game units per metre of head movement in VR.
    pub fn vr_units_per_metre(&self) -> f32 {
        self.vr_units.unwrap_or(VR_UNITS[self.vr_scale.min(2) as usize])
    }

    /// Pushes the settings that act on their own (renderer, shake).
    pub fn apply(&self, shake: &sor_machine::comfort::Handle) {
        shake.set(self.shake);
        sor_machine::parry::global().set(sor_machine::parry::Timing::from_u32(self.parry as u32));
        let phys = sor_machine::vr_physical::global();
        phys.set_sword(self.vr_sword);
        phys.set_props(self.vr_props);
        phys.set_roll(self.vr_sword_roll);
        phys.set_hands_only(self.vr_body == 0);
        sor_render::access::set_colour_filter(self.filter, self.filter_strength);
        sor_render::access::set_hud_scale(self.hud_scale);
        sor_machine::subtitles::global().set(SUB_PERCENT[self.sub_size.min(3) as usize], self.sub_back);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_original_game() {
        let m = Modern::default();
        assert_eq!(m.shake, 100);
        assert_eq!(m.filter, 0);
        assert_eq!(m.background, 0);
        assert_eq!(m.hud_scale, 1.0);
        assert_eq!(m.parry, 0);
        assert_eq!((m.sub_size, m.sub_back), (0, 0));
    }

    #[test]
    fn subtitles_round_trip() {
        let mut m = Modern::default();
        (m.sub_size, m.sub_back) = (2, 3);
        let n = Modern::parse(&m.to_ini());
        assert_eq!((n.sub_size, n.sub_back), (2, 3));
        let o = Modern::parse("subtitle_size = 175%\nsubtitle_background = light");
        assert_eq!((o.sub_size, o.sub_back), (3, 1));
        assert_eq!(Modern::parse("subtitle_size = 130").sub_size, 0);
    }

    #[test]
    fn extra_modes_round_trip() {
        let m = Modern::default();
        assert!(m.chapter_save && m.endless_title && m.chapter_title);
        let mut m = Modern::default();
        (m.chapter_save, m.endless_title, m.chapter_title) = (false, false, true);
        let n = Modern::parse(&m.to_ini());
        assert_eq!((n.chapter_save, n.endless_title, n.chapter_title), (false, false, true));
        assert!(!Modern::default().arena_tips, "arena modes skip the tutorial by default");
        let mut t = Modern::default();
        t.arena_tips = true;
        assert!(Modern::parse(&t.to_ini()).arena_tips);
    }

    #[test]
    fn chapter_difficulty_row() {
        use sor_machine::difficulty::Level;
        let mut m = Modern::default();
        m.chapters = vec![(0, "1. A".into()), (3, "4. B".into())];
        m.chapter_levels = vec![crate::chapter_unlocks::allowed(Some(3)), vec![None]];
        assert_eq!(m.picked_level(), Some(Level::Hard), "the hardest open level first");
        m.step(Id::ChapterLevel, 1);
        assert_eq!(m.picked_level(), Some(Level::Story));
        m.step(Id::Chapter, 1);
        assert_eq!(m.picked_level(), None);
        assert_eq!(m.text(Id::ChapterLevel), "As saved");
        m.step(Id::ChapterGo, 0);
        assert_eq!(m.take_action(), Some(Action::Chapter(1, None)));
    }

    #[test]
    fn parry_round_trips() {
        let mut m = Modern::default();
        m.parry = 3;
        assert_eq!(Modern::parse(&m.to_ini()).parry, 3);
        assert_eq!(Modern::parse("parry = normal").parry, 2);
    }

    #[test]
    fn ini_round_trips() {
        let mut m = Modern::default();
        m.shake = 35;
        m.filter = 2;
        m.filter_strength = 0.6;
        m.background = 2;
        m.hud_scale = 0.8;
        m.photo_look = 3;
        m.popups = false;
        m.hudless = true;
        (m.crosshair, m.crosshair_colour, m.crosshair_size) = (2, 3, 0);
        let n = Modern::parse(&m.to_ini());
        assert!(n.hudless);
        assert_eq!((n.crosshair, n.crosshair_colour, n.crosshair_size), (2, 3, 0));
        assert_eq!(
            (n.shake, n.filter, n.background, n.photo_look, n.popups),
            (35, 2, 2, 3, false)
        );
        assert!((n.filter_strength - 0.6).abs() < 1e-4 && (n.hud_scale - 0.8).abs() < 1e-4);
        assert!(n.vr == 2 && n.vr_fovea == 1 && n.vr_scale == 0 && n.vr_units.is_none());
        let mut v = Modern::default();
        (v.vr, v.vr_scale, v.vr_pitch, v.vr_units, v.vr_gestures, v.vr_turn, v.vr_fovea) = (1, 2, true, Some(120.0), false, 2, 2);
        let w = Modern::parse(&v.to_ini());
        assert!(w.vr == 1 && w.vr_fovea == 2 && w.vr_pitch && w.vr_scale == 2 && w.vr_units == Some(120.0) && !w.vr_gestures && w.vr_turn == 2);
        assert_eq!(w.vr_units_per_metre(), 120.0);
        let d = Modern::parse("");
        assert!(d.vr_sword && d.vr_props && d.vr_sword_roll == 0.0);
        let mut v = d;
        (v.vr_sword, v.vr_props, v.vr_sword_roll) = (false, false, 90.0);
        let w = Modern::parse(&v.to_ini());
        assert!(!w.vr_sword && !w.vr_props && w.vr_sword_roll == 90.0);
        let mut v = Modern::default();
        assert_eq!(v.vr_body, 0);
        v.vr_body = 1;
        assert_eq!(Modern::parse(&v.to_ini()).vr_body, 1);
    }

    #[test]
    fn every_row_has_a_value() {
        let mut m = Modern::default();
        for r in ROWS {
            let _ = m.text(r.id);
            m.step(r.id, 1);
            m.step(r.id, -1);
        }
        assert!(m.take_action().is_none());
        m.step(Id::PhotoOpen, 0);
        assert_eq!(m.take_action(), Some(Action::Photo));
    }
}
