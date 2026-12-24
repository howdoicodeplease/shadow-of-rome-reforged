//! Plays the game: boots the player's disc image on the recomp runtime
//! (`sor-machine`), runs one original frame per 60 Hz tick, and draws the
//! live GS output through `sor-gfx` and the PC renderer.
//!
//! Pad 1 is driven from the keyboard and mouse; see `input` and the
//! `controls.ini` it writes. Click to capture the mouse for the right stick,
//! menus and focus loss free it. Esc is Start (pause, skip cutscenes, even
//! the ones the original would not let you skip),
//! Alt+F4 quits, F11 switches between fullscreen,
//! borderless (fullscreen windowed) and windowed, F9 switches between
//! widescreen (16:9, the default) and the PS2's 4:3, F8 between crisp
//! text and the PS2's bitmap font, and ` (under Esc) saves a bug report
//! (see `bugreport`). The display options are saved in
//! `display.ini` (see `display`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use std::time::Duration;

use sor_machine::{Boot, BootOptions, RunState};
use sor_render::{Blit, RenderThread, Renderer, Settings};
use std::sync::mpsc::{channel, Receiver, Sender};
use crate::timing::Part;
use sor_runtime::FixedStep;
use winit::application::ApplicationHandler;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, CustomCursor, Window, WindowId};

use crate::display::{Display, Mode};
use crate::input::{btn, Controls, Input};
use crate::gamepad::{Gamepads, PadKind};
use crate::live_input::{Live, Options as ShapeOptions, Raw, Shaper, ORBIT_PER_COUNT};
use crate::menus::MenuMouse;
use crate::settings_menu::{Ctx, Effects, SettingsMenu, OPEN_KEY};

/// Photo mode, screenshots, comfort settings (F1 > Extras).
#[path = "game_modern.rs"]
mod modern_game;

/// The newest input for pictures drawn between two game steps.
#[path = "game_live.rs"]
mod live_game;

/// Pictures at their own moment between the game's steps.
#[path = "game_step.rs"]
mod game_step;
#[path = "game_marks.rs"]
mod game_marks;

/// Lock-on marker: height above the target's hips, in game units.
const MARKER_LIFT: f32 = 10.0;
/// Lock-on marker life: how long the life just lost stays pale (seconds),
/// then how fast it drains (share of full life a second).
const MARKER_LOST_HOLD: f32 = 0.45;
const MARKER_LOST_DRAIN: f32 = 0.8;

pub struct GameArgs {
    pub iso: PathBuf,
    pub windowed: bool,
    /// Keep going past unported calls (they return 0) instead of stopping.
    pub lenient: bool,
    /// Skip the console boot screens; `None` shows them (`--original-boot`).
    pub pc_boot: Option<sor_machine::pcboot::PcBoot>,
    /// Folder that holds memory card 1's saves; `None` plays with no card.
    pub save_dir: Option<PathBuf>,
    /// Backups kept in the save folder.
    pub save_backups: usize,
    /// `PORT_STATUS.md`, to list unverified functions the run used.
    pub port_status: Option<PathBuf>,
    /// `--language` / `--50hz` were given: they win over `display.ini`.
    pub language_set: bool,
    pub hz_set: bool,
}

struct Gpu {
    _settle: SettleGpu,
    window: Arc<Window>,
    surface: gpu::Surface,
    config: gpu::SurfaceConfiguration,
    /// Present modes the window's surface offers (for the VSync option).
    present_modes: Vec<gpu::PresentMode>,
    /// The renderer, on its own thread so drawing overlaps the game.
    rt: RenderThread,
    /// DLSS frame generation, when on and running (`crate::framegen`).
    fg: Option<crate::framegen::FrameGen>,
    /// The renderer's settings as last read back (picture placement).
    settings: Settings,
    /// Finished pictures from the render thread; `true` = kept for
    /// in-between frames (see `inbetween`).
    /// (picture, replayable, hand-over, when the render thread finished it).
    pictures: Receiver<(Option<gpu::Texture>, bool, Instant)>,
    picture_tx: Sender<(Option<gpu::Texture>, bool, Instant)>,
    /// Game frames handed to the render thread and not finished ("Keep
    /// game speed" drops a frame's drawing when too many are).
    frame_gate: sor_render::thread::FrameGate,
    /// In-between pictures from the render thread, tagged with the count
    /// of game pictures they were drawn after (stale ones are dropped).
    replays: Receiver<(u64, std::time::Duration, Option<gpu::Texture>, Instant, f32)>,
    replay_tx: Sender<(u64, std::time::Duration, Option<gpu::Texture>, Instant, f32)>,
    /// In-between pictures drawn ahead, each held until its moment, with
    /// the moment of the game it shows (game pictures so far + alpha).
    held: Vec<(Instant, f64, gpu::Texture)>,
    /// The game frame shown (as in `held`): nothing older is shown after it.
    shown_key: f64,
    /// Free frame timing in effect (`inbetween::Inbetween::want_free`).
    free_now: bool,
    blit: Blit,
    /// The performance overlay and frame-time graph (F7).
    perf: crate::perf_overlay::PerfOverlay,
    /// GPU time per drawn frame, when the GPU has timestamp queries.
    gpu_timer: Option<Arc<std::sync::Mutex<crate::gpu_timer::GpuTimer>>>,
    /// The PC settings menu (or its corner button) over the picture.
    ui: crate::ui::UiPass,
    /// The PC difficulty list over the game's difficulty select.
    /// Load Game's save list.
    browser_ui: crate::ui::UiPass,
    /// The "Starting new game" card (`starting`).
    start_ui: crate::ui::UiPass,
    /// The loading card with a picture and a fact (`loading_facts`), and
    /// its moving "Loading" line.
    loading_ui: crate::ui::UiPass,
    loading_label_ui: crate::ui::UiPass,
    diff_ui: crate::ui::UiPass,
    /// The lock-on marker, and where and how big it was last drawn.
    marker_ui: crate::ui::UiPass,
    marker_at: Option<(u32, u32, u32)>,
    /// What the marker's canvas was last painted with (size, life style,
    /// life and lost life in 1/200ths).
    marker_paint: Option<(u32, u8, u16, u16)>,
    /// Co-op name tags: one layer each, and what each last showed (text,
    /// colour bits, size).
    tag_ui: Vec<crate::ui::UiPass>,
    tag_key: Vec<Option<(String, [u32; 4], Option<crate::coop_tags::Noticing>, u32, u32)>>,
    /// Local co-op: player 2's life bar, and what it last showed where.
    coop_ui: crate::ui::UiPass,
    coop_at: Option<(u32, u32, u32, u32, crate::coop_hud::P2Bar)>,
    drop_ui: crate::ui::UiPass,
    /// What the drop prompt's pass holds (what to press, height) and where.
    drop_key: Option<(crate::drop_prompt::Press, u32)>,
    drop_at: Option<(u32, u32)>,
    /// The mini map (`minimap`), what it last showed and where.
    minimap_ui: crate::ui::UiPass,
    /// The map last asked of the painter (key, place), and whether a
    /// painted map of the current showing is uploaded (drawn only then).
    minimap_key: Option<(Vec<i32>, u32, u32)>,
    minimap_ready: bool,
    minimap_painter: crate::minimap::Painter,
    /// HUD style Modern: the PC's crowd meter (`crowd_hud`) and what it
    /// last showed.
    crowd_ui: crate::ui::UiPass,
    crowd_key: Option<(i32, i64, u8, u32, u32, u32)>,
    coop_fonts: crate::ui::Fonts,
    /// Co-op from the title: the "Co-op" word, the co-op screen, the wave
    /// banner (see `coop_menu`).
    coop_menu_ui: crate::ui::UiPass,
    maker_ui: [crate::ui::UiPass; crate::arena_editor::LAYERS],
    /// The online lobby (`online_lobby`).
    lobby_ui: crate::ui::UiPass,
    /// The PC title screen (`title_screen`): backdrop and logo, the lower
    /// lines (menu, difficulty, copyright), Press Start.
    title_back_ui: crate::ui::UiPass,
    title_low_ui: crate::ui::UiPass,
    /// The PC pause menu (`pause_screen`).
    pause_ui: crate::ui::UiPass,
    /// The travel map (`travel_map`; its list card goes to `ui`).
    travel_ui: crate::ui::UiPass,
    title_press_ui: crate::ui::UiPass,
}

impl Gpu {
    /// Changes a renderer setting (in order with the frames) and reads the
    /// settings back for picture placement.
    #[track_caller]
    fn set(&mut self, f: impl FnOnce(&mut Renderer) + Send + 'static) {
        let _busy = crate::bootlog::open().then(|| crate::bootlog::Busy::new("a renderer setting (waits for the render thread)"));
        if let Some(s) = self.rt.call(move |r| {
            f(r);
            r.settings()
        }) {
            self.settings = s;
        }
    }
}

/// What the UI texture holds now.
#[derive(Clone, Copy, PartialEq)]
enum UiShown {
    Nothing,
    Panel(u32, u32),
    Strip(u32, u32),
    /// The recap card of a skipped Octavianus mission.
    Recap(u32, u32),
    /// The travel menu in place of the area map (`travel_menu`).
    Travel(u32, u32),
}

struct Game {
    /// The sim's sound queue (fast transitions drop what their ticks make).
    sound_out: sor_audio::AudioOut,
    /// The PC audio device playing the game's sound (None: silent).
    _audio: Option<crate::audio::AudioDevice>,
    _args: GameArgs,
    boot: Boot,
    /// VIF/VU1 and GS on worker threads, a frame or two behind the game.
    fe: sor_gfx::Pipeline,
    clock: FixedStep,
    last: Instant,
    picture: Option<gpu::Texture>,
    /// Where `picture` came from (perf test shots): tick, between, travel.
    picture_src: &'static str,
    /// Counts pictures put up (with `picture_src`).
    picture_gen: u64,
    /// Extras: photo mode, background pause, screen shake (`modern_game`).
    modern: modern_game::State,
    /// The VR headset's thread (`crate::vr`), when VR is on and found.
    /// Before `gpu`: dropped first, so the headset session ends before the
    /// renderer and device go.
    vr: Option<crate::vr::VrRunner>,
    /// Ticks left on each VR gesture press (`vr_hands::merge`).
    vr_pulse: [u8; 16],
    /// VR snap turns not yet given to the orbit camera (radians).
    vr_snap: f32,
    /// VR on Auto while flat: notices SteamVR starting.
    vr_watch: Option<crate::vr::VrWatch>,
    gpu: Option<Gpu>,
    controls: Controls,
    menus: MenuMouse,
    gamepads: Gamepads,
    /// The game's vibration events (`sor_machine::haptics`) and the mixer
    /// that turns them and the game's rumble into controller haptics.
    haptic_events: Option<sor_machine::haptics::Queue>,
    /// Local co-op (sor_machine::coop): player 2 on a second controller.
    coop: Option<sor_machine::coop::Handle>,
    /// The game's footsteps for the renderer's dust and prints.
    ground_steps: sor_render::GroundSteps,
    /// Rain or snow for the renderer (the arena mix's weather in wave runs).
    weather_now: sor_render::precip::WeatherNow,
    mixer: crate::pad::haptics::Mixer,
    /// Lock-on and crouch toggles, target flick, camera stick and mouse:
    /// what goes on from tick to tick (`live_input`), and what pictures
    /// between ticks have seen of the controller.
    shaper: Shaper,
    live: Live,
    game_step: game_step::GameStep,
    marks: game_marks::Marks,
    /// Whether the last step has the wreath and the tags on at all.
    marks_on: (bool, bool),
    /// The device used last, for on-screen button names: `None` is
    /// keyboard and mouse.
    device: Option<PadKind>,
    /// The button prompts last handed to the renderer.
    prompts_sent: Option<Option<sor_render::prompts::PromptSet>>,
    frames: u64,
    ticks: u64,
    /// Frame-time breakdown for the log and the performance overlay.
    timing: crate::timing::Timing,
    /// Triangle counts of native meshes, for the overlay's native share.
    native_tris: crate::perf_overlay::NativeTriangles,
    started: Instant,
    /// Boot steps and freezes (`boot-log.txt`); the F7 overlay waits for
    /// `loaded`.
    boot_view: crate::bootlog::BootView,
    reported: bool,
    /// PC option: 16:9 (3D drawn with a wider view), F9 toggles.
    widescreen: bool,
    /// The shown view over the game's, for what the game culls before
    /// drawing (see `sor_machine::wide_cull`).
    cull: sor_machine::wide_cull::Handle,
    /// The culling cone last set (sent to an online friend).
    cull_now: (f32, f32),
    /// Online co-op session (see `online`), if hosting or joined.
    online: Option<crate::online::Online>,
    /// Joined a friend's game: this PC's own game to go back to, and its
    /// own settings (the host's are used meanwhile).
    online_back: Option<(Vec<u8>, crate::online::NetSettings)>,
    /// Host: the title as the lobby stood on it (kept while the lobby is
    /// up), to go back to when the game played is over; `Err`: since when
    /// it has been waited on.
    online_home: Result<(Vec<u8>, crate::online::NetSettings), Option<Instant>>,
    /// Host: the shared game has been seen past its title.
    online_past_title: bool,
    /// Joining: since when this PC's own game has been waited on to be
    /// kept (it cannot be saved during a movie or a memory card check),
    /// and whether that was given up on (the session's game is played on
    /// after it ends, with saving off).
    online_keep_since: Option<Instant>,
    /// Debug: rollback check on one PC (`SOR_SELFCHECK`).
    selfcheck: Option<sor_net::selfcheck::SelfCheck>,
    online_own_lost: bool,
    /// The online lobby screen (and the join form).
    lobby_ui: crate::online_lobby::LobbyUi,
    lobby_shown: bool,
    /// Host: when Begin was pressed (the new game gets going).
    online_started: Option<Instant>,
    /// Host: ticks the hand-over waited for a frame it can save at.
    online_tries: u64,
    /// A Shift key is held (typing capitals).
    shift: bool,
    /// Blood pools kept (`Display::blood_pools`), set every frame.
    blood: sor_machine::blood_limit::Handle,
    /// Instant screen fades (`display.ini` `screen_fades`).
    fades: sor_machine::fades::Handle,
    /// Ticks in a row the fade has covered the screen (instant fades
    /// keep the last picture then, for up to `COVER_HOLD_MAX`).
    cover_ticks: u32,
    /// For each game frame the front end still holds: whether its picture
    /// is kept off the screen (area changes, covered screens).
    hide_fifo: std::collections::VecDeque<bool>,
    /// Reads the areas that may come next (`crate::area_ahead`).
    area_ahead: crate::area_ahead::AreaAhead,
    /// The game's screen effects switched off at their source (see
    /// `sor_machine::screen_fx`).
    screen_fx: sor_machine::screen_fx::Handle,
    /// Display mode and shape, from `display.ini`.
    display: Display,
    /// The PC settings menu (F1); the game waits while it is open.
    settings: SettingsMenu,
    /// The difficulty select with the PC levels.
    diff: crate::difficulty::DiffMenu,
    diff_shown: bool,
    /// Co-op modes from the title (`coop_menu`).
    coop_menu: Option<crate::coop_menu::CoopMenu>,
    coop_menu_shown: bool,
    /// Arena Maker: its screens, the game side, and the title as it was
    /// when they opened (leaving goes straight back to it).
    maker: crate::arena_editor::Editor,
    maker_game: Option<sor_machine::arena_maker::MakerHandle>,
    maker_home: Option<Vec<u8>>,
    /// Ctrl is held (the editor's shortcuts).
    ctrl: bool,
    /// The PC title screen (F1 > Display > Title screen).
    title: Option<crate::title_screen::TitleScreen>,
    /// The PC pause menu, and whether it is on screen.
    pause_screen: Option<crate::pause_screen::PauseScreen>,
    pause_shown: bool,
    /// What the title showed at the last paint: (shown, Press Start).
    title_shown: (bool, bool),
    /// Esc went Back in a menu: swallowed until let go.
    esc_back: bool,
    /// Load Game's save list (see `save_browser`).
    browser: crate::save_browser::SaveBrowser,
    browser_shown: bool,
    /// Leaving the title: a card until the game is in (`starting`).
    start_card: crate::starting::StartCard,
    start_shown: bool,
    /// Loading screens with Roman pictures and facts (`loading_facts`);
    /// its opacity this frame (0 = not drawn).
    loading_card: crate::loading_facts::LoadingCard,
    loading_alpha: f32,
    /// Tick the game was first seen playing an area uncovered (the card
    /// never stays up over that, see `LOADING_PLAY_TICKS`).
    loading_play_since: Option<u64>,
    /// A load was on last frame (for starting the upscalers' NGX when one
    /// begins: `Renderer::prewarm`).
    loading_was: bool,
    /// Tick the current loading signal began (`LOADING_SIGNAL_TICKS`).
    loading_between_since: Option<u64>,
    /// Octavianus missions skip (`sor_machine::octavian`) and its recap
    /// card; the game waits while the card is up.
    octavian: Option<sor_machine::octavian::Handle>,
    recap: crate::octavian_recap::Recap,
    /// A pad button was down on the card's last frame.
    recap_pad_held: bool,
    /// The area travel map as a pop-up menu (`sor_machine::travel`,
    /// `travel_menu`); the game waits while it is up.
    travel_hook: Option<sor_machine::travel::Handle>,
    travel_menu: crate::travel_menu::TravelMenu,
    /// The game is on its travel map (menu mode): the area's last clean
    /// picture stays on screen instead of the map's.
    travel_hold: bool,
    /// The latest picture of an area in play with no fade over it.
    clean_picture: Option<gpu::Texture>,
    /// This tick's picture is such a one (`sor_machine::travel::clean_picture`).
    clean_now: bool,
    /// The travel map in the hub (F1 > Game > Travel map in the hub):
    /// ticks the game's Select has been held where the map can open (it
    /// does not reach the game meanwhile; a short tap is passed on when
    /// let go), `None` while Select is held somewhere else.
    hub_select: Option<u32>,
    /// Ticks left of a passed-on Select tap.
    hub_tap: u8,
    /// Open the travel map after this tick (held Select or the key).
    hub_open: bool,
    /// The tick a trip picked in the hub was asked for (the picture is
    /// held until the game's map step takes it, at most `HUB_WAIT`).
    hub_since: Option<u64>,
    /// An exit's request for the map was already shown (once per request).
    early_done: bool,
    /// Pointer position (window pixels), for the travel map.
    travel_pointer: (f32, f32),
    /// Gladiator's Trial's pick card is up and has the pointer; true if the
    /// mouse goes back to the camera after it.
    card_mouse: Option<bool>,
    ui_shown: UiShown,
    /// After the settings menu closes, the pad stays neutral until every
    /// button is let go, so the key that closed it does not reach the game.
    hold_pad: bool,
    /// Our settings were opened from the pause menu's Options.
    options_from_pause: bool,
    /// Resuming from the pause menu after those settings closed: ticks
    /// left at most, and ticks since the pause menu was last up. The panel
    /// stays on screen and the picture is held meanwhile, so the game's
    /// pause menu never shows again.
    resume_hold: u16,
    resume_clear: u8,
    /// L1 / R1 held last tick, for stepping onto the PC pages from the
    /// game's Options screen.
    tab_bits: u16,
    /// Pad buttons given to the game last tick (menu confirm edges).
    menu_prev: u16,
    /// The game's Options screen was replaced by the PC settings: 1 while
    /// they are open, 2 while the game's screen is being left.
    options_redirect: u8,
    /// Snapshot saves (F5 save, F6 load): where they go.
    snap_dir: PathBuf,
    /// F5 was pressed: take a snapshot at the first frame one can be
    /// taken, giving up at this tick.
    snap_pending: Option<u64>,
    /// `SOR_PERF_TEST=SNAPSHOT,SECONDS` (see `perf_test_step`).
    perf_test: Option<PerfTest>,
    /// `SOR_ONLINE_TEST` (see `crate::online_test`).
    online_test: Option<crate::online_test::OnlineTest>,
    /// `SOR_OPTIONS_TEST=1`: walks title > Options and checks the PC
    /// settings open in its place and the game's screen is left after.
    options_test: Option<OptionsTest>,
    /// `SOR_SETTINGS_TEST` (see `settings_test_run`).
    settings_test: Option<settings_test_run::Child>,
    /// `SOR_PLAY_TEST` (see `play_test_run`).
    play_test: Option<play_test_run::Child>,
    /// A snapshot being written on a worker thread.
    snap_writing: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    /// A short message in the corner ("Saved", "Loaded", why not).
    toast: Option<(String, Instant)>,
    /// Where the lock-on marker goes on the picture (0..1), if shown.
    marker: Option<(f32, f32)>,
    /// The marker's target and its life (0..1), when it has one.
    marker_life: Option<(u32, f32)>,
    /// The life just lost on the marker: target, pale level, time held
    /// before it drains, the life last seen.
    marker_ghost: (u32, f32, f32, f32),
    marker_clock: Instant,
    /// Co-op name tags this frame.
    tags: Vec<crate::coop_tags::Tag>,
    /// Local co-op split screen showing now (see `split_views`).
    split_on: bool,
    /// Player 2's life bar (local co-op), when player 2 is in the game.
    p2_bar: Option<crate::coop_hud::P2Bar>,
    /// What drops the thing in Octavianus's hand, while he holds one.
    drop_prompt: Option<(crate::drop_prompt::Hand, crate::drop_prompt::Press)>,
    /// The mini map's view (F1 > Game > Mini map), when shown.
    minimap: Option<sor_machine::minimap::View>,
    /// The stage's collision for the mini map's layout, read again only
    /// when its fingerprint changes (a new area, a gate moving).
    minimap_level: Option<crate::minimap::Level>,
    /// HUD style Modern: the crowd meter the game drew last (its frame
    /// counter and the tick it changed), and the PC meter's animation.
    crowd: Option<sor_machine::native::hud::pc::Crowd>,
    crowd_seen: Option<(u64, u64)>,
    crowd_hud: crate::crowd_hud::CrowdHud,
    crowd_clock: Instant,
    crowd_painted: Instant,
    /// When the lock-on wreath was last painted (`overlay_throttle`).
    marker_painted: Instant,
    /// The crowd meter's and wreath's animation repaints on a worker
    /// (`overlay_paint`, `SOR_OVERLAY_THREAD=0`: None).
    painter: Option<crate::overlay_paint::Painter>,
    /// What the last present showed (`present_pace`).
    presented: Presented,
    /// When a minimised window was last tried again.
    minimised_look: Option<Instant>,
    /// Main-loop time per window redraw by phase (`RedrawProf`), printed
    /// every 10 s next to the timing line.
    rprof: RedrawProf,
    /// Locked on last tick (the camera faces the target, not the mouse).
    look_locked: bool,
    /// Mouse look not yet in a game frame, sampled before each redraw (see
    /// [`LookDelta`]).
    pub look_delta: LookDelta,
    /// Debug tools (off unless `debug.ini` or `SOR_DEBUG` turns them on).
    debug: crate::debug::DebugTools,
    /// F1 > Cheats in the game (`crate::cheats`).
    cheats: crate::cheats::Runtime,
    /// The frame-rate cap (`display.ini` `fps_cap`).
    pacer: crate::pacer::Pacer,
    /// When to ask for in-between frames (`display.ini` `inbetween_frames`).
    inbetween: crate::inbetween::Inbetween,
    /// Holds the game after a load while first-use work is done (crate::load_warm).
    load_warm: crate::load_warm::LoadWarm,
    /// Even frame pacing (`crate::even_pace`): game pictures shown on the
    /// game's clock.
    pace: crate::even_pace::EvenPace,
    /// The moment on the game's clock of the picture numbered `.0`
    /// (`picture_gen`), for the pacing.
    moment: (u64, Option<Instant>),
    /// When pictures came on screen, from the thread that waits for the GPU.
    shown_rx: (std::sync::mpsc::Sender<ShownAt>, std::sync::mpsc::Receiver<ShownAt>),
    /// When the tick being run was due on the game's clock (even pacing).
    tick_slot: Option<Instant>,
    /// Input latency (picture log): when the newest key, mouse or pad
    /// change came in, when the tick being run started, the pad as last
    /// handed to the game, and (event, tick start) of each game frame in
    /// the graphics front end, oldest first (it hands frames back in order).
    last_input: Option<Instant>,
    tick_started: Option<Instant>,
    last_pad: Option<(u16, [u8; 4])>,
    input_fifo: std::collections::VecDeque<(Option<Instant>, Option<Instant>)>,
    /// Seamless area travel in progress (see `seamless_travel`).
    travel: Travel,
    /// One-key bug reports (the ` key; see `bugreport`).
    bugs: crate::bugreport::BugReports,
}

/// How long F5 keeps trying to find a frame it can save at (a movie or a
/// card save in progress) before saying why it could not: 5 s.
const SNAP_PATIENCE: u64 = 300;

/// The game side of `--settings-test` (`crate::settings_test`).
#[path = "settings_test_run.rs"]
mod settings_test_run;
#[path = "play_test_run.rs"]
mod play_test_run;

pub fn run(mut args: GameArgs) -> Result<(), String> {
    let dir = std::env::current_dir().unwrap_or_default();
    crate::bootlog::mark("game starting");
    let mut display = Display::load(&dir);
    sor_machine::native::bodies::set_cap(display.bodies);
    sor_machine::native::cloth::set_enabled(display.cloth);
    sor_machine::native::lights::set_enabled(display.fire_lights_read());
    sor_machine::native::crowd::set_enabled(display.crowd);
    sor_machine::native::street::set_enabled(display.street_crowd);
    sor_render::set_foliage(display.foliage);
    sor_render::set_relief(display.relief);
    sor_machine::pctext::set_full_font(display.full_font);
    {
        // The detailed crowd's spectators come from the installed game's
        // IMAGE0 (read once, on a thread, the first time a crowd shows).
        let game = crate::launcher::data_dir();
        let same = game.clone();
        sor_machine::native::crowd::set_loader(move || sor_extract::crowd::load(&same));
        sor_machine::native::street::set_loader(move || sor_extract::street::load(&game));
    }
    display.apply_world();
    // Language and refresh mode come from display.ini unless given on the
    // command line.
    if let Some(pb) = args.pc_boot.as_mut() {
        if !args.language_set {
            pb.language = display.language;
        }
        if !args.hz_set {
            pb.sixty_hz = display.sixty_hz;
        }
        pb.skip_logos = display.skip_logos;
        pb.skip_intro = display.skip_intro;
    }
    crate::bootlog::mark("settings read");
    let disc = crate::launcher::open_disc(&args.iso)?;
    crate::bootlog::mark("game data opened");
    // Mods: the mods folder next to the game (created on first run).
    // SOR_MODS_DIR=FOLDER: the mods from there (the settings test plays
    // with the game's own mods from its own settings folder).
    let mods_dir = std::env::var_os("SOR_MODS_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| dir.join("mods"));
    let mut mods = sor_mod::Mods::load(&mods_dir);
    crate::char_import::set_mods_dir(mods_dir.clone());
    // Imported character models get their look bits as the mods load.
    sor_mod::texpack::LOOKS.store(display.looks(), std::sync::atomic::Ordering::Relaxed);
    // Before the first frame too: an area loaded at once reads its packs
    // in the background when that is the setting.
    sor_mod::texpack::BACKGROUND.store(display.pack_background, std::sync::atomic::Ordering::Relaxed);
    let disc = mods.prepare_disc(disc);
    // Real-time music reads its own handle on the game data (not when mods
    // change the files: then the game's own stream plays).
    if !mods.replaces_files() {
        let open = || crate::launcher::open_disc(&args.iso);
        if let (Ok(play), Ok(search)) = (open(), open()) {
            sor_audio::rtmusic::set_source(play, search);
        }
    }
    crate::bootlog::mark("mods loaded");
    let sound = sor_audio::AudioOut::new();
    let opts = BootOptions {
        port_status: args
            .port_status
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok()),
        lenient: args.lenient,
        trace_first_calls: false,
        pc_boot: args.pc_boot,
        save_dir: args.save_dir.clone(),
        save_backups: Some(args.save_backups),
        audio: Some(sound.clone()),
    };
    // SOR_ELF=FILE: the game program from a file (tests on a partial disc
    // image that lacks it).
    let elf = std::env::var_os("SOR_ELF").and_then(|p| std::fs::read(p).ok());
    let mut boot = Boot::new(disc, elf, opts)?;
    crate::bootlog::mark("game machine booted (Boot::new)");
    // PC difficulty levels first, so mods hooking the same calls have the
    // last word.
    let cull = sor_machine::wide_cull::Handle::new();
    let blood = sor_machine::blood_limit::Handle::new(display.blood_pools);
    let fades = sor_machine::fades::Handle::new(display.instant_fades);
    let screen_fx = sor_machine::screen_fx::Handle::new();
    display.apply_game_fx(&screen_fx);
    let diff = crate::difficulty::DiffMenu::new(&display.difficulty);
    diff.handle.lock().unwrap_or_else(|e| e.into_inner()).overlay = true;
    let browser = crate::save_browser::SaveBrowser::new(args.save_dir.clone());
    if let Some(m) = boot.machine() {
        browser.install(m);
        sor_machine::difficulty::install(m, diff.handle.clone());
        sor_machine::wide_cull::install(m, cull.clone());
        sor_machine::blood_limit::install(m, blood.clone());
        sor_machine::fades::install(m, fades.clone());
        sor_machine::screen_fx::install(m, screen_fx.clone());
        sor_machine::native::hud::pc::install(m);
        mods.install(m);
    }
    let modern = modern_game::State::new(boot.machine(), &display);
    // Octavianus missions: the hook does nothing while they are played
    // (the default), so the original game runs unchanged.
    display.apply_octavian();
    if let Some(m) = std::env::var("SOR_OCTAVIAN").ok().and_then(|v| sor_machine::octavian::Mode::parse(&v)) {
        sor_machine::octavian::set_mode(m);
    }
    let octavian = boot.machine().map(sor_machine::octavian::install);
    display.apply_travel();
    if let Some(m) = std::env::var("SOR_TRAVEL").ok().and_then(|v| sor_machine::travel::Mode::parse(&v)) {
        sor_machine::travel::set_mode(m);
    }
    let travel_hook = boot.machine().map(sor_machine::travel::install);
    // Controller haptics: a read-only view of the game's vibration calls.
    let haptic_events = boot.machine().map(sor_machine::haptics::install);
    // Local co-op: wants one player (does nothing) until a second
    // controller joins with the F1 option on.
    let coop = boot.machine().map(sor_machine::coop::install);
    // Parrying (F1 > Extras > Combat): does nothing while Off.
    if let Some(m) = boot.machine() {
        sor_machine::parry::install(m, sor_machine::parry::global().clone());
        // Guard sight (F1 > Game > Story): does nothing while Original.
        sor_machine::guard_sight::install(m, sor_machine::guard_sight::global().clone());
        // Guards notice the player gradually: does nothing while Instantly.
        sor_machine::guard_notice::install(m, sor_machine::guard_notice::global().clone());
        // The alarm spreads by shouting: does nothing while All at once.
        sor_machine::guard_alarm::install(m, sor_machine::guard_alarm::global().clone());
        // VR physical sword and grab-and-throw: idle unless the VR thread
        // feeds hands with the F1 options on.
        sor_machine::vr_physical::install(m, sor_machine::vr_physical::global().clone());
    }
    // Footsteps and the ground under them (read only), for the renderer's
    // dust and footprints.
    let ground_steps = sor_render::GroundSteps::default();
    if let Some(m) = boot.machine() {
        sor_machine::footsteps::install(m, footstep_sink(ground_steps.clone()));
    }
    crate::bootlog::mark("game hooks installed");
    print!("{}", mods.report());
    mods.write_report();
    crate::mods::set_textures(mods.texture_replacer());
    crate::mods::set_wide_art(mods.wide_art_on(), mods.wide_art_dirs());
    let table = sor_vu1::ProgramTable::from_ram(&boot.machine().ok_or("no machine")?.ram.main);
    println!("reforged: VU1 programs recognised: {}", table.len());
    if args.windowed {
        // --windowed overrides display.ini for this run.
        display.saved_mode = Some(display.mode);
        display.mode = Mode::Windowed;
    }
    let controls = Controls::load(&dir);
    let mut coop_menu = boot.machine().map(|m| crate::coop_menu::CoopMenu::new(m, controls.coop_title));
    // Endless Arena's best run, beside the other settings files.
    if let Some(cm) = coop_menu.as_mut() {
        cm.set_records(dir.join("endless.ini"));
        cm.set_trial_records(dir.join("trial.ini"));
        cm.rush.set_records(crate::boss_rush::records_in(&dir));
    }
    let maker_game = boot.machine().map(sor_machine::arena_maker::install);
    // After it: the weekly challenge's fight is played by it.
    if let (Some(cm), Some(h), Some(m)) = (coop_menu.as_mut(), maker_game.as_ref(), boot.machine()) {
        cm.weekly.set_records(crate::weekly::records_in(&dir));
        cm.weekly.install(m, h);
    }
    // After the co-op line's hook: the title's lines (its own included)
    // are drawn by the PC title when it is on.
    let title = boot
        .machine()
        .map(|m| crate::title_screen::TitleScreen::new(m, display.title_modern));
    let pause_screen = boot.machine().map(crate::pause_screen::PauseScreen::new);
    // Movies the PC way (F1 Movies): the decoder's pictures go straight to
    // the renderer; each movie is known by its first video bytes (for the
    // HD pack).
    if let Some(m) = boot.machine() {
        m.pc_movies = true;
        let ids = sor_platform::mpeg::movie_ids(&crate::launcher::data_dir());
        println!("reforged: movies known for the HD pack: {}", ids.len());
        m.plat.mpeg.movie_ids = std::sync::Arc::new(ids);
    }
    crate::bootlog::mark("movies listed, title set up");
    let gamepads = Gamepads::new(controls.pad_settings, controls.pad_map)
        .with_options(crate::pad::PadOptions::load(&dir, controls.pad_settings));
    let snap_dir = crate::snapshots::dir(args.save_dir.as_deref());
    let debug = crate::debug::DebugTools::load(&dir);
    if debug.enabled {
        println!("reforged: debug tools on (F2 panel, F3 pause, F4 step, F10 views, F12 draw list)");
    }
    let bugs = crate::bugreport::BugReports::new(&dir);
    let mut g = Game {
        bugs,
        debug,
        cheats: Default::default(),
        _args: args,
        boot,
        fe: sor_gfx::Pipeline::new(table, display.widescreen),
        clock: FixedStep::original(),
        last: Instant::now(),
        picture: None,
        picture_src: "none",
        picture_gen: 0,
        modern,
        vr: None,
        vr_pulse: [0; 16],
        vr_snap: 0.0,
        vr_watch: None,
        gpu: None,
        prompts_sent: None,
        controls,
        menus: MenuMouse::default(),
        gamepads,
        haptic_events,
        coop,
        ground_steps,
        weather_now: Default::default(),
        mixer: crate::pad::haptics::Mixer::new(),
        device: None,
        frames: 0,
        ticks: 0,
        timing: crate::timing::Timing::new(),
        native_tris: Default::default(),
        started: Instant::now(),
        boot_view: Default::default(),
        reported: false,
        widescreen: display.widescreen,
        cull,
        cull_now: (1.0, 1.0),
        online: None,
        online_back: None,
        online_home: Err(None),
        online_past_title: false,
        online_keep_since: None,
        selfcheck: sor_net::selfcheck::SelfCheck::from_env(),
        online_own_lost: false,
        lobby_ui: Default::default(),
        lobby_shown: false,
        online_started: None,
        online_tries: 0,
        shift: false,
        blood,
        fades,
        cover_ticks: 0,
        hide_fifo: Default::default(),
        area_ahead: crate::area_ahead::AreaAhead::new(crate::launcher::data_dir()),
        screen_fx,
        display,
        settings: SettingsMenu::new(),
        diff,
        diff_shown: false,
        coop_menu,
        coop_menu_shown: false,
        maker: crate::arena_editor::Editor::new(dir.join("arenas")),
        maker_game,
        maker_home: None,
        ctrl: false,
        title,
        title_shown: (false, false),
        pause_screen,
        pause_shown: false,
        esc_back: false,
        browser,
        browser_shown: false,
        start_card: crate::starting::StartCard::new(),
        start_shown: false,
        loading_card: crate::loading_facts::LoadingCard::new(),
        loading_alpha: 0.0,
        loading_play_since: None,
        loading_was: false,
        loading_between_since: None,
        octavian,
        recap: crate::octavian_recap::Recap::new(),
        recap_pad_held: true,
        travel_hook,
        travel_menu: crate::travel_menu::TravelMenu::new(),
        travel_hold: false,
        clean_picture: None,
        clean_now: false,
        hub_select: Some(0),
        hub_tap: 0,
        hub_open: false,
        hub_since: None,
        early_done: false,
        travel_pointer: (0.0, 0.0),
        card_mouse: None,
        ui_shown: UiShown::Nothing,
        hold_pad: false,
        options_from_pause: false,
        resume_hold: 0,
        resume_clear: 0,
        tab_bits: 0,
        menu_prev: 0,
        options_redirect: 0,
        snap_dir,
        snap_pending: None,
        perf_test: PerfTest::from_env(),
        online_test: crate::online_test::OnlineTest::from_env(),
        settings_test: settings_test_run::Child::from_env(),
        play_test: play_test_run::Child::from_env(),
        options_test: std::env::var("SOR_OPTIONS_TEST").ok().map(|_| OptionsTest { phase: 0, at: 0, buttons: 0, since: Instant::now(), saw_game: false, on_row: false, downs: 0, last: 0 }),
        snap_writing: None,
        toast: None,
        shaper: Shaper::default(),
        live: Live::default(),
        game_step: Default::default(),
        marks: Default::default(),
        marks_on: (false, false),
        marker: None,
        marker_life: None,
        marker_ghost: (0, 0.0, 0.0, 0.0),
        marker_clock: Instant::now(),
        tags: Vec::new(),
        split_on: false,
        p2_bar: None,
        drop_prompt: None,
        minimap: None,
        minimap_level: None,
        crowd: None,
        crowd_seen: None,
        crowd_hud: Default::default(),
        crowd_clock: Instant::now(),
        crowd_painted: Instant::now(),
        marker_painted: Instant::now(),
        painter: crate::overlay_paint::Painter::new(),
        presented: Presented { gen: 0, shown: None, at: Instant::now() },
        minimised_look: None,
        rprof: RedrawProf::default(),
        look_locked: false,
        look_delta: LookDelta::default(),
        pacer: Default::default(),
        inbetween: Default::default(),
        load_warm: Default::default(),
        pace: Default::default(),
        moment: (0, None),
        shown_rx: std::sync::mpsc::channel(),
        tick_slot: None,
        last_input: None,
        tick_started: None,
        last_pad: None,
        input_fifo: Default::default(),
        travel: Default::default(),
        sound_out: sound.clone(),
        _audio: crate::audio::start(sound),
    };
    // Bug reports keep the last seconds of graphics input in memory.
    let (ring_secs, ring_max) = crate::bugreport::BugReports::ring_config();
    g.fe.set_ring(ring_secs, ring_max);
    if ring_secs > 0 {
        println!("reforged: ` saves a bug report (keeps the last {ring_secs} s of graphics)");
    }
    crate::bootlog::mark("opening the window");
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    game_step::set_loop(el.create_proxy());
    el.run_app(&mut g).map_err(|e| e.to_string())?;
    g.report();
    let secs = g.started.elapsed().as_secs_f64();
    println!(
        "reforged: {} frames in {secs:.1} s ({:.0} fps), {} game ticks",
        g.frames,
        g.frames as f64 / secs,
        g.ticks
    );
    Ok(())
}

/// The monitor the window opens on: the primary one, or with
/// `SOR_MONITOR` (tests) the one matching its index, a part of its name
/// or its size as WxH.
fn pick_monitor(el: &ActiveEventLoop) -> Option<winit::monitor::MonitorHandle> {
    let Ok(want) = std::env::var("SOR_MONITOR") else { return el.primary_monitor() };
    let all: Vec<_> = el.available_monitors().collect();
    for (i, m) in all.iter().enumerate() {
        println!("monitor {i}: {:?} {}x{}", m.name(), m.size().width, m.size().height);
    }
    let want = want.trim().to_lowercase();
    let found = all.iter().enumerate().find(|(i, m)| {
        want == i.to_string()
            || want == format!("{}x{}", m.size().width, m.size().height)
            || m.name().is_some_and(|n| n.to_lowercase().contains(&want))
    });
    match found {
        Some((i, m)) => {
            println!("monitor: opening on {i}");
            Some(m.clone())
        }
        None => el.primary_monitor(),
    }
}

impl Game {
    fn init_gpu(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let attrs = self.display.attributes(
            crate::icon::with_icon(Window::default_attributes().with_title("Shadow of Rome: Reforged")),
            pick_monitor(el),
        );
        // Hidden until its first (black) picture is up: a window shown
        // before the GPU is ready sits unpainted (white) while the
        // renderer is built, and Windows calls it not responding.
        let attrs = attrs.with_visible(false);
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        crate::bootlog::mark("window made (hidden)");
        // Gladius pointer, sized for the display's scale.
        let size = (32.0 * window.scale_factor()).round().clamp(32.0, 128.0) as u16;
        let hot = (size as u32 / 32) as u16;
        match CustomCursor::from_rgba(crate::cursor::gladius(size as u32), size, size, hot, hot) {
            Ok(src) => window.set_cursor(el.create_custom_cursor(src)),
            Err(e) => eprintln!("reforged: pointer image: {e}"),
        }
        // The engine's own GPU layer (sor-gpu) on our Vulkan or Direct3D 12
        // backend: no wgpu. Direct3D 12 (SOR_DX12=1 / graphics_api = dx12)
        // is only opened once it is ready (startup::DX12_READY) or when
        // asked for outright with SOR_DX12_FORCE=1 (tests); VR and frame
        // generation stay on Vulkan.
        let want_dx12 = std::env::var("SOR_DX12").is_ok_and(|v| v == "1")
            && (crate::startup::DX12_READY || std::env::var("SOR_DX12_FORCE").is_ok_and(|v| v == "1"));
        if std::env::var("SOR_DX12").is_ok_and(|v| v == "1") && !want_dx12 {
            println!("reforged: Direct3D 12 is not ready yet (F1 > Graphics API); using Vulkan");
        }
        let present_modes = vec![gpu::PresentMode::Fifo, gpu::PresentMode::Mailbox, gpu::PresentMode::Immediate];
        // VR (F1 > Extras): the headset's runtime picks the GPU and the
        // Vulkan extensions before the device is opened.
        let xr = match crate::vr::prepare(self.display.modern.vr) {
            Some(Ok(x)) => Some(x),
            Some(Err(e)) => {
                self.say(format!("VR is off this time: {e}"));
                None
            }
            None => None,
        };
        // DLSS frame generation (F1 > Display): Streamline is loaded before
        // the device, which then comes from its Vulkan loader. Not with VR.
        let fg_mode = if xr.is_some() { sor_framegen::Mode::Off } else { self.display.frame_gen };
        let mut fg = match crate::framegen::FrameGen::load(fg_mode) {
            Ok(f) => f,
            Err(e) => {
                println!("reforged: frame generation off: {e}");
                crate::bootlog::mark(&format!("frame generation off: {e}"));
                self.say(format!("Frame generation is off: {e}"));
                None
            }
        };
        let loader = fg.as_ref().and_then(|f| f.loader());
        let mode = if fg.is_some() { gpu::PresentMode::Immediate } else { present_mode(self.display.vsync, &present_modes) };
        crate::bootlog::mark("VR and frame generation checked");
        let dx12 = want_dx12 && xr.is_none() && fg.is_none();
        if want_dx12 && !dx12 {
            // Never a silent Vulkan fallback: say why.
            let why = if xr.is_some() {
                "DirectX 12 does not run with VR yet; using Vulkan"
            } else {
                "DirectX 12 does not run with frame generation yet; using Vulkan"
            };
            println!("reforged: {why}");
            self.say(why);
        }
        let (device, queue, surface, config) = match dx12 {
            true => match open_window_gpu_api(&window, mode, gpu::Backend::Dx12, None, None) {
                Ok(v) => v,
                Err(e) => {
                    println!("reforged: Direct3D 12 did not open ({e}); using Vulkan");
                    self.say(format!("Direct3D 12 did not open ({e}); using Vulkan"));
                    open_window_gpu_xr(&window, mode, xr.as_ref(), loader)?
                }
            },
            false => open_window_gpu_xr(&window, mode, xr.as_ref(), loader)?,
        };
        crate::bootlog::mark("GPU and swap chain opened");
        let info = device.adapter_info();
        let vk = device.raw_vk().cloned();
        #[cfg(windows)]
        let dx = device.raw_dx12().cloned();
        println!("reforged: vsync {} -> {:?}, fps cap {}", self.display.vsync.name(), config.present_mode, self.display.fps_cap);
        let monitor = window.current_monitor().map(|m| m.size()).unwrap_or(window.inner_size());
        let mut settings = Settings::for_display(monitor.width.max(1), monitor.height.max(1));
        settings.output = Some(perf_render_size((config.width, config.height)));
        settings.widescreen = self.widescreen;
        self.display.apply_shape(&mut settings, config.width, config.height);
        self.fe.set_aspect(settings.aspect);
        self.fe.set_fov(settings.fov);
        settings.crisp_text = self.display.crisp_text;
        settings.item_art = self.display.item_pictures;
        settings.hud_art = self.display.hud_native && self.display.hud_pc && self.display.hud_modern;
        let hud_native = self.display.hud_native;
        sor_gs::store::set_enabled(self.display.tex_store);
        sor_native::textab::set_enabled(self.display.tex_store && self.display.tex_table);
        settings.ray_tracing = self.display.ray_tracing;
        settings.parallax = self.display.parallax;
        for e in sor_render::effects::Effect::ALL {
            let m = self.display.effect(e);
            settings.effects.set(e, m == sor_render::effects::Mode::Original);
            settings.modern_effects.set(e, m == sor_render::effects::Mode::Modern);
            settings.effect_strength[e as usize] = self.display.effect_strength(e);
        }
        println!(
            "reforged: {} on {:?}, {}, internal {:.2}x{:.2} (follows the window), output {}x{}",
            info.name,
            info.backend,
            self.display.mode.name(),
            settings.scale[0],
            settings.scale[1],
            settings.output.map_or(config.width, |o| o.0),
            settings.output.map_or(config.height, |o| o.1)
        );
        let blit = Blit::new(&device, config.format);
        let mut perf = crate::perf_overlay::PerfOverlay::new(&device, config.format);
        perf.info = crate::perf_overlay::RenderInfo::new(
            &sor_native::Switches::from_env(),
            info.backend,
            vk.is_some(),
            &info.name,
        );
        let gpu_timer = crate::gpu_timer::GpuTimer::new(&device, &queue).map(|t| Arc::new(std::sync::Mutex::new(t)));
        let ui = crate::ui::UiPass::new(&device, config.format);
        let diff_ui = crate::ui::UiPass::new(&device, config.format);
        let browser_ui = crate::ui::UiPass::new(&device, config.format);
        let start_ui = crate::ui::UiPass::new(&device, config.format);
        let loading_ui = crate::ui::UiPass::new(&device, config.format);
        let loading_label_ui = crate::ui::UiPass::new(&device, config.format);
        let marker_ui = crate::ui::UiPass::new(&device, config.format);
        let coop_ui = crate::ui::UiPass::new(&device, config.format);
        let drop_ui = crate::ui::UiPass::new(&device, config.format);
        let tag_ui: Vec<crate::ui::UiPass> = (0..crate::coop_tags::MAX).map(|_| crate::ui::UiPass::new(&device, config.format)).collect();
        let minimap_ui = crate::ui::UiPass::new(&device, config.format);
        let crowd_ui = crate::ui::UiPass::new(&device, config.format);
        let coop_menu_ui = crate::ui::UiPass::new(&device, config.format);
        let maker_ui = std::array::from_fn(|_| crate::ui::UiPass::new(&device, config.format));
        let lobby_ui = crate::ui::UiPass::new(&device, config.format);
        let title_back_ui = crate::ui::UiPass::new(&device, config.format);
        let title_low_ui = crate::ui::UiPass::new(&device, config.format);
        let pause_ui = crate::ui::UiPass::new(&device, config.format);
        let travel_ui = crate::ui::UiPass::new(&device, config.format);
        let title_press_ui = crate::ui::UiPass::new(&device, config.format);
        crate::bootlog::mark("overlay and menu passes made");
        let mut renderer = Renderer::with_device(device, queue, settings);
        crate::bootlog::mark("renderer made");
        if let Some(f) = fg.as_mut() {
            match f.device_ready(renderer.frame_gen_slot(), (config.width, config.height)) {
                Ok(()) => {
                    crate::bootlog::mark("frame generation on");
                    renderer.set_frame_gen(true);
                }
                Err(e) => {
                    println!("reforged: frame generation off: {e}");
                    crate::bootlog::mark(&format!("frame generation off: {e}"));
                    self.say(format!("Frame generation is off: {e}"));
                    // The device came through Streamline's loader: it must
                    // stay loaded (no slShutdown) while the device lives.
                    if let Some(f) = fg.take() {
                        f.keep_loaded();
                    }
                }
            }
        }
        let fg_on = fg.is_some();
        renderer.set_anti_aliasing(fg_anti_aliasing(self.display.anti_aliasing, fg_on));
        renderer.set_upscale_quality(self.display.upscaling);
        renderer.set_sharpening(self.display.sharpening as f32 / 100.0);
        renderer.set_hud_native(hud_native);
        sor_machine::native::hud::pc::set(hud_native && self.display.hud_pc);
        sor_machine::native::hud::pc::set_modern(self.display.hud_modern);
        renderer.set_hd_movies(self.display.hd_movies, Some(crate::launcher::data_dir().join("movies-hd")));
        renderer.set_pc_frame(self.display.pc_frame);
        renderer.set_ray_tracing_style(self.display.rt_full);
        renderer.set_rt_effects(self.display.reflections, self.display.ambient_occlusion);
        renderer.set_dynamic_lights(self.display.dyn_lights);
        renderer.set_fire_flicker(self.display.fire_flicker);
        renderer.set_embers(self.display.fire_embers);
        renderer.set_stable_lighting(self.display.stable_lighting);
        renderer.set_path_tracing(self.display.path_tracing, self.display.ray_reconstruction);
        renderer.set_tone_mapping(self.display.tone_mapping, self.display.auto_exposure);
        renderer.set_materials(self.display.materials);
        renderer.set_hd_models(self.display.hd_models);
        renderer.set_looks(self.display.looks());
        renderer.set_skin_detail(self.display.eye_gloss, crate::display::sweat_amount(self.display.sweat));
        renderer.set_skin_blood(crate::display::blood_amount(self.display.skin_blood));
        renderer.set_blood_decals(self.display.blood_decals);
        renderer.set_smoke_look(self.display.smoke_realistic);
        sor_machine::native::blood::set_enabled(self.display.skin_blood > 0);
        sor_machine::native::sand::set_enabled(self.display.smoke_realistic);
        renderer.set_strand_hair(self.display.strand_hair);
        renderer.set_world_fx(self.display.world);
        renderer.set_ground_steps(self.ground_steps.clone());
        renderer.set_weather(self.weather_now.clone());
        renderer.set_fog(self.display.fog);
        renderer.set_sky(self.display.sky);
        renderer.set_motion_blur(self.display.motion_blur);
        renderer.set_lens(self.display.lens_glare, self.display.chromatic, self.display.vignette);
        renderer.set_depth_fx(self.display.depth_of_field, self.display.focus_blur, self.display.mist);
        crate::bootlog::mark("renderer settings applied");
        if let Some(vk) = vk {
            renderer.set_vulkan(vk);
        }
        #[cfg(windows)]
        if let Some(dx) = dx {
            renderer.set_dx12(dx);
        }
        crate::bootlog::mark("native Vulkan renderer made");
        renderer.set_texture_replacer(crate::mods::take_textures());
        crate::bootlog::mark("texture packs handed over");
        // 16:9 versions of the game's 4:3 full-screen pictures: mods'
        // wide-art packs in load order, then wide-art\ (wins); each picture
        // shown is also written to wide-art\_dump to extend
        // (SOR_WIDE_ART_DUMP=0 turns that off). wide_art = false in
        // mods.ini turns them all off.
        let (wide_on, wide_packs) = crate::mods::wide_art();
        if wide_on {
            let dump = std::env::var("SOR_WIDE_ART_DUMP").map_or(true, |v| v != "0");
            let dir = crate::display::game_folder().join("wide-art");
            renderer.set_wide_art(Some(Box::new(sor_mod::wideart::WideArtDir::with_packs(&dir, &wide_packs, dump))));
        }
        if xr.is_some() {
            // VR draws each eye as an in-between frame of the kept tick;
            // temporal anti-aliasing would blend the two eyes' pictures.
            renderer.set_vr(true);
            if renderer.anti_aliasing() != sor_render::AntiAliasing::Off {
                println!("reforged: VR: anti-aliasing off while VR runs (it would mix the eyes)");
                renderer.set_anti_aliasing(sor_render::AntiAliasing::Off);
            }
        }
        let settings = renderer.settings();
        sor_render::gpu_log_epoch(crate::picture_log::epoch());
        let mut rt = RenderThread::new(renderer);
        crate::bootlog::mark("render thread started");
        // NGX (DLSS, Ray Reconstruction) starts now, before the first title
        // frame, not during the first load (1.4-1.6 s there, Dec 22).
        rt.run(|r| r.prewarm_boot());
        if let (Some(x), Some(remote)) = (xr, rt.remote()) {
            let m = &self.display.modern;
            match crate::vr::VrRunner::start(x, rt.device.clone(), remote, m) {
                Ok(v) => {
                    self.vr = Some(v);
                    self.say("VR on: put the headset on (Home recentres the view)");
                }
                Err(e) => {
                    println!("reforged: VR could not start: {e}");
                    self.say(format!("VR could not start: {e}"));
                }
            }
        }
        // Auto: flat now, but say so if SteamVR is started later.
        if self.vr.is_none() && self.display.modern.vr == 2 && std::env::var_os("SOR_HEADLESS").is_none() {
            self.vr_watch = Some(crate::vr::VrWatch::start());
        }
        let (picture_tx, pictures) = channel();
        let (replay_tx, replays) = channel();
        self.gpu = Some(Gpu {
            _settle: SettleGpu,
            window,
            surface,
            config,
            present_modes,
            rt,
            fg,
            settings,
            pictures,
            picture_tx,
            frame_gate: Default::default(),
            replays,
            replay_tx,
            held: Vec::new(),
            shown_key: 0.0,
            free_now: false,
            blit,
            perf,
            gpu_timer,
            ui,
            diff_ui,
            browser_ui,
            start_ui,
            loading_ui,
            loading_label_ui,
            marker_ui,
            marker_at: None,
            marker_paint: None,
            tag_ui,
            tag_key: vec![None; crate::coop_tags::MAX],
            coop_ui,
            drop_ui,
            drop_key: None,
            drop_at: None,
            minimap_ui,
            minimap_key: None,
            minimap_ready: false,
            minimap_painter: crate::minimap::Painter::new(),
            crowd_ui,
            crowd_key: None,
            coop_menu_ui,
            maker_ui,
            lobby_ui,
            title_back_ui,
            title_low_ui,
            pause_ui,
            travel_ui,
            title_press_ui,
            coop_at: None,
            coop_fonts: crate::ui::Fonts::new(),
        });
        self.show_window_black();
        Ok(())
    }

    /// Puts one black picture in the (hidden) new window, then shows it:
    /// the window never appears unpainted.
    fn show_window_black(&mut self) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        if let gpu::CurrentSurfaceTexture::Success(f) | gpu::CurrentSurfaceTexture::Suboptimal(f) = gpu.surface.get_current_texture() {
            let view = f.texture.create_view(&gpu::TextureViewDescriptor { format: Some(gpu.config.format), ..Default::default() });
            let mut enc = gpu.rt.device.create_command_encoder(&Default::default());
            let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("first black picture"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::BLACK), store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            gpu.rt.queue.submit([enc.finish()]);
            f.present();
        }
        gpu.window.set_visible(true);
        crate::bootlog::mark("window shown (black)");
    }

    /// The last picture shown, scaled down for a save's thumbnail.
    fn capture_thumb(&mut self) -> Option<crate::save_browser::Thumb> {
        let gpu = self.gpu.as_mut()?;
        let tex = self.picture.clone()?;
        let (w, h, px) = gpu.rt.call(move |r| r.read_rgba(&tex))?;
        crate::save_browser::Thumb::from_frame(w, h, &px)
    }

    /// A snapshot picked in Load Game.
    fn load_picked_snapshot(&mut self, p: &std::path::Path) {
        match self.load_snapshot(p) {
            Ok(()) => self.say("Game loaded"),
            Err(e) => self.say(format!("Could not load: {e}")),
        }
    }

    /// The settings that change how the game plays, as this PC has them
    /// (see `online::NetSettings`).
    fn net_settings(&self) -> crate::online::NetSettings {
        use sor_machine::octavian::Mode;
        let d = &self.display;
        crate::online::NetSettings {
            instant_fades: d.instant_fades,
            blood_pools: d.blood_pools,
            fast_decompress: d.fast_decompress,
            octavian: match d.octavian {
                Mode::Play => 0,
                Mode::Skip => 1,
                Mode::SkipKeepCutscenes => 2,
            },
            octavian_cutscenes: d.octavian_cutscenes,
            octavian_recap: d.octavian_recap,
            octavian_coins: d.octavian_coins,
            title_modern: d.title_modern,
            pause_modern: d.pause_modern,
            draw_distance: d.draw_distance,
            people_detail: d.people_detail,
            circle_back: self.controls.circle_back,
            shake: d.modern.shake,
            sub_size: d.modern.sub_size,
            sub_back: d.modern.sub_back,
            cull: self.cull_now,
            card_messages: d.saves.card_messages,
            guard_sight: d.guard_sight as u8,
            guard_notice: d.guard_notice,
            guard_alarm: d.guard_alarm,
        }
    }

    /// Puts `s` in force (a friend takes the host's; back to its own
    /// after). Only in memory: nothing is written to the ini files.
    fn use_net_settings(&mut self, s: &crate::online::NetSettings) {
        use sor_machine::octavian::Mode;
        let d = &mut self.display;
        d.instant_fades = s.instant_fades;
        d.blood_pools = s.blood_pools;
        d.fast_decompress = s.fast_decompress;
        d.octavian = match s.octavian {
            1 => Mode::Skip,
            2 => Mode::SkipKeepCutscenes,
            _ => Mode::Play,
        };
        d.octavian_cutscenes = s.octavian_cutscenes;
        d.octavian_recap = s.octavian_recap;
        d.octavian_coins = s.octavian_coins;
        d.title_modern = s.title_modern;
        d.pause_modern = s.pause_modern;
        d.draw_distance = s.draw_distance;
        d.people_detail = s.people_detail;
        d.modern.shake = s.shake;
        d.modern.sub_size = s.sub_size;
        d.modern.sub_back = s.sub_back;
        d.saves.card_messages = s.card_messages;
        d.guard_sight = sor_machine::guard_sight::Level::ALL[(s.guard_sight as usize).min(2)];
        d.guard_notice = s.guard_notice;
        d.guard_alarm = s.guard_alarm;
        self.controls.circle_back = s.circle_back;
        self.display.apply_octavian();
        self.display.modern.apply(&self.modern.shake);
        // In force from the very next game frame: these are otherwise only
        // handed on once a frame has run, or before the next picture, and
        // the first shared frame would still run with this PC's own.
        if let Some(t) = &mut self.title {
            t.set_enabled(self.display.title_modern);
            t.before_frame(false);
        }
        if let Some(p) = &mut self.pause_screen {
            p.set_enabled(self.display.pause_modern);
        }
        self.blood.set(self.display.blood_pools);
        self.fades.set(self.display.instant_fades);
        sor_sim::ports::finish::FAST_LZSS.store(self.display.fast_decompress, std::sync::atomic::Ordering::Relaxed);
        self.push_shape();
    }

    /// Online: the settings that change how the game plays stay as they
    /// were when it was handed over. A change made on one PC alone (in F1,
    /// or by resizing the window) would make the games drift apart.
    fn online_pin(&mut self) {
        let Some(o) = self.online.as_ref().filter(|o| o.playing()) else { return };
        let Some(s) = o.settings.clone() else { return };
        if self.net_settings() != s {
            self.use_net_settings(&s);
            self.cull_now = s.cull;
            self.cull.set(s.cull.0, s.cull.1);
            self.say("That setting is shared and stays as the host had it until the online game is over");
        }
    }

    /// What both PCs switch to the game's own screens while online (a
    /// screen only one PC drives would make the games drift apart): the
    /// PC load list, more saves, the travel pop-up, the extra difficulty
    /// levels' overlay. `on` false puts this PC's own choices back.
    fn online_screens(&mut self, on: bool) {
        sor_machine::vr_physical::global().set_online(on);
        if let Some(m) = self.boot.machine() {
            if on {
                m.pc_save.browser = false;
                m.pc_save.shelf_root = None;
            } else {
                self.browser.install(m);
            }
        }
        if on {
            sor_machine::travel::set_mode(sor_machine::travel::Mode::Original);
            self.diff.handle.lock().unwrap_or_else(|e| e.into_inner()).extra_levels = false;
            // One shared camera (see `split_views`, which only turns the
            // split off with the next picture drawn).
            if let Some(h) = &self.coop {
                h.lock().unwrap_or_else(|e| e.into_inner()).split = false;
            }
        } else {
            self.display.apply_travel();
            self.diff.apply(&self.display.difficulty, self.boot.machine());
        }
        if let Some(cm) = &mut self.coop_menu {
            cm.set_enabled(!on && self.controls.coop_title);
        }
    }

    /// Host an online game on the port in controls.ini: the lobby opens.
    fn online_host(&mut self) {
        if self.online.is_some() {
            return self.say("Already online (leave first)");
        }
        let colours = crate::coop_menu::COLOURS.len() as u8;
        crate::online::ROUTER.store(self.controls.online_router, std::sync::atomic::Ordering::Relaxed);
        match crate::online::Online::host(self.controls.online_port, &self.controls.online_name, colours) {
            Ok(mut o) => {
                // At the title: a new game in a co-op mode; in a game:
                // everyone joins it.
                let at_title = self.coop_menu.as_ref().is_some_and(|c| c.at_title);
                o.set_mode(match at_title {
                    true if self.maker.for_online.is_some() => crate::online_lobby::MODE_ARENA,
                    true => 0,
                    false => crate::online_lobby::MODE_HERE,
                });
                let t = self.coop_menu.as_ref().map(|c| c.team_setup).unwrap_or_default();
                o.set_teams(t.size, t.place);
                self.online = Some(o);
                self.lobby_ui.form = None;
                self.lobby_ui.dirty();
                println!("reforged: online: hosting a lobby on port {}", self.controls.online_port);
            }
            Err(e) => self.say(format!("Could not host: {e}")),
        }
    }

    /// Join the host at the address in controls.ini: the lobby opens once
    /// connected.
    fn online_join(&mut self) {
        if self.online.is_some() {
            return self.say("Already online (leave first)");
        }
        crate::online::ROUTER.store(self.controls.online_router, std::sync::atomic::Ordering::Relaxed);
        match crate::online::Online::join(&self.controls.online_address, self.controls.online_port, &self.controls.online_name) {
            Ok(o) => {
                self.online = Some(o);
                self.lobby_ui.form = None;
                self.lobby_ui.dirty();
            }
            Err(e) => self.say(format!("Could not join: {e}")),
        }
    }

    /// Leave the online game (or stop hosting).
    fn online_leave(&mut self) {
        if let Some(o) = self.online.as_mut() {
            o.leave();
        }
    }

    /// The frame cap now: the player's, but at most 60 while the lobby is
    /// up (a still menu; another game on the same GPU needs it more).
    /// Local co-op split screen: asks the co-op hooks to keep the camera
    /// on player 1 and the culling off, and returns this tick's views
    /// (empty: one shared picture, as with the setting off, single player,
    /// online play or a VR headset).
    fn split_views(&mut self) -> Vec<sor_render::SplitView> {
        let want = self.controls.coop_split && self.online.is_none() && self.vr.is_none();
        let views = match &self.coop {
            Some(h) => {
                let mut st = h.lock().unwrap_or_else(|e| e.into_inner());
                st.split = want;
                if want { sor_render::split_views(&st.views) } else { Vec::new() }
            }
            None => Vec::new(),
        };
        self.split_on = views.len() > 1;
        self.cull.set_all(self.split_on);
        views
    }

    fn frame_cap(&self) -> u32 {
        let c = self.display.fps_cap;
        if lobby_up_of(self.online.as_ref(), &self.lobby_ui) && (c == 0 || c > 60) {
            60
        } else {
            c
        }
    }

    /// The lobby screen (or the join form) is up.
    fn lobby_up(&self) -> bool {
        lobby_up_of(self.online.as_ref(), &self.lobby_ui)
    }

    fn lobby_view(&self) -> crate::online_lobby::View {
        lobby_view_of(self.online.as_ref(), self.coop_menu.as_ref(), self.maker.for_online.is_some())
    }

    /// The lobby's buttons and choices, once a tick (before the game
    /// would run).
    fn lobby_frame(&mut self) {
        // From the co-op screen on the title.
        if let Some(item) = self.coop_menu.as_mut().and_then(|c| c.online_pick.take()) {
            match item {
                crate::coop_menu::Item::HostOnline => self.online_host(),
                _ => {
                    let (a, n, p) = (self.controls.online_address.clone(), self.controls.online_name.clone(), self.controls.online_port);
                    self.lobby_ui.open_form(&a, &n, p);
                }
            }
        }
        if !self.lobby_up() || self.settings.open {
            return;
        }
        let typing = self.online.as_ref().is_some_and(|o| o.typing.is_some());
        let mut buttons = 0;
        if !typing {
            buttons = self.controls.keyboard_menu_bits();
            for (a, _) in self.gamepads.pads() {
                buttons |= self.gamepads.menu_buttons_of(a);
            }
        }
        let v = self.lobby_view();
        let act = self.lobby_ui.step(buttons, &v);
        self.lobby_act(act);
    }

    fn lobby_act(&mut self, act: crate::online_lobby::Act) {
        use crate::online_lobby::Act;
        let colours = crate::coop_menu::COLOURS.len() as u8;
        match act {
            Act::None => {}
            Act::Leave => {
                if self.lobby_ui.form.take().is_some() {
                    self.lobby_ui.dirty();
                } else {
                    self.online_leave();
                }
            }
            Act::Name(n) => {
                self.controls.online_name = n.clone();
                self.controls.save();
                if let Some(o) = self.online.as_mut() {
                    o.set_name(&n);
                }
            }
            Act::Colour(d) => {
                if let Some(o) = self.online.as_mut() {
                    o.step_colour(d, colours);
                }
            }
            Act::Team => {
                if let Some(o) = self.online.as_mut() {
                    o.swap_team();
                }
            }
            Act::Teams(t) => {
                if let Some(o) = self.online.as_mut() {
                    o.set_teams(t.size, t.place);
                }
                if let Some(cm) = self.coop_menu.as_mut() {
                    cm.team_setup = t;
                }
            }
            Act::Character(d) => {
                if let Some(o) = self.online.as_mut() {
                    o.step_character(d, crate::coop_menu::CHARACTERS.len() as u8);
                }
            }
            Act::Gear(k, d) => {
                if let Some(o) = self.online.as_mut() {
                    let n = crate::coop_menu::GEAR_NAMES[k as usize % 3].len() as u8;
                    o.step_gear(k as usize % 3, d, n);
                }
            }
            Act::Mode(m) => {
                if let Some(o) = self.online.as_mut() {
                    o.set_mode(m);
                }
            }
            Act::Begin => {
                let Some(o) = self.online.as_mut() else { return };
                o.begin();
                let cfg = o.session_config();
                let mode = o.lobby.mode;
                // The game's own screens from now on (a PC-only screen in
                // the new game's start would wait for a press).
                self.online_screens(true);
                println!("reforged: online: {} players begin {}", cfg.players, crate::online_lobby::MODES[mode as usize % crate::online_lobby::MODES.len()].0);
                if mode != crate::online_lobby::MODE_HERE {
                    if let (Some(cm), Some(h), crate::online_lobby::MODE_ARENA) = (self.coop_menu.as_mut(), self.maker_game.as_ref(), mode) {
                        cm.online_seats(&cfg.names, &cfg.colour_ids, &cfg.chars, &cfg.gear);
                        self.maker.start_online(cm, h);
                    } else if let Some(cm) = self.coop_menu.as_mut() {
                        cm.team_setup = crate::coop_menu::TeamSetup { size: cfg.team_size, place: cfg.team_place };
                        cm.sides = std::array::from_fn(|k| cfg.teams.get(k).copied().unwrap_or(0));
                        cm.start_online(mode, &cfg.names, &cfg.colour_ids, &cfg.chars, &cfg.gear);
                    }
                }
                self.online_started = Some(Instant::now());
            }
            Act::Join(f) => {
                self.controls.online_address = f.address.clone();
                self.controls.online_name = f.name.clone();
                self.controls.save();
                self.online_join();
            }
        }
    }

    /// Online co-op before a tick: connections, the lobby, the hand-over,
    /// chat, the end. True while the game must wait.
    fn online_before(&mut self) -> bool {
        self.lobby_frame();
        let Some(o) = self.online.as_mut() else { return false };
        o.poll(crate::coop_menu::COLOURS.len() as u8);
        if o.want_have {
            // The host asks which memory pages this PC holds: the game
            // waits now, so they stay as they are until its game arrives.
            match self.boot.machine() {
                Some(m) => o.send_have(&m.ram.main),
                None => o.send_have(&[]),
            }
        }
        for l in o.take_log() {
            println!("reforged: online: {l}");
        }
        let notes = std::mem::take(&mut o.notes);
        let starting = matches!(o.phase, crate::online::Phase::Starting);
        let arrived = matches!(o.phase, crate::online::Phase::Arrived(_));
        let needs_hook = o.playing() && o.net.as_ref().is_some_and(|n| n.before_frame.is_none());
        let ended = o.ended.take();
        for n in notes {
            self.say(n);
        }
        if needs_hook {
            // Frames played again after going back are not heard twice.
            let out = self.sound_out.clone();
            let coop = self.coop.clone();
            if let Some(n) = self.online.as_mut().and_then(|o| o.net.as_mut()) {
                n.before_frame = Some(Box::new(move |_m, _ins, again| out.set_discard(again)));
                // Who is away (dropped out) goes to the co-op hook each frame.
                n.coop = coop;
            }
        }
        if let Some(why) = ended {
            self.online_end(why);
            return false;
        }
        self.online_title();
        if starting {
            // Handing a running game over again: it waits with everyone
            // else until it is known who is there and who reaches whom.
            let settled = self.online.as_mut().is_none_or(|o| o.settled());
            if !settled && self.online.as_ref().is_some_and(|o| o.regroup) {
                return true;
            }
            if settled {
                self.online_starting();
            }
        }
        if arrived {
            self.online_load();
        }
        // Joining: this PC's own game is kept as soon as it can be saved
        // (to go back to after), not only once the host's game arrives
        // (a movie or the memory card check at the title would hold up
        // everyone's start meanwhile).
        let keeping = self.online_keeping() || self.online_home_keeping();
        // While the lobby is up this PC's game waits (nobody plays it),
        // except while it is still being kept; the host's runs while a new
        // game is being made ready.
        let Some(o) = self.online.as_ref() else { return false };
        match o.phase {
            crate::online::Phase::Starting | crate::online::Phase::Playing => false,
            crate::online::Phase::Arrived(_) => !keeping,
            crate::online::Phase::Regroup => true,
            _ => !keeping,
        }
    }

    /// Online: the shared game went back to its title (Quit on Game Over or
    /// in the pause menu, the end of the story): the host takes everyone
    /// back to the lobby, and each PC gets its own title back.
    fn online_title(&mut self) {
        let Some(o) = self.online.as_mut() else { return };
        if let Some(n) = o.fresh {
            let t = self.boot.machine().map(|m| sor_machine::transition::travel(m));
            let title = self.boot.machine().is_some_and(|m| sor_machine::transition::at_title(m));
            if n > 0 && !title && t.is_some_and(|t| t.movie || (t.in_area && !t.covered)) || n > 600 {
                o.fresh = None;
            }
        }
        let title = o.playing() && self.boot.machine().is_some_and(|m| sor_machine::transition::at_title(m));
        if !o.host && title && o.fresh.is_none() {
            // The host's word is on its way: the lobby is in view already,
            // not the opening movie.
            o.fresh = Some(0);
        }
        if o.host && o.playing() {
            // Nothing kept to go back to (hosted from a running game):
            // this game's own title, once its menu is up.
            let there = title && (self.online_home.is_ok() || self.online_back.is_some() || self.coop_menu.as_ref().is_some_and(|c| c.at_title));
            if !title {
                self.online_past_title = true;
            } else if there && self.online_past_title {
                o.to_lobby();
            }
        }
        if !std::mem::take(&mut o.home) {
            return;
        }
        let host = o.host;
        self.online_past_title = false;
        self.online_started = None;
        self.online_tries = 0;
        sor_machine::parry::global().set_session(None);
        self.sound_out.set_discard(false);
        // (A friend who took the game over goes back to their own.)
        let kept = if host { self.online_home.as_ref().ok().or(self.online_back.as_ref()) } else { self.online_back.as_ref() }.cloned();
        if let Some((title, own)) = kept {
            match crate::snapshots::decode(&title) {
                Ok((game, fe)) => {
                    if let Err(e) = self.boot.restore_keep_cards(&game) {
                        eprintln!("reforged: online: back to the title: {e}");
                    }
                    if let Err(e) = self.fe.load_state(fe) {
                        eprintln!("reforged: online: graphics state: {e}");
                    }
                }
                Err(e) => eprintln!("reforged: online: the title: {e}"),
            }
            self.boot.set_card_writes(true);
            let theirs = self.net_settings() != own;
            self.use_net_settings(&own);
            if theirs {
                self.display.save();
                self.controls.save();
            }
        }
        if let (Some(cm), Some(h)) = (self.coop_menu.as_mut(), self.maker_game.as_ref()) {
            self.maker.online_over(h, host);
            cm.online_over();
        }
        self.online_screens(false);
        self.hold_pad = true;
        self.modern.watch.jumped();
        self.modern.ch_pic = None;
        self.lobby_ui.dirty();
    }

    /// Hosting from the title: keeps it as soon as it can be saved (see
    /// `online_home`). True while the game must run on for that.
    fn online_home_keeping(&mut self) -> bool {
        let lobby = self.online.as_ref().is_some_and(|o| o.host && matches!(o.phase, crate::online::Phase::Lobby));
        if !lobby || self.online_home.is_ok() || !self.coop_menu.as_ref().is_some_and(|c| c.at_title) {
            return false;
        }
        let Err(since) = &mut self.online_home else { return false };
        let since = *since.get_or_insert_with(Instant::now);
        if self.boot.rewind_ready().is_ok() {
            if let Ok(b) = self.snapshot_bytes() {
                println!("reforged: online: kept the title to go back to ({:.1} s)", since.elapsed().as_secs_f64());
                self.online_home = Ok((b, self.net_settings()));
                return false;
            }
        }
        since.elapsed().as_secs() < 20
    }

    /// Joining: tries to keep this PC's own game (see `online_back`).
    /// True while it is still being tried (the game must run on until it
    /// can be saved); gives up after 20 s.
    fn online_keeping(&mut self) -> bool {
        let joining = self.online.as_ref().is_some_and(|o| !o.host && o.config.is_none());
        if !joining || self.online_back.is_some() || self.online_own_lost {
            return false;
        }
        let since = *self.online_keep_since.get_or_insert_with(Instant::now);
        if self.boot.rewind_ready().is_ok() {
            if let Ok(b) = self.snapshot_bytes() {
                println!("reforged: online: kept this PC's own game ({:.1} s)", since.elapsed().as_secs_f64());
                self.online_back = Some((b, self.net_settings()));
                return false;
            }
        }
        if since.elapsed().as_secs() >= 20 {
            let why = self.boot.rewind_ready().err().unwrap_or_default();
            println!("reforged: online: this PC's own game could not be kept ({why}): joining without it");
            self.online_own_lost = true;
            return false;
        }
        true
    }

    /// Host, after Begin: once the new game has got going (the title left,
    /// any start place used up) and can be saved, hand it over.
    fn online_starting(&mut self) {
        let here = self.online.as_ref().is_some_and(|o| o.lobby.mode == crate::online_lobby::MODE_HERE || o.regroup);
        let waited = self.online_started.map_or(0.0, |t| t.elapsed().as_secs_f64());
        let ready = here
            || self.coop_menu.as_ref().is_some_and(|c| c.running() && !c.at_title && c.start_settled())
            || waited > 90.0;
        if !ready && std::env::var_os("SOR_NET_DEBUG").is_some() {
            static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let s = waited as u64;
            if LAST.swap(s, std::sync::atomic::Ordering::Relaxed) != s {
                let c = self.coop_menu.as_ref().map(|c| (c.running(), c.at_title, c.start_settled()));
                println!("reforged: online: starting {waited:.0} s: (running, at title, start used) {c:?}, game frame {}", self.boot.frames);
            }
        }
        if ready {
            self.online_send();
        }
    }

    /// Host: hands the game to everyone (tried each tick until a snapshot
    /// can be taken).
    fn online_send(&mut self) {
        if let Err(e) = self.boot.rewind_ready() {
            self.online_tries += 1;
            if self.online_tries % 60 == 1 {
                println!("reforged: online: waiting for a frame the game can be saved at ({e})");
            }
            return;
        }
        let Some(cfg) = self.online.as_ref().map(|o| o.session_config()) else { return };
        // The friends come in as players 2.. at the session's first frame,
        // on every PC alike (the co-op hook's state goes with the game).
        if let Some(h) = &self.coop {
            let mut st = h.lock().unwrap_or_else(|e| e.into_inner());
            st.want = cfg.players;
            st.join_now = true;
        }
        if let Some(cm) = self.coop_menu.as_mut() {
            cm.online_seats(&cfg.names, &cfg.colour_ids, &cfg.chars, &cfg.gear);
        }
        self.online_screens(true);
        if let Some(t) = &mut self.title {
            t.before_frame(false);
        }
        let game = match self.boot.net_snapshot() {
            Ok(g) => g,
            Err(e) => {
                self.online_tries += 1;
                if self.online_tries % 60 == 1 {
                    println!("reforged: online: the game cannot be saved yet ({e})");
                }
                return;
            }
        };
        self.online_tries = 0;
        let Some(fe) = self.fe.save_state() else { return };
        self.boot.net_align();
        let shared = self.net_settings();
        let start = crate::online::pack_start(&game, &fe, &shared);
        let phase = self.boot.machine().map_or(0, |m| sor_net::delta::find_phase(&start, &m.ram.main));
        println!("reforged: online: handing over the game ({} KB whole)", start.len() / 1024);
        if let Some(o) = self.online.as_mut() {
            o.settings = Some(shared);
            o.send_game(start, phase);
        }
    }

    /// Friend: loads the host's game and starts playing. This PC's own game
    /// is saved first (to go back to after); until that can be done it
    /// runs on.
    fn online_load(&mut self) {
        if self.online_keeping() {
            return;
        }
        let Some(o) = self.online.as_mut() else { return };
        let crate::online::Phase::Arrived(x) = std::mem::replace(&mut o.phase, crate::online::Phase::Playing) else { return };
        let (cfg, peers, data, me) = *x;
        let r = crate::online::unpack_start(&data).and_then(|(game, fe, settings)| {
            self.boot.net_restore(&game)?;
            if let Err(e) = self.fe.load_state(fe) {
                eprintln!("reforged: online: graphics state: {e}");
            }
            Ok(settings)
        });
        match r {
            Ok(settings) => {
                self.boot.set_card_writes(false);
                // Known to the session first: the culling (`push_shape`)
                // reads the host's view there, and the first tick must
                // already run with it.
                if let Some(o) = self.online.as_mut() {
                    o.settings = Some(settings.clone());
                }
                self.use_net_settings(&settings);
                self.online_screens(true);
                if let Some(cm) = self.coop_menu.as_mut() {
                    cm.online_seats(&cfg.names, &cfg.colour_ids, &cfg.chars, &cfg.gear);
                }
                self.hold_pad = true;
                let o = self.online.as_mut().expect("online");
                if let Err(e) = o.joined(me, cfg, peers) {
                    o.ended = Some(format!("Could not start: {e}"));
                }
            }
            Err(e) => {
                if let Some(o) = self.online.as_mut() {
                    o.ended = Some(format!("Could not load the host's game: {e}"));
                }
            }
        }
    }

    /// Arena Maker and Weekly Challenge: the title is kept while their
    /// screens are up over it, and put back when the place is left.
    fn maker_title(&mut self) {
        let Some(cm) = self.coop_menu.as_mut() else { return };
        let weekly = cm.weekly.on();
        if cm.end_maker && (self.maker.in_place() || weekly) {
            if let Some(b) = self.maker_home.as_ref() {
                match crate::snapshots::decode(b) {
                    Ok((game, fe)) => {
                        if let Err(e) = self.boot.restore_keep_cards(&game) {
                            eprintln!("reforged: arena maker: back to the title: {e}");
                        }
                        if let Err(e) = self.fe.load_state(fe) {
                            eprintln!("reforged: arena maker: graphics state: {e}");
                        }
                    }
                    Err(e) => eprintln!("reforged: arena maker: the title: {e}"),
                }
                self.hold_pad = true;
                self.modern.watch.jumped();
                self.modern.ch_pic = None;
                self.maker_home = None;
                cm.end_maker &= !weekly;
                return;
            }
            cm.end_maker = false;
            if weekly {
                cm.weekly.leave();
            } else {
                self.maker.no_way_back();
            }
        } else if self.maker.up() && cm.maker_up || cm.weekly.open {
            if self.maker_home.is_none() && self.ticks % 10 == 0 && self.boot.rewind_ready().is_ok() {
                self.maker_home = self.snapshot_bytes().ok();
                println!("reforged: arena maker: title kept: {}", self.maker_home.is_some());
            }
        } else if !self.maker.in_place() && !cm.assigning() && !weekly && self.maker_home.is_some() {
            self.maker_home = None;
        }
    }

    /// The session is over: a friend goes back to their own game, the
    /// host plays on alone.
    fn online_end(&mut self, why: String) {
        self.online = None;
        self.online_home = Err(None);
        self.online_past_title = false;
        sor_machine::parry::global().set_session(None);
        self.sound_out.set_discard(false);
        if let Some((back, own)) = self.online_back.take() {
            match crate::snapshots::decode(&back) {
                Ok((game, fe)) => {
                    if let Err(e) = self.boot.restore(&game) {
                        eprintln!("reforged: online: could not go back to this PC's game: {e}");
                    }
                    if let Err(e) = self.fe.load_state(fe) {
                        eprintln!("reforged: online: graphics state: {e}");
                    }
                }
                Err(e) => eprintln!("reforged: online: own game: {e}"),
            }
            self.boot.set_card_writes(true);
            // Any row changed in F1 meanwhile wrote the host's shared ones
            // to this PC's files as well: its own go back there too.
            let theirs = self.net_settings() != own;
            self.use_net_settings(&own);
            if theirs {
                self.display.save();
                self.controls.save();
            }
            self.hold_pad = true;
        } else {
            // This PC's own culling again (see `push_shape`).
            self.push_shape();
        }
        let why = if std::mem::take(&mut self.online_own_lost) {
            format!("{why}. Your own game could not be kept when you joined: you play on in this one, with saving off until you restart")
        } else {
            why
        };
        self.online_keep_since = None;
        self.online_screens(false);
        self.say(why);
    }

    fn say(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        println!("reforged: {msg}");
        self.toast = Some((msg, Instant::now()));
    }

    /// F5: asks for a snapshot (taken by [`Game::snapshot_tick`]).
    fn quick_save(&mut self) {
        if self.snap_pending.is_none() && self.snap_writing.is_none() {
            self.snap_pending = Some(self.ticks + SNAP_PATIENCE);
        }
    }

    /// After a tick: takes a pending snapshot if this frame allows one, and
    /// reports a finished write.
    fn snapshot_tick(&mut self) {
        if let Some(rx) = &self.snap_writing {
            if let Ok(r) = rx.try_recv() {
                self.snap_writing = None;
                match r {
                    Ok(()) => self.say("Game saved (F6 loads it)"),
                    Err(e) => self.say(format!("Could not save: {e}")),
                }
            }
        }
        let Some(deadline) = self.snap_pending else { return };
        match self.boot.snapshot() {
            Ok(game) => {
                self.snap_pending = None;
                let Some(fe) = self.fe.save_state() else {
                    self.say("Could not save: graphics stopped");
                    return;
                };
                // The picture is read here (the GPU is on this thread);
                // it is written beside the file once that is in place.
                let thumb = self.capture_thumb();
                let frame = self.boot.frames;
                let path = crate::snapshots::quick(&self.snap_dir);
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let bytes = crate::snapshots::encode(&game, &fe, frame);
                    let r = crate::snapshots::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()));
                    if r.is_ok() {
                        if let Some(t) = &thumb {
                            crate::save_browser::SaveBrowser::snapshot_thumb(&path, t);
                        }
                    }
                    let _ = tx.send(r);
                });
                self.snap_writing = Some(rx);
                self.say("Saving...");
            }
            Err(why) if self.ticks >= deadline => {
                self.snap_pending = None;
                self.say(format!("Can't save right now: {why}"));
            }
            Err(_) => {}
        }
    }

    /// A snapshot of this moment in F5's file format, or why not.
    fn snapshot_bytes(&mut self) -> Result<Vec<u8>, String> {
        let game = self.boot.snapshot()?;
        let fe = self.fe.save_state().ok_or("graphics stopped")?;
        Ok(crate::snapshots::encode(&game, &fe, self.boot.frames))
    }

    /// The ` key: saves a bug report (see `bugreport`).
    fn bug_report(&mut self) {
        use std::fmt::Write as _;
        let mut game = String::new();
        if let Some(m) = self.boot.machine() {
            let i = sor_machine::debug::info(m);
            let _ = writeln!(game, "area        0x{:x} (door {}, scene {}, next area 0x{:x})", i.area, i.door, i.scene, i.next_area);
            let _ = writeln!(game, "chapter     {} {}", i.chapter, i.chapter_name.as_deref().unwrap_or(""));
            let _ = writeln!(
                game,
                "kind/type   {}/{}  mission {}  story {}  fight {}  difficulty {}  game time {}",
                i.area_kind, i.area_type, i.mission, i.story, i.fight, i.difficulty, i.game_time
            );
        }
        let _ = writeln!(game, "run state   {:?}", self.boot.state);
        let _ = writeln!(game, "delta time  {}", self.display.delta_time);
        let d = &self.display;
        let mut picture = String::new();
        let _ = writeln!(
            picture,
            "mode {}, widescreen {}, aspect {}, hud {}, fov {}, crisp text {}, performance overlay {}",
            d.mode.name(),
            d.widescreen,
            d.aspect.name(),
            d.hud.name(),
            d.fov,
            d.crisp_text,
            d.perf.name()
        );
        if let Some(gpu) = &self.gpu {
            let s = &gpu.settings;
            let _ = writeln!(
                picture,
                "window {}x{}, internal scale {:.2}x{:.2}, renderer aspect {:.3}, fov {:.2}",
                gpu.config.width, gpu.config.height, s.scale[0], s.scale[1], s.aspect, s.fov
            );
        }
        for e in sor_render::effects::Effect::ALL {
            let _ = writeln!(picture, "effect {e:?}: {:?} (strength {:.2})", d.effect(e), d.effect_strength(e));
        }
        // Graphics and snapshot from the same point: both are taken after
        // the last frame handed to the front end.
        let gfx = self.fe.dump_ring();
        let snapshot = self.snapshot_bytes().ok();
        let screenshot = match (self.gpu.as_mut(), self.picture.clone()) {
            (Some(gpu), Some(tex)) => gpu.rt.call(move |r| r.read_rgba(&tex)),
            _ => None,
        };
        let name = self.bugs.start(crate::bugreport::Capture {
            frame: self.boot.frames,
            ticks: self.ticks,
            game,
            picture,
            fps: {
                let mut l = self.timing.stats.lines();
                l.push(self.inbetween.line());
                // A perf test's play figures (from the snapshot load).
                if let Some(r) = self.timing.record.as_ref() {
                    l.extend(r.summary());
                }
                let slow = self.timing.slow.lines(std::time::Instant::now());
                if !slow.is_empty() {
                    l.push(format!("game frames that took long, newest last ({}):", slow.len()));
                    l.extend(slow);
                }
                l
            },
            screenshot,
            gfx,
            snapshot,
        });
        self.say(format!("Saving bug report {name}..."));
    }

    /// F6: loads the quick save.
    fn quick_load(&mut self) {
        let path = crate::snapshots::quick(&self.snap_dir);
        if !path.exists() {
            self.say("No quick save yet (F5 saves)");
            return;
        }
        match self.load_snapshot(&path) {
            Ok(()) => self.say("Game loaded"),
            Err(e) => self.say(format!("Could not load: {e}")),
        }
    }

    /// Loads the snapshot file at `path` (between ticks). On error the
    /// running game is unchanged. Used by F6 and by the save browser.
    pub fn load_snapshot(&mut self, path: &std::path::Path) -> Result<(), String> {
        if self.online.is_some() {
            return Err("not while online (the other player's game would no longer match)".into());
        }
        let file = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (game, fe) = crate::snapshots::decode(&file)?;
        self.boot.restore_keep_cards(&game).map_err(|e| e.to_string())?;
        if let Err(e) = self.fe.load_state(fe) {
            eprintln!("reforged: snapshot graphics state: {e}");
        }
        self.snap_pending = None;
        self.hold_pad = true;
        self.modern.watch.jumped();
        self.modern.ch_pic = None;
        Ok(())
    }

    /// One original frame: input, guest run to the next VBlank, graphics.
    fn tick(&mut self) {
        self.tick_body();
        // Keys tapped since the last tick were seen by this one.
        self.controls.end_tick();
    }

    fn tick_body(&mut self) {
        if self.boot.state != RunState::Running {
            return;
        }
        self.take_import();
        // Online co-op: while the game is handed over, nothing runs.
        if self.online_before() {
            self.take_pictures();
            return;
        }
        self.online_pin();
        let online = self.online.as_ref().is_some_and(|o| o.playing());
        let mut net_input = None;
        if let Some(m) = self.boot.machine() {
            // The debug tools change the game on this PC alone: not online.
            if self.online.is_none() {
                self.debug.before_frame(m);
            }
        }
        let tick = self.ticks;
        self.tick_started = Some(Instant::now());
        self.gamepads.poll();
        self.track_device();
        let menu = self.menus.active(tick);
        self.send_prompts(menu);
        let mut open_tab = None;
        let mut cheat_note: Option<String> = None;
        let mut open_game_page = false;
        let mut want_thumb = false;
        let mut release_capture = false;
        let mut maker_capture = false;
        let mut thumb_for = None;
        if let Some(rt) = self.vr_watch.as_ref().and_then(|w| w.take()) {
            self.vr_watch = None;
            self.say(format!("{rt} is running: restart the game to play in VR"));
        }
        // Game frames so far, for SOR_PERF_PRESS (read before the machine is borrowed).
        let perf_frames = self.boot.frames as u64;
        if let Some(m) = self.boot.machine() {
            // The game's own menus read the controller in the PS2 layout
            // (Cross / A confirms wherever a preset put the main attack).
            let state = if menu || self.maker.up() {
                let map = std::mem::take(&mut self.gamepads.map);
                let s = self.gamepads.state();
                self.gamepads.map = map;
                s
            } else {
                self.gamepads.state()
            };
            // A button tapped between two ticks (seen by the pictures in
            // between) reaches the game once. Changes nothing without them.
            let state = state.map(|mut s| {
                s.buttons = if menu { self.live.taps.reset(s.buttons) } else { self.live.taps.take(s.buttons) };
                s
            });
            // The game's own Options settings (shown on the PC pages), its
            // menu buttons (New / Old) and who is being played.
            crate::game_options::before_frame(m);
            let rumble = self.gamepads.opts.haptics.rumble > 0.0;
            crate::game_options::set(|g| g.vibration = rumble);
            // Online, the game's own options stay as the host's game has
            // them (they are in its memory, on both PCs).
            if !online {
                crate::game_options::sync(m);
                crate::game_options::menu_buttons(m, self.controls.circle_back);
            }
            // Co-op seats from the assign screen: player 1 plays only with
            // their own device; the keyboard may belong to another player.
            let assign = self.gamepads.assign;
            let kb_seat = assign.and_then(|a| a.iter().position(|d| *d == Some(crate::gamepad::Device::Keyboard)));
            let mut kb_pad = None;
            let mut pad = match (assign, kb_seat) {
                (Some(_), Some(0)) => self.controls.pad_with(None),
                (Some(_), Some(_)) => {
                    kb_pad = Some(self.controls.pad_with(None));
                    crate::input::pad_from_state(state.unwrap_or_default())
                }
                _ => self.controls.pad_with(state),
            };
            // Online with the PC settings open: the game runs on with
            // nothing pressed (the menu has the buttons).
            let lobby = lobby_up_of(self.online.as_ref(), &self.lobby_ui);
            if lobby || (online && (self.settings.open || self.online.as_ref().is_some_and(|o| o.typing.is_some()))) {
                pad = Default::default();
                pad.sticks = [0x80; 4];
                pad.connected = true;
                self.hold_pad = true;
            }
            // Just after the PC settings menu closed: nothing reaches the
            // game until everything is let go.
            if self.hold_pad {
                if pad.buttons == 0 && pad.sticks == [0x80; 4] {
                    self.hold_pad = false;
                } else {
                    pad = Default::default();
                    pad.sticks = [0x80; 4];
                }
            }
            // VR motion controllers (buttons, sticks, gestures, parry).
            if let Some(v) = self.vr.as_ref().filter(|v| v.running()) {
                let vp = v.take_pad();
                crate::vr_hands::merge(&vp, &mut self.vr_pulse, &mut pad);
                self.vr_snap += vp.snap;
                for _ in 0..vp.parries {
                    sor_machine::parry::global().press(0);
                }
            }
            // SOR_PERF_PRESS: a perf test's scripted presses (pause and
            // resume, to time a paused frame), held 6 game frames each.
            if let Some(t) = self.perf_test.as_ref().filter(|t| t.phase == 1) {
                let f = perf_frames.saturating_sub(t.start_frame);
                for &(at, b) in &t.presses {
                    if (at..at + 6).contains(&f) {
                        pad.buttons |= b;
                    }
                }
                for &(from, to, x) in &t.turns {
                    if (from..to).contains(&f) {
                        pad.sticks[0] = x;
                    }
                }
                for &(from, to, y) in &t.moves {
                    if (from..to).contains(&f) {
                        pad.sticks[3] = y;
                    }
                }
                if t.fight > 0 {
                    if f == FIGHT_WARP {
                        let ok = sor_machine::debug::warp(m, sor_machine::debug::Place { area: 0x71, ..Default::default() });
                        println!("perf test: the fight's arena {}", if ok { "is loading" } else { "was refused" });
                    }
                    if FIGHT_OPENING.iter().any(|&at| (at..at + 5).contains(&f)) {
                        pad.buttons |= btn::CROSS;
                    }
                    if f >= FIGHT_FROM {
                        if f % 10 < 5 {
                            pad.buttons |= btn::SQUARE;
                        }
                        if f % t.fight == 0 {
                            sor_machine::debug::hunt(m, None, 0);
                        }
                        self.display.cheats.one_hit = f >= FIGHT_KILL;
                    }
                }
            }
            // Modern menu buttons: Circle backs out (the game's Triangle)
            // and only Cross confirms.
            if menu && self.controls.circle_back && pad.buttons & btn::CIRCLE != 0 {
                pad.buttons = (pad.buttons & !btn::CIRCLE) | btn::TRIANGLE;
            }
            // Esc means Back in menus and Pause / Resume in play, never
            // "go": in a menu (the title, its More Modes screens, Options,
            // a Yes / No choice...) its Start becomes the game's Back
            // (Triangle); on Press Start it does nothing. The pause menu's
            // list keeps Start (Esc resumes; from its Memo, Stats... Esc
            // goes back to the list), and so do cutscenes (Esc skips).
            // One press is one thing: once Esc went Back (or did nothing),
            // it stays swallowed until let go, so the screen it lands on
            // never sees it as Start.
            if !self.controls.esc_only_start() {
                self.esc_back = false;
            } else if pad.buttons & btn::START != 0 {
                let press = self.title.as_ref().is_some_and(|t| t.press_up);
                let more = self.coop_menu.as_ref().is_some_and(|c| c.open);
                if self.esc_back {
                    pad.buttons &= !btn::START;
                } else if press && !more {
                    pad.buttons &= !btn::START;
                    self.esc_back = true;
                } else if (menu && (!self.menus.pause_active(tick) || self.menus.pause_screen_open(tick) || self.menus.choice_up(tick))) || more {
                    pad.buttons = (pad.buttons & !btn::START) | btn::TRIANGLE;
                    self.esc_back = true;
                }
            }
            // On the game's Options screen L1 / R1 step to the PC pages
            // (the tabs drawn over it), so they do not reach the game.
            // The game's Options screen: the PC settings open on their Game
            // page in its place (unless the original screen is chosen), and
            // the game's screen is left when they close.
            if !self.menus.options_active(tick) {
                self.options_redirect = 0;
            } else if !self.controls.original_options && self.options_redirect == 0 && self.menus.options_list_up(tick) {
                self.options_redirect = 1;
                open_game_page = true;
                println!("reforged: the game's Options list is up: PC settings open in its place ({})", self.menus.describe());
            }
            // On the pause menu's list too, but not on its screens: there
            // L1 / R1 turn the Salvo List's pages.
            if self.menus.options_active(tick) || (self.menus.pause_active(tick) && !self.menus.pause_screen_open(tick)) {
                let bits = pad.buttons & (btn::L1 | btn::R1);
                let new = bits & !self.tab_bits;
                self.tab_bits = bits;
                pad.buttons &= !(btn::L1 | btn::R1);
                if new & btn::R1 != 0 {
                    open_tab = Some(0);
                } else if new & btn::L1 != 0 {
                    open_tab = Some(3);
                }
            } else {
                self.tab_bits = pad.buttons & (btn::L1 | btn::R1);
            }
            self.menus.difficulty_overlay = self.diff.active;
            self.menus.online = self.online.is_some();
            pad.buttons |= self.menus.before_frame(m, tick);
            if self.options_test.is_some() {
                let on_row = self.menus.on_options_row(m, tick);
                if let Some(t) = self.options_test.as_mut() {
                    pad.buttons |= t.buttons;
                    t.buttons = 0;
                    t.on_row = on_row;
                }
            }
            // The play test presses the controller itself.
            if let Some(t) = self.play_test.as_mut() {
                t.pad(&mut pad);
            }
            // Options on the title or pause menu: the PC settings open on
            // their Game page and the confirm never reaches the game, so
            // its own Options screen never starts (unless the original
            // screen is chosen in the settings).
            // Start confirms only on the title: on the pause menu it
            // resumes the game, wherever the cursor is.
            let start = if self.menus.title_up(tick) { btn::START } else { 0 };
            let confirm = btn::CROSS | start | if self.controls.circle_back { 0 } else { btn::CIRCLE };
            let pressed = pad.buttons & !self.menu_prev & confirm;
            self.menu_prev = pad.buttons;
            if pressed != 0 && !self.controls.original_options && self.menus.on_options_row(m, tick) {
                pad.buttons &= !confirm;
                self.menu_prev = 0;
                self.menus.cancel_confirm();
                self.options_from_pause = self.menus.pause_active(tick);
                open_game_page = true;
                println!("reforged: Options chosen: PC settings open in place of the game's screen");
            }
            let (moved, clicked) = self.menus.overlay_input;
            // Going to the Arena Maker's map: the difficulty is asked when
            // an arena is played, not when one is made. The weekly
            // challenge is the same for everyone: always on Normal.
            let weekly = self.coop_menu.as_ref().filter(|_| self.online.is_none()).map_or((false, false), |c| (c.weekly.way(), c.weekly.lines_up()));
            if weekly.1 {
                crate::chapter_unlocks::set_level(m, sor_machine::difficulty::Level::Normal, &self.display.difficulty.custom);
            }
            if self.diff.active && (self.maker.loading() || weekly.0) {
                pad.buttons = if tick % 16 < 4 { btn::CROSS } else { 0 };
            }
            pad.buttons |= self.diff.before_frame(&pad, self.menus.pos, moved, clicked);
            // Co-op from the title: its screen takes the input while open.
            if let Some(cm) = &mut self.coop_menu {
                // Online, the host's new game starts through the title's
                // co-op line too.
                let starting = self.online.as_ref().is_some_and(|o| matches!(o.phase, crate::online::Phase::Starting));
                let local = self.online.is_none();
                let offer = crate::coop_menu::Offer {
                    coop: self.controls.coop_title && local,
                    endless: self.display.modern.endless_title && local,
                    chapters: self.display.modern.chapter_title && local,
                    trial: self.display.modern.trial_title && local,
                    maker: self.display.modern.maker_title && local,
                    rush: self.display.modern.boss_rush_title && local,
                    weekly: self.display.modern.weekly_title && local,
                    teams: self.display.modern.team_fights_title && local,
                };
                cm.cheating = self.display.cheats.any() || self.debug.helps();
                cm.set_offer(offer, starting);
                cm.online_me = self.online.as_ref().filter(|_| online).map(|o| o.me);
                cm.paused = self.menus.pause_active(tick);
                cm.level = if cm.rush.on() { sor_machine::difficulty::current(m) } else { None };
                cm.arena_tips_shown = self.display.modern.arena_tips;
                cm.extras = crate::coop_menu::Extras {
                    kills: self.controls.coop_kills,
                    colours: self.controls.coop_colours,
                    tags: self.controls.coop_tags,
                };
                cm.mix_opts = crate::coop_menu::MixOpts {
                    places: self.display.modern.mix_places,
                    weather: self.display.modern.mix_weather,
                    modifiers: self.display.modern.mix_mods,
                };
                *self.weather_now.lock().unwrap_or_else(|e| e.into_inner()) = cm.weather();
                // Every device, for the assign screen.
                let devs: Vec<crate::coop_menu::DevIn> = if cm.open || cm.trial_picking() {
                    let mut v = vec![crate::coop_menu::DevIn {
                        dev: crate::gamepad::Device::Keyboard,
                        name: "Keyboard".into(),
                        buttons: self.controls.keyboard_menu_bits(),
                    }];
                    for (a, name) in self.gamepads.pads() {
                        v.push(crate::coop_menu::DevIn { dev: crate::gamepad::Device::Pad(a), name, buttons: self.gamepads.menu_buttons_of(a) });
                    }
                    v
                } else {
                    Vec::new()
                };
                if let Some(t) = self.online_test.as_mut().filter(|_| online) {
                    if cm.trial_picking() {
                        pad.buttons = t.card();
                        t.ticks_card += 1;
                    } else {
                        t.ticks_card = 0;
                    }
                }
                let mut maker_pad = pad;
                // A movie (the opening after Quit) shows no fight score.
                cm.movie_on(sor_machine::transition::travel(m).movie);
                if cm.before_frame(&pad, self.menus.pos, moved, clicked, self.gamepads.seat2.is_some(), &devs) {
                    pad.buttons = 0;
                    pad.sticks = [0x80; 4];
                }
                // A made arena online: the same card on every PC; the
                // weather is set while the host still has the game alone.
                if let (Some(h), Some(o)) = (self.maker_game.as_ref(), self.online.as_ref()) {
                    self.maker.online_frame(h, cm);
                    if matches!(o.phase, crate::online::Phase::Starting) && self.maker.in_place() {
                        cm.maker_sky(self.maker.sky());
                    }
                }
                let trip = sor_machine::transition::travel(m);
                self.maker.playing = trip.in_area;
                // Arena Maker: its screens over the title and over the
                // place an arena is made in.
                if let Some(h) = self.maker_game.as_ref().filter(|_| self.online.is_none()) {
                    if cm.maker_up && !self.maker.up() && !self.maker.in_place() && !cm.assigning() && !cm.maker_begin {
                        self.maker.open();
                    }
                    let was = self.maker.up();
                    if self.maker.up() || self.maker.in_place() || cm.assigning() || cm.maker_begin {
                        self.maker.before_frame(m, h, cm, &mut maker_pad, &devs);
                        if self.maker.in_place() || self.maker.up() {
                            pad = maker_pad;
                        }
                    }
                    if self.maker.in_place() {
                        cm.maker_sky(self.maker.sky());
                    }
                    // From the title until the game's own loading screen (or
                    // the place) is up; the difficulty question stays in view.
                    let there = crate::arena_editor::arrived(h);
                    self.maker.there = there;
                    // Quit (Game Over, pause menu) goes on to the game's
                    // opening movie: back to the list instead.
                    if there && trip.movie && self.maker.in_place() {
                        cm.end_maker = true;
                    }
                    self.maker.way = self.maker.in_place() && !there && (cm.at_title || self.maker.way);
                    self.maker.cover = self.maker.way && !self.diff.active && !cm.assigning();
                    if self.maker.up() && self.controls.captured {
                        release_capture = true;
                    }
                    if was != self.maker.up() {
                        self.controls.clear();
                        // Walking off with the mouse in use: it looks around.
                        maker_capture = !self.maker.up() && self.maker.walking() && !self.maker.by_pad();
                    }
                }
                self.gamepads.assign = if cm.session && self.online.is_none() { cm.chosen } else { None };
                // Cheats: the title's Cheats line and Disco armour.
                let cheats_off = self.online.is_some();
                let open_cheats = {
                    let mut t = cm.title.lock().unwrap_or_else(|e| e.into_inner());
                    t.cheats = self.display.cheats.title_line && !cheats_off;
                    std::mem::take(&mut t.cheats_chosen)
                };
                if open_cheats {
                    open_tab = Some(usize::MAX);
                }
                if let Some(col) = self.cheats.disco(&self.display.cheats, cheats_off) {
                    sor_machine::coop_look::lock(&cm.look).colour[0] = Some(col);
                }
            }
            // Cheats: the game side follows F1 > Cheats; button codes.
            {
                let cheats_off = self.online.is_some();
                let over = self.diff.handle.lock().unwrap_or_else(|e| e.into_inner()).enemy_override.clone();
                if let Some(n) = self.cheats.before_frame(m, &mut self.display.cheats, cheats_off, &over) {
                    cheat_note = Some(n);
                }
                if self.display.cheats.codes && !cheats_off {
                    if let Some(id) = self.cheats.codes.feed(pad.buttons, tick) {
                        let n = self.display.cheats.code_entered(id);
                        self.display.cheats.save();
                        println!("reforged: {n}");
                        cheat_note = Some(n);
                    }
                }
            }
            // Load Game's save list: while it is up the title waits and
            // gets no buttons.
            // The title's More Modes screens too: the pointer is theirs,
            // never the title list's underneath.
            let more_open = self.coop_menu.as_ref().is_some_and(|c| c.open);
            let lobby = lobby_up_of(self.online.as_ref(), &self.lobby_ui);
            self.menus.browser_overlay = self.browser.active || self.start_card.active() || more_open || lobby || self.card_mouse.is_some();
            // The Trial's pick card: a free pointer while it is up, and the
            // mouse back to the camera when the fight goes on.
            let picking = self.coop_menu.as_ref().is_some_and(|c| c.trial_picking());
            if picking && self.card_mouse.is_none() {
                self.card_mouse = Some(self.controls.captured);
                release_capture |= self.controls.captured;
            } else if !picking && self.card_mouse.take() == Some(true) {
                maker_capture = true;
            }
            if (self.browser.active || lobby) && self.controls.captured {
                // The list is used with a free pointer.
                release_capture = true;
            }
            // More than ten saves (F1 > Saves): the shelf's folder, or none.
            let shelf = if self.display.saves.more_saves && self.online.is_none() { self.browser.root() } else { None };
            if m.pc_save.shelf_root.as_deref() != shelf {
                m.pc_save.shelf_root = shelf.map(std::path::Path::to_path_buf);
            }
            // F1 > Saves "Loading and saving messages" (online: the host's).
            m.pc_save.show_card_messages = self.display.saves.card_messages;
            if self.online.is_none() && self.browser.before_frame(m, &pad, self.menus.pos, moved, clicked) {
                pad.buttons = 0;
                pad.sticks = [0x80; 4];
            }
            // Leaving the title (New Game, Continue, a picked save): a
            // card says so and the game gets no buttons until it is in.
            if self.start_card.before_frame(m, self.display.title_modern) {
                pad.buttons = 0;
                pad.sticks = [0x80; 4];
            }
            // Saving: keep the picture when a mission ends, write it with
            // the save that follows.
            if std::mem::take(&mut m.pc_save.thumb_now) {
                want_thumb = true;
            }
            thumb_for = m.pc_save.thumb_for.take();
            // PC cutscene skip: holding Start skips the running in-engine
            // scene as soon as the game can (sor-machine makes the game's
            // own skip run).
            m.skip_event = self.controls.skip_cutscenes && pad.buttons & btn::START != 0;
            // Native mouse look: the mouse turns the camera by angle while it
            // is captured and keyboard and mouse are in use.
            let look = self.controls.take_look();
            // VR is always first person (third person in a headset is
            // janky): the orbit camera at Agrippa's eyes while the headset
            // runs, whatever F1 > Controller > Camera says for the screen.
            let vr_eyes = self.vr.as_ref().is_some_and(|v| v.running());
            let orbit_camera = self.controls.orbit_camera || vr_eyes;
            m.lock_watch = self.controls.lockon_marker || self.controls.lockon_toggle || orbit_camera;
            let lock = m.lock_out;
            let locked = !menu && lock.is_some_and(|l| l.held);
            self.look_locked = locked;
            // Gyro aim (DualSense / DualShock 4), in camera degrees; not
            // in menus or while locked on (the lock-on camera frames the
            // target itself).
            let gyro = self.gamepads.gyro_look(menu || locked);
            let gyro = self.live.take_gyro(gyro, menu || locked);
            // Lock-on and crouch toggles, the switch-target flick and the
            // camera's turning: `live_input`, shared with the pictures
            // drawn between ticks.
            let raw = Raw {
                pad,
                look,
                gyro,
                switch: self.controls.take_switch(),
                lock_tap: self.controls.pad_lock_toggle.is_some_and(|b| self.gamepads.held(b)),
                snap: if orbit_camera { std::mem::take(&mut self.vr_snap) } else { 0.0 },
                lock,
                menu,
                captured: self.controls.captured,
                own_mouse: self.device.is_none(),
            };
            let shaped = self.shaper.step(&ShapeOptions::of(&self.controls, orbit_camera), &raw);
            pad = shaped.pad;
            m.crowd_latched = shaped.latched;
            m.first_person = orbit_camera && (self.controls.first_person || vr_eyes);
            m.camera_shared = false;
            m.orbit = shaped.orbit;
            m.cam_mouse = shaped.cam_mouse;
            // The travel map in the hub: hold Select (the game's map
            // button) or press the travel map key. Select is held back
            // while it might become a hold; a tap reaches the game when it
            // is let go.
            let travel_key = self.controls.take_travel_key();
            let hub_on = self.display.travel_anywhere
                && self.online.is_none()
                && sor_machine::travel::mode() == sor_machine::travel::Mode::Menu
                && self.travel_hook.is_some()
                && !menu;
            let sel = pad.buttons & btn::SELECT != 0;
            if !sel {
                if self.hub_select.is_some_and(|n| n > 0 && n < HUB_HOLD) {
                    self.hub_tap = 3;
                }
                self.hub_select = Some(0);
            } else if let Some(n) = self.hub_select {
                if n == 0 && !(hub_on && sor_machine::travel::here(m).is_some()) {
                    self.hub_select = None;
                } else {
                    pad.buttons &= !btn::SELECT;
                    self.hub_select = Some(n + 1);
                    if n + 1 == HUB_HOLD {
                        self.hub_open = true;
                    }
                }
            }
            if self.hub_tap > 0 {
                self.hub_tap -= 1;
                pad.buttons |= btn::SELECT;
            }
            if travel_key && hub_on {
                self.hub_open = true;
            }
            // Analog pressure (off by default: the game never reads it).
            if let Some(p) = self.gamepads.pressure(pad.buttons) {
                pad.pressure = Some(p);
            }
            if online {
                // Online: this PC's player, sent to the other PC; the
                // session puts everyone's input in before each frame.
                let ask = self.coop_menu.as_ref().map_or(0, |c| c.trial_ask);
                if let Some(t) = self.online_test.as_mut().filter(|_| ask == 0) {
                    pad = t.pad(pad);
                    if let Some(b) = t.quit_pad().filter(|_| self.online.as_ref().is_some_and(|o| o.host)) {
                        pad.buttons = b;
                        pad.sticks = [0x80; 4];
                        // (Held Start also skips a movie, as offline.)
                        m.skip_event = b & btn::START != 0;
                    } else if t.past_quit() && self.online.as_ref().is_some_and(|o| o.host) && sor_machine::transition::at_title(m) {
                        // On past the opening movie and Press Start.
                        pad.sticks = [0x80; 4];
                        let tick_no = t.since.elapsed().as_millis() / 16;
                        pad.buttons = if tick_no % 60 < 4 { btn::START } else { 0 };
                        m.skip_event = pad.buttons != 0;
                    }
                }
                net_input = Some(sor_net::NetInput { ask, ..sor_net::NetInput::pad(&pad).with_host(m) });
            } else {
                m.trial_asks = [0; 4];
                // Online test, host starting a mode: confirm whatever
                // the new game's start asks (difficulty) as a player would.
                if let Some(t) = self.online_test.as_ref().filter(|t| t.host && t.phase == 1) {
                    if (t.since.elapsed().as_millis() / 250) % 4 == 0 {
                        pad.connected = true;
                        pad.buttons |= btn::CROSS;
                    }
                }
                // Online, host, after Begin: the lobby is drawn over the new
                // game's own questions (the difficulty), and the player's
                // buttons belong to the lobby (Cross there is "Leave"), so
                // they are answered here with what they offer first.
                if let Some(t) = self.online_started.filter(|_| {
                    self.online.as_ref().is_some_and(|o| {
                        o.host && !o.regroup && o.lobby.mode != crate::online_lobby::MODE_HERE && matches!(o.phase, crate::online::Phase::Starting)
                    }) && self.coop_menu.as_ref().is_some_and(|c| !c.running() || c.at_title || !c.start_settled())
                }) {
                    pad.connected = true;
                    pad.buttons = if (t.elapsed().as_millis() / 250) % 4 == 0 { btn::CROSS } else { 0 };
                }
                // Input latency: a pad change counts from this poll (XInput
                // keeps no time of its own).
                if crate::picture_log::on() && self.last_pad.is_some_and(|p| p != (pad.buttons, pad.sticks)) {
                    self.last_input = self.last_input.max(self.tick_started);
                }
                self.last_pad = Some((pad.buttons, pad.sticks));
                let pushed = |a: u8, b: u8| a.abs_diff(0x80).max(b.abs_diff(0x80)) > 0x20;
                let orbit = m.orbit.is_some_and(|o| o.yaw != 0.0 || o.pitch != 0.0);
                self.timing.doing.turning = orbit || m.cam_mouse.is_some_and(|c| c.yaw != 0) || pushed(pad.sticks[0], pad.sticks[1]);
                self.timing.doing.walking = pushed(pad.sticks[2], pad.sticks[3]);
                m.plat.pads.set_input(0, pad);
                if self.selfcheck.is_some() {
                    net_input = Some(sor_net::NetInput::pad(&pad).with_host(m));
                }
            }
            // Local co-op: player 2's controller on the multitap's slot B,
            // where the game reads player 2. Joins (drop-in) when it
            // presses Start with the option on.
            if self.online.as_ref().is_some_and(|o| o.regroup) {
                // Host, handing a running game over again: the seats stay
                // as the session had them (nobody else plays meanwhile).
                for k in 1..4 {
                    m.plat.pads.set_player_input(k, sor_net::NetInput::away().pad_input());
                }
            } else if let (true, Some(h), Some(o)) = (online, &self.coop, &self.online) {
                // Online: the seats are the session's.
                let mut st = h.lock().unwrap_or_else(|e| e.into_inner());
                st.want = o.players;
                if let Some(cm) = self.coop_menu.as_ref() {
                    st.chars = crate::coop_menu::char_ids(&cm.chars);
                    st.gear = crate::coop_menu::gear_ids(&cm.gear);
                }
                for l in st.log.drain(..) {
                    println!("reforged: {l}");
                }
            } else if let Some(h) = &self.coop {
                // A co-op mode from the title arms the seat too.
                let armed = self.controls.local_coop || self.coop_menu.as_ref().is_some_and(|c| c.arms_seats());
                // With the assign screen's seats, nobody drops in by Start.
                self.gamepads.coop_armed = armed && assign.is_none();
                if !armed {
                    self.gamepads.seat2 = None;
                }
                let seated = self.gamepads.seat2.is_some();
                let players = match assign {
                    Some(a) => a.iter().filter(|d| d.is_some()).count().max(1) as u8,
                    None if seated => 2,
                    None => 1,
                };
                {
                    let mut st = h.lock().unwrap_or_else(|e| e.into_inner());
                    let more = players > st.want.max(1);
                    st.away = 0;
                    st.want = players;
                    // The assign screen's characters (players 2-4).
                    (st.chars, st.gear) = match self.coop_menu.as_ref() {
                        Some(cm) if cm.session && assign.is_some() => (crate::coop_menu::char_ids(&cm.chars), crate::coop_menu::gear_ids(&cm.gear)),
                        _ => ([None; 4], [[0; 3]; 4]),
                    };
                    if std::mem::take(&mut self.gamepads.seat2_joined) || (more && assign.is_some()) {
                        st.join_now = true;
                        println!("reforged: {players} players");
                    }
                    for l in st.log.drain(..) {
                        println!("reforged: {l}");
                    }
                }
                if let Some(a) = assign {
                    for (k, d) in a.iter().enumerate().skip(1) {
                        let input = match d {
                            Some(crate::gamepad::Device::Pad(_)) => crate::input::pad_from_state(self.live.seat_taps[k].step(self.gamepads.seat_state(k).unwrap_or_default(), menu)),
                            Some(crate::gamepad::Device::Keyboard) => kb_pad.unwrap_or_else(|| crate::input::pad_from_state(Default::default())),
                            None => continue,
                        };
                        m.plat.pads.set_player_input(k, input);
                    }
                    if players <= 1 && m.plat.pads.tap.iter().any(|p| p.input.0.connected) {
                        m.plat.pads.unplug_tap();
                    }
                } else if seated {
                    let s2 = self.live.seat_taps[1].step(self.gamepads.seat_state(1).unwrap_or_default(), menu);
                    m.plat.pads.set_player_input(1, crate::input::pad_from_state(s2));
                } else if m.plat.pads.tap.iter().any(|p| p.input.0.connected) {
                    m.plat.pads.unplug_tap();
                }
            }
        }
        if want_thumb {
            self.browser.pending_thumb = self.capture_thumb();
        }
        if let Some(f) = thumb_for {
            let shot = self.browser.pending_thumb.is_none().then(|| self.capture_thumb()).flatten();
            self.browser.save_thumb(f, || shot);
        }
        if let Some(p) = self.browser.take_snapshot() {
            // Snapshots: loads the picked file (the title is back on its
            // menu under it).
            self.load_picked_snapshot(&p);
        }
        if release_capture {
            self.set_capture(false);
        } else if maker_capture {
            self.set_capture(true);
        }
        self.maker_title();
        if open_game_page {
            self.open_settings(false, 3);
            return;
        }
        if let Some(n) = cheat_note {
            self.say(n);
        }
        if open_tab == Some(usize::MAX) {
            println!("reforged: Cheats chosen on the title: F1 > Cheats");
            self.open_settings(false, crate::settings_menu::CHEATS_TAB);
            return;
        }
        if let Some(t) = open_tab {
            self.open_settings(true, t);
            return;
        }
        let mut outs = if online {
            let input = net_input.unwrap_or_default();
            self.game_step_watch();
            let (boot, o) = (&mut self.boot, self.online.as_mut().expect("online"));
            let r = self.timing.time(Part::Sim, || o.step(boot, input));
            self.sound_out.set_discard(false);
            match r {
                Some(v) => v,
                None => {
                    // Waiting for the other PC's input: the picture stays.
                    self.take_pictures();
                    return;
                }
            }
        } else if let (Some(sc), Some(input)) = (self.selfcheck.as_mut(), net_input) {
            // Debug (SOR_SELFCHECK): rollbacks on one PC, checked.
            let outs = sc.step(&mut self.boot, input);
            for l in sc.log.drain(..) {
                println!("reforged: {l}");
            }
            outs
        } else {
            let ran = Instant::now();
            let sim = self.timing.sim_total();
            let out = self.game_frame();
            if sor_machine::tick_log::on() {
                let ms = (self.timing.sim_total() - sim).as_secs_f64() * 1000.0;
                let tick = self.boot.frames as u64;
                if let Some(m) = self.boot.machine() {
                    sor_machine::tick_log::note(m, out.native.as_ref().map(|n| &n.0), tick, crate::picture_log::ms(ran), ms);
                }
            }
            ram_hash_log(self.ticks, self.boot.machine().map(|m| &m.ram.main[..]));
            // The end of the game's frame runs without the waiting call (the
            // frame's draws are taken out of the machine): a picture that
            // finished meanwhile is shown now, before the frame's own work
            // (show-wake-v1).
            if show_wake() && show_in_sim() && self.pump_ok() {
                self.show_waiting();
            }
            vec![out]
        };
        let out = outs.pop().unwrap_or_default();
        // Frames played again after going back (online) are not drawn:
        // only what they hand the renderer to keep (meshes, textures).
        // The game sends a frame's drawing a tick after building its 3D
        // scene, so the picture drawn next is of the last one's scene.
        let last = outs.len().saturating_sub(1);
        for (k, extra) in outs.into_iter().enumerate() {
            self.drop_frame(extra, k == last);
        }
        let saved = self.boot.machine().and_then(|m| m.pc_save.saved.take());
        if let (Some(_), Some(o)) = (saved, self.online_back.as_ref().and(self.online.as_ref())) {
            let host = o.config.as_ref().and_then(|c| c.names.first().cloned()).unwrap_or_else(|| "The host".into());
            self.say(format!("{host}'s game saved (on their PC)"));
        } else if let Some(f) = saved {
            self.say(format!("Progress saved (save {})", f + 1));
        }
        if let Some(m) = self.boot.machine() {
            // Haptics: the game's motors (read, not taken, so the pad's
            // state is untouched), its vibration events and the player's
            // health for the lightbar.
            // Only this PC's own player's: online that is our seat (its
            // motors are on the multitap slot the game rumbles for it),
            // and in local co-op player 1's, so nobody feels another
            // player's steps and hits.
            let seat = self.online.as_ref().map_or(0, |o| o.me);
            let motors = match seat {
                0 => m.plat.pads.ports[0].actuator,
                k => m.plat.pads.tap.get(k - 1).map_or([0; 6], |p| p.actuator),
            };
            self.mixer.set_motors(motors);
            self.mixer.set_health(sor_machine::haptics::player_health(m, seat));
            if let Some(q) = &self.haptic_events {
                let evs = std::mem::take(&mut *q.lock().unwrap_or_else(|e| e.into_inner()));
                for e in evs.iter().filter(|e| e.pad as usize == seat) {
                    // The mixer works for "this PC's pad" (pad 0).
                    self.mixer.event(&sor_machine::haptics::Event { pad: 0, ..*e }, &self.gamepads.map);
                }
            }
            let paused = self.menus.active(tick);
            self.gamepads.haptics(&mut self.mixer, paused);
            self.menus.after_frame(m, tick);
            if self.resume_hold > 0 {
                self.resume_hold -= 1;
                self.resume_clear = if self.menus.pause_active(tick) { 0 } else { self.resume_clear.saturating_add(1) };
                if self.resume_clear >= 20 {
                    self.resume_hold = 0;
                }
                if self.resume_hold == 0 {
                    self.ui_shown = UiShown::Nothing;
                }
            }
            if let Some(t) = &mut self.title {
                t.update(tick, self.diff.active);
                // Window shares -> shares of the menu rectangle the pointer
                // is measured in.
                self.menus.title_rows = t.rows().map(|(y0, step)| match &self.gpu {
                    Some(g) => {
                        let (w, h) = (g.config.width, g.config.height);
                        let [_, ry, _, rh] = g.settings.menu_rect(w, h);
                        let hf = h as f32;
                        ((y0 * hf - ry) / rh.max(1.0), step * hf / rh.max(1.0))
                    }
                    None => (y0, step),
                });
                // A message window over the title (a choice): the game's
                // own title next frame, so the message shows.
                t.set_enabled(self.display.title_modern);
                // (Online every PC must draw the same title, and this PC's
                // menu watch is not the same everywhere; the group is back
                // in the lobby before the title can ask anything.)
                t.before_frame(!online && self.menus.choice_up(tick));
            }
            if let Some(p) = &mut self.pause_screen {
                p.update(tick);
                self.menus.pause_rows = self.gpu.as_ref().and_then(|g| {
                    let (w, h) = (g.config.width, g.config.height);
                    p.rows(w, h, g.settings.menu_rect(w, h))
                });
                // The headset shows the game's picture only, so there the
                // game draws its own menu (a session's PCs draw alike).
                let headset = self.online.is_none() && self.vr.as_ref().is_some_and(|v| v.running());
                p.set_enabled(self.display.pause_modern && !headset);
            }
            // Each character's own controls, switched as the game switches.
            if let Some(ch) = crate::game_options::after_frame(m) {
                if !self.settings.open && self.controls.set_character(ch) {
                    self.gamepads.map = self.controls.pad_map;
                    println!("reforged: controls for {}", crate::game_options::CHARACTERS[ch]);
                }
            }
            // The lock-on marker, on the target's hips (it follows them
            // down when they fall).
            let revives = self.coop_menu.as_ref().map_or(true, |c| !matches!(c.mode(), sor_machine::coop_modes::Mode::Versus | sor_machine::coop_modes::Mode::Teams));
            // The game over screens keep the area's last state in memory:
            // nothing of the play HUD belongs over them, nor over the last
            // picture while it is held through an area change or restart.
            let in_play = sor_machine::transition::travel(m).in_area && !self.travel.hiding();
            self.p2_bar = if in_play && self.coop.is_some() && !self.menus.active(tick) { crate::coop_hud::read(m, revives) } else { None };
            // What drops the thing in Octavianus's hand (not over the
            // cutscenes, which run with his hands full too).
            let octavianus = self.controls.character() == 1 && !self.split_on;
            self.drop_prompt = if in_play && octavianus && self.display.drop_prompt && !self.menus.active(tick) && !self.settings.open && !sor_render::access::hud_hidden() && sor_machine::minimap::playing(m) {
                let work = (0..4).fold(0u32, |v, i| v | (m.ram.rd(sor_machine::coop::PLAYER_SLOTS + i) as u32) << (8 * i));
                crate::drop_prompt::held(&m.ram.main, work).and_then(|hand| Some((hand, crate::drop_prompt::press(&self.controls, self.device, hand)?)))
            } else {
                None
            };
            // Co-op name tags over the players.
            let want = self.coop_menu.as_ref().map(|c| c.tags()).unwrap_or_default();
            // (Split screen: no tags, they follow the shared camera.)
            let marks = self.coop_menu.as_ref().map(|c| c.team_marks()).unwrap_or_default();
            // (Nobody is noticing anyone during the cutscenes.)
            let notices = self.display.guard_notice && octavianus && sor_machine::minimap::playing(m);
            self.tags = if in_play && !(want.is_empty() && marks.is_empty() && !notices) && !self.split_on && !self.menus.active(tick) && !self.settings.open && !sor_render::access::hud_hidden() {
                let mut t = crate::coop_tags::read(m, &want);
                t.extend(crate::coop_tags::read_marks(m, &marks));
                if notices {
                    // The guards noticing the player, and how far along.
                    t.extend(crate::coop_tags::read_notices(m, 4 + marks.len()));
                }
                t
            } else {
                Vec::new()
            };
            // HUD style Modern: the crowd meter, while the game draws its
            // own (it hands the numbers over and leaves its picture out).
            let crowd = sor_machine::native::hud::pc::crowd();
            if let Some(c) = crowd {
                if self.crowd_seen.map(|s| s.0) != Some(c.seq) {
                    self.crowd_seen = Some((c.seq, tick));
                }
            }
            let fresh = self.crowd_seen.is_some_and(|s| tick.saturating_sub(s.1) <= 3);
            self.crowd = crowd.filter(|_| fresh && !self.settings.open && !sor_render::access::hud_hidden());
            // The mini map: guards and what they see, while playing.
            self.minimap = if in_play
                && self.display.minimap != crate::minimap::Mode::Off
                && !self.menus.active(tick)
                && !self.settings.open
                && !sor_render::access::hud_hidden()
            {
                sor_machine::minimap::read(m).filter(|v| self.display.minimap.shows(v))
            } else {
                None
            };
            if self.minimap.is_some() {
                let key = sor_machine::minimap::level_key(&m.ram.main);
                if self.minimap_level.as_ref().map(|l| l.0) != Some(key) {
                    self.minimap_level = Some(std::sync::Arc::new((key, sor_machine::minimap::level(&m.ram.main), sor_machine::minimap::sight_walls(&m.ram.main))));
                }
            }
            self.marker = if in_play && self.controls.lockon_marker && !self.menus.active(tick) {
                m.lock_out
                    .filter(|l| l.held)
                    .and_then(|l| m.project([l.pos[0], l.pos[1] + MARKER_LIFT, l.pos[2]]))
            } else {
                None
            };
            // For the pictures between this step and the next.
            if self.display.live_step {
                self.marks_on = (in_play && self.controls.lockon_marker && !self.menus.active(tick), !self.tags.is_empty());
                let held = |work, point, hips| game_marks::Held { work, point, hips };
                let wreath = m
                    .lock_out
                    .filter(|l| self.marks_on.0 && l.held)
                    .map(|l| held(l.target, [l.pos[0], l.pos[1] + MARKER_LIFT, l.pos[2]], true));
                let tags = self.tags.iter().map(|t| (t.clone(), held(t.work, t.point, false))).collect();
                game_step::note(|| format!("marked,{},{:?},{:?}", tick + 1, self.marks_on, m.lock_out));
                self.marks.step(tick + 1, game_marks::Marked { wreath, tags });
            }
            self.marker_life = m
                .lock_out
                .and_then(|l| l.life.map(|(life, max)| (l.target, (life.max(0) as f32 / max as f32).clamp(0.0, 1.0))));
        }
        // A menu (pause, options, title) gives the pointer back.
        if self.controls.captured && self.menus.active(tick) {
            self.set_capture(false);
        }
        // Online test (SOR_ONLINE_TEST_BLIND=1): several copies on one PC
        // without a graphics card play at full speed, drawing nothing.
        if online && crate::online_test::blind() {
            self.drop_frame(out, false);
            return;
        }
        for l in &out.log {
            print!("[game] {l}");
            if !l.ends_with('\n') {
                println!();
            }
        }
        let field = self.boot.machine().map_or(0, |m| m.plat.hw.field() as u8);
        let mut out = out;
        // The graphics run on the pipeline's workers; the screen shows the
        // frame from `fe_keep()` ticks ago (or the last one, once the game stops).
        let keep = if self.boot.state == RunState::Running { fe_keep() } else { 0 };
        // Native renderer (SOR_NATIVE): the front end hands the GS path's
        // copy of what the items own to the GS with drawing off and marks
        // where each item goes; the renderer draws the items there.
        let mut native_later = None;
        if let Some((nf, claims)) = out.native.take() {
            let tris = self.native_tris.count(&nf);
            self.timing.add_triangles(tris, 0, true);
            self.fe.claim(claims, nf.frame.saturating_sub(8));
            self.game_step.frame = (nf.frame, self.ticks + 1);
            if keep > 0 && native_after() {
                // The frames handed over below are older than this one (the
                // front end keeps it `keep` ticks) and never need it.
                native_later = Some(nf);
            } else if let Some(gpu) = self.gpu.as_mut() {
                gpu.rt.run(move |r| r.add_native(nf));
            }
        }
        let frames = {
            let fe = &mut self.fe;
            self.timing.time(Part::Frontend, || {
                fe.submit(std::mem::take(&mut out.writes), std::mem::take(&mut out.packets), field);
                fe.frames_keeping(keep)
            })
        };
        if crate::picture_log::on() {
            // This tick's input goes with its frame; the front end hands
            // frames back in order, `keep` ticks later.
            let fresh = self.last_input.filter(|t| self.tick_started.is_some_and(|s| s.saturating_duration_since(*t) < std::time::Duration::from_millis(200)));
            self.input_fifo.push_back((fresh, self.tick_started));
            while self.input_fifo.len() > 8 {
                self.input_fifo.pop_front();
            }
        }
        self.snapshot_tick();
        if self.bugs.wants_snapshot() {
            let r = self.snapshot_bytes();
            self.bugs.snapshot(self.ticks, r);
        }
        self.ticks += 1;
        self.timing.tick();
        // Every finished frame is drawn, oldest first: the renderer's GPU
        // buffers carry over between frames, so none may be skipped.
        // Instant fades: while the fade covers the screen (between screens)
        // the last picture stays instead of black, for up to
        // COVER_HOLD_MAX ticks (anything shown above a black screen, such
        // as a prompt, then appears as in the original). Never above a
        // movie, which plays over a full fade.
        let covered = self.display.instant_fades
            && self.boot.machine().is_some_and(|m| {
                let t = sor_machine::transition::travel(m);
                t.covered && !t.movie
            });
        self.cover_ticks = if covered { self.cover_ticks.saturating_add(1) } else { 0 };
        let cover_hold = (1..=COVER_HOLD_MAX).contains(&self.cover_ticks);
        // The front end hands frames back `keep` ticks later: whether each
        // is shown goes with it (deciding it when it came out showed the
        // last black frames of an area change).
        // A restart after a lose screen is hidden from its very first tick
        // (black, and it would be the picture held).
        let restart = self.display.seamless_travel && self.online.is_none() && self.travel.restart && self.boot.machine().is_some_and(|m| {
            let t = sor_machine::transition::travel(m);
            t.game && !t.movie
        });
        self.hide_fifo.push_back(self.travel.hiding() || cover_hold || restart);
        self.travel.ticked();
        self.game_step_ran();
        // Local co-op split screen: a view per player (empty = one shared
        // picture). Never online: each PC shows its own picture there.
        let split = self.split_views();
        let last = frames.len().wrapping_sub(1);
        for (i, fr) in frames.into_iter().enumerate() {
            // Jobs that may wait while this frame is drawn without the render
            // thread being behind: itself, and this tick's uploads (below).
            let expected = if i == last && native_later.is_some() { 2 } else { 1 };
            let input = if crate::picture_log::on() { self.input_fifo.pop_front() } else { None };
            let hide = self.hide_fifo.pop_front().unwrap_or(false);
            let drawn_cam = self.game_step.frame_cam();
            // SOR_AREA_CHANGE=0: decided as the frame comes out.
            let hide = if crate::area_ahead::new_changes() { hide } else { self.travel.active || cover_hold };
            self.timing.add(Part::Vu1, fr.vu1_time);
            self.timing.add(Part::Gs, fr.gs_time);
            self.timing.add_ps2_work(fr.stats.vu1_runs, fr.stats.gs_draws);
            self.timing.add_triangles(0, crate::perf_overlay::ps2_triangles(&fr.commands), false);
            if let Some(gpu) = self.gpu.as_mut() {
                // Drawn on the render thread; the picture comes back over
                // `pictures` and is shown by the next redraw. The frame's
                // memory copy is dropped there.
                let tx = gpu.picture_tx.clone();
                let timer = gpu.gpu_timer.clone();
                // VR redraws the kept tick for each eye, so ticks are kept
                // with VR on even without in-between frames.
                let fg_on = gpu.fg.as_ref().is_some_and(|f| f.active);
                let keep = ((self.display.inbetween || self.display.live_step) && !fg_on) || self.vr.is_some() || !split.is_empty();
                let split = split.clone();
                let hold = hide || self.resume_hold > 0;
                let queue = gpu.rt.pending_counter();
                // Pictures at their own moment are on show: this one is only kept.
                let unseen = self.vr.is_none() && self.game_step.showing();
                // When this game frame was handed over: the next one comes
                // about a game frame later (in-between frames must be done
                // by then, see `inbetween`).
                let submitted = Instant::now();
                if let Some(slot) = self.tick_slot {
                    self.pace.handed_over(submitted, slot);
                }
                if let Some((event, start)) = input {
                    crate::picture_log::game_input(submitted, event, start);
                }
                let _busy = crate::bootlog::open().then(|| crate::bootlog::Busy::new("handing a game frame to the render thread (it was busy)"));
                // Keep game speed: with KEEP_SPEED_DEPTH game frames still
                // being drawn, this one is not drawn (`execute_light`): the
                // game goes on at 60 and the screen shows fewer of its
                // frames. Off (the old way): the game waits for room, so it
                // slows down with the GPU. Never in VR (each eye redraws the
                // kept frame).
                let light = self.display.keep_speed && self.vr.is_none() && gpu.frame_gate.count() >= keep_speed_depth();
                let gate = gpu.frame_gate.clone();
                // Memory copies the render thread is done with go back to
                // the front end (a new one is a zeroed 4 MB and a full copy).
                let mem_back = self.fe.spare_sender();
                if light {
                    static SAID: std::sync::Once = std::sync::Once::new();
                    SAID.call_once(|| println!("keep game speed: the render thread is behind, frames it can't keep up with are not drawn"));
                } else {
                    let t = Instant::now();
                    gate.enter_below(if self.display.keep_speed { usize::MAX } else { 1 });
                    self.timing.add(Part::Present, t.elapsed());
                }
                self.timing.time(Part::Present, || {
                    gpu.rt.run(move |r| {
                        r.set_mem_return(mem_back);
                        if light {
                            if r.execute_light(&fr.commands, &fr.mem) {
                                r.give_back_mem(fr.mem);
                                return;
                            }
                            // Not a frame that may be dropped: drawn as usual
                            // (counted in flight from here).
                            gate.enter_below(usize::MAX);
                        }
                        let job_start = Instant::now();
                        let _leave = GateLeave(gate);
                        let lock = |t: &Arc<std::sync::Mutex<crate::gpu_timer::GpuTimer>>| {
                            t.lock().unwrap_or_else(|e| e.into_inner()).begin()
                        };
                        let slot = timer.as_ref().and_then(lock);
                        r.hold_picture = hold;
                        r.set_split(split);
                        r.set_unseen(unseen);
                        if keep {
                            r.before_frame(&fr.commands);
                        } else {
                            r.no_replay_frame();
                        }
                        r.execute(&fr.commands, &fr.mem);
                        let executed = Instant::now();
                        if keep {
                            // Shown at once as without in-between frames,
                            // and kept: until the next game frame the
                            // render thread draws it again between this
                            // picture and the next (see `inbetween`).
                            r.keep_frame(fr.commands, *fr.mem, fr.priv_regs);
                            r.set_drawn_camera(drawn_cam);
                            // No in-between frames while the render thread
                            // is behind (a job waits behind this one).
                            let behind = queue.load(std::sync::atomic::Ordering::Acquire) > expected;
                            let replayable = r.can_replay() && !behind;
                            let kept = Instant::now();
                            let pic = if unseen {
                                r.end_unseen();
                                None
                            } else {
                                r.present_kept()
                            };
                            job_lat(submitted, job_start, executed, kept);
                            crate::picture_log::game_job(submitted, job_start, executed, kept, Instant::now());
                            let _ = tx.send((pic, replayable, submitted));
                            wake_for_picture();
                        } else {
                            let kept = Instant::now();
                            let pic = r.present(&fr.priv_regs, &fr.mem);
                            r.give_back_mem(fr.mem);
                            job_lat(submitted, job_start, executed, kept);
                            crate::picture_log::game_job(submitted, job_start, executed, kept, Instant::now());
                            let _ = tx.send((pic, false, submitted));
                            wake_for_picture();
                        }
                        if let (Some(t), Some(s)) = (&timer, slot) {
                            t.lock().unwrap_or_else(|e| e.into_inner()).end(s);
                        }
                    })
                });
            } else {
                fr.recycle(&self.fe);
            }
        }
        // (In step again after a snapshot load, which starts a new front end.)
        while self.hide_fifo.len() > keep {
            self.hide_fifo.pop_front();
        }
        self.game_step.trim(keep);
        // This tick's meshes and textures go to the render thread behind the
        // finished frame, not in front of it: loading them (often 1-5 ms in
        // the arena, a different time each tick) made that frame's picture
        // late by as much.
        if let (Some(nf), Some(gpu)) = (native_later, self.gpu.as_mut()) {
            gpu.rt.run(move |r| r.add_native(nf));
        }
        if let Some(m) = self.boot.machine() {
            self.area_ahead.tick(m, self.ticks);
        }
        if let (Some(ts), Some(gpu)) = (self.area_ahead.take(), self.gpu.as_mut()) {
            gpu.rt.run(move |r| {
                let (n, t) = (ts.len(), Instant::now());
                r.prefetch_ahead(ts);
                if crate::area_ahead::log() {
                    eprintln!("area ahead: {n} textures handed to the packs in {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);
                }
            });
        }
        if let Some(gpu) = self.gpu.as_mut() {
            self.timing.add(Part::Execute, gpu.rt.busy());
            if let Some(t) = &gpu.gpu_timer {
                let done = t.lock().unwrap_or_else(|e| e.into_inner()).take();
                self.timing.add_gpu(&done);
            }
        }
        self.take_pictures();
        if self.boot.state != RunState::Running {
            self.report();
        }
    }

    /// A frame that is not drawn (online: played again after going back).
    /// Its draws are dropped; its native claims and uploads are kept, since
    /// later frames count on them. `scene`: its 3D scene too, for the
    /// picture drawn next (without it that one is black behind the HUD).
    fn drop_frame(&mut self, mut out: sor_machine::FrameOut, scene: bool) {
        for l in &out.log {
            print!("[game] {l}");
            if !l.ends_with('\n') {
                println!();
            }
        }
        if let Some((nf, claims)) = out.native.take() {
            self.fe.claim(claims, nf.frame.saturating_sub(8));
            if let Some(gpu) = self.gpu.as_mut() {
                gpu.rt.run(move |r| if scene { r.add_native(nf) } else { r.add_native_uploads(nf) });
            }
        }
    }

    /// Hands the renderer the button prompts for the device in use and the
    /// current bindings, when they change.
    fn send_prompts(&mut self, menu: bool) {
        // The messages' controller words: those of the device in use. Not
        // in an online game: they are written into the game's memory, which
        // must be the same on every PC (each has its own device and keys).
        let shared = self.online.as_ref().is_some_and(|o| o.shared());
        let terms = (self.display.message_words && !shared).then(|| crate::prompts::message_terms(&self.controls, self.device));
        if let Some(m) = self.boot.machine() {
            m.set_pc_terms(terms);
        }
        let set = crate::prompts::prompt_set(&self.controls, self.device, menu);
        if let Some(t) = &mut self.title {
            if t.press_words != set.title {
                t.press_words = set.title.clone();
            }
        }
        // F1 > Display > Button icons: the PS2's own.
        let set = self.display.button_icons.then_some(set);
        if self.prompts_sent.as_ref() == Some(&set) {
            return;
        }
        if let Some(gpu) = self.gpu.as_mut() {
            let s = set.clone();
            gpu.set(move |r| r.set_prompts(s));
            self.prompts_sent = Some(set);
        }
    }

    /// Notes whether keyboard and mouse or a controller was used last.
    fn track_device(&mut self) {
        let now = if self.gamepads.take_used() {
            Some(self.gamepads.kind().unwrap_or(PadKind::Other))
        } else if self.controls.take_used() {
            None
        } else {
            return;
        };
        if now != self.device {
            self.device = now;
            match now {
                None => println!("reforged: using keyboard and mouse"),
                Some(k) => println!("reforged: using a controller ({k:?})"),
            }
        }
    }

    /// Captures the mouse for the right stick, or lets it go.
    fn set_capture(&mut self, on: bool) {
        self.controls.captured = on;
        if !on {
            self.controls.clear();
        }
        let Some(gpu) = &self.gpu else { return };
        if on {
            let ok = gpu
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| gpu.window.set_cursor_grab(CursorGrabMode::Confined));
            if let Err(e) = ok {
                eprintln!("reforged: could not capture the mouse: {e}");
            }
        } else {
            let _ = gpu.window.set_cursor_grab(CursorGrabMode::None);
        }
        gpu.window.set_cursor_visible(!on);
    }

    fn report(&mut self) {
        if self.reported {
            return;
        }
        self.reported = true;
        println!(
            "reforged: game state {:?} after {} ticks",
            self.boot.state, self.ticks
        );
        if let Some(m) = self.boot.machine() {
            let r = &m.report;
            if !r.unported.is_empty() {
                println!("reforged: unported functions called:");
                for (a, n) in &r.unported {
                    println!("  {} x{n}", sor_machine::describe(*a));
                }
            }
            if !r.unverified.is_empty() {
                println!("reforged: unverified ports used: {}", r.unverified.len());
            }
        }
    }

    /// Opens the PC settings menu: the game waits, the pointer is freed.
    fn open_settings(&mut self, embedded: bool, tab: usize) {
        self.settings.game_tab = if self.menus.pause_active(self.ticks) { crate::settings_menu::PAUSE_TAB } else { "Game Options" };
        let Some(gpu) = &self.gpu else { return };
        let monitor = gpu.window.current_monitor();
        let desktop = monitor
            .as_ref()
            .map(|m| (m.size().width, m.size().height))
            .unwrap_or((gpu.config.width, gpu.config.height));
        let modes: Vec<(u32, u32)> = monitor
            .map(|m| crate::display::fullscreen_sizes(&m))
            .unwrap_or_default();
        self.settings.window = Some(gpu.window.clone());
        self.settings.show(modes, desktop, embedded, tab);
        self.set_capture(false);
        self.controls.clear();
        println!("reforged: PC settings opened");
    }

    /// Controller input to the open settings menu.
    /// A skipped Octavianus mission is over: show its recap card.
    fn take_recap(&mut self) -> bool {
        let Some(h) = &self.octavian else { return false };
        let Ok(mut c) = h.lock() else { return false };
        for n in c.notes.drain(..) {
            print!("reforged: {n}");
        }
        let Some(m) = c.recap.take() else { return false };
        drop(c);
        self.recap.show(m);
        true
    }

    /// Repaint the recap card (its prompt names the device last used).
    fn recap_dirty(&mut self) {
        self.ui_shown = UiShown::Nothing;
    }

    /// The pad while the recap card is up: confirm, Start or back close it.
    fn recap_pad(&mut self) {
        self.gamepads.poll();
        self.mixer.set_motors([0; 6]);
        self.gamepads.haptics(&mut self.mixer, true);
        if self.gamepads.take_used() && self.device.is_none() {
            self.device = Some(self.gamepads.kind().unwrap_or(PadKind::Other));
            self.recap_dirty();
        }
        let mp = self.gamepads.menu_pad().unwrap_or_default();
        let go = (mp.confirm || mp.back || mp.close) && !self.recap_pad_held;
        self.recap_pad_held = mp.confirm || mp.back || mp.close;
        if go && self.recap.confirm() {
            // As after the settings menu: the button that closed the card
            // does not reach the game.
            self.hold_pad = true;
        }
    }

    /// The travel map: hold the area's picture while the game is on it,
    /// open the menu when it asks, hand back the answer. Returns true when
    /// the menu just opened (the game waits from then on).
    fn take_travel(&mut self) -> bool {
        if let Some(m) = self.boot.machine() {
            self.clean_now = sor_machine::travel::clean_picture(m);
        }
        let Some(h) = self.travel_hook.clone() else { return false };
        // Opened in the hub: only where the game allows it, now.
        let mut hub = None;
        if std::mem::take(&mut self.hub_open) && !self.travel_menu.showing() && !self.settings.open && !self.recap.active() {
            match self.boot.machine().and_then(sor_machine::travel::here) {
                Some(r) => hub = Some(r),
                None => println!("reforged: travel map: not here (outdoors in the hub only)"),
            }
        }
        let mut go = None;
        let mut pick = None;
        let Ok(mut c) = h.lock() else { return false };
        for n in c.notes.drain(..) {
            print!("reforged: {n}");
        }
        if let Some(a) = self.travel_menu.take_answer() {
            use crate::travel_menu::Kind;
            match a.kind {
                Kind::Hub => go = a.area,
                // An exit's map answered before the game's fade out: the
                // game is leaving anyway, so staying reloads the place left.
                Kind::Early => pick = if a.answer == sor_machine::travel::Answer::Stay { a.here } else { a.area },
                Kind::Game => c.answer = Some(a.answer),
            }
        }
        if hub.is_some() {
            c.pending = None;
        }
        if go.is_some() || pick.is_some() {
            self.hub_since = Some(self.ticks);
        }
        if c.pending.is_none() {
            self.hub_since = None;
        } else if self.hub_since.is_some_and(|t| self.ticks > t + HUB_WAIT) {
            // The game never took the trip: show the game again.
            println!("reforged: travel map: the trip was not taken; picture released");
            c.pending = None;
            self.hub_since = None;
        }
        // From a trip picked in the hub until the game's own map step
        // takes it, the picture stays (no fade-out).
        let hold = c.hold || self.travel_menu.active() || hub.is_some() || go.is_some() || pick.is_some() || c.pending.is_some();
        let open = if c.answer.is_none() && !self.travel_menu.active() { c.open.clone() } else { None };
        drop(c);
        if let (Some(area), Some(m)) = (go, self.boot.machine()) {
            sor_machine::travel::go(m, &h, area);
        }
        if let Some(area) = pick {
            sor_machine::travel::pick(&h, area);
        }
        // An exit just asked for the map: show it now, before the game's
        // fade out (the game waits; the pick goes to its map step).
        let mut early = None;
        if hub.is_none() && open.is_none() && !self.travel_menu.showing() {
            let asked = self.boot.machine().and_then(|m| sor_machine::travel::exit_to_map(m, &h));
            if asked.is_none() {
                self.early_done = false;
            } else if !self.early_done {
                self.early_done = true;
                early = asked;
            }
        }
        let opened = match (hub, early) {
            (Some(r), _) => Some((r, crate::travel_menu::Kind::Hub)),
            (None, Some(r)) => Some((r, crate::travel_menu::Kind::Early)),
            _ => None,
        };
        let open = match opened {
            Some((r, kind)) => {
                self.travel_menu.language = self.display.language;
                self.travel_menu.crisp = self.display.crisp_text;
                if kind == crate::travel_menu::Kind::Hub {
                    self.travel_menu.open_hub(r);
                } else {
                    self.travel_menu.open_early(r);
                }
                self.set_capture(false);
                self.ui_shown = UiShown::Nothing;
                self.travel_hold = true;
                if let Some(p) = self.clean_picture.clone() {
                    self.picture = Some(p);
                    self.picture_gen += 1;
                    self.picture_src = "travel";
                }
                return true;
            }
            None => open,
        };
        if hold && !self.travel_hold {
            // From the map's first frame: the area's last clean picture.
            if let Some(p) = self.clean_picture.clone() {
                self.picture = Some(p);
                self.picture_gen += 1;
                self.picture_src = "travel";
            }
        }
        self.travel_hold = hold;
        match open {
            Some(r) => {
                self.travel_menu.language = self.display.language;
                self.travel_menu.crisp = self.display.crisp_text;
                self.travel_menu.open(r);
                self.set_capture(false);
                self.ui_shown = UiShown::Nothing;
                true
            }
            None => false,
        }
    }

    /// The pad while the travel menu is up.
    fn travel_pad(&mut self) {
        self.gamepads.poll();
        self.mixer.set_motors([0; 6]);
        self.gamepads.haptics(&mut self.mixer, true);
        if self.gamepads.take_used() && self.device.is_none() {
            self.device = Some(self.gamepads.kind().unwrap_or(PadKind::Other));
            self.ui_shown = UiShown::Nothing;
        }
        let mp = self.gamepads.menu_pad().unwrap_or_default();
        if self.travel_menu.pad(&mp, self.controls.circle_back) {
            self.hold_pad = true;
        }
        // The answer reaches the game on its next frame.
        self.take_travel();
    }

    /// The travel menu's footer: what travels and what stays, named for the
    /// device last used.
    fn travel_hints(device: Option<PadKind>, modern: bool) -> (&'static str, &'static str) {
        match (device, modern) {
            (None, _) => ("Enter: travel", "Esc: stay here"),
            (Some(PadKind::PlayStation), true) => ("Cross: travel", "Circle / Start: stay here"),
            (Some(PadKind::PlayStation), false) => ("Cross / Circle: travel", "Triangle / Start: stay here"),
            (Some(_), true) => ("A: travel", "B / Start: stay here"),
            (Some(_), false) => ("A / B: travel", "Y / Start: stay here"),
        }
    }

    fn settings_pad(&mut self) {
        self.gamepads.poll();
        // The game is stopped under the menu: no rumble, triggers free.
        self.mixer.set_motors([0; 6]);
        self.gamepads.haptics(&mut self.mixer, true);
        let before = self.device;
        if self.gamepads.take_used() {
            self.device = Some(self.gamepads.kind().unwrap_or(PadKind::Other));
        }
        if self.device != before {
            self.settings.refresh();
        }
        let mp = self.gamepads.menu_pad();
        let pressed = self.gamepads.take_pressed();
        let mut ctx = Ctx { display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts, device: self.device };
        let fx = self.settings.pad(mp, pressed, &mut ctx);
        self.apply_settings(fx);
    }

    /// Sends the picture's shape, the 2D options and the field of view from
    /// `display` to VU1 and the renderer (after a settings change, F9, or a
    /// resize when the shape follows the window).
    fn push_shape(&mut self) {
        self.fe.set_widescreen(self.widescreen);
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        let mut s = gpu.settings;
        s.widescreen = self.widescreen;
        self.display.apply_shape(&mut s, gpu.config.width, gpu.config.height);
        self.fe.set_aspect(s.aspect);
        self.fe.set_fov(s.fov);
        // Culling follows the view the VU1 rewrite shows (`squeeze_for`).
        let wide = if s.widescreen { (4.0 / 3.0) / sor_vu1::squeeze_for(s.aspect) } else { 1.0 };
        // Online, a friend culls as the host does (the same game must run
        // on both PCs).
        self.cull_now = match self.online.as_ref().and_then(|o| o.settings.as_ref()) {
            Some(h) => h.cull,
            None => (wide * s.fov, s.fov),
        };
        self.cull.set(self.cull_now.0, self.cull_now.1);
        gpu.set(move |r| r.set_shape(&s));
    }

    /// A character model imported from F1 (`crate::char_import`): its
    /// character's row switches to it and the renderer takes the reloaded
    /// mods, then every mesh is sent again so it shows at once.
    fn take_import(&mut self) {
        let Some(r) = crate::char_import::take_ready() else { return };
        match r.character.as_str() {
            "agrippa" => self.display.agrippa_model = r.id.clone(),
            "octavianus" => self.display.octavianus_model = r.id.clone(),
            c => {
                self.display.character_models.insert(c.to_string(), r.id.clone());
            }
        }
        self.display.apply_world();
        self.display.save();
        let looks = self.display.looks();
        let replacer = r.replacer;
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set(move |rr| {
                rr.set_texture_replacer(replacer);
                rr.set_looks(looks);
                // After the swap (on the render thread), so the meshes
                // sent again meet the new replacer.
                sor_machine::native::resend_meshes();
            });
        } else {
            crate::mods::set_textures(replacer);
        }
        self.settings.mark_dirty();
        eprintln!("character import: {} now shown as {}", r.id, r.character);
    }

    /// Carries out what a settings change needs beyond the ini files.
    fn apply_settings(&mut self, fx: Effects) {
        if let Some(v) = &self.vr {
            v.set_view(&self.display.modern);
        }
        match fx.online {
            Some(crate::settings_menu::OnlineAct::Host) => {
                self.controls.save();
                self.online_host();
            }
            Some(crate::settings_menu::OnlineAct::Join) => {
                self.controls.save();
                self.online_join();
            }
            Some(crate::settings_menu::OnlineAct::Leave) => {
                if self.online.is_some() {
                    self.online_leave();
                } else {
                    self.say("Not online");
                }
            }
            None => {}
        }
        if fx.window {
            self.display.saved_mode = None;
            if let Some(gpu) = &self.gpu {
                self.display.apply(&gpu.window);
            }
            println!("reforged: {}", self.display.mode.name());
        }
        if fx.widescreen {
            self.widescreen = self.display.widescreen;
            self.push_shape();
        }
        if fx.crisp {
            if let Some(gpu) = self.gpu.as_mut() {
                let (crisp, items) = (self.display.crisp_text, self.display.item_pictures);
                gpu.set(move |r| {
                    r.set_crisp_text(crisp);
                    r.set_item_art(items);
                });
            }
        }
        if fx.hud {
            if let Some(gpu) = self.gpu.as_mut() {
                let on = self.display.hud_native;
                sor_machine::native::hud::pc::set(on && self.display.hud_pc);
                sor_machine::native::hud::pc::set_modern(self.display.hud_modern);
                let art = on && self.display.hud_pc && self.display.hud_modern;
                gpu.set(move |r| r.set_hud_art(art));
                let pc = self.display.pc_frame;
                let hd = self.display.hd_movies;
                let dir = crate::launcher::data_dir().join("movies-hd");
                gpu.set(move |r| {
                    r.set_hud_native(on);
                    r.set_pc_frame(pc);
                    r.set_hd_movies(hd, Some(dir));
                });
            }
        }
        if fx.pads {
            self.gamepads.settings = self.controls.pad_settings;
            self.gamepads.map = self.controls.pad_map;
        }
        if fx.effects {
            self.display.apply_game_fx(&self.screen_fx);
            if let Some(gpu) = self.gpu.as_mut() {
                let modes = self.display.effects;
                let strength = self.display.effect_strength;
                gpu.set(move |r| {
                    for (i, e) in sor_render::effects::Effect::ALL.into_iter().enumerate() {
                        r.set_effect_mode(e, modes[i]);
                        r.set_effect_strength(e, strength[i]);
                    }
                });
            }
        }
        if fx.rt {
            if let Some(gpu) = self.gpu.as_mut() {
                let level = self.display.ray_tracing;
                let rt_full = self.display.rt_full;
                let rt_effects = (self.display.reflections, self.display.ambient_occlusion);
                let dyn_lights = self.display.dyn_lights;
                let fire = (self.display.fire_flicker, self.display.fire_embers);
                let stable = self.display.stable_lighting;
                let (pt, rr) = (self.display.path_tracing, self.display.ray_reconstruction);
                let aa = fg_anti_aliasing(self.display.anti_aliasing, gpu.fg.is_some());
                let (upscaling, sharpening) = (self.display.upscaling, self.display.sharpening as f32 / 100.0);
                let parallax = self.display.parallax;
                let materials = self.display.materials;
                let hd_models = self.display.hd_models;
                let looks = self.display.looks();
                let skin = (self.display.eye_gloss, crate::display::sweat_amount(self.display.sweat));
                let skin_blood = crate::display::blood_amount(self.display.skin_blood);
                let blood_decals = self.display.blood_decals;
                let smoke = self.display.smoke_realistic;
                sor_machine::native::sand::set_enabled(smoke);
                let strand_hair = self.display.strand_hair;
                let world = self.display.world;
                let (tone, auto_ev, fog) = (self.display.tone_mapping, self.display.auto_exposure, self.display.fog);
                let sky = self.display.sky;
                let (mblur, lens) = (self.display.motion_blur, (self.display.lens_glare, self.display.chromatic, self.display.vignette));
                let deep = (self.display.depth_of_field, self.display.focus_blur, self.display.mist);
                gpu.set(move |r| {
                    r.set_depth_fx(deep.0, deep.1, deep.2);
                    r.set_tone_mapping(tone, auto_ev);
                    r.set_fog(fog);
                    r.set_sky(sky);
                    r.set_motion_blur(mblur);
                    r.set_lens(lens.0, lens.1, lens.2);
                    r.set_ray_tracing_style(rt_full);
                    r.set_rt_effects(rt_effects.0, rt_effects.1);
                    r.set_dynamic_lights(dyn_lights);
                    r.set_fire_flicker(fire.0);
                    r.set_embers(fire.1);
                    r.set_stable_lighting(stable);
                    r.set_path_tracing(pt, rr);
                    r.set_ray_tracing(level);
                    r.set_anti_aliasing(aa);
                    r.set_upscale_quality(upscaling);
                    r.set_sharpening(sharpening);
                    r.set_parallax(parallax);
                    r.set_materials(materials);
                    r.set_hd_models(hd_models);
                    r.set_looks(looks);
                    r.set_skin_detail(skin.0, skin.1);
                    r.set_skin_blood(skin_blood);
                    r.set_blood_decals(blood_decals);
                    r.set_smoke_look(smoke);
                    r.set_strand_hair(strand_hair);
                    r.set_world_fx(world);
                });
            }
        }
        if fx.difficulty {
            self.diff.apply(&self.display.difficulty, self.boot.machine());
        }
        if fx.present {
            if let Some(gpu) = self.gpu.as_mut() {
                gpu.config.present_mode = if gpu.fg.is_some() {
                    // Frame generation paces its own frames: no VSync.
                    gpu::PresentMode::Immediate
                } else {
                    present_mode(self.display.vsync, &gpu.present_modes)
                };
                if let Some(f) = gpu.fg.as_mut() {
                    f.pause();
                }
                gpu.surface.configure(&gpu.rt.device, &gpu.config);
                if let Some(f) = gpu.fg.as_mut() {
                    f.resume((gpu.config.width, gpu.config.height));
                }
                println!("reforged: vsync {} -> {:?}", self.display.vsync.name(), gpu.config.present_mode);
            }
        }
        if fx.closed {
            // The menu may have shown another character's controls.
            if self.controls.set_character(crate::game_options::character()) {
                self.gamepads.map = self.controls.pad_map;
            }
            if self.options_redirect == 1 {
                self.options_redirect = 2;
                self.menus.leave_options();
            }
            // Opened from the pause menu: straight back into the game.
            if std::mem::take(&mut self.options_from_pause) {
                self.menus.resume_pause();
                self.resume_hold = 300;
                self.resume_clear = 0;
            }
            self.hold_pad = true;
            self.controls.clear();
            self.last = Instant::now();
            println!("reforged: PC settings closed");
        }
    }

    /// Repaints and uploads the settings panel or the corner button when
    /// they changed.
    fn update_ui(&mut self) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        let (w, h) = (gpu.config.width, gpu.config.height);
        // The difficulty list, under the settings panel.
        if let Some((canvas, x, y)) = self.diff.paint(w, h, gpu.settings.menu_rect(w, h)) {
            gpu.diff_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
        }
        self.diff_shown = self.diff.active;
        if let Some(t) = self.title.as_mut().filter(|t| t.shown()) {
            if let Some(canvas) = t.paint_back(w, h) {
                gpu.title_back_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, 0, 0);
            }
            if let Some((canvas, x, y)) = t.paint_low(w, h) {
                gpu.title_low_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
            }
            let press = t.show == crate::title_screen::Show::Press;
            if press {
                if let Some((canvas, x, y)) = t.paint_press(w, h) {
                    gpu.title_press_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
                }
            }
            self.title_shown = (true, press);
            // Back at Press Start: a mode run (Endless Arena...) is over,
            // its wave banner goes.
            if press {
                if let Some(cm) = self.coop_menu.as_mut() {
                    cm.title_press_seen();
                }
            }
        } else {
            self.title_shown = (false, false);
        }
        // The pause menu, except under the settings it opened.
        self.pause_shown = false;
        if let Some(p) = self.pause_screen.as_mut().filter(|p| p.shown() && !self.settings.open && self.resume_hold == 0) {
            let (x, y) = p.place(w, h);
            if let Some(canvas) = p.paint(w, h) {
                gpu.pause_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
            }
            gpu.pause_ui.place(x, y);
            self.pause_shown = true;
        }
        if let Some(cm) = &mut self.coop_menu {
            if let Some((canvas, x, y)) = cm.paint(w, h, gpu.settings.menu_rect(w, h)) {
                gpu.coop_menu_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
            }
            self.coop_menu_shown = cm.shown;
        }
        for (l, canvas, x, y) in self.maker.paint(w, h) {
            gpu.maker_ui[l].upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
        }
        let (x, y) = self.maker.pointer_px();
        gpu.maker_ui[crate::arena_editor::LAYERS - 1].place(x, y);
        let lobby_up = lobby_up_of(self.online.as_ref(), &self.lobby_ui) || self.online.as_ref().is_some_and(|o| o.fresh.is_some());
        if lobby_up {
            let v = lobby_view_of(self.online.as_ref(), self.coop_menu.as_ref(), self.maker.for_online.is_some());
            if let Some(canvas) = self.lobby_ui.paint(w, h, &v) {
                gpu.lobby_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, 0, 0);
            }
        } else if self.lobby_shown {
            self.lobby_ui.dirty();
        }
        self.lobby_shown = lobby_up;
        if let Some((canvas, x, y)) = self.browser.paint(w, h, gpu.settings.menu_rect(w, h)) {
            gpu.browser_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
        }
        self.browser_shown = self.browser.active;
        if let Some((canvas, x, y)) = self.start_card.paint(w, h) {
            gpu.start_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
        }
        self.start_shown = self.start_card.active();
        // Loading screens: starting a game, seamless travel holding the
        // picture, or the game sitting between areas behind a full fade
        // (the original black "Now Loading").
        let between = self.boot.machine().is_some_and(|m| sor_machine::transition::covered(m));
        // Never over gameplay: the game playing an area with nothing
        // covering it (no fade in or out running) for a moment means the
        // load is over, whatever else says otherwise.
        let playing = self.boot.machine().is_some_and(|m| {
            let t = sor_machine::transition::travel(m);
            t.in_area && !t.covered && !t.darkening && !t.fading && !t.movie
        });
        if !playing {
            self.loading_play_since = None;
        } else if self.loading_play_since.is_none() {
            self.loading_play_since = Some(self.ticks);
        }
        let in_play = self.loading_play_since.is_some_and(|t| self.ticks.saturating_sub(t) >= LOADING_PLAY_TICKS);
        // A trip picked on the travel map: the map stays up (no loading
        // card) until the place picked is on screen.
        if self.travel_menu.travelling() {
            // Left = out of the old area behind a full fade (not the tick
            // or two between leaving and the fade starting).
            let left = self.boot.machine().is_some_and(|m| {
                let t = sor_machine::transition::travel(m);
                !t.in_area && t.covered
            });
            // The map goes as soon as the game shows anything of its own
            // again: play, a page or screen fading in (a story page with
            // NEXT), or a movie; never while a fade still covers the load.
            let showing = self.boot.machine().is_some_and(|m| {
                let t = sor_machine::transition::travel(m);
                t.movie || (!t.covered && !t.darkening)
            });
            self.travel_menu.trip_update(left, (playing || showing) && !self.travel.hiding() && !self.travel_hold);
        }
        // An area change takes a couple of seconds of game time (~135
        // ticks measured, fewer seen with fast transitions). A loading
        // signal that stays on for much longer while the game runs on is
        // not a load (a fade left covering the screen, a stuck travel
        // state): no card then.
        let signal = self.travel.hiding() || between;
        if !signal {
            self.loading_between_since = None;
        } else if self.loading_between_since.is_none() {
            self.loading_between_since = Some(self.ticks);
        }
        let too_long = self.loading_between_since.is_some_and(|t| self.ticks.saturating_sub(t) >= LOADING_SIGNAL_TICKS);
        let loading = if let Some(what) = self.start_card.what() {
            Some(what)
        } else if signal && !in_play && !too_long && !self.travel_menu.travelling() {
            Some("Loading")
        } else {
            None
        };
        // A load begins: NGX for DLSS / Ray Reconstruction starts now, on
        // the render thread, not on the first frame of play.
        if loading.is_some() && !self.loading_was {
            gpu.rt.run(|r| r.prewarm());
        }
        self.loading_was = loading.is_some();
        let online = self.online.is_some();
        self.loading_card.update(self.display.loading_facts && !online, loading, self.start_card.active(), w, h);
        if let Some((cw, ch, bytes)) = self.loading_card.take_upload() {
            gpu.loading_ui.upload_bytes(&gpu.rt.device, &gpu.rt.queue, cw, ch, bytes, 0, 0);
        }
        self.loading_alpha = self.loading_card.alpha();
        if self.loading_alpha > 0.0 {
            if let Some((canvas, x, y)) = self.loading_card.paint_label(w, h) {
                gpu.loading_label_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
            }
        }
        let want = if self.settings.open || self.resume_hold > 0 {
            UiShown::Panel(w, h)
        } else if self.recap.active() {
            UiShown::Recap(w, h)
        } else if self.travel_menu.showing() {
            UiShown::Travel(w, h)
        } else if self.online.as_ref().is_some_and(|o| o.home_screen()) {
            // The lobby covers the menu the game was left from.
            UiShown::Nothing
        } else if (self.menus.options_active(self.ticks) && self.controls.original_options) || (self.menus.pause_active(self.ticks) && !self.menus.pause_screen_open(self.ticks)) {
            UiShown::Strip(w, h)
        } else {
            UiShown::Nothing
        };
        if !self.settings.open {
            // The first tab names the game's page under the row: its pause
            // menu or its Options screen (the pause menu's Options included).
            let tab = if self.menus.pause_active(self.ticks) { crate::settings_menu::PAUSE_TAB } else { "Game Options" };
            if tab != self.settings.game_tab {
                self.settings.game_tab = tab;
                self.ui_shown = UiShown::Nothing;
            }
        }
        if matches!(want, UiShown::Travel(..)) {
            let hints = Self::travel_hints(self.device, self.controls.circle_back);
            for p in self.travel_menu.poll(w, h, hints) {
                let g = p.geom;
                gpu.travel_ui.upload_part(&gpu.rt.device, &gpu.rt.queue, (g.cw, g.ch), p.rect, &p.bytes, g.x0, g.y0);
            }
            if self.travel_menu.on_map() {
                self.ui_shown = want;
                return;
            }
        }
        if want == self.ui_shown
            && !self.settings.needs_paint()
            && !(matches!(want, UiShown::Recap(..)) && self.recap.needs_paint(w, h))
            && !(matches!(want, UiShown::Travel(..)) && self.travel_menu.needs_paint(w, h))
        {
            return;
        }
        let pic = gpu.settings.menu_rect(w, h);
        let ctx = Ctx { display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts, device: self.device };
        let painted = match want {
            UiShown::Panel(..) => Some(self.settings.paint(w, h, &ctx)),
            UiShown::Strip(..) => self.settings.paint_strip(true, pic, &ctx),
            UiShown::Recap(..) => {
                let prompt = if self.device.is_some() { "Press the confirm button to continue" } else { "Press Enter to continue" };
                self.recap.paint(w, h, prompt)
            }
            UiShown::Travel(..) => {
                let hints = Self::travel_hints(self.device, self.controls.circle_back);
                self.travel_menu.paint(w, h, hints)
            }
            UiShown::Nothing => {
                self.settings.paint_strip(false, pic, &ctx);
                None
            }
        };
        if let Some((canvas, x, y)) = painted {
            gpu.ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
        }
        self.ui_shown = want;
    }

    /// Runs the game to its next VBlank. The game runs on its own threads
    /// meanwhile, so finished pictures are shown and in-between frames asked
    /// for during it: in the cell and the burning street the game's 6-8 ms
    /// and the render thread's 10-12 ms do not fit in one tick one after
    /// the other, so every picture came just after the game was done, waited
    /// for the next tick to be shown, and no in-between frame ever fitted.
    fn game_frame(&mut self) -> sor_machine::FrameOut {
        self.game_step_begin();
        if !show_in_sim() || !self.pump_ok() {
            let boot = &mut self.boot;
            return self.timing.time(Part::Sim, || boot.frame());
        }
        let stand_in = self.boot.stand_in();
        let mut boot = std::mem::replace(&mut self.boot, stand_in);
        let start = Instant::now();
        let mut away = std::time::Duration::ZERO;
        let out = boot.frame_waiting(&mut || {
            let t = Instant::now();
            self.show_waiting();
            away += t.elapsed();
        });
        self.boot = boot;
        self.timing.add(Part::Sim, start.elapsed().saturating_sub(away));
        out
    }

    /// Whether pictures may be shown while the game runs its frame: in plain
    /// play with VSync off (with it on, a second present in a tick can block
    /// until the next refresh and hold the game up). Not with frame
    /// generation or VR, which time their own presents.
    fn pump_ok(&self) -> bool {
        self.vr.is_none()
            && !self.travel.hiding()
            && !self.travel_hold
            && !self.start_card.fresh()
            && self.loading_alpha <= 0.0
            // Perf-test shots are taken between redraws: every picture there.
            && self.perf_test.as_ref().is_none_or(|t| t.shots == 0)
            && self.gpu.as_ref().is_some_and(|g| g.fg.is_none() && no_vsync(g.config.present_mode))
    }

    /// The game is running its frame: shows a picture that came in, asks
    /// for the next in-between frame.
    fn show_waiting(&mut self) {
        let now = Instant::now();
        let cap = self.frame_cap();
        if self.vr.is_none() && self.game_step.showing() {
            self.game_step_ask();
        }
        let slot = self.pacer.due(cap);
        if !slot && !self.game_step.picture_due() || !self.gpu.as_ref().is_some_and(|g| g.surface.ready()) {
            return;
        }
        let gen = self.picture_gen;
        self.take_pictures();
        self.inbetween_frames(now);
        if self.picture_gen != gen {
            // (A picture that came late for its redraw leaves the next
            // redraw where it is.)
            if slot {
                self.pacer.drawn(cap, now);
            }
            self.show_picture();
        }
    }

    /// Before a redraw runs the game: a picture whose time has come
    /// (`game_step`) goes on screen first, not after the game's step.
    fn show_before(&mut self) {
        if self.game_step.picture_due() && self.pump_ok() && self.gpu.as_ref().is_some_and(|g| g.surface.ready()) {
            let gen = self.picture_gen;
            self.game_step_frames(Instant::now());
            if self.picture_gen != gen {
                self.show_picture();
            }
        }
    }

    /// Takes the game's finished pictures from the render thread.
    fn take_pictures(&mut self) {
        self.note_shown();
        let Some(gpu) = self.gpu.as_ref() else { return };
        let got: Vec<_> = gpu.pictures.try_iter().collect();
        for (p, replayable, submitted) in got {
            let Some(p) = p else { continue };
            if self.clean_now {
                self.clean_picture = Some(p.clone());
            }
            if self.travel_hold {
                // The travel menu keeps the area's picture up.
                continue;
            }
            self.use_game_picture(p, replayable, submitted);
        }
    }

    /// Pictures the GPU has finished since: when they came on screen goes to
    /// the frame times, and how late they were to the even pacing.
    fn note_shown(&mut self) {
        while let Ok(s) = self.shown_rx.1.try_recv() {
            self.timing.shown_at(s.due.map_or(s.done, |d| d.max(s.done)));
            if let Some(m) = s.moment {
                self.pace.done(m, s.done, s.due);
            }
        }
    }

    /// Even pacing is in play: on, with VSync off, no frame generation or
    /// VR, in plain play.
    fn pace_on(&self) -> bool {
        crate::even_pace::enabled(self.display.even_pace)
            && self.vr.is_none()
            && !self.travel.hiding()
            && !self.travel_hold
            && self.loading_alpha <= 0.0
            && !self.settings.open
            && self.modern.photo.is_none()
            && self.boot.state == RunState::Running
            && self.gpu.as_ref().is_some_and(|g| g.fg.is_none() && no_vsync(g.config.present_mode))
    }

    /// A game frame's picture becomes the one shown.
    fn use_game_picture(&mut self, p: gpu::Texture, replayable: bool, submitted: Instant) {
        self.inbetween.real(Instant::now(), replayable, submitted, self.display.fps_cap);
        crate::picture_log::game_taken(submitted, self.inbetween.gen(), Instant::now());
        if self.game_step.showing() {
            // Pictures of a later moment are up (`game_step`).
            return;
        }
        // The game shows the frame before: this picture is alpha 0
        // of the newest frame's in-betweens.
        self.picture = Some(p);
        self.picture_gen += 1;
        self.picture_src = "tick";
        self.moment = (self.picture_gen, self.pace.game(submitted));
        if let Some(gpu) = self.gpu.as_mut() {
            // In-betweens of the frame before that are still held: too late.
            gpu.held.clear();
            gpu.shown_key = self.inbetween.gen() as f64;
        }
        self.timing.shown();
    }

    /// In-between frames: takes a finished one, and asks for the next when
    /// the render thread is idle (see `crate::inbetween`).
    fn inbetween_frames(&mut self, now: Instant) {
        if self.game_step_frames(now) {
            return;
        }
        let Some(gpu) = self.gpu.as_mut() else { return };
        while let Ok((gen, took, p, at, alpha)) = gpu.replays.try_recv() {
            if self.inbetween.done(gen, took, now) && !self.travel_hold {
                if let Some(p) = p {
                    gpu.held.push((at, gen as f64 + f64::from(alpha), p));
                }
            }
        }
        // The newest held picture whose moment has come (a slightly early
        // one too: the present itself takes a little while), never one
        // older than the one shown.
        let due = now + std::time::Duration::from_micros(500);
        let shown_key = gpu.shown_key;
        gpu.held.retain(|(_, k, _)| *k > shown_key);
        gpu.held.sort_by(|a, b| a.1.total_cmp(&b.1));
        if let Some(i) = gpu.held.iter().rposition(|(at, _, _)| *at <= due) {
            let (_, k, p) = gpu.held.drain(..=i).last().expect("found");
            if !self.travel_hold {
                crate::picture_log::between_taken(k.floor() as u64, k.fract() as f32, Instant::now());
                self.picture = Some(p);
                self.picture_gen += 1;
                self.picture_src = "between";
                let period = self.clock.tick_duration();
                self.moment = (self.picture_gen, self.pace.between(period.mul_f64(k.fract())));
                gpu.shown_key = k;
                self.timing.shown();
            }
        }
        self.inbetween.set_gpu(sor_render::gpu_frame_ms());
        // While the headset shows the game, the render thread's spare time
        // goes to the eyes.
        let vr = self.vr.as_ref().is_some_and(|v| v.running());
        // DLSS frame generation makes the in-between frames itself.
        let fg_on = gpu.fg.as_ref().is_some_and(|f| f.active);
        let on = self.display.inbetween && !fg_on && !vr && !self.settings.open && self.modern.photo.is_none() && self.boot.state == RunState::Running && !self.load_warm.active();
        // A load warm-up: the newest frame drawn again, never shown.
        if let Some(tx) = self.load_warm.want_replay(gpu.rt.pending() == 0, now) {
            gpu.rt.run(move |r| {
                let t = Instant::now();
                // The game's own pictures may be held back meanwhile (an
                // area change); this one goes nowhere, but is made whole.
                let held = r.hold_picture;
                r.hold_picture = held && !crate::area_ahead::new_changes();
                r.untimed_replay = between_retry();
                let take = crate::load_warm::textures();
                if take {
                    r.warm_replay_begin();
                }
                let p = r.replay(1.0);
                if take {
                    r.warm_replay_end();
                }
                r.untimed_replay = false;
                r.hold_picture = held;
                // Nothing is presented, so nothing else waits for the GPU:
                // without this the hidden replays ran far ahead of it and
                // their submissions piled up (the Vulkan boss rush crash).
                r.wait_gpu();
                let _ = tx.send(p.is_some().then(|| t.elapsed()));
            });
        }
        if !on {
            gpu.held.clear();
        }
        gpu.free_now = on && self.display.free_frames;
        self.inbetween.set_free(gpu.free_now);
        self.inbetween.set_budget(between_budget());
        self.inbetween.set_guard(between_guard());
        self.inbetween.set_space(between_space());
        self.inbetween.set_retry(between_retry());
        let tx = gpu.replay_tx.clone();
        let idle = gpu.rt.pending() == 0;
        let want = if gpu.free_now {
            self.inbetween.want_free(on, idle, now, self.display.fps_cap)
        } else {
            self.inbetween.want(on, idle, now)
        };
        if let Some(crate::inbetween::Want::Replay(gen, alpha, at)) = want {
            gpu.rt.run(move |r| {
                let t = Instant::now();
                let p = r.replay(alpha);
                crate::picture_log::between_job(gen, alpha, t, Instant::now());
                let _ = tx.send((gen, t.elapsed(), p, at, alpha));
                // The render thread is free again: the next one may be asked.
                wake_for_picture();
            });
        }
    }

    /// Fast area transitions: while the screen is fully faded out between
    /// areas, runs further ticks back to back (up to ~8 ms of work per
    /// drawn frame, while the renderer keeps up), with their sound
    /// dropped. Every tick still runs in order with the same input, so the
    /// game is unchanged; only the wait is gone.
    fn fast_transition(&mut self, start: Instant) {
        const BUDGET: std::time::Duration = std::time::Duration::from_millis(8);
        let mut n = 0;
        while n < 600 && start.elapsed() < BUDGET {
            let covered = self.boot.machine().is_some_and(|m| sor_machine::transition::covered(m));
            let behind = self.gpu.as_ref().is_some_and(|g| g.rt.pending() > 2);
            if !covered || behind || self.boot.state != RunState::Running || self.start_card.fresh() {
                break;
            }
            self.sound_out.set_discard(true);
            self.tick();
            n += 1;
        }
        self.sound_out.set_discard(false);
        if n > 0 {
            // The clock owes nothing for ticks run early.
            self.last = Instant::now();
        }
    }

    /// Seamless area travel (`display.ini` `seamless_travel`, on by
    /// default): from the moment the game leaves an area until the next
    /// one has faded in, the last picture stays on screen while the ticks
    /// in between (the wipe, "Now Loading", the fade in) run back to back
    /// with their sound dropped. The game itself is unchanged: every tick
    /// runs in order with the same input; only what is shown and the wait
    /// differ. A movie, or any other screen fading in (a briefing, the
    /// results), ends it, and so does a long stay (`TRAVEL_MAX` ticks).
    ///
    /// The ticks run on every redraw, whether or not one is due, until the
    /// next area plays; then a few more (`TRAVEL_TAIL`) so that the
    /// renderer has drawn it, and the held picture goes once that and the
    /// load's warm-up are done ([`Self::travel_settle`]).
    fn seamless_travel(&mut self, redraw: Instant) {
        let new = crate::area_ahead::new_changes();
        let budget = std::time::Duration::from_millis(if new { 12 } else { 8 });
        let start = if new { Instant::now() } else { redraw };
        let mut n = 0;
        // At least one look at the area change every redraw: on a slow
        // machine the redraw's own ticks use up the old way's budget, and
        // the held picture stayed while the next area played on.
        let mut first = true;
        while n < 600 && (std::mem::take(&mut first) || start.elapsed() < budget) {
            let Some((t, area)) = self.boot.machine().map(|m| (sor_machine::transition::travel(m), sor_machine::exits::here(m))) else { break };
            let was = self.travel.active;
            if !self.travel.step(self.display.seamless_travel, t) {
                if self.travel.tail == 0 {
                    break;
                }
            } else if !was {
                self.travel.begun(area.map(|a| a.0));
            }
            if self.boot.state != RunState::Running || self.start_card.fresh() || self.travel_menu.active() {
                self.travel.drop_tail();
                break;
            }
            if self.gpu.as_ref().is_some_and(|g| g.rt.pending() > 2) {
                if !new {
                    break;
                }
                // The render thread is behind: wait for it here, a new
                // redraw could wait for the display.
                let w = Instant::now();
                std::thread::sleep(std::time::Duration::from_micros(200));
                self.travel.waited += w.elapsed();
                continue;
            }
            self.sound_out.set_discard(true);
            let w = Instant::now();
            self.tick();
            self.travel.ran += w.elapsed();
            n += 1;
        }
        self.sound_out.set_discard(false);
        if n > 0 {
            // The clock owes nothing for ticks run early.
            self.last = Instant::now();
        }
    }

    /// After the hidden ticks of an area change: whether the game still
    /// waits, behind the held picture, for the renderer to have drawn the
    /// new area (the load warm-up starts from its first frames).
    fn travel_settle(&mut self, now: Instant) -> bool {
        let behind = self.gpu.as_ref().is_some_and(|g| g.rt.pending() > 0);
        if self.travel.settle(now, behind) {
            return true;
        }
        if let Some(line) = self.travel.finished(now, self.boot.machine().and_then(|m| sor_machine::exits::here(m)).map(|a| a.0)) {
            // The new area is ready: every frame from here on is shown.
            self.hide_fifo.iter_mut().for_each(|h| *h = false);
            eprintln!("{line}");
        }
        false
    }

    fn redraw(&mut self) {
        self.boot_view.frame_start();
        let now = Instant::now();
        self.rprof.start(now);
        let cap = self.frame_cap();
        self.pacer.drawn(cap, now);
        // Extras: photo mode or paused in the background hold the game.
        // Texture packs read in the background (F1 > Graphics > Texture pack loading):
        // every frame, so menus, recaps and the travel map follow the setting too.
        sor_mod::texpack::BACKGROUND.store(self.display.pack_background, std::sync::atomic::Ordering::Relaxed);
        let hold = self.modern_frame(now);
        // Online the game never waits for one PC's menus (the other player
        // plays on): the settings take the buttons, the game gets none.
        let online = self.online.as_ref().is_some_and(|o| o.playing());
        if online && self.settings.open {
            self.settings_pad();
        }
        if hold && !online {
            self.last = now;
        } else if self.settings.open && !online {
            // The game waits while the settings menu is open.
            self.last = now;
            self.settings_pad();
        } else if self.recap.active() {
            // ... and while a skipped mission's recap card is up.
            self.last = now;
            self.recap_pad();
        } else if self.travel_menu.active() {
            // ... and while the travel menu is up.
            self.last = now;
            self.travel_pad();
        } else if self.load_warm.hold(now, self.online.is_none() && self.boot.state == RunState::Running) {
            // ... and right after a load while the renderer does its
            // first-use work out of sight (`crate::load_warm`).
            self.last = now;
            self.timing.doing.warm_up = true;
        } else if self.travel_settle(now) {
            // ... and while a new area's first frames are drawn.
            self.last = now;
        } else {
            let mut step = self.clock.advance(now - self.last);
            self.last = now;
            // Delta time (`display.ini` `delta_time`, on by default): a
            // frame that came late runs every whole 60 Hz tick it owes (up
            // to 4), so everything in the game (gravity, timers, AI, the
            // camera) keeps its real speed, exactly as at 60 fps. Off: at
            // most one tick a frame, the game slows down as on the PS2.
            if !self.display.delta_time {
                step.ticks = step.ticks.min(1);
            }
            sor_sim::ports::finish::FAST_LZSS.store(self.display.fast_decompress, std::sync::atomic::Ordering::Relaxed);
            self.display.apply_world();
            self.blood.set(self.display.blood_pools);
            self.fades.set(self.display.instant_fades);
            let ran = self.debug.ticks(step.ticks);
            // F1 > Cheats > Game speed (while playing; menus keep theirs).
            let playing = !self.menus.active(self.ticks);
            let ran = self.cheats.ticks(ran, &self.display.cheats, playing, self.online.is_some());
            let _busy = crate::bootlog::open().then(|| crate::bootlog::Busy::new("game ticks (with fast or seamless area loads)"));
            // Even pacing: when each tick was due on the game's clock (the
            // last one owed `alpha` of a tick ago, the ones before a tick apart).
            let period = self.clock.tick_duration();
            let back = period.mul_f32(step.alpha.clamp(0.0, 1.0));
            if ran > 0 {
                self.show_before();
            }
            for k in 0..ran {
                let behind = u32::try_from(ran).unwrap_or(u32::MAX).saturating_sub(1 + u32::try_from(k).unwrap_or(0));
                self.tick_slot = now.checked_sub(back + period * behind);
                self.tick();
                if behind == 0 && self.vr.is_none() && self.game_step.showing() {
                    self.game_step_ask();
                }
                if self.take_recap() || self.take_travel() {
                    break;
                }
                if self.start_card.fresh() {
                    // "Starting new game" goes on screen before any more
                    // ticks (the first area's textures can keep the
                    // render thread busy for seconds).
                    break;
                }
            }
            if (ran > 0 || (self.travel.hiding() && crate::area_ahead::new_changes())) && !self.start_card.fresh() && (self.display.seamless_travel || self.travel.hiding()) && self.online.is_none() {
                self.seamless_travel(now);
            }
            if ran > 0 && !self.start_card.fresh() && !self.travel.hiding() && self.display.fast_transitions && self.online.is_none() {
                self.fast_transition(now);
            }
            self.settings.idle_pad(self.gamepads.menu_pad());
        }
        // Subtick look: the mouse motion since the latest game frame, as
        // the orbit will turn by it on the next one, so the renderer can
        // turn the view now.
        let tick = self.ticks;
        self.look_delta = if self.controls.orbit_camera
            && self.controls.captured
            && !self.settings.open
            && !self.look_locked
            && !self.menus.active(tick)
        {
            let (x, y) = self.controls.pending_look();
            LookDelta { yaw: x * ORBIT_PER_COUNT, pitch: -y * ORBIT_PER_COUNT }
        } else {
            LookDelta::default()
        };
        for msg in self.bugs.finished() {
            self.say(msg);
        }
        self.rprof.mark(RP_TICKS);
        self.take_pictures();
        self.rprof.mark(RP_PICTURES);
        self.inbetween_frames(Instant::now());
        self.rprof.mark(RP_INBETWEEN);
        self.update_ui();
        self.rprof.mark(RP_UI);
        self.timing.redraw();
        let Some(gpu) = self.gpu.as_mut() else { return };
        if let Some(link) = self.debug.renderer_link() {
            gpu.set(move |r| r.set_draw_debug(Some(link)));
        }
        self.debug.prepare(&gpu.rt.device, &gpu.rt.queue, gpu.config.format, (gpu.config.width, gpu.config.height), self.frames);
        self.rprof.mark(RP_PREPARE);
        self.show_picture();
    }

    /// Brings the overlays up to date and shows them over the newest
    /// picture (nothing when both are as last shown, see `present_pace`).
    fn show_picture(&mut self) {
        self.marks_with_picture();
        let even = self.pace_on();
        let Some(gpu) = self.gpu.as_mut() else { return };
        let tail0 = Instant::now();
        // The overlays below are brought up to date first (none of them
        // draws yet), then the swap chain image is acquired: a redraw that
        // would show nothing new is skipped before it holds an image
        // (`present_pace`).
        // The lock-on marker: where the game's 4:3 3D lands on the picture
        // (the widescreen and field-of-view options widen it about the
        // centre), redrawn only when it moves.
        // The target's life on the marker; a hit leaves the life just lost
        // pale for a moment, then it drains down to the life left.
        let life_dt = self.marker_clock.elapsed().as_secs_f32().min(0.1);
        self.marker_clock = Instant::now();
        let style = self.controls.lockon_life.min(2);
        let life = self.marker_life.filter(|_| style > 0 && self.marker.is_some()).map(|(target, now)| {
            let g = &mut self.marker_ghost;
            if g.0 != target || now >= g.1 {
                *g = (target, now, 0.0, now);
            } else {
                if now < g.3 {
                    g.2 = 0.0;
                }
                g.3 = now;
                if g.2 < MARKER_LOST_HOLD {
                    g.2 += life_dt;
                } else {
                    g.1 = (g.1 - life_dt * MARKER_LOST_DRAIN).max(now);
                }
            }
            crate::cursor::MarkerLife { style, now, ghost: g.1 }
        });
        let marker_div = [18.0, 14.0, 11.0][self.controls.lockon_size.min(2) as usize];
        // Repaints the worker finished since the last redraw.
        let [mut crowd_done, mut wreath_done] = match self.painter.as_mut().map(|p| p.take()) {
            Some((done, true)) => done,
            Some((done, false)) => {
                eprintln!("overlay paint: the worker stopped; painting on the render thread");
                self.painter = None;
                done
            }
            None => [None, None],
        };
        let marker = self.marker.map(|(u, v)| {
            let (w, h) = (gpu.config.width, gpu.config.height);
            let st = &gpu.settings;
            let r = st.picture_rect(w, h);
            let fov = st.fov.max(0.1);
            let kx = if st.widescreen { (4.0 / 3.0) / st.picture_aspect() } else { 1.0 } / fov;
            let ky = 1.0 / fov;
            let x = r[0] + r[2] * (0.5 + (u - 0.5) * kx);
            let y = r[1] + r[3] * (0.5 + (v - 0.5) * ky);
            let size = ((r[3] / marker_div).round() as u32).clamp(24, 220);
            let at = ((x - size as f32 / 2.0).max(0.0) as u32, (y - size as f32 / 2.0).max(0.0) as u32, size);
            let q = |f: f32| (f * 200.0).round() as u16;
            let paint = (size, life.map_or(0, |l| l.style), life.map_or(0, |l| q(l.now)), life.map_or(0, |l| q(l.ghost)));
            // While the life on it drains, about 60 paints a second (not
            // one per redraw, 300+ a second); a new size or style at once.
            let repaint = gpu.marker_paint != Some(paint)
                && (!overlay_throttle()
                    || gpu.marker_paint.is_none_or(|p| p.0 != paint.0 || p.1 != paint.1)
                    || self.marker_painted.elapsed().as_secs_f32() >= 1.0 / 62.0);
            // The worker's wreath, if it is still the size shown.
            if let Some(c) = wreath_done.take().filter(|c| c.w == size && gpu.marker_paint.is_some_and(|p| p.0 == size)) {
                gpu.marker_ui.upload_bytes(&gpu.rt.device, &gpu.rt.queue, c.w, c.h, &c.bytes, at.0, at.1);
                gpu.marker_at = Some(at);
            }
            // Only the life draining (same size and style): painted on
            // the worker, shown when it is done.
            let drain_only = repaint && gpu.marker_paint.is_some_and(|p| p.0 == paint.0 && p.1 == paint.1);
            if drain_only && self.painter.is_some() {
                if self.painter.as_mut().is_some_and(|p| p.send(crate::overlay_paint::Job::Wreath { size, life })) {
                    self.marker_painted = Instant::now();
                    gpu.marker_paint = Some(paint);
                }
                if gpu.marker_at != Some(at) {
                    gpu.marker_ui.place(at.0, at.1);
                    gpu.marker_at = Some(at);
                }
            } else if gpu.marker_at != Some(at) || repaint {
                // The wreath only changes with its size and the life on
                // it: a move is a new place, not a new paint (it follows
                // the target every frame while locked on).
                if repaint {
                    self.marker_painted = Instant::now();
                    if let Some(p) = self.painter.as_mut() {
                        p.forget(crate::overlay_paint::WREATH);
                    }
                    let canvas = crate::cursor::wreath(size, life);
                    gpu.marker_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, at.0, at.1);
                    gpu.marker_paint = Some(paint);
                } else {
                    gpu.marker_ui.place(at.0, at.1);
                }
                gpu.marker_at = Some(at);
            }
        });
        // Co-op name tags, mapped like the marker; each tag's canvas is
        // painted again only when its text, colour or size changes.
        let mut tags_shown = [false; crate::coop_tags::MAX];
        for t in &self.tags {
            let (w, h) = (gpu.config.width, gpu.config.height);
            let st = &gpu.settings;
            let r = st.picture_rect(w, h);
            let fov = st.fov.max(0.1);
            let kx = if st.widescreen { (4.0 / 3.0) / st.picture_aspect() } else { 1.0 } / fov;
            let ky = 1.0 / fov;
            let x = r[0] + r[2] * (0.5 + (t.at.0 - 0.5) * kx);
            let y = r[1] + r[3] * (0.5 + (t.at.1 - 0.5) * ky);
            let (tw, th) = if t.notice.is_some() { crate::coop_tags::notice_size(r[3]) } else { crate::coop_tags::size(r[3]) };
            let k = t.player.min(crate::coop_tags::MAX - 1);
            let key = (t.text.clone(), t.colour.map(f32::to_bits), t.notice, tw, th);
            if gpu.tag_key[k].as_ref() != Some(&key) {
                let canvas = match t.notice {
                    Some(n) => crate::coop_tags::paint_notice(&gpu.coop_fonts, tw, th, n),
                    None => crate::coop_tags::paint(&gpu.coop_fonts, tw, th, &t.text, t.colour),
                };
                gpu.tag_ui[k].upload(&gpu.rt.device, &gpu.rt.queue, &canvas, 0, 0);
                gpu.tag_key[k] = Some(key);
            }
            let (px, py) = if t.notice.is_some() {
                crate::coop_tags::inside(r, tw as f32, th as f32, x, y)
            } else {
                ((x - tw as f32 / 2.0).max(0.0) as u32, (y - th as f32).max(0.0) as u32)
            };
            gpu.tag_ui[k].place(px, py);
            tags_shown[k] = true;
        }
        // Player 2's life bar (local co-op), top right of the picture.
        let p2_shown = self.p2_bar.map(|bar| {
            let (w, h) = (gpu.config.width, gpu.config.height);
            // Inside the HUD area (F1 > Display > HUD area), so on an
            // ultrawide screen it sits where player 1's HUD sits.
            let spread = if gpu.settings.fix_2d { gpu.settings.hud_aspect } else { f32::INFINITY };
            let r = crate::coop_hud::hud_area(gpu.settings.picture_rect(w, h), spread);
            let (bw, bh, x, y) = crate::coop_hud::layout(r, bar.rows());
            let at = (bw, bh, x, y, bar);
            if gpu.coop_at != Some(at) {
                let canvas = crate::coop_hud::paint(&gpu.coop_fonts, bw, bh, bar);
                gpu.coop_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
                gpu.coop_at = Some(at);
            }
        });
        // The drop prompt, under Octavianus's item box; painted when the
        // key, the device or the size changes.
        gpu.drop_at = self.drop_prompt.as_ref().map(|(hand, press)| {
            let (w, h) = (gpu.config.width, gpu.config.height);
            let spread = if gpu.settings.fix_2d { gpu.settings.hud_aspect } else { f32::INFINITY };
            let r = crate::coop_hud::hud_area(gpu.settings.picture_rect(w, h), spread);
            let (dh, x, y) = crate::drop_prompt::layout(r, sor_render::access::hud_scale(), *hand);
            if gpu.drop_key.as_ref().is_none_or(|k| k.0 != *press || k.1 != dh) {
                let canvas = crate::drop_prompt::paint(&gpu.coop_fonts, dh, press);
                gpu.drop_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
                gpu.drop_key = Some((press.clone(), dh));
                // A new picture on it: never taken for the one last shown.
                self.presented.shown = None;
            }
            gpu.drop_ui.place(x, y);
            (x, y)
        });
        // HUD style Modern: the PC crowd meter, bottom right of the HUD
        // area, repainted while it moves or glows.
        let dt = self.crowd_clock.elapsed().as_secs_f32();
        self.crowd_clock = Instant::now();
        let crowd_shown = self.crowd.map(|c| {
            let (w, h) = (gpu.config.width, gpu.config.height);
            let spread = if gpu.settings.fix_2d { gpu.settings.hud_aspect } else { f32::INFINITY };
            let r = crate::coop_hud::hud_area(gpu.settings.picture_rect(w, h), spread);
            let (cw, ch, x, y) = crate::crowd_hud::layout(r);
            let look = self.crowd_hud.step(&c, dt);
            let key = ((look.frac * 4000.0) as i32, look.total, look.state, cw, x, y);
            // While it moves, about 60 repaints a second is plenty, at
            // any frame rate.
            let due = self.crowd_painted.elapsed().as_secs_f32() >= 1.0 / 62.0;
            // The fill moving is animation too (it changed the key on every
            // redraw, so it was painted 300+ times a second): only a new
            // count, state or place is painted at once.
            let moved = gpu.crowd_key != Some(key);
            let repaint = if overlay_throttle() {
                let same_place = gpu.crowd_key.is_some_and(|k| k.1 == key.1 && k.2 == key.2 && k.3 == key.3 && k.4 == key.4 && k.5 == key.5);
                !same_place || ((moved || look.animating()) && due)
            } else {
                (look.animating() && due) || moved
            };
            // The worker's picture, if it is still the size and place
            // shown.
            if let Some(c) = crowd_done.take().filter(|c| c.w == cw && c.h == ch && gpu.crowd_key.is_some_and(|k| k.3 == cw && k.4 == x && k.5 == y)) {
                gpu.crowd_ui.upload_bytes(&gpu.rt.device, &gpu.rt.queue, c.w, c.h, &c.bytes, x, y);
            }
            // Animation (same size and place as shown): on the worker. A
            // new place or the first paint: here, at once.
            let placed = gpu.crowd_key.is_some_and(|k| k.3 == key.3 && k.4 == key.4 && k.5 == key.5);
            if repaint && placed && self.painter.is_some() {
                if self.painter.as_mut().is_some_and(|p| p.send(crate::overlay_paint::Job::Crowd { cw, ch, look: look.clone() })) {
                    gpu.crowd_key = Some(key);
                    self.crowd_painted = Instant::now();
                }
            } else if repaint {
                if let Some(p) = self.painter.as_mut() {
                    p.forget(crate::overlay_paint::CROWD);
                }
                let canvas = crate::crowd_hud::paint(&gpu.coop_fonts, cw, ch, &look);
                gpu.crowd_ui.upload(&gpu.rt.device, &gpu.rt.queue, &canvas, x, y);
                gpu.crowd_key = Some(key);
                self.crowd_painted = Instant::now();
            }
        });
        if crowd_shown.is_none() {
            self.crowd_hud = Default::default();
        }
        // The mini map, top right of the picture, repainted when what it
        // shows moves by a pixel or a degree.
        // A new map arrived from the painter this redraw.
        let mut minimap_new = false;
        let minimap_shown = self.minimap.as_ref().map(|v| {
            let (w, h) = (gpu.config.width, gpu.config.height);
            // Inside the HUD area (F1 > Display > HUD area), like the rest
            // of the HUD on an ultrawide screen.
            let spread = if gpu.settings.fix_2d { gpu.settings.hud_aspect } else { f32::INFINITY };
            let r = crate::coop_hud::hud_area(gpu.settings.picture_rect(w, h), spread);
            let (side, x, y) = crate::minimap::layout(r, self.display.minimap_size);
            let range = crate::minimap::RANGES[(self.display.minimap_range as usize).min(2)].1;
            let lkey = self.minimap_level.as_ref().map_or(0, |l| l.0);
            let key = (crate::minimap::key(v, side, range, lkey), x, y);
            if gpu.minimap_key.as_ref() != Some(&key) {
                // Painted on its own thread (see `minimap::Painter`): the
                // main loop never waits for it.
                gpu.minimap_painter.ask(crate::minimap::Job {
                    view: v.clone(),
                    side,
                    range,
                    stealth_only: self.display.minimap == crate::minimap::Mode::Stealth,
                    level: self.minimap_level.clone(),
                    tag: key.clone(),
                });
                gpu.minimap_key = Some(key);
            }
            if let Some(((_, x, y), side, bytes)) = gpu.minimap_painter.take() {
                gpu.minimap_ui.upload_bytes(&gpu.rt.device, &gpu.rt.queue, side, side, &bytes, x, y);
                gpu.minimap_ready = true;
                minimap_new = true;
            }
        });
        if minimap_shown.is_none() && (gpu.minimap_ready || gpu.minimap_key.is_some()) {
            // Gone: the next showing starts from a fresh paint, never an
            // old map.
            gpu.minimap_painter.clear();
            gpu.minimap_key = None;
            gpu.minimap_ready = false;
        }
        let minimap_shown = minimap_shown.filter(|_| gpu.minimap_ready);
        let tail_ovl = Instant::now();
        // Present pacing (VSync off; never with frame generation or VR): no
        // present when the game picture and every overlay are as last shown
        // (the arena ran ~300 identical presents a second), and on Direct3D
        // 12 none while the last present still waits for the GPU (the
        // window's present shares the queue with the frame's ray tracing:
        // the main thread blocked 5-17 ms in it). At least one present
        // every 250 ms all the same.
        let paced = present_pace()
            && gpu.fg.is_none()
            && self.vr.is_none()
            // As the Direct3D 12 swapchain counts VSync off (latency 1).
            && no_vsync(gpu.config.present_mode);
        let shown_now = (
            marker.is_some(),
            tags_shown,
            p2_shown.is_some(),
            crowd_shown.is_some(),
            minimap_shown.is_some(),
            gpu.marker_at,
            gpu.marker_paint,
            gpu.coop_at,
            gpu.drop_at,
            gpu.crowd_key,
            (self.display.perf, self.display.frame_graph, self.timing.stats.serial),
        );
        if paced {
            let plain = !self.settings.open
                && matches!(self.ui_shown, UiShown::Nothing)
                && !self.diff_shown
                && !self.browser_shown
                && !self.start_shown
                && self.loading_alpha <= 0.0
                && !self.title_shown.0
                && !self.pause_shown
                && !self.coop_menu_shown
                && !self.maker.shown.contains(&true)
                && !self.lobby_shown
                && self.modern.photo.is_none()
                && self.toast.is_none()
                && self.online.is_none()
                // The performance overlay only changes with a new picture (its
                // graph) or new numbers (twice a second, in `shown_now`).
                && (perf_pace() || (self.display.perf == crate::perf_overlay::Level::Off && !self.display.frame_graph))
                && !self.debug.enabled
                && !tags_shown.contains(&true)
                && !minimap_new;
            let same = plain
                && self.presented.gen == self.picture_gen
                && self.presented.shown == Some(shown_now)
                && self.presented.at.elapsed() < std::time::Duration::from_millis(250);
            if same || !gpu.surface.ready() {
                crate::picture_log::skipped(!same);
                self.rprof.skipped += 1;
                return;
            }
        }
        let acquired = {
            let _busy = crate::bootlog::open().then(|| crate::bootlog::Busy::new("waiting for a swap chain image"));
            self.timing.time(Part::Acquire, || gpu.surface.get_current_texture())
        };
        let frame = match acquired {
            gpu::CurrentSurfaceTexture::Success(f)
            | gpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            gpu::CurrentSurfaceTexture::Outdated | gpu::CurrentSurfaceTexture::Lost => {
                // A minimised window (0x0) stays out of date: look now and
                // then (each look waits for the GPU), not at every redraw.
                // Its next size comes as `Resized`, which acts at once.
                let s = gpu.window.inner_size();
                if s.width == 0 || s.height == 0 {
                    if self.minimised_look.is_some_and(|t| t.elapsed().as_millis() < 100) {
                        return;
                    }
                    self.minimised_look = Some(Instant::now());
                }
                gpu.surface.configure(&gpu.rt.device, &gpu.config);
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&gpu::TextureViewDescriptor {
            format: Some(gpu.config.format),
            ..Default::default()
        });
        let new_picture = self.presented.gen != self.picture_gen;
        self.presented = Presented { gen: self.picture_gen, shown: Some(shown_now), at: Instant::now() };
        let tail_acq = Instant::now();
        let picture = &self.picture;
        // Not before the game has loaded: over the black boot screen the
        // overlay and its graph of boot-length frames look broken.
        let loaded = self.boot_view.update(
            self.title_shown.0,
            self.start_shown,
            self.picture.is_some(),
            self.ticks,
        );
        let perf_level = if loaded { self.display.perf } else { crate::perf_overlay::Level::Off };
        let frame_graph = self.display.frame_graph && loaded;
        // DLSS frame generation: one present per real game picture (each
        // present shows the generated frames too); menus, the title and
        // photo mode go out as drawn, without generated frames.
        let fg_picture = self.picture.as_ref().map(|p| rhi_vk::ash::vk::Handle::as_raw(p.raw_vk()));
        let fg_plain = self.settings.open
            || !matches!(self.ui_shown, UiShown::Nothing)
            || self.diff_shown
            || self.browser_shown
            || self.start_shown
            || self.loading_alpha > 0.0
            || self.title_shown.0
            || self.pause_shown
            || self.coop_menu_shown
            || self.maker.shown.contains(&true)
            || self.lobby_shown
            || self.modern.photo.is_some();
        if gpu.fg.as_ref().is_some_and(|f| !f.wants_present(fg_picture, fg_plain)) {
            return;
        }
        if let Some(f) = gpu.fg.as_mut() {
            f.begin(fg_picture, fg_plain);
        }
        if self.toast.as_ref().is_some_and(|(_, at)| at.elapsed() >= std::time::Duration::from_secs(3)) {
            self.toast = None;
        }
        // Online: the status line, recent chat and the line being typed
        // join the toast.
        let online_text = self.online.as_ref().filter(|o| o.playing()).map(|o| {
            let mut t = o.status();
            for (who, line, at) in &o.chat {
                if at.elapsed() < std::time::Duration::from_secs(12) {
                    t.push_str(&format!("\n{who}: {line}"));
                }
            }
            if let Some(typed) = &o.typing {
                t.push_str(&format!("\nSay: {typed}_"));
            }
            if let Some((m, _)) = &self.toast {
                t = format!("{m}\n{t}");
            }
            t
        });
        let toast = online_text.as_deref().or(self.toast.as_ref().map(|(m, _)| m.as_str()));
        let perf_stats = self.timing.stats.clone();
        let samples: Vec<f32> = if frame_graph {
            self.timing.recent(crate::timing::GRAPH_SAMPLES).collect()
        } else {
            Vec::new()
        };
        let ui_shown = self.ui_shown;
        let (travel_map, travel_ready) = (self.travel_menu.on_map(), self.travel_menu.map_ready());
        let diff_shown = self.diff_shown;
        // The PC title draws the co-op line itself.
        let coop_menu_shown = self.coop_menu_shown
            && !(self.title_shown.0 && self.coop_menu.as_ref().is_some_and(|c| c.word_shown()));
        let title_shown = self.title_shown;
        let maker_shown = self.maker.shown;
        let pause_alpha = self.pause_screen.as_ref().filter(|_| self.pause_shown).map(|p| p.alpha());
        // A More Modes screen open over the title: the title's own list is
        // not drawn under it (one screen at a time).
        let title_list = !self.coop_menu.as_ref().is_some_and(|c| c.open);
        let title_alpha = self.title.as_ref().map_or(1.0, |t| t.alpha());
        let title_pulse = self.title.as_ref().map_or(1.0, |t| t.pulse);
        let browser_shown = self.browser_shown;
        let start_shown = self.start_shown;
        let loading_alpha = self.loading_alpha;
        let lobby_shown = self.lobby_shown;
        let dbg = &self.debug;
        let _busy = crate::bootlog::open().then(|| crate::bootlog::Busy::new("drawing and showing the picture"));
        // Its moment on the game's clock, and with even pacing when it is to
        // be seen: the GPU holds it back until then, nothing here waits.
        let moment = self.moment.1.filter(|_| new_picture && self.moment.0 == self.picture_gen);
        let due = moment.filter(|_| paced && even).and_then(|m| self.pace.due(m, sor_render::gpu_frame_ms()));
        let finished = std::cell::Cell::new(None);
        let tail_prep = Instant::now();
        let tail_sub = std::cell::Cell::new(tail_prep);
        let tail_pres = std::cell::Cell::new(tail_prep);
        self.timing.time(Part::Show, || {
            let mut enc = gpu.rt.device
                .create_command_encoder(&Default::default());
            let blitted = match picture {
                Some(pic) if pic.width() == gpu.config.width && pic.height() == gpu.config.height => {
                    gpu.blit.draw(&gpu.rt.device, &mut enc, pic, &view);
                    true
                }
                _ => false,
            };
            if !blitted {
                // No game picture of the window's size yet (boot, resize):
                // clear the swapchain image, because the passes below load
                // it and would otherwise present undefined memory (a white
                // box at the top left at boot).
                let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                    label: Some("clear swapchain"),
                    color_attachments: &[Some(gpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: gpu::Operations {
                            load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                            store: gpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            if title_shown.0 {
                // The game's picture is black under the PC title; the
                // game's fade to black is the title's opacity.
                let size = (gpu.config.width, gpu.config.height);
                gpu.title_back_ui.draw_alpha(&gpu.rt.queue, &mut enc, &view, size, 0.0, title_alpha);
                if title_list {
                    gpu.title_low_ui.draw_alpha(&gpu.rt.queue, &mut enc, &view, size, 0.0, title_alpha);
                }
                if title_shown.1 {
                    gpu.title_press_ui.draw_alpha(&gpu.rt.queue, &mut enc, &view, size, 0.0, title_alpha * title_pulse);
                }
            }
            if marker.is_some() {
                let size = (gpu.config.width, gpu.config.height);
                gpu.marker_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            if p2_shown.is_some() {
                let size = (gpu.config.width, gpu.config.height);
                gpu.coop_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            if gpu.drop_at.is_some() {
                let size = (gpu.config.width, gpu.config.height);
                gpu.drop_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            for (k, shown) in tags_shown.iter().enumerate() {
                if *shown {
                    let size = (gpu.config.width, gpu.config.height);
                    gpu.tag_ui[k].draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
                }
            }
            if crowd_shown.is_some() {
                let size = (gpu.config.width, gpu.config.height);
                gpu.crowd_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            if minimap_shown.is_some() {
                let size = (gpu.config.width, gpu.config.height);
                gpu.minimap_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            {
                let size = (gpu.config.width, gpu.config.height);
                gpu.perf.draw(
                    &gpu.rt.device,
                    &gpu.rt.queue,
                    &mut enc,
                    &view,
                    size,
                    perf_level,
                    frame_graph,
                    &perf_stats,
                    &samples,
                    toast,
                );
            }
            if let Some(alpha) = pause_alpha {
                let size = (gpu.config.width, gpu.config.height);
                gpu.pause_ui.draw_alpha(&gpu.rt.queue, &mut enc, &view, size, 0.0, alpha);
            }
            if diff_shown {
                let size = (gpu.config.width, gpu.config.height);
                gpu.diff_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            if browser_shown {
                let size = (gpu.config.width, gpu.config.height);
                gpu.browser_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.45);
            }
            if coop_menu_shown {
                let size = (gpu.config.width, gpu.config.height);
                gpu.coop_menu_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            for (p, _) in gpu.maker_ui.iter().zip(maker_shown).filter(|(_, on)| *on) {
                let size = (gpu.config.width, gpu.config.height);
                p.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            if lobby_shown {
                let size = (gpu.config.width, gpu.config.height);
                gpu.lobby_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
            }
            if start_shown {
                // Over everything the game and the menus drew: the window
                // goes dark around the card.
                let size = (gpu.config.width, gpu.config.height);
                gpu.start_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 1.0);
            }
            if loading_alpha > 0.0 {
                // The loading card covers the whole window (a picture and
                // a fact about Rome, `loading_facts`).
                let size = (gpu.config.width, gpu.config.height);
                gpu.loading_ui.draw_alpha(&gpu.rt.queue, &mut enc, &view, size, 0.0, loading_alpha);
                gpu.loading_label_ui.draw_alpha(&gpu.rt.queue, &mut enc, &view, size, 0.0, loading_alpha);
            }
            match ui_shown {
                UiShown::Panel(..) => {
                    let size = (gpu.config.width, gpu.config.height);
                    gpu.ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.55);
                }
                UiShown::Strip(..) => {
                    let size = (gpu.config.width, gpu.config.height);
                    gpu.ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.0);
                }
                UiShown::Recap(..) => {
                    let size = (gpu.config.width, gpu.config.height);
                    gpu.ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.6);
                }
                UiShown::Travel(..) => {
                    let size = (gpu.config.width, gpu.config.height);
                    if !travel_map {
                        gpu.ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.5);
                    } else if travel_ready {
                        gpu.travel_ui.draw(&gpu.rt.queue, &mut enc, &view, size, 0.5);
                    }
                }
                UiShown::Nothing => {}
            }
            dbg.draw(&gpu.rt.queue, &mut enc, &view, (gpu.config.width, gpu.config.height));
            let fg = gpu.fg.as_ref();
            let mark = |m| {
                if let Some(f) = fg {
                    f.mark(m);
                }
            };
            use crate::framegen::Mark;
            mark(Mark::SubmitStart);
            tail_sub.set(Instant::now());
            gpu.rt.queue.submit([enc.finish()]);
            mark(Mark::SubmitEnd);
            mark(Mark::PresentStart);
            tail_pres.set(Instant::now());
            finished.set(Some(frame.present_at(due)));
            mark(Mark::PresentEnd);
        });
        let tail_end = Instant::now();
        if let Some(at) = finished.get() {
            crate::picture_log::presented(at.0, tail_acq, tail_sub.get(), tail_pres.get(), tail_end);
            if new_picture {
                let tx = self.shown_rx.0.clone();
                gpu.rt.queue.when_done(at, move |done| {
                    crate::picture_log::finished(at.0, done, due);
                    let _ = tx.send(ShownAt { moment, done, due });
                });
            }
        }
        let t = &mut self.rprof.tail;
        let mut prev = tail0;
        for (i, at) in [tail_ovl, tail_acq, tail_prep, tail_sub.get(), tail_pres.get(), tail_end].into_iter().enumerate() {
            t[i] += at.saturating_duration_since(prev);
            prev = at;
        }
        self.rprof.tail_n += 1;
        self.frames += 1;
    }
}

/// Mouse look since the latest game frame, in radians (yaw positive turns
/// right, pitch positive tilts up), for the renderer to turn the view by
/// between game frames. Zero while locked on, in menus or with the mouse
/// free.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LookDelta {
    pub yaw: f32,
    pub pitch: f32,
}

impl ApplicationHandler for Game {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gpu.is_none() {
            if let Err(e) = self.init_gpu(el) {
                eprintln!("reforged: {e}");
                el.exit();
            }
            self.last = Instant::now();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }) && crate::picture_log::on() {
            self.last_input = Some(Instant::now());
        }
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.config.width = size.width.max(1);
                    gpu.config.height = size.height.max(1);
                    // Frame generation must be off while the swapchain changes.
                    if let Some(f) = gpu.fg.as_mut() {
                        f.pause();
                    }
                    gpu.surface.configure(&gpu.rt.device, &gpu.config);
                    if let Some(f) = gpu.fg.as_mut() {
                        f.resume((gpu.config.width, gpu.config.height));
                    }
                    let out = Some(perf_render_size((gpu.config.width, gpu.config.height)));
                    gpu.set(move |r| r.set_output(out));
                    self.picture = None;
                    self.picture_gen += 1;
                    // An automatic shape follows the window.
                    self.push_shape();
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat,
                        text,
                        ..
                    },
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                // What the press typed (layout and Shift applied), for the
                // text boxes.
                let typed = if pressed { crate::settings_menu::typed(text.as_deref()) } else { None };
                if matches!(code, KeyCode::ShiftLeft | KeyCode::ShiftRight) {
                    self.shift = pressed;
                }
                if matches!(code, KeyCode::ControlLeft | KeyCode::ControlRight) {
                    self.ctrl = pressed;
                }
                // Arena Maker's screens take the whole keyboard (but the
                // PC keys).
                if !self.settings.open && !matches!(code, OPEN_KEY | KeyCode::F7 | KeyCode::F8 | KeyCode::F9 | KeyCode::F11 | crate::bugreport::KEY) {
                    if self.maker.up() {
                        if pressed {
                            self.maker.key(code, typed.as_deref(), self.ctrl, repeat);
                        } else {
                            self.controls.release(Input::Key(code));
                        }
                        return;
                    }
                    if pressed && self.maker.play_key(code, repeat) {
                        return;
                    }
                    // No quick save in a made arena, no quick load over it (nor in the
                    // weekly challenge).
                    let weekly = self.coop_menu.as_ref().is_some_and(|c| c.weekly.on());
                    if (self.maker.in_place() || weekly) && matches!(code, KeyCode::F5 | KeyCode::F6) {
                        return;
                    }
                }
                // The lobby's name / address rows being typed.
                if pressed && self.lobby_ui.editing.is_some() && !self.settings.open {
                    if let Some(act) = self.lobby_ui.key(code, typed.as_deref(), self.shift, repeat) {
                        self.lobby_act(act);
                        return;
                    }
                }
                // Online chat: T starts a line, Enter sends it, Esc drops it.
                let lobby = self.lobby_up();
                if let Some(o) = self.online.as_mut().filter(|o| (o.playing() || (lobby && !matches!(o.phase, crate::online::Phase::Connecting(_)))) && !self.settings.open) {
                    if let Some(t) = o.typing.as_mut() {
                        if pressed {
                            match code {
                                KeyCode::Enter | KeyCode::NumpadEnter if !repeat => {
                                    let line = o.typing.take().unwrap_or_default();
                                    o.say(&line);
                                }
                                KeyCode::Escape if !repeat => o.typing = None,
                                KeyCode::Backspace => drop(t.pop()),
                                _ => {
                                    let s = typed.clone().or_else(|| crate::settings_menu::key_char(code).map(String::from)).unwrap_or_default();
                                    for ch in s.chars() {
                                        if t.chars().count() < 100 {
                                            t.push(ch);
                                        }
                                    }
                                }
                            }
                        }
                        return;
                    }
                    if pressed && !repeat && code == KeyCode::KeyT {
                        o.typing = Some(String::new());
                        return;
                    }
                }
                if !self.settings.open {
                    let was_open = self.debug.open;
                    if self.debug.key(code, pressed, repeat) {
                        if self.debug.open && !was_open {
                            self.set_capture(false);
                        }
                        return;
                    }
                }
                let pc_key = matches!(code, KeyCode::F7 | KeyCode::F8 | KeyCode::F9 | KeyCode::F11 | crate::bugreport::KEY);
                if self.settings.open && !pc_key {
                    if pressed && self.device.is_some() {
                        self.device = None;
                        self.settings.refresh();
                    }
                    let mut ctx =
                        Ctx { display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts, device: self.device };
                    if let Some(t) = typed.as_deref().filter(|_| self.settings.wants_text()) {
                        self.settings.type_text(t, &mut ctx);
                        return;
                    }
                    let fx = self.settings.key(code, pressed, repeat, &mut ctx);
                    self.apply_settings(fx);
                    return;
                }
                if pc_key {
                    self.settings.refresh();
                }
                if self.recap.active() && pressed && code != OPEN_KEY && !pc_key {
                    // The recap card takes the keyboard until it closes.
                    if self.device.is_some() {
                        self.device = None;
                        self.recap_dirty();
                    }
                    if !repeat && matches!(code, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space | KeyCode::Escape) {
                        self.recap.confirm();
                    }
                    return;
                }
                if self.travel_menu.active() && pressed && code != OPEN_KEY && !pc_key {
                    // The travel menu takes the keyboard until it closes.
                    if self.device.is_some() {
                        self.device = None;
                        self.ui_shown = UiShown::Nothing;
                    }
                    let closed = match code {
                        KeyCode::ArrowUp | KeyCode::KeyW | KeyCode::ArrowLeft | KeyCode::KeyA => {
                            self.travel_menu.step(-1);
                            false
                        }
                        KeyCode::ArrowDown | KeyCode::KeyS | KeyCode::ArrowRight | KeyCode::KeyD => {
                            self.travel_menu.step(1);
                            false
                        }
                        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space if !repeat => self.travel_menu.confirm(),
                        KeyCode::Escape | KeyCode::Backspace | KeyCode::KeyM if !repeat => self.travel_menu.back(),
                        _ => false,
                    };
                    if closed {
                        self.hold_pad = true;
                        self.take_travel();
                    }
                    return;
                }
                if code != OPEN_KEY && !pc_key && self.modern_key(code, pressed, repeat) {
                    return;
                }
                // Load Game's list: Esc / Backspace go back (Esc is Start
                // elsewhere).
                if self.browser.active && matches!(code, KeyCode::Escape | KeyCode::Backspace) {
                    if pressed && !repeat {
                        self.browser.ask_back();
                    }
                    return;
                }
                match code {
                    OPEN_KEY if pressed && !repeat => {
                        let embedded = self.menus.options_active(self.ticks) || self.menus.pause_active(self.ticks);
                        self.open_settings(embedded, 0);
                    }
                    OPEN_KEY => {}
                    // Esc is Start: it pauses and skips cutscenes. The
                    // pause menu frees the mouse; Alt+F4 quits.
                    KeyCode::Escape if repeat => {}
                    KeyCode::Home if pressed && !repeat && self.vr.is_some() => {
                        if let Some(v) = &self.vr {
                            v.recenter();
                        }
                        self.say("VR: view recentred");
                    }
                    KeyCode::F9 if pressed && !repeat => {
                        self.widescreen = !self.widescreen;
                        self.display.widescreen = self.widescreen;
                        self.display.save();
                        self.push_shape();
                        println!(
                            "reforged: {}",
                            if self.widescreen {
                                format!("widescreen {}", self.display.aspect.name())
                            } else {
                                "4:3".into()
                            }
                        );
                    }
                    crate::bugreport::KEY if pressed && !repeat => self.bug_report(),
                    crate::bugreport::KEY => {}
                    KeyCode::F5 if pressed && !repeat => self.quick_save(),
                    KeyCode::F6 if pressed && !repeat => self.quick_load(),
                    KeyCode::F5 | KeyCode::F6 => {}
                    KeyCode::F8 if pressed && !repeat => {
                        self.display.crisp_text = !self.display.crisp_text;
                        self.display.save();
                        if let Some(gpu) = self.gpu.as_mut() {
                            let crisp = self.display.crisp_text;
                gpu.set(move |r| r.set_crisp_text(crisp));
                        }
                        println!(
                            "reforged: {} text",
                            if self.display.crisp_text { "crisp" } else { "original" }
                        );
                    }
                    KeyCode::F7 if pressed && !repeat => {
                        self.display.perf = self.display.perf.next();
                        self.display.save();
                        println!("reforged: performance overlay {}", self.display.perf.name());
                    }
                    KeyCode::F11 if pressed && !repeat => {
                        self.display.mode = self.display.mode.next();
                        self.display.saved_mode = None;
                        self.display.save();
                        if let Some(gpu) = &self.gpu {
                            self.display.apply(&gpu.window);
                        }
                        println!("reforged: {}", self.display.mode.name());
                    }
                    _ if pressed => self.controls.press(Input::Key(code)),
                    _ => self.controls.release(Input::Key(code)),
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                if self.settings.open {
                    if pressed && self.device.is_some() {
                        self.device = None;
                        self.settings.refresh();
                    }
                    let mut ctx =
                        Ctx { display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts, device: self.device };
                    let fx = self.settings.mouse_button(button, pressed, &mut ctx);
                    self.apply_settings(fx);
                    return;
                }
                // The travel map: a left click travels to the place under
                // the pointer, a right click stays; the game never sees them.
                if self.travel_menu.showing() {
                    if self.travel_menu.active() && pressed {
                        let (x, y) = self.travel_pointer;
                        let closed = match button {
                            MouseButton::Left => self.travel_menu.click(x, y),
                            MouseButton::Right => self.travel_menu.back(),
                            _ => false,
                        };
                        if closed {
                            self.hold_pad = true;
                            self.take_travel();
                        }
                    }
                    return;
                }
                if pressed && button == MouseButton::Left && self.debug.open {
                    if let Some(gpu) = &self.gpu {
                        let r = gpu.settings.picture_rect(gpu.config.width, gpu.config.height);
                        if self.debug.click(r) {
                            return;
                        }
                    }
                }
                if pressed && button == MouseButton::Left && !self.controls.captured {
                    if let Some(t) = self.settings.strip_hovered() {
                        self.open_settings(true, t);
                        return;
                    }
                }
                if self.maker.up() {
                    if pressed && self.controls.captured {
                        self.set_capture(false);
                    }
                    self.maker.mouse(button, pressed);
                    return;
                }
                // The online lobby / join form: a left click goes to it,
                // never to the title's rows underneath.
                if self.lobby_up() {
                    if pressed && button == MouseButton::Left {
                        if self.controls.captured {
                            self.set_capture(false);
                        } else {
                            self.lobby_ui.click();
                        }
                    }
                    return;
                }
                // Load Game's list: a left click goes to it, a right click
                // goes back; the mouse is never captured under it.
                if self.start_card.active() {
                    // Starting: clicks wait until the game is in.
                    return;
                }
                // The Trial's pick card: a left click takes the card under it.
                if self.card_mouse.is_some() {
                    if pressed && button == MouseButton::Left {
                        self.menus.click();
                    }
                    return;
                }
                if self.browser.active {
                    if pressed && button == MouseButton::Left {
                        self.menus.click();
                    } else if pressed && button == MouseButton::Right {
                        self.browser.ask_back();
                    }
                    return;
                }
                // In a menu the pointer stays free: a left click picks the
                // item under it.
                if !self.controls.captured && self.menus.active(self.ticks) {
                    if pressed && button == MouseButton::Left {
                        self.menus.click();
                        return;
                    }
                    if button == MouseButton::Left {
                        return;
                    }
                }
                // The click that captures the mouse is not passed to the game.
                if pressed && !self.controls.captured {
                    self.set_capture(true);
                    return;
                }
                if pressed {
                    self.controls.press(Input::Mouse(button));
                } else {
                    self.controls.release(Input::Mouse(button));
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.travel_pointer = (position.x as f32, position.y as f32);
                self.travel_menu.hover(position.x as f32, position.y as f32);
                self.debug.mouse_moved(position.x as f32, position.y as f32);
                self.lobby_ui.pointer(Some((position.x as f32, position.y as f32)));
                self.maker.pointer(position.x as f32, position.y as f32);
                let mut ctx = Ctx { display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts, device: self.device };
                let fx = self.settings.cursor(Some((position.x as f32, position.y as f32)), &mut ctx);
                self.apply_settings(fx);
                if let Some(gpu) = &self.gpu {
                    let [x, y, w, h] = gpu
                        .settings
                        .menu_rect(gpu.config.width, gpu.config.height);
                    let p = ((position.x as f32 - x) / w, (position.y as f32 - y) / h);
                    self.menus.moved_to(Some(p));
                }
            }
            WindowEvent::CursorLeft { .. } => {
                let mut ctx = Ctx { display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts, device: self.device };
                self.settings.cursor(None, &mut ctx);
                self.menus.moved_to(None);
                self.lobby_ui.pointer(None);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if self.settings.open {
                    let mut ctx =
                        Ctx { display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts, device: self.device };
                    self.settings.wheel(y, &mut ctx);
                    return;
                }
                if self.maker.up() {
                    self.maker.wheel(y);
                    return;
                }
                self.controls.wheel(y);
            }
            WindowEvent::DroppedFile(p) => {
                if let Some(t) = self.maker.dropped(&p) {
                    self.say(t);
                }
            }
            WindowEvent::Focused(false) => {
                self.set_capture(false);
                // Away from the game: the pointer stays free after a card.
                self.card_mouse = self.card_mouse.map(|_| false);
                self.controls.clear();
                self.modern_focus(false);
            }
            WindowEvent::Focused(true) => self.modern_focus(true),
            WindowEvent::RedrawRequested => {
                self.redraw();
                self.rprof.end();
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if crate::picture_log::on() {
                self.last_input = Some(Instant::now());
            }
            if self.modern_mouse(delta.0, delta.1) {
                return;
            }
            self.controls.mouse_motion(delta.0, delta.1);
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let hook = Instant::now();
        self.perf_test_step(el);
        self.online_test_step(el);
        self.options_test_step(el);
        self.settings_test_step(el);
        self.play_test_step(el);
        self.rprof.sums[RP_WAITHOOK] += hook.elapsed();
        // Pictures from beside the game are asked for, and late ones shown,
        // between redraws too: at a low cap the next redraw is too late.
        if self.game_step.beside() && !self.pacer.due(self.frame_cap()) && self.pump_ok() {
            self.show_waiting();
        }
        let look = self.game_step.look_at();
        let Some(gpu) = &self.gpu else { return };
        // The frame cap: sleep (still taking input) until close to the
        // next frame's time; the pacer spins the last stretch.
        match self.pacer.ready(self.frame_cap()) {
            // An area change runs on behind the held picture: no waiting.
            Err(_) if self.travel.hiding() && crate::area_ahead::new_changes() => {
                el.set_control_flow(ControlFlow::Poll);
                gpu.window.request_redraw();
            }
            Err(at) => {
                let at = look.map_or(at, |t| at.min(t));
                self.rprof.waited(at);
                el.set_control_flow(ControlFlow::WaitUntil(at));
            }
            Ok(()) => {
                el.set_control_flow(ControlFlow::Poll);
                gpu.window.request_redraw();
            }
        }
    }
}

/// The swap chain's present mode for a VSync choice, from what the surface
/// offers (`Fifo` is always there).
/// Opens the GPU (sor-gpu on Vulkan; DLSS extensions when built) and a
/// swapchain for `window`.
pub(crate) fn open_window_gpu(
    window: &winit::window::Window,
    mode: gpu::PresentMode,
) -> Result<(gpu::Device, gpu::Queue, gpu::Surface, gpu::SurfaceConfiguration), String> {
    open_window_gpu_xr(window, mode, None, None)
}

/// As `open_window_gpu`, on the GPU and with the Vulkan extensions an
/// OpenXR runtime asks for (`crate::vr`), and Vulkan loaded from `loader`
/// when given (Streamline, `crate::framegen`).
pub(crate) fn open_window_gpu_xr(
    window: &winit::window::Window,
    mode: gpu::PresentMode,
    xr: Option<&sor_vr::XrSetup>,
    loader: Option<std::path::PathBuf>,
) -> Result<(gpu::Device, gpu::Queue, gpu::Surface, gpu::SurfaceConfiguration), String> {
    open_window_gpu_api(window, mode, gpu::Backend::Vulkan, xr, loader)
}

/// [`open_window_gpu_xr`] on a chosen API (Direct3D 12 takes no VR set-up
/// or loader).
pub(crate) fn open_window_gpu_api(
    window: &winit::window::Window,
    mode: gpu::PresentMode,
    backend: gpu::Backend,
    xr: Option<&sor_vr::XrSetup>,
    loader: Option<std::path::PathBuf>,
) -> Result<(gpu::Device, gpu::Queue, gpu::Surface, gpu::SurfaceConfiguration), String> {
    let handle = window_handle(window)?;
    let mut opts = gpu::Options {
        backend: Some(backend),
        prefer: std::env::var("SOR_GPU").ok().filter(|s| !s.is_empty()),
        validation: std::env::var(if backend == gpu::Backend::Dx12 { "RHI_DX12_VALIDATION" } else { "RHI_VK_VALIDATION" }).is_ok_and(|v| v == "1"),
        window: Some(handle),
        // DLSS (when built) and XeSS (when its library is there) need
        // extensions and features; FSR 4 uses more where the GPU has them.
        instance_extensions: sor_upscale::upscaler_instance_extensions(),
        extra_device_extensions: Some(sor_upscale::upscaler_device_extensions),
        extra_device_features: Some(sor_upscale::upscaler_device_features),
        upscaler_features: true,
        // Streamline's sl.interposer.dll for frame generation.
        loader,
        ..Default::default()
    };
    if let Some(x) = xr {
        for e in &x.instance_extensions {
            if !opts.instance_extensions.contains(e) {
                opts.instance_extensions.push(e);
            }
        }
        opts.optional_device_extensions = x.device_extensions.clone();
        opts.pick_device = Some(x.pick_device());
    }
    let (device, queue) = gpu::open(&opts).map_err(|e| e.to_string())?;
    let surface = gpu::Surface::new(&device, handle).map_err(|e| e.to_string())?;
    let size = window.inner_size();
    let mut config = gpu::SurfaceConfiguration {
        usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_DST,
        format: gpu::TextureFormat::Bgra8Unorm,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: mode,
        // Two frames queued at most: less delay with VSync on.
        desired_maximum_frame_latency: 2,
        alpha_mode: gpu::CompositeAlphaMode::Opaque,
        view_formats: Vec::new(),
    };
    surface.configure(&device, &config);
    // The PS2 picture is already gamma encoded: write it as is.
    config.format = surface.format().unwrap_or(config.format).remove_srgb_suffix();
    Ok((device, queue, surface, config))
}

/// Present pacing (`SOR_PRESENT_PACE`, on by default; VSync off only, never
/// with frame generation or VR): a redraw whose picture and overlays are
/// what the last present showed is not presented again, and on Direct3D 12
/// none is while the last present still waits for the GPU
/// (`rhi_dx12::swapchain::Swapchain::ready`). `SOR_PRESENT_PACE=0`: every
/// redraw presents (old).
fn present_pace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_PRESENT_PACE").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_PERF_PACE` (on by default): the performance overlay does not make
/// the window show a picture again. 0: with it on, every redraw presents
/// (~350 repeats a second in the arena, each one a pass over the whole
/// window, and new pictures waited behind them), as before.
fn perf_pace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_PERF_PACE").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_BETWEEN_GUARD` (on by default): a free-timing in-between starts
/// only when the next game picture can still come on time after it, and
/// in-betweens pause for 2 s when game pictures keep coming late after them
/// (`Inbetween::guard_fits`, feedback). `=0`: off (the old way).
fn between_guard() -> bool {
    static G: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *G.get_or_init(|| std::env::var("SOR_BETWEEN_GUARD").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_BETWEEN_RETRY` (on by default): in-betweens refused for what they
/// cost when last drawn are tried again (`Inbetween::set_retry`), and a load
/// warm-up's hidden replays do not count as their cost. `=0`: the old way.
fn between_retry() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_BETWEEN_RETRY").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_BETWEEN_BUDGET` (on by default): free-timing in-between frames
/// start only when they do not hold up the next game frame
/// (`Inbetween::fits`), allowing this much lateness on the render thread
/// (`SOR_BETWEEN_SLACK_MS`, default 3: a little lateness for one more
/// frame, as town at 4K had). `=0`: no check (the old way).
fn between_budget() -> Option<std::time::Duration> {
    static B: std::sync::OnceLock<Option<std::time::Duration>> = std::sync::OnceLock::new();
    *B.get_or_init(|| {
        if std::env::var("SOR_BETWEEN_BUDGET").is_ok_and(|v| v.trim() == "0") {
            return None;
        }
        let ms: f64 = std::env::var("SOR_BETWEEN_SLACK_MS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(3.0);
        Some(std::time::Duration::from_secs_f64(ms.clamp(0.0, 16.0) / 1000.0))
    })
}

/// What a redraw shows besides the game picture: which overlays are up
/// and their places and paints (`present_pace`).
type OverlaysShown = (
    bool,
    [bool; crate::coop_tags::MAX],
    bool,
    bool,
    bool,
    Option<(u32, u32, u32)>,
    Option<(u32, u8, u16, u16)>,
    Option<(u32, u32, u32, u32, crate::coop_hud::P2Bar)>,
    Option<(u32, u32)>,
    Option<(i32, i64, u8, u32, u32, u32)>,
    // The performance overlay: how much, its graph, which numbers.
    (crate::perf_overlay::Level, bool, u64),
);

/// The last present: picture generation, overlays, when.
struct Presented {
    gen: u64,
    shown: Option<OverlaysShown>,
    at: Instant,
}

/// A picture the GPU has finished (`Game::note_shown`).
struct ShownAt {
    /// Its moment on the game's clock, where known.
    moment: Option<Instant>,
    done: Instant,
    /// When even pacing shows it.
    due: Option<Instant>,
}

/// Dropped first: nothing may still wait for the device's work when it goes.
struct SettleGpu;

impl Drop for SettleGpu {
    fn drop(&mut self) {
        gpu::settle_done();
    }
}

/// A present mode that never waits for the screen's refresh.
fn no_vsync(m: gpu::PresentMode) -> bool {
    matches!(m, gpu::PresentMode::Immediate | gpu::PresentMode::AutoNoVsync | gpu::PresentMode::Mailbox)
}

/// Pictures shown while the game runs its frame (`Game::game_frame`).
/// `SOR_SHOW_IN_SIM=0`: only between game frames (old).
fn show_in_sim() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SHOW_IN_SIM").map_or(true, |v| v.trim() != "0"))
}

/// In-betweens spaced evenly in the game frame (`Inbetween::set_space`);
/// `SOR_BETWEEN_SPACE=0`: shown as they come back (the old way).
fn between_space() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_BETWEEN_SPACE").map_or(true, |v| v.trim() != "0"))
}

/// show-wake-v1: the render thread wakes the game's frame as soon as a
/// picture is ready, so it is shown at once instead of at the waiting
/// call's next millisecond (1-3 ms on Windows; run21 arena: +1.7 ms on
/// average in the intervals over 20 ms). `SOR_SHOW_WAKE=0`: old.
/// `SOR_RAM_HASH_LOG=FILE`: one line per game tick, `tick hash` of main
/// RAM after the tick, to prove a host-side change leaves the game alone
/// (two runs from the same snapshot with the same scripted presses must
/// write the same file). Costs a few ms a tick: not for timed runs.
fn ram_hash_log(tick: u64, ram: Option<&[u8]>) {
    use std::io::Write as _;
    static OUT: std::sync::OnceLock<Option<std::sync::Mutex<std::io::BufWriter<std::fs::File>>>> = std::sync::OnceLock::new();
    let Some(ram) = ram else { return };
    let Some(out) = OUT.get_or_init(|| std::env::var_os("SOR_RAM_HASH_LOG").and_then(|p| std::fs::File::create(p).ok()).map(|f| std::sync::Mutex::new(std::io::BufWriter::new(f)))) else { return };
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for c in ram.chunks_exact(8) {
        let w = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
        h = (h ^ w).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29);
    }
    let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
    let _ = writeln!(o, "{tick} {h:016x}");
    if tick % 60 == 0 {
        let _ = o.flush();
    }
}

/// Game frames the graphics front end keeps in flight while the game runs
/// (its VU1 and GS workers finish them behind the main loop); each one is a
/// tick more between a press and its picture. Default 1 (run22, Dec 22: 2
/// -> 1 cut tick start to present 48.8 -> 38.3 ms in the arena, game ticks
/// barely slower; 0 cut it to 18.6 ms but the main loop then waits ~2.4 ms a
/// tick for the VU1/GS workers). `SOR_FE_KEEP=0|1|2`; 2 = the old way. The
/// game's RAM is the same tick for tick at any value.
fn fe_keep() -> usize {
    static K: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *K.get_or_init(|| std::env::var("SOR_FE_KEEP").ok().and_then(|v| v.trim().parse().ok()).filter(|k| *k <= 2).unwrap_or(1))
}

/// A tick's native uploads go to the render thread after the finished frame
/// (see `tick_body`), which does not need them. `SOR_NATIVE_AFTER=0`: in
/// front of it, the old way. On the PC (Dec 23) the arena had 46 pictures
/// over 20 ms instead of 205, and the library kept its 120 a second (2,759
/// in-between pictures against 2,742).
fn native_after() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NATIVE_AFTER").map_or(true, |v| v.trim() != "0"))
}

fn show_wake() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SHOW_WAKE").map_or(true, |v| v.trim() != "0"))
}

/// The render thread: a picture (or an in-between frame) is ready.
fn wake_for_picture() {
    if show_wake() && show_in_sim() {
        sor_machine::wake_host();
    }
}

/// The crowd meter and the lock-on wreath are painted (on the CPU, then
/// uploaded) about 60 times a second while they animate, not on every
/// window redraw (0.8-1.2 ms a redraw at 300 redraws a second in the arena,
/// Dec 22). `SOR_OVERLAY_THROTTLE=0`: every redraw that changes them (old).
fn overlay_throttle() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_OVERLAY_THROTTLE").map_or(true, |v| v.trim() != "0"))
}

/// The native handles of `window` (Win32 on Windows and under Proton; X11
/// or Wayland on Linux, e.g. Steam Deck desktop builds).
/// Game frames that may be in flight before "Keep game speed" drops one
/// (`SOR_KEEP_SPEED_DEPTH`, default 2: one being drawn, one waiting).
fn keep_speed_depth() -> usize {
    static D: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *D.get_or_init(|| std::env::var("SOR_KEEP_SPEED_DEPTH").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(2).max(1))
}

/// Ends a game frame's count in `FrameGate` when its job ends (also when
/// the job is dropped unrun or panics).
struct GateLeave(sor_render::thread::FrameGate);

impl Drop for GateLeave {
    fn drop(&mut self) {
        self.0.leave();
    }
}

fn window_handle(window: &winit::window::Window) -> Result<gpu::WindowHandle, String> {
    use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    let w = window.window_handle().map_err(|e| e.to_string())?.as_raw();
    let d = window.display_handle().map_err(|e| e.to_string())?.as_raw();
    match (w, d) {
        (RawWindowHandle::Win32(w), _) => Ok(gpu::WindowHandle::Win32 { hinstance: w.hinstance.map_or(0, |i| i.get()), hwnd: w.hwnd.get() }),
        (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) => {
            let display = d.display.ok_or("X11 display handle missing")?.as_ptr() as usize;
            Ok(gpu::WindowHandle::Xlib { display, window: w.window as u64 })
        }
        (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => {
            Ok(gpu::WindowHandle::Wayland { display: d.display.as_ptr() as usize, surface: w.surface.as_ptr() as usize })
        }
        (other, _) => Err(format!("unsupported window system {other:?}")),
    }
}

/// The anti-aliasing to run: frame generation needs the TAA pass's motion
/// vectors, so it turns TAA on when anti-aliasing is off.
fn fg_anti_aliasing(aa: sor_render::AntiAliasing, fg: bool) -> sor_render::AntiAliasing {
    if fg && aa == sor_render::AntiAliasing::Off {
        sor_render::AntiAliasing::Taa
    } else {
        aa
    }
}

fn present_mode(v: crate::display::VSync, offered: &[gpu::PresentMode]) -> gpu::PresentMode {
    use crate::display::VSync;
    use gpu::PresentMode as P;
    let first = |want: &[P]| want.iter().copied().find(|m| offered.contains(m)).unwrap_or(P::Fifo);
    match v {
        VSync::Off => first(&[P::Immediate, P::Mailbox]),
        VSync::On => P::Fifo,
        VSync::Fast => first(&[P::Mailbox]),
    }
}

/// A timed run for performance checks without a player
/// (`SOR_PERF_TEST=SNAPSHOT,SECONDS`): once the game has run 10 s it
/// loads the snapshot, plays it SECONDS with no input, saves a bug report
/// (frame counter + GPU time by step) and quits. Uses the player's own
/// settings; changes no save or setting.
struct PerfTest {
    snapshot: std::path::PathBuf,
    seconds: f64,
    phase: u8,
    since: std::time::Instant,
    /// `SOR_PERF_SHOTS=N`: the first N pictures shown from 3 s after the
    /// snapshot loads, saved small to `perf-shots\` with their mean
    /// brightness (flicker checks of the real present path).
    shots: u32,
    shot_n: u32,
    shot_last: u64,
    shot_src: &'static str,
    /// `SOR_PERF_SHOT_FRAME=N`: one bug report (screenshot) N game frames
    /// after the snapshot loads, so runs with different settings can be
    /// compared at the same game frame (the sim runs the same with no input).
    shot_frame: Option<u64>,
    /// Game frame counter when the snapshot loaded.
    start_frame: u64,
    /// `SOR_PERF_PRESS=FRAME:HEXBUTTONS[,...]`: pad 1 buttons (libpad bits,
    /// 800 = Start) held for 6 game frames from FRAME after the load.
    presses: Vec<(u64, u16)>,
    /// `SOR_PERF_TURN=FROM:TO:HEX[,...]`: pad 1's right stick held sideways
    /// at HEX (00 = left, 80 = middle, ff = right) from game frame FROM to TO
    /// after the load: what comes into view when the camera turns.
    turns: Vec<(u64, u64, u8)>,
    /// `SOR_PERF_MOVE=FROM:TO:HEX[,...]`: the same for the left stick
    /// pushed forward or back (00 = forward, ff = back): walking.
    moves: Vec<(u64, u64, u8)>,
    /// `SOR_PERF_FIGHT=N`: a fight that runs the same every time: Endless
    /// Arena's waves in the first arena, the player hitting all the time, put
    /// next to a standing gladiator every N game frames (0 or not set: none),
    /// and taking no damage. First long blows, then a kill with every hit.
    fight: u64,
}

/// Game frames after the load: the warp to the arena, the presses that end
/// its opening, the first blow.
const FIGHT_WARP: u64 = 10;
const FIGHT_OPENING: [u64; 4] = [200, 260, 320, 380];
const FIGHT_FROM: u64 = 500;
/// From here every blow kills: deaths and new waves.
const FIGHT_KILL: u64 = 2300;

impl PerfTest {
    fn from_env() -> Option<PerfTest> {
        let v = std::env::var("SOR_PERF_TEST").ok()?;
        let (path, secs) = v.rsplit_once(',').unwrap_or((&v, "30"));
        let shots = std::env::var("SOR_PERF_SHOTS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        Some(PerfTest { snapshot: path.into(), seconds: secs.trim().parse().unwrap_or(30.0), phase: 0, since: std::time::Instant::now(), shots, shot_n: 0, shot_last: 0, shot_src: "", shot_frame: std::env::var("SOR_PERF_SHOT_FRAME").ok().and_then(|v| v.trim().parse().ok()), start_frame: 0, presses: perf_presses(), turns: perf_turns(std::env::var("SOR_PERF_TURN").ok().as_deref()), moves: perf_turns(std::env::var("SOR_PERF_MOVE").ok().as_deref()), fight: std::env::var("SOR_PERF_FIGHT").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0) })
    }
}

/// The size the renderer draws the picture for: the window's, or with
/// `SOR_PERF_RENDER_SIZE=WxH` (perf tests only) that size whatever the
/// window is, so a run on a smaller screen still costs what 4K does (DLSS
/// output, picture targets and ray tracing at WxH; the present scales it
/// to the window). Not set: the window's size, as before.
fn perf_render_size(window: (u32, u32)) -> (u32, u32) {
    parse_size(std::env::var("SOR_PERF_RENDER_SIZE").ok().as_deref()).unwrap_or(window)
}

/// `WxH` (both 64..=16384).
fn parse_size(v: Option<&str>) -> Option<(u32, u32)> {
    let (w, h) = v?.trim().split_once(['x', 'X'])?;
    let (w, h): (u32, u32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    ((64..=16384).contains(&w) && (64..=16384).contains(&h)).then_some((w, h))
}

/// `SOR_PERF_PRESS` (see `PerfTest::presses`).
fn perf_presses() -> Vec<(u64, u16)> {
    let Ok(v) = std::env::var("SOR_PERF_PRESS") else { return Vec::new() };
    v.split(',')
        .filter_map(|p| {
            let (f, b) = p.trim().split_once(':')?;
            Some((f.trim().parse().ok()?, u16::from_str_radix(b.trim(), 16).ok()?))
        })
        .collect()
}

/// `SOR_PERF_TURN` and `SOR_PERF_MOVE` (see `PerfTest::turns`, `moves`).
fn perf_turns(v: Option<&str>) -> Vec<(u64, u64, u8)> {
    v.unwrap_or_default()
        .split(',')
        .filter_map(|p| {
            let mut f = p.trim().split(':');
            let (from, to, x) = (f.next()?.trim().parse().ok()?, f.next()?.trim().parse().ok()?, u8::from_str_radix(f.next()?.trim(), 16).ok()?);
            (from < to && f.next().is_none()).then_some((from, to, x))
        })
        .collect()
}

/// One `SOR_PERF_SHOTS` picture: a quarter-size PNG and a log line with
/// the mean brightness of the whole picture and of its middle.
fn perf_shot(n: u32, src: &str, w: u32, h: u32, px: &[u8]) {
    let (w, h) = (w as usize, h as usize);
    if w < 4 || h < 4 || px.len() < w * h * 4 {
        return;
    }
    let (sw, sh) = (w / 4, h / 4);
    let mut small = vec![0u8; sw * sh * 4];
    let (mut all, mut mid, mut mid_n) = (0f64, 0f64, 0f64);
    for y in 0..sh {
        for x in 0..sw {
            let i = ((y * 4 + 2) * w + x * 4 + 2) * 4;
            small[(y * sw + x) * 4..(y * sw + x) * 4 + 4].copy_from_slice(&px[i..i + 4]);
            let l = (f64::from(px[i]) + f64::from(px[i + 1]) + f64::from(px[i + 2])) / 3.0;
            all += l;
            if (sw / 4..sw * 3 / 4).contains(&x) && (sh / 4..sh * 3 / 4).contains(&y) {
                mid += l;
                mid_n += 1.0;
            }
        }
    }
    let dir = std::path::Path::new("perf-shots");
    let _ = std::fs::create_dir_all(dir);
    let _ = crate::bugreport::write_png(&dir.join(format!("{n:04}-{src}.png")), sw as u32, sh as u32, &small);
    println!("perf shot {n}: {src} {w}x{h} mean {:.1} middle {:.1}", all / (sw * sh) as f64, mid / mid_n.max(1.0));
}

impl Game {
    fn perf_test_step(&mut self, el: &ActiveEventLoop) {
        let Some(t) = self.perf_test.as_ref() else { return };
        let waited = t.since.elapsed().as_secs_f64();
        match t.phase {
            0 if waited >= 10.0 && self.gpu.is_some() && self.boot.state == RunState::Running => {
                let path = t.snapshot.clone();
                // A snapshot load has no loading screen: start NGX now.
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.rt.run(|r| r.prewarm());
                }
                // Every frame from here on, for the play figures and the CSV.
                self.timing.record = Some(crate::timing::Record::new());
                crate::bg_work::start_clock();
                match self.load_snapshot(&path) {
                    Ok(()) => println!("perf test: loaded {}", path.display()),
                    Err(e) => {
                        eprintln!("perf test: {e}");
                        el.exit();
                    }
                }
                let start = self.boot.frames as u64;
                let t = self.perf_test.as_mut().expect("checked");
                t.phase = 1;
                t.since = std::time::Instant::now();
                t.start_frame = start;
                if t.fight > 0 {
                    self.display.cheats.demi_god = true;
                    if let Some(c) = self.coop_menu.as_mut() {
                        c.perf_fight();
                    }
                }
            }
            1 if t.shot_frame.is_some_and(|n| self.boot.frames as u64 >= t.start_frame + n) => {
                println!("perf test: shot at game frame {} ({} after the load)", self.boot.frames, self.boot.frames as u64 - t.start_frame);
                let from = std::time::Instant::now();
                self.bug_report();
                if let Some(r) = self.timing.record.as_mut() {
                    r.harness(from, std::time::Instant::now());
                }
                self.perf_test.as_mut().expect("checked").shot_frame = None;
            }
            1 if waited >= 3.0 && t.shot_n < t.shots && waited < t.seconds => {
                let Some(tex) = self.picture.clone() else { return };
                let key = self.picture_gen;
                if key == t.shot_last {
                    return;
                }
                let src = self.picture_src;
                // SOR_PERF_SHOTS_ONLY=between (or tick/travel): only those
                // pictures (each read back stalls a frame); =alt: a game
                // frame, then an in-between, and so on.
                let only = std::env::var("SOR_PERF_SHOTS_ONLY").ok();
                if only.as_deref().is_some_and(|o| o != "alt" && o != src) {
                    return;
                }
                if only.as_deref() == Some("alt") && self.perf_test.as_ref().is_some_and(|t| t.shot_src == src) {
                    return;
                }
                let Some(gpu) = self.gpu.as_mut() else { return };
                let from = std::time::Instant::now();
                let read = gpu.rt.call(move |r| r.read_rgba(&tex));
                if let Some(r) = self.timing.record.as_mut() {
                    r.harness(from, std::time::Instant::now());
                }
                let Some((w, h, px)) = read else { return };
                let t = self.perf_test.as_mut().expect("checked");
                t.shot_last = key;
                t.shot_src = src;
                let n = t.shot_n;
                t.shot_n += 1;
                perf_shot(n, src, w, h, &px);
            }
            1 if waited >= t.seconds => {
                for l in self.timing.stats.lines() {
                    println!("perf test: {l}");
                }
                println!("perf test: {}", self.inbetween.line());
                println!("perf test: {}", self.pace.line());
                println!("perf test: {}", sor_render::gpu_profile_text());
                if let Some(r) = self.timing.record.as_ref() {
                    for l in r.summary() {
                        println!("perf test: {l}");
                    }
                    // Every interval, for checking the lows offline.
                    crate::picture_log::flush();
                    sor_machine::tick_log::flush();
                    match std::fs::write("perf-frames.csv", r.csv()) {
                        Ok(()) => println!("perf test: frame times in perf-frames.csv"),
                        Err(e) => eprintln!("perf test: cannot write perf-frames.csv: {e}"),
                    }
                }
                self.bug_report();
                let t = self.perf_test.as_mut().expect("checked");
                t.phase = 2;
                t.since = std::time::Instant::now();
            }
            2 if waited >= 10.0 => el.exit(),
            _ => {}
        }
    }
}

impl Game {
    /// `SOR_ONLINE_TEST`: hosts or joins on its own, prints the session's
    /// numbers, quits (see `crate::online_test`).
    fn online_test_step(&mut self, el: &ActiveEventLoop) {
        let Some(t) = self.online_test.as_ref() else { return };
        let waited = t.since.elapsed().as_secs_f64();
        let ready = self.gpu.is_some() && self.boot.state == RunState::Running;
        if let (0, Ok(n)) = (t.phase, std::env::var("SOR_ONLINE_TEST_NAME")) {
            self.controls.online_name = n;
        }
        match t.phase {
            0 if t.host && waited >= 10.0 && ready => {
                let path = std::path::PathBuf::from(&t.target);
                if let Some(p) = t.port {
                    self.controls.online_port = p;
                }
                match self.load_snapshot(&path) {
                    Ok(()) => println!("online test: loaded {}", path.display()),
                    Err(e) => {
                        eprintln!("online test: {e}");
                        return el.exit();
                    }
                }
                self.online_host();
                if let Some(o) = self.online.as_mut() {
                    // The snapshot is a game in progress: everyone joins it.
                    // SOR_ONLINE_TEST_MODE: another lobby mode (0 Story,
                    // 1 Survive, 2 Versus: the snapshot should be the title).
                    let mode = std::env::var("SOR_ONLINE_TEST_MODE").ok().and_then(|v| v.parse().ok());
                    o.set_mode(mode.unwrap_or(crate::online_lobby::MODE_HERE));
                }
                println!("online test: hosting: {}", self.online.as_ref().map_or("failed".into(), |o| o.status()));
                let t = self.online_test.as_mut().expect("checked");
                t.phase = 1;
                t.since = std::time::Instant::now();
            }
            0 if !t.host && waited >= 10.0 && ready && t.own.is_some() => {
                let path = std::path::PathBuf::from(t.own.clone().unwrap_or_default());
                match self.load_snapshot(&path) {
                    Ok(()) => println!("online test: loaded own game {}", path.display()),
                    Err(e) => println!("online test: own game: {e}"),
                }
                self.online_test.as_mut().expect("checked").own = None;
            }
            0 if !t.host && waited >= 20.0 && ready => {
                let target = t.target.clone();
                if let Some(p) = t.port {
                    self.controls.online_port = p;
                }
                self.controls.online_address = target.clone();
                self.online_join();
                println!("online test: joining {target}: {}", self.online.as_ref().map_or("failed".into(), |o| o.status()));
                let t = self.online_test.as_mut().expect("checked");
                t.phase = 1;
                t.since = std::time::Instant::now();
            }
            1 => {
                let full = self.online.as_ref().is_some_and(|o| o.host && matches!(o.phase, crate::online::Phase::Lobby) && o.seated() >= crate::online_test::players_wanted());
                if full {
                    println!("online test: everyone is in the lobby: begin");
                    self.lobby_act(crate::online_lobby::Act::Begin);
                }
                if self.online.as_ref().is_some_and(|o| o.playing()) {
                    println!("online test: playing");
                    let t = self.online_test.as_mut().expect("checked");
                    t.phase = 2;
                    t.since = std::time::Instant::now();
                } else if self.online.is_none() || waited >= 180.0 {
                    println!("online test: never started ({})", if self.online.is_none() { "session ended" } else { "timed out" });
                    el.exit();
                }
            }
            2 => {
                let print = t.last_print.elapsed().as_secs_f64() >= 5.0;
                // What the guards know, whenever it changes.
                if let Some(m) = self.boot.machine() {
                    static LAST: std::sync::Mutex<(usize, usize, u8)> = std::sync::Mutex::new((0, 0, 0));
                    let ram = &m.ram.main;
                    let n = sor_machine::guard_notice::global().notices(ram);
                    let now = (n.len(), n.iter().filter(|n| n.sure).count(), ram[0x4e_7cf4] /* classENEMY_MAN, the area's */);
                    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
                    if *last != now {
                        *last = now;
                        println!("online test: {waited:.1} s: guards noticing {}, sure {}, alarm level {}", now.0, now.1, now.2);
                    }
                }
                // Back in the lobby after `SOR_ONLINE_TEST_QUIT`: again.
                if t.since.elapsed().as_secs_f64() > 1.0 && self.online.as_ref().is_some_and(|o| o.host && !o.lobby.starting && matches!(o.phase, crate::online::Phase::Lobby) && o.seated() >= crate::online_test::players_wanted()) {
                    println!("online test: {waited:.0} s: back in the lobby: begin again");
                    self.lobby_act(crate::online_lobby::Act::Begin);
                    return;
                }
                // SOR_ONLINE_TEST_FLIP=1: this side changes shared settings
                // every 5 s, as somebody in F1 would (they must stay).
                if print && std::env::var_os("SOR_ONLINE_TEST_FLIP").is_some() {
                    let d = &mut self.display;
                    d.instant_fades = !d.instant_fades;
                    d.draw_distance = if d.draw_distance == 1 { 4 } else { 1 };
                    d.people_detail = !d.people_detail;
                    d.blood_pools = if d.blood_pools == 512 { 64 } else { 512 };
                    self.cull_now = (2.0, 1.5);
                    self.cull.set(2.0, 1.5);
                    println!("online test: changed shared settings here");
                }
                // SOR_ONLINE_TEST_LEAVE=S: this side leaves after S seconds
                // (host migration check).
                let leave = std::env::var("SOR_ONLINE_TEST_LEAVE").ok().and_then(|v| v.parse::<f64>().ok());
                let done = waited >= t.seconds || leave.is_some_and(|l| waited >= l);
                if print || done {
                    let line = match self.online.as_ref() {
                        Some(o) => {
                            let s = o.net.as_ref().map(|n| format!("{:?}", n.stats)).unwrap_or_default();
                            format!("{} | game frame {} | {s}", o.status(), self.boot.frames)
                        }
                        None => "session ended".into(),
                    };
                    println!("online test: {:.0} s: {line}", waited);
                    self.online_test.as_mut().expect("checked").last_print = std::time::Instant::now();
                }
                if done || self.online.is_none() {
                    println!("online test: done");
                    if let Some(o) = self.online.as_mut() {
                        o.leave();
                    }
                    let t = self.online_test.as_mut().expect("checked");
                    t.phase = 3;
                    t.since = std::time::Instant::now();
                }
            }
            3 if waited >= 3.0 => el.exit(),
            _ => {}
        }
    }
}


/// The lobby screen (or the join form) is up.
fn lobby_up_of(online: Option<&crate::online::Online>, ui: &crate::online_lobby::LobbyUi) -> bool {
    ui.form.is_some() || online.is_some_and(|o| o.in_lobby())
}

/// What the lobby screen shows.
fn lobby_view_of(online: Option<&crate::online::Online>, cm: Option<&crate::coop_menu::CoopMenu>, arena: bool) -> crate::online_lobby::View {
    use crate::online::Phase;
    let mut v = crate::online_lobby::View::default();
    let Some(o) = online else { return v };
    v.host = o.host;
    v.me = o.me;
    for k in 0..4 {
        v.seats[k] = o.lobby.seats.get(k).and_then(|s| s.as_ref()).map(|s| (s.name.clone(), s.colour, s.character, s.gear));
    }
    v.mode = o.lobby.mode;
    v.teams = std::array::from_fn(|k| o.lobby.seats.get(k).and_then(|s| s.as_ref()).map_or(0, |s| s.team & 1));
    v.setup = crate::coop_menu::TeamSetup { size: o.lobby.team_size, place: o.lobby.team_place };
    let at_title = cm.is_some_and(|c| c.at_title);
    v.modes = [at_title, at_title, at_title, !at_title, at_title && arena, at_title, at_title];
    v.starting = o.lobby.starting || !matches!(o.phase, Phase::Lobby | Phase::Connecting(_));
    let n = o.seated();
    v.status = match &o.phase {
        Phase::Connecting(_) => "Connecting to the host...".into(),
        Phase::Lobby if o.lobby.starting => "The host has begun: the game is on its way...".into(),
        Phase::Lobby if o.host && n < 2 => "Waiting for friends to join".into(),
        Phase::Lobby if o.host => "Pick the mode, then Begin".into(),
        Phase::Lobby => "The host picks the mode and begins".into(),
        Phase::Starting | Phase::Sending(_) => "Starting: getting the game ready for everyone...".into(),
        Phase::Arrived(_) => "Loading the host's game...".into(),
        Phase::Playing if o.fresh.is_some() => "One moment...".into(),
        Phase::Playing | Phase::Regroup => String::new(),
    };
    if o.host {
        let port = o.port;
        let home = crate::online::local_ip().map_or(String::new(), |a| format!(" (same house: {a}:{port})"));
        v.address = format!("Friends join your internet address, port {port}{home}. Your router must pass port {port} (TCP and UDP) to this PC.");
    }
    v.chat = o.chat.iter().map(|(w, t, _)| (w.clone(), t.clone())).collect();
    v.typing = o.typing.clone();
    v
}

/// Ticks Select is held to open the travel map in the hub (0.5 s).
const HUB_HOLD: u32 = 30;
/// Ticks a trip picked in the hub may take to reach the game's map step
/// before the held picture is let go (it takes about 140).
const HUB_WAIT: u64 = 600;

/// Seamless area travel state (see `Game::seamless_travel`).
#[derive(Default, Clone, Copy)]
struct Travel {
    /// Holding the last picture while the area change runs.
    active: bool,
    /// The fade has fully covered the screen since it began.
    seen_cover: bool,
    /// A lose screen was up and the restart has not played yet: the load
    /// after it is hidden like an area change.
    restart: bool,
    /// What is hidden now is such a restart.
    restarting: bool,
    /// Ticks run since it began.
    ticks: u32,
    /// The new area plays: ticks still to run hidden.
    tail: u32,
    /// The tail has run and the picture is still held: since when, and
    /// whether the renderer has caught up since.
    settling: Option<(Instant, bool)>,
    /// For the log line: when it began and where, the time its ticks took
    /// and the time spent waiting for the render thread.
    start: Option<Instant>,
    from: Option<u16>,
    ran: std::time::Duration,
    waited: std::time::Duration,
}

/// Ticks run hidden once the new area plays, so that its first two frames
/// have come through the front end (`fe_keep`) and the load warm-up can
/// start behind the held picture.
const TRAVEL_TAIL: u32 = 3;
/// The longest the held picture waits for the render thread to catch up.
const TRAVEL_SETTLE_MAX: std::time::Duration = std::time::Duration::from_secs(2);

/// Ticks of the game playing an area uncovered after which the loading
/// card goes, even if a loading signal is stuck on.
const LOADING_PLAY_TICKS: u64 = 20;
/// Game ticks a loading signal (seamless travel, a between-areas fade)
/// may last and still count as loading.
const LOADING_SIGNAL_TICKS: u64 = 480;

/// Longest a covered screen keeps the last picture with instant fades.
const COVER_HOLD_MAX: u32 = 240;

/// Longest seamless travel, in ticks, before the picture is shown anyway.
const TRAVEL_MAX: u32 = 900;

impl Travel {
    /// Whether the last picture stays up instead of the game's.
    fn hiding(&self) -> bool {
        self.active || self.tail > 0 || self.settling.is_some()
    }

    /// A game tick has run (hidden, while [`Self::hiding`]).
    fn ticked(&mut self) {
        if self.active {
            self.ticks += 1;
        } else {
            self.tail = self.tail.saturating_sub(1);
        }
    }

    fn begun(&mut self, from: Option<u16>) {
        self.start = Some(Instant::now());
        self.from = from;
    }

    /// Shown from the next tick on.
    fn drop_tail(&mut self) {
        self.tail = 0;
        self.settling = None;
    }

    /// Whether the game waits for the render thread (`behind`) before the
    /// new area is shown: from the end of the tail until it has caught up,
    /// and one more look, as its last frame may ask for a load warm-up.
    fn settle(&mut self, now: Instant, behind: bool) -> bool {
        if self.active || self.tail > 0 {
            return false;
        }
        let Some((since, caught_up)) = self.settling else { return false };
        if now.saturating_duration_since(since) >= TRAVEL_SETTLE_MAX || (caught_up && !behind) {
            self.settling = None;
            return false;
        }
        self.settling = Some((since, !behind));
        true
    }

    /// The log line, once, when an area change is over.
    fn finished(&mut self, now: Instant, to: Option<u16>) -> Option<String> {
        if self.hiding() {
            return None;
        }
        let start = self.start.take()?;
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        let name = |a: Option<u16>| a.map_or("?".into(), |a| format!("{a:03x}"));
        Some(format!(
            "area change: {} to {}: {:.0} ms behind the held picture ({} game ticks {:.0} ms, waiting for the renderer {:.0} ms)",
            name(self.from),
            name(to),
            ms(now.saturating_duration_since(start)),
            self.ticks,
            ms(self.ran),
            ms(self.waited)
        ))
    }

    /// Whether to run the next tick hidden, given the game's area-change
    /// state now; starts and ends `active`.
    fn step(&mut self, on: bool, t: sor_machine::transition::Travel) -> bool {
        self.restart = t.lose_screen || (self.restart && t.game && !t.in_area);
        if !self.active {
            // The lose screen itself is always seen; the restart after it
            // begins once the game's own task is back.
            let begins = t.leaving || (self.restart && t.game);
            if !(on && begins && !t.movie) {
                if t.movie {
                    self.drop_tail();
                }
                return false;
            }
            *self = Travel { active: true, restart: self.restart, restarting: self.restart, ..Default::default() };
        }
        self.seen_cover |= t.covered;
        // Revealing again: the next area's own fade in runs on (hidden),
        // anything else is shown (or back in an area with no fade at all:
        // a snapshot was loaded).
        let revealed = (self.seen_cover || t.in_area) && !t.darkening && !(t.in_area && t.fading);
        // A restart that goes elsewhere (the title) is not hidden.
        let elsewhere = self.restarting && !t.game;
        if t.movie || revealed || elsewhere || self.ticks >= TRAVEL_MAX {
            self.active = false;
            if t.in_area && (self.seen_cover || self.restarting) && !t.movie && self.ticks < TRAVEL_MAX && crate::area_ahead::new_changes() {
                self.tail = TRAVEL_TAIL;
                self.settling = Some((Instant::now(), false));
            }
            return false;
        }
        true
    }
}

#[cfg(test)]
mod perf_size_tests {
    use super::*;

    /// SOR_PERF_RENDER_SIZE: only a sane WxH is taken; else the window's.
    #[test]
    fn render_size_parses_and_falls_back() {
        assert_eq!(parse_size(Some("3840x2160")), Some((3840, 2160)));
        assert_eq!(parse_size(Some(" 2560 X 1440 ")), Some((2560, 1440)));
        for bad in ["", "4k", "3840", "0x0", "3840x99999", "-1x2"] {
            assert_eq!(parse_size(Some(bad)), None, "{bad}");
        }
        assert_eq!(parse_size(None), None);
        if std::env::var_os("SOR_PERF_RENDER_SIZE").is_none() {
            assert_eq!(perf_render_size((1920, 1080)), (1920, 1080));
        }
    }
}

#[cfg(test)]
mod travel_tests {
    use super::*;
    use sor_machine::transition::Travel as T;

    fn t(r0: u8, r1: u8, attr: u32) -> T {
        T {
            leaving: r0 == 1 && r1 == 2,
            in_area: r0 == 1 && r1 == 1,
            covered: attr & 7 == 7,
            darkening: attr & 4 != 0,
            fading: attr & 1 != 0,
            game: r0 == 1,
            ..T::default()
        }
    }

    /// Octavianus fails: "You Failed!" stays in view, then his restart is
    /// hidden until it plays. (Before, `leaving` was said of a loss too:
    /// nothing covers that screen, so all of it ran hidden.)
    #[test]
    fn the_lose_screen_is_seen_and_the_restart_is_not() {
        let up = |attr| T { lose_screen: true, ..t(0, 0, attr) };
        let lost = T { leaving: false, ..t(1, 2, 0) };
        let mut tr = Travel::default();
        let mut run = |x: T, n: usize| (0..n).map(|_| tr.step(true, x)).collect::<Vec<_>>();
        assert!(run(t(1, 1, 0), 3).iter().all(|h| !h));
        assert!(run(lost, 40).iter().all(|h| !h));
        assert!(run(up(0), 180).iter().all(|h| !h));
        assert!(run(up(13), 4).iter().all(|h| !h));
        assert!(run(t(1, 0, 15), 5).iter().all(|&h| h));
        assert!(run(t(1, 1, 9), 4).iter().all(|&h| h));
        assert!(run(t(1, 1, 0), 3).iter().all(|h| !h));
        assert!(!tr.restart);
        // Agrippa's Continue: no fade over the load.
        let mut tr = Travel::default();
        assert!(!tr.step(true, up(0)));
        assert!(tr.step(true, t(1, 0, 0)));
        assert!(tr.step(true, t(1, 1, 9)));
        assert!(!tr.step(true, t(1, 1, 0)));
        assert_eq!(tr.tail, TRAVEL_TAIL);
        // A restart with nothing to go back to ends at the title: shown.
        let mut tr = Travel::default();
        tr.step(true, up(0));
        assert!(tr.step(true, t(1, 0, 0)));
        assert!(!tr.step(true, t(0, 0, 0)));
        // Quit to the title instead: nothing left over for a new game.
        let mut tr = Travel::default();
        tr.step(true, up(0));
        assert!(!tr.step(true, t(0, 0, 15)));
        assert!(!tr.step(true, t(1, 0, 15)));
    }

    /// The tutorial cell's warp to the arena, tick by tick (game step,
    /// fade attr) as read with sor-boot --peek.
    #[test]
    fn hides_the_whole_area_change() {
        let mut timeline = vec![(1, 1, 0); 2];
        timeline.extend([(1, 2, 0)]);
        timeline.extend([(1, 2, 13); 10]);
        timeline.extend([(1, 2, 15); 117]);
        timeline.extend([(1, 3, 15), (2, 0, 15), (0, 0, 15)]);
        timeline.extend([(1, 0, 15); 5]);
        timeline.extend([(1, 1, 9); 30]);
        timeline.extend([(1, 1, 11), (1, 1, 0), (1, 1, 0)]);
        let mut tr = Travel::default();
        let hidden: Vec<bool> = timeline
            .iter()
            .map(|&(a, b, c)| {
                let h = tr.step(true, t(a, b, c));
                tr.ticked();
                h
            })
            .collect();
        // Shown up to the step that leaves, hidden from it through the fade
        // in, shown again once the new area is fully in.
        let first = hidden.iter().position(|&h| h).unwrap();
        let last = hidden.iter().rposition(|&h| h).unwrap();
        assert_eq!(first, 2);
        assert_eq!(timeline[last], (1, 1, 11));
        assert!(hidden[first..=last].iter().all(|&h| h));
        assert!(!tr.active);
        // Off: never hidden.
        let mut tr = Travel::default();
        assert!(timeline.iter().all(|&(a, b, c)| !tr.step(false, t(a, b, c))));
    }

    /// The same warp with instant fades (sor-boot --instant-fades).
    #[test]
    fn hides_the_area_change_with_instant_fades() {
        let mut timeline = vec![(1, 1, 0), (1, 2, 0)];
        timeline.extend([(1, 2, 15); 127]);
        timeline.extend([(1, 3, 15), (2, 0, 15), (0, 0, 15)]);
        timeline.extend([(1, 0, 15); 5]);
        timeline.extend([(1, 1, 11), (1, 1, 0)]);
        let mut tr = Travel::default();
        let hidden: Vec<bool> = timeline.iter().map(|&(a, b, c)| tr.step(true, t(a, b, c))).collect();
        assert_eq!(hidden.iter().position(|&h| h), Some(1));
        assert_eq!(hidden.iter().rposition(|&h| h), Some(timeline.len() - 2));
        assert!(!tr.active);
    }

    /// Once the new area plays, the picture stays held for the tail's ticks
    /// and until the render thread has caught up and was looked at again.
    #[test]
    fn the_new_area_shows_once_it_has_been_drawn() {
        let mut tr = Travel::default();
        for x in [t(1, 2, 0), t(1, 2, 15), t(1, 0, 15), t(1, 1, 11)] {
            assert!(tr.step(true, x));
        }
        tr.begun(Some(0x70));
        assert!(!tr.step(true, t(1, 1, 0)));
        assert_eq!(tr.tail, TRAVEL_TAIL);
        assert!(tr.hiding());
        let now = Instant::now();
        // The tail's own ticks are not waited for.
        assert!(!tr.settle(now, true));
        assert!(tr.finished(now, None).is_none());
        for _ in 0..TRAVEL_TAIL {
            assert!(tr.tail > 0);
            tr.ticked();
        }
        assert!(tr.settle(now, true));
        assert!(tr.settle(now, false), "caught up: one more look");
        assert!(!tr.settle(now, false));
        assert!(!tr.hiding());
        assert!(tr.finished(now, Some(0x71)).is_some_and(|l| l.starts_with("area change: 070 to 071: ")));
        assert!(tr.finished(now, Some(0x71)).is_none(), "said once");
        // A stuck render thread does not hold it for ever.
        let mut tr = Travel { settling: Some((now, false)), ..Default::default() };
        assert!(tr.settle(now, true));
        assert!(!tr.settle(now + TRAVEL_SETTLE_MAX, true));
    }

    #[test]
    fn a_loaded_snapshot_ends_it() {
        let mut tr = Travel::default();
        assert!(tr.step(true, t(1, 2, 0)));
        assert!(!tr.step(true, t(1, 1, 0)));
    }

    #[test]
    fn another_screen_fading_in_is_shown() {
        let mut tr = Travel::default();
        assert!(tr.step(true, t(1, 2, 13)));
        assert!(tr.step(true, t(1, 2, 15)));
        // A briefing or result screen (not an area) fading in.
        assert!(!tr.step(true, t(3, 0, 9)));
    }
}

/// `SOR_OPTIONS_TEST=1`: from the title, opens the game's Options (down
/// three times, Cross), expects the PC settings in its place, closes them
/// and expects the title back. Prints `options test:` lines and quits.
struct OptionsTest {
    phase: u8,
    at: u64,
    buttons: u16,
    since: Instant,
    /// The game's own Options screen came up at some point.
    saw_game: bool,
    /// The title cursor is on the Options row (set each game tick).
    on_row: bool,
    /// Down presses given looking for the Options row.
    downs: u8,
    /// The tick the last step ran on (the step runs many times a tick).
    last: u64,
}

impl Game {
    fn options_test_step(&mut self, el: &ActiveEventLoop) {
        let tick = self.ticks;
        let title = self.menus.title_up(tick);
        let options = self.menus.options_active(tick);
        let open = self.settings.open;
        let menu = self.menus.describe();
        let Some(t) = self.options_test.as_mut() else { return };
        if t.phase >= 2 && options && !t.saw_game {
            t.saw_game = true;
            println!("options test: the game's own Options screen came up ({menu})");
        }
        let fail = |el: &ActiveEventLoop, why: &str| {
            println!("options test: FAIL {why}");
            el.exit();
        };
        match t.phase {
            0 => {
                if !title {
                    t.at = tick;
                    // Past the logos and "Press Start".
                    t.buttons = if tick > 300 && tick % 180 < 4 { crate::input::btn::START } else { 0 };
                } else if tick - t.at > 120 {
                    println!("options test: title up at tick {tick} ({menu})");
                    t.phase = 1;
                    t.at = tick;
                }
                if t.since.elapsed().as_secs() > 120 {
                    fail(el, &format!("no title menu after 120 s ({menu})"));
                }
            }
            // Down every 20 ticks until the cursor is on Options (the
            // co-op row may sit in between), then Cross.
            1 if tick != t.last => {
                t.last = tick;
                let d = tick - t.at;
                if t.on_row && d >= 10 {
                    println!("options test: cursor on Options after {} down presses, pressing Cross", t.downs);
                    t.buttons = crate::input::btn::CROSS;
                    t.phase = 2;
                    t.at = tick;
                    t.since = Instant::now();
                } else if d >= 20 {
                    if t.downs >= 12 {
                        fail(el, &format!("cursor never reached Options ({menu})"));
                        t.phase = 6;
                    } else {
                        t.buttons = crate::input::btn::DOWN;
                        t.downs += 1;
                        t.at = tick;
                    }
                }
            }
            2 => {
                if open {
                    println!("options test: PC settings opened in place of the game's Options (game Options up: {options}, {menu})");
                    t.phase = 3;
                    t.since = Instant::now();
                } else if t.since.elapsed().as_secs() > 20 {
                    fail(el, &format!("PC settings did not open (game Options up: {options}, {menu})"));
                    t.phase = 6;
                }
            }
            3 if t.since.elapsed().as_secs() >= 3 => {
                t.phase = 4;
                t.at = tick;
                t.since = Instant::now();
                let fx = self.settings.close_now();
                self.apply_settings(fx);
                println!("options test: closed the PC settings");
            }
            4 => {
                if t.saw_game {
                    fail(el, "the game's own Options screen showed");
                    t.phase = 6;
                } else if !options && title && tick - t.at > 30 {
                    println!("options test: PASS (back on the title, {menu})");
                    t.phase = 5;
                    t.since = Instant::now();
                } else if open && tick - t.at > 5 {
                    fail(el, "PC settings opened again after closing");
                    t.phase = 6;
                } else if t.since.elapsed().as_secs() > 20 {
                    fail(el, &format!("still on the game's Options after closing (game Options up: {options}, {menu})"));
                    t.phase = 6;
                }
            }
            5 if t.since.elapsed().as_secs() >= 2 => el.exit(),
            _ => {}
        }
    }
}

/// Hands the game's footsteps to the renderer's queue (kept short when
/// nothing takes them, e.g. with the world effects off).
pub(crate) fn footstep_sink(q: sor_render::GroundSteps) -> sor_machine::footsteps::Sink {
    Box::new(move |s| {
        let mut v = q.lock().unwrap_or_else(|e| e.into_inner());
        if v.len() >= 128 {
            v.remove(0);
        }
        v.push(sor_render::GroundStep { pos: s.pos, ground: s.ground, kind: s.kind });
    })
}

const RP_TICKS: usize = 0;
const RP_PICTURES: usize = 1;
const RP_INBETWEEN: usize = 2;
const RP_UI: usize = 3;
const RP_PREPARE: usize = 4;
/// From the prepare mark to the end of `redraw` (acquire, overlays, show).
const RP_TAIL: usize = 5;
/// From the end of one redraw to the start of the next (the event loop,
/// other window and device events, `about_to_wait`).
const RP_OUTSIDE: usize = 6;
/// `about_to_wait`'s own work (part of outside).
const RP_WAITHOOK: usize = 7;
/// The parts of a redraw's tail (`RedrawProf::tail`).
const TAIL_NAMES: [&str; 6] = ["overlays", "acquire", "text/fg", "encode", "submit", "present"];
const RP_NAMES: [&str; 8] = ["ticks", "pictures", "in-betweens", "ui", "prepare", "tail", "outside", "(of which about_to_wait)"];

/// Main-loop wall time per window redraw, by phase: what keeps the loop
/// from going round (a slow loop shows few in-between frames). The rest
/// of a redraw (acquire, overlays, present) and the time outside redraws
/// (event loop, input) is "rest": start-to-start minus the phases.
/// Printed every 10 s ("reforged: redraw ms ...").
#[derive(Default)]
struct RedrawProf {
    since: Option<Instant>,
    prev_start: Option<Instant>,
    last: Option<Instant>,
    sums: [Duration; 8],
    /// End of the latest redraw (`end`).
    ended: Option<Instant>,
    /// The tail of redraws that reached the show step, by part
    /// (`TAIL_NAMES`), and how many did.
    tail: [Duration; 6],
    tail_n: u32,
    /// Redraws not presented (`present_pace`: nothing new, or the last
    /// present still waiting for the GPU).
    skipped: u32,
    period: Duration,
    worst: Duration,
    n: u32,
    /// Frame-cap sleeps asked for (`about_to_wait`) and their total length.
    waits: u32,
    wait_asked: Duration,
}

impl RedrawProf {
    fn start(&mut self, now: Instant) {
        if let Some(e) = self.ended.take() {
            self.sums[RP_OUTSIDE] += now.saturating_duration_since(e);
        }
        if let Some(p) = self.prev_start {
            let d = now.saturating_duration_since(p);
            self.period += d;
            self.worst = self.worst.max(d);
            self.n += 1;
        }
        self.prev_start = Some(now);
        self.last = Some(now);
        let since = *self.since.get_or_insert(now);
        if now.saturating_duration_since(since) >= Duration::from_secs(10) && self.n > 0 {
            let ms = |d: Duration| d.as_secs_f64() * 1000.0 / f64::from(self.n);
            let mut line = format!("reforged: redraw ms over {} redraws: period {:.2} (worst {:.1})", self.n, ms(self.period), self.worst.as_secs_f64() * 1000.0);
            let mut sum = Duration::ZERO;
            for (i, name) in RP_NAMES.iter().enumerate() {
                line += &format!(" {name} {:.2}", ms(self.sums[i]));
                if i != RP_WAITHOOK {
                    sum += self.sums[i];
                }
            }
            line += &format!(" rest {:.2}; frame-cap sleeps {} asking {:.1} ms in all", ms(self.period.saturating_sub(sum)), self.waits, self.wait_asked.as_secs_f64() * 1000.0);
            println!("{line}");
            if self.tail_n > 0 {
                let mut l = format!("reforged: redraw tail ms over {} shown ({} not presented):", self.tail_n, self.skipped);
                for (i, name) in TAIL_NAMES.iter().enumerate() {
                    l += &format!(" {name} {:.2}", self.tail[i].as_secs_f64() * 1000.0 / f64::from(self.tail_n));
                }
                println!("{l}");
            }
            if let Some(l) = job_lat_take() {
                println!("{l}");
            }
            *self = RedrawProf { prev_start: Some(now), last: Some(now), since: Some(now), ..Default::default() };
        }
    }

    /// The end of a redraw: the rest of it counts as tail.
    fn end(&mut self) {
        self.mark(RP_TAIL);
        self.ended = self.last;
    }

    fn waited(&mut self, until: Instant) {
        self.waits += 1;
        self.wait_asked += until.saturating_duration_since(Instant::now());
    }

    fn mark(&mut self, i: usize) {
        let now = Instant::now();
        if let Some(l) = self.last {
            self.sums[i] += now.saturating_duration_since(l);
        }
        self.last = Some(now);
    }
}

/// Game-frame jobs on the render thread, summed since the last print:
/// waiting in the queue, `execute`, keeping the frame, the picture read-out
/// (`present_kept`/`present`). Their sum is what the in-between timing
/// calls "game frame drawn in" (less the main loop's pick-up).
static JOB_LAT: std::sync::Mutex<([Duration; 4], u32, Duration)> = std::sync::Mutex::new(([Duration::ZERO; 4], 0, Duration::ZERO));

fn job_lat(submitted: Instant, start: Instant, executed: Instant, kept: Instant) {
    let now = Instant::now();
    let mut l = JOB_LAT.lock().unwrap_or_else(|e| e.into_inner());
    l.0[0] += start.saturating_duration_since(submitted);
    l.0[1] += executed.saturating_duration_since(start);
    l.0[2] += kept.saturating_duration_since(executed);
    l.0[3] += now.saturating_duration_since(kept);
    l.1 += 1;
    l.2 = l.2.max(now.saturating_duration_since(submitted));
}

fn job_lat_take() -> Option<String> {
    let mut l = JOB_LAT.lock().unwrap_or_else(|e| e.into_inner());
    if l.1 == 0 {
        return None;
    }
    let ms = |d: Duration| d.as_secs_f64() * 1000.0 / f64::from(l.1);
    let s = format!(
        "reforged: game frame jobs ms over {}: queued {:.2} execute {:.2} keep {:.2} picture {:.2} (worst total {:.1})",
        l.1,
        ms(l.0[0]),
        ms(l.0[1]),
        ms(l.0[2]),
        ms(l.0[3]),
        l.2.as_secs_f64() * 1000.0
    );
    *l = ([Duration::ZERO; 4], 0, Duration::ZERO);
    Some(s)
}
