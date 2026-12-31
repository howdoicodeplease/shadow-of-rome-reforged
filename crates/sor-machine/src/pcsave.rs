//! PC saving: no memory card screens, one save per playthrough.
//!
//! The game's save and load screens (`classSAVELOAD`) start with a memory
//! card check and a "slot 1 or slot 2" choice. On a PC the save folder is
//! the only card, so that part runs without its messages and picks slot 1
//! by itself.
//!
//! Saving then needs no screens at all. The game keeps ten save files on
//! the card. A playthrough has one of them: the file it was loaded from
//! or continued from, or for a new game the first free file. Every save,
//! such as the one after each mission, goes to that file without asking.
//! The "save your progress?" question after a mission is answered yes.
//! Only when a new game finds all ten files used does the save list show,
//! so the player can pick one to overwrite. Earlier versions of the card
//! are kept by the save folder's backups ([`crate::savedir`]).
//!
//! Loading: when the host has a save browser ([`PcSave::browser`] set),
//! the title's Load Game asks the host instead of opening the game's load
//! screen ([`PcSave::browser_open`]). The host answers with [`Pick`]: a
//! file, which the game's own load then reads with no screen and no
//! questions, or a cancel. Without a browser the game's file list shows,
//! without the card check before it.
//!
//! Each finished save also leaves a [`SaveInfo`] (time, level, place,
//! play time) for the host to keep beside the card, since the card's own
//! index has no date and only the game's four levels.
//!
//! Everything here is on only when the card is a save folder
//! ([`crate::Machine::pc_text`]).

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// `classSAVELOAD::save_sub00/01/02`: card check and slot choice, file
/// list, writing.
const SAVE_SUB00: u32 = 0x0034_2a00;
const SAVE_SUB01: u32 = 0x0034_24a0;
const SAVE_SUB02: u32 = 0x0034_20a0;
/// `classSAVELOAD::error_sub02`: no save data on the card. While saving it
/// asks "Create a save file?" and creates it on "yes".
const ERROR_NO_DATA: u32 = 0x0033_fc10;
/// `classSAVELOAD::load_sub00/01/02`, the same steps for loading.
const LOAD_SUB00: u32 = 0x0034_4070;
const LOAD_SUB01: u32 = 0x0034_3a70;
const LOAD_SUB02: u32 = 0x0034_3790;
/// `classSAVELOAD::load()`, called by the title's Load Game.
const LOAD: u32 = 0x0034_4440;
/// `classSAVELOAD::save(uchar)` and `disp()`, which draws the screen.
const SAVE: u32 = 0x0034_2dd0;
const DISP: u32 = 0x0033_ce40;
/// `disp`'s parts for the memory card slots: the slot names, printed with
/// `classMESSAGE::print` (0x2183d0), and the slot cursor.
const MESSAGE_PRINT: u32 = 0x0021_83d0;
const SLOT_NAMES: [u64; 2] = [0x179, 0x17a];
const DISP_SLOT_CURSOR: u32 = 0x0033_c410;
/// `classTITLE_TASK::task_init` (the title screen starts: no playthrough)
/// and `move_to_continue` (the title's continue, from the file the boot
/// loaded).
pub(crate) const TITLE_TASK_INIT: u32 = 0x0013_fc30;
pub(crate) const TITLE_TO_CONTINUE: u32 = 0x0013_e560;
/// `classTITLE_TASK` `mRno1` steps that leave the title: continue (from a
/// loaded save) and a new game.
pub const TITLE_STEP_CONTINUE: u8 = 4;
pub const TITLE_STEP_NEW_GAME: u8 = 6;
/// `classRESULT_TASK::task_init`: a mission's results start.
const RESULT_TASK_INIT: u32 = 0x003d_d7f0;
/// `classRESULT_TASK::save_screen`, the after-mission save question.
const RESULT_SAVE_SCREEN: u32 = 0x003d_bae0;
/// `classMESSAGE::ask(no, ...)`, which opens a Yes/No message, and the
/// message system's answer (1 yes, 2 no).
const MESSAGE_ASK: u32 = 0x0021_8a80;
const MESSAGE_ANSWER: u32 = 0x004f_573e;
/// "Save your progress?" in the after-mission message list.
const SAVE_PROMPT: i16 = 0x2e0;
/// The same question's other wording, asked after the last story fight
/// (`Global` game id 13).
const SAVE_PROMPT_LAST: i16 = 0x2e5;
/// `classCOMPLETE_DEMO_TASK::move_main`: after a story fight's closing
/// cutscene (the first arena, for one) it asks the save question itself
/// (`mRno2` 2 asks, 3 waits for the answer, 4 saves). Answered "yes" here
/// with no prompt, as after a mission's results (user asked Dec 12).
const COMPLETE_DEMO_MOVE_MAIN: u32 = 0x0031_11a0;
const COMPLETE_DEMO_WAIT_STEP: u8 = 3;

/// The `classSAVELOAD` object and its fields.
const SAVELOAD: u32 = 0x0055_8580;
const RNO0: u32 = 0x0;
const RNO1: u32 = 0x1;
const RNO2: u32 = 0x2;
const RNO3: u32 = 0x3;
const SLOT_NO: u32 = 0x7;
const FILE_NO: u32 = 0x8;
const ERR_PROC_FLAG: u32 = 0xa;
const MSG_TIMER: u32 = 0x16;
/// The error step's own step (`mErr_rno`), and the one that waits for the
/// answer to its question.
const ERR_RNO: u32 = 0x4;
const ERR_ANSWER_STEP: u8 = 2;
/// `mErr_no`: which error step runs, and "no save data".
const ERR_NO: u32 = 0x14;
const ERR_NO_DATA: u16 = 3;
const PAD_TRG: u32 = 0x24;
/// `mSystem.mFile_no`: the file the boot check loaded, or -1.
const SYSTEM_FILE_NO: u32 = 0x84 + 0x802;
/// `mIndex[slot]` (0x200 bytes a card): 48 bytes a file, the first byte
/// nonzero once the file is used.
const INDEX: u32 = 0x8a8;
const INDEX_SIZE: u32 = 0x200;
const INDEX_ENTRY: u32 = 48;
const FILES: u8 = 10;

/// The slot choice's step, waiting for the player, and the confirm bit.
const SLOT_CHOICE_STEP: u8 = 4;
const PAD_CONFIRM: u32 = 1;
/// The save list's step, waiting for the player to pick a file.
const FILE_LIST_STEP: u8 = 6;
/// The list's "select a file" message step, the first the player sees.
const LIST_MESSAGE_STEP: u8 = 5;
/// The writing/reading step once the data is written or read.
const DONE_STEP: u8 = 2;

/// Saving state kept between calls.
#[derive(Default, Debug)]
pub struct PcSave {
    /// The playthrough's save file, once known.
    pub file: Option<u8>,
    /// Inside the after-mission save question.
    in_result: bool,
    /// The save question was answered here and not shown.
    prompt_skipped: bool,
    /// A save that needs no screen is running: the save screen is not
    /// drawn.
    auto: bool,
    /// This save makes the first save file by itself, with no question.
    creating: bool,
    /// That save file was made (once per save).
    created: bool,
    /// Inside `disp`.
    in_disp: bool,
    /// A save just finished, to the file given; the host may show it
    /// and take it.
    pub saved: Option<u8>,
    /// What that save holds, for the host to keep (see [`SaveInfo`]).
    pub saved_info: Option<SaveInfo>,
    /// The host draws its own save list for Load Game.
    pub browser: bool,
    /// Show the game's "Loading/Saving/Checking ... Do not close the game
    /// or switch off your PC." boxes while the save folder is read or
    /// written (F1 > Saves "Save and load messages"). Off (the default):
    /// those boxes stay closed and their waits are cut. Errors and
    /// questions always show.
    pub show_card_messages: bool,
    /// The title asked for a load and waits for [`Self::pick`].
    pub browser_open: bool,
    /// The host's answer to an open browser.
    pub pick: Option<Pick>,
    /// The file being loaded for a pick.
    loading: Option<u8>,
    /// A mission just ended: the host may keep the picture now, for the
    /// save that follows.
    pub thumb_now: bool,
    /// A save to this file just finished: the host may write its picture.
    pub thumb_for: Option<u8>,
    /// More than ten saves ([`crate::shelf`]): the save folder, set by the
    /// host while the option is on. `None`: the game's ten files only.
    pub shelf_root: Option<std::path::PathBuf>,
    /// Frames the title has drawn (`classTITLE_TASK::title_trans` calls,
    /// wrapping): the host's Load Game shows "Loading" until these stop.
    pub title_frames: u64,
    /// The title task's step (`mRno1`) in its last frame: 6 starts a new
    /// game, 4 continues from a loaded save (both leave the title). 0 once
    /// a title starts.
    pub title_step: u8,
    /// The title was left by step 6 (new game) or 4 (continue), kept
    /// until the host takes it (`Option::take`). Cleared when a title
    /// starts.
    pub title_left: Option<u8>,
    /// The load of a pick hit an error the game shows (a damaged save):
    /// the host steps aside for the game's message.
    pub load_error: bool,
}

impl PcSave {
    /// A save or load step is under way (a snapshot now could not be
    /// resumed with this state).
    pub fn busy(&self) -> bool {
        self.in_result || self.prompt_skipped || self.auto || self.in_disp || self.loading.is_some() || self.browser_open
    }

    /// Forgets the step state (a snapshot was loaded).
    pub fn clear_transient(&mut self) {
        self.in_result = false;
        self.prompt_skipped = false;
        self.auto = false;
        self.in_disp = false;
        self.loading = None;
        self.browser_open = false;
        self.pick = None;
        self.load_error = false;
    }

    /// A picked card file is still being read by the game's load.
    pub fn load_running(&self) -> bool {
        self.loading.is_some()
    }
}

/// The host's answer to Load Game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Load this card file (0..10).
    File(u8),
    /// Back to the title menu (also when the host loads something else,
    /// such as a snapshot).
    Cancel,
}

/// What a save holds, as the host keeps it beside the card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveInfo {
    pub file: u8,
    /// Seconds since 1970 (UTC).
    pub time: u64,
    /// The difficulty's name.
    pub level: String,
    /// Where the story stands, as the game names it.
    pub place: String,
    /// Play time, in game frames (60 a second).
    pub play_frames: u32,
}

impl SaveInfo {
    pub fn to_ini(&self) -> String {
        format!(
            "# Shadow of Rome Reforged: save file {}\ntime = {}\nlevel = {}\nplace = {}\nplay_frames = {}\n",
            self.file + 1,
            self.time,
            self.level,
            self.place,
            self.play_frames
        )
    }

    pub fn parse_ini(file: u8, text: &str) -> SaveInfo {
        let mut i = SaveInfo { file, ..Default::default() };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "time" => i.time = v.parse().unwrap_or(0),
                "level" => i.level = v.to_string(),
                "place" => i.place = v.to_string(),
                "play_frames" => i.play_frames = v.parse().unwrap_or(0),
                _ => {}
            }
        }
        i
    }
}

/// The folder beside the card that keeps each save's details and picture.
pub fn info_dir(save_root: &std::path::Path) -> std::path::PathBuf {
    save_root.join("save-info")
}

/// `save-info/fileN.ini` and `fileN.png` (N from 1).
pub fn info_path(save_root: &std::path::Path, file: u8, ext: &str) -> std::path::PathBuf {
    info_dir(save_root).join(format!("file{}.{ext}", file + 1))
}

/// Writes a save's details (through a temporary file).
pub fn write_info(save_root: &std::path::Path, info: &SaveInfo) -> std::io::Result<()> {
    std::fs::create_dir_all(info_dir(save_root))?;
    let path = info_path(save_root, info.file, "ini");
    let tmp = path.with_extension("ini.tmp");
    std::fs::write(&tmp, info.to_ini())?;
    std::fs::rename(&tmp, &path)
}

/// The details kept for a file, if any.
pub fn read_info(save_root: &std::path::Path, file: u8) -> Option<SaveInfo> {
    let t = std::fs::read_to_string(info_path(save_root, file, "ini")).ok()?;
    Some(SaveInfo::parse_ini(file, &t))
}

/// The card file holding the saves, inside the card's save directory.
pub const CARD_FILE: &str = "BESLES-52950SOR/BESLES-52950SOR";
/// Where the index (`SVLD_INDEX_DATA`) sits in that file.
const INDEX_IN_FILE: usize = 0xcb24;

/// One used file of the card, from its index entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub file: u8,
    /// The game's level: 0 Normal, 1 Hard, 2 Extreme, 3 Easy.
    pub base_level: u8,
    pub play_frames: u32,
    /// The place's message (list 8) as the game's file list shows it.
    pub place_msg: Option<u16>,
}

/// The used files of a card file's bytes.
pub fn slots(card_file: &[u8]) -> Vec<Slot> {
    let mut v = Vec::new();
    for f in 0..FILES {
        let at = INDEX_IN_FILE + usize::from(f) * INDEX_ENTRY as usize;
        let Some(e) = card_file.get(at..at + INDEX_ENTRY as usize) else { break };
        if e[0] == 0 {
            continue;
        }
        v.push(Slot {
            file: f,
            base_level: e[1],
            play_frames: u32::from_le_bytes([e[8], e[9], e[10], e[11]]),
            place_msg: place_msg(e),
        });
    }
    v
}

/// The game's level names by its byte.
pub fn base_level_name(b: u8) -> &'static str {
    match b {
        0 => "Normal",
        1 => "Hard",
        2 => "Extreme",
        3 => "Easy",
        _ => "",
    }
}

/// Place messages, as `classSAVELOAD::disp_info` (0x33c500) picks them
/// from an index entry: by chapter (+0x12, when +0x13 is 1), else by area
/// and stage (+0x20, +0x22).
const PLACE_BY_CHAPTER: [u16; 48] = [
    336, 337, 338, 339, 340, 341, 342, 343, 344, 345, 346, 347, 352, 349, 350, 351, 348, 353, 354, 355, 356, 357, 358, 359,
    360, 361, 362, 363, 364, 365, 366, 367, 368, 369, 370, 371, 372, 373, 374, 375, 379, 380, 381, 382, 383, 412, 413, 414,
];
const PLACE_BY_AREA: [(u16, u8, u16); 15] = [
    (32, 0, 384),
    (224, 0, 385),
    (67, 0, 387),
    (67, 1, 408),
    (17, 0, 388),
    (97, 0, 389),
    (184, 0, 392),
    (181, 0, 403),
    (192, 0, 398),
    (194, 0, 399),
    (197, 0, 400),
    (35, 0, 401),
    (65, 0, 404),
    (239, 0, 405),
    (179, 0, 407),
];
/// The message list the place names are in, and its English copy.
const PLACE_LIST: u32 = 8;
const PLACE_LIST_EN: u32 = 9;
const MESSAGE: u32 = 0x004f_0830;
const CFG_MESS_TYPE: u32 = 0x0055_140f;

fn place_msg(e: &[u8]) -> Option<u16> {
    if e[0x13] == 1 {
        return PLACE_BY_CHAPTER.get(usize::from(e[0x12])).copied();
    }
    let area = u16::from_le_bytes([e[0x20], e[0x21]]);
    PLACE_BY_AREA.iter().find(|&&(a, s, _)| a == area && s == e[0x22]).map(|&(_, _, m)| m)
}

/// Every function that reaches [`hook`]. One that is missing here never
/// does after its first call: the runtime then runs the port straight away
/// (`plain`), past its arm in `hook`. So it is still with the mission
/// results' save question, their picture and the title's own steps (the
/// loading card).
pub(crate) const HOOKED: &[u32] = &[
    SAVE_SUB00,
    SAVE_SUB01,
    SAVE_SUB02,
    ERROR_NO_DATA,
    LOAD_SUB00,
    LOAD_SUB01,
    LOAD_SUB02,
    LOAD,
    SAVE,
    DISP,
    MESSAGE_PRINT,
    DISP_SLOT_CURSOR,
    // A title starts: no playthrough, so a new game's first save never goes
    // into the file played or saved last. Continue: that file goes on.
    TITLE_TASK_INIT,
    TITLE_TO_CONTINUE,
];

/// Handles `addr` when it is a save or load step; `None` lets the call go
/// on as usual.
pub(crate) fn hook(cx: &mut crate::Ctx, addr: u32, int: &[u64], float: &[Ps2F32]) -> Option<(u64, Ps2F32)> {
    let this = int.first().copied().unwrap_or(0) as u32;
    if addr == LOAD && !cx.m().pc_save.browser {
        // Test hook: SOR_TEST_PICK=N answers Load Game with file N.
        if let Some(n) = std::env::var("SOR_TEST_PICK").ok().and_then(|v| v.parse::<u8>().ok()) {
            let ps = &mut cx.m().pc_save;
            ps.browser = true;
            ps.pick = Some(Pick::File(n));
        }
    }
    match addr {
        SAVE_SUB00 | LOAD_SUB00 => {
            let ok = no_error(cx, this);
            if ok {
                cx.write_u16(this + MSG_TIMER, 0);
                if cx.read_u8(this + RNO2) == SLOT_CHOICE_STEP {
                    // Memory card slot 1, the save folder, confirmed.
                    cx.write_u8(this + SLOT_NO, 0);
                    cx.write_u32(this + PAD_TRG, PAD_CONFIRM);
                }
            }
            run(cx, addr, int, float, ok)
        }
        SAVE => {
            if cx.read_u8(this + RNO0) == 0 {
                cx.m().pc_save.auto = true;
                cx.m().pc_save.creating = true;
                cx.m().pc_save.created = false;
            }
            let r = call(cx, addr, int, float);
            if r.is_some_and(|r| r.0 != 0) || !(no_error(cx, this) || making_file(cx, this)) {
                // Done, or an error to show the player.
                cx.m().pc_save.auto = false;
            }
            r
        }
        // The first save of an empty save folder makes the save file by
        // itself. The game's question starts on "No", and "No" only asked
        // it again, as there is no other slot to go back to.
        ERROR_NO_DATA if making_file(cx, this) => {
            match cx.read_u8(this + ERR_RNO) {
                // Made once and still not there: the game says so itself.
                0 if cx.m().pc_save.created => {
                    cx.m().pc_save.creating = false;
                    return None;
                }
                ERR_ANSWER_STEP => {
                    cx.m().pc_save.created = true;
                    cx.write_u16(MESSAGE_ANSWER, 1);
                }
                _ => {}
            }
            cx.write_u16(this + MSG_TIMER, 0);
            run(cx, addr, int, float, true)
        }
        DISP => {
            if cx.m().pc_save.auto {
                return Some((0, Ps2F32::ZERO));
            }
            cx.m().pc_save.in_disp = true;
            let r = call(cx, addr, int, float);
            cx.m().pc_save.in_disp = false;
            r
        }
        // The screens draw no memory card slots.
        MESSAGE_PRINT if cx.m().pc_save.in_disp && int.get(1).is_some_and(|v| SLOT_NAMES.contains(&(v & 0xffff))) => {
            Some((0, Ps2F32::ZERO))
        }
        DISP_SLOT_CURSOR if cx.m().pc_save.in_disp => Some((0, Ps2F32::ZERO)),
        SAVE_SUB01 => {
            if !no_error(cx, this) {
                return None;
            }
            let step = cx.read_u8(this + RNO2);
            let target = if step >= LIST_MESSAGE_STEP { target(cx, this) } else { None };
            if step >= LIST_MESSAGE_STEP && target.is_none() {
                // All ten files used by other playthroughs: the list shows.
                cx.m().pc_save.auto = false;
            }
            if step == FILE_LIST_STEP {
                if let Some(file) = target {
                    // As if the file was picked and "Yes" answered.
                    cx.write_u8(this + FILE_NO, file);
                    cx.write_u8(this + RNO1, 2);
                    cx.write_u8(this + RNO2, 0);
                    cx.write_u8(this + RNO3, 0);
                    cx.write_u8(this + ERR_PROC_FLAG, 0);
                    return Some((0, Ps2F32::ZERO));
                }
            }
            let quiet = step < LIST_MESSAGE_STEP || target.is_some();
            if quiet {
                cx.write_u16(this + MSG_TIMER, 0);
            }
            run(cx, addr, int, float, quiet)
        }
        LOAD_SUB01 => {
            if !no_error(cx, this) {
                return None;
            }
            let step = cx.read_u8(this + RNO2);
            if let Some(file) = cx.m().pc_save.loading {
                // The host's pick: picked in the list, "yes" answered.
                cx.write_u16(this + MSG_TIMER, 0);
                if step == FILE_LIST_STEP {
                    cx.write_u8(this + FILE_NO, file);
                    cx.write_u32(this + PAD_TRG, PAD_CONFIRM);
                } else if step == FILE_LIST_STEP + 1 {
                    cx.write_u16(MESSAGE_ANSWER, 1);
                }
                return run(cx, addr, int, float, true);
            }
            // The card check before the list; the list itself shows.
            if step < LIST_MESSAGE_STEP {
                cx.write_u16(this + MSG_TIMER, 0);
                return run(cx, addr, int, float, true);
            }
            None
        }
        LOAD if cx.m().pc_save.browser && cx.read_u8(this + RNO0) == 0 && cx.m().pc_save.loading.is_none() => {
            // Load Game: the host's list instead of the game's screen.
            match cx.m().pc_save.pick.take() {
                None => {
                    cx.m().pc_save.browser_open = true;
                    Some((0, Ps2F32::ZERO))
                }
                Some(Pick::Cancel) => {
                    cx.m().pc_save.browser_open = false;
                    Some((-1i64 as u64, Ps2F32::ZERO))
                }
                Some(Pick::File(f)) => {
                    let ps = &mut cx.m().pc_save;
                    ps.browser_open = false;
                    ps.load_error = false;
                    ps.loading = Some(f);
                    ps.auto = true;
                    load_step(cx, addr, int, float)
                }
            }
        }
        LOAD if cx.m().pc_save.loading.is_some() => load_step(cx, addr, int, float),
        SAVE_SUB02 => {
            let ok = no_error(cx, this);
            let quiet = ok && !cx.m().pc_save.show_card_messages;
            if quiet {
                cx.write_u16(this + MSG_TIMER, 0);
            }
            if ok {
                if cx.read_u8(this + RNO2) == DONE_STEP {
                    let file = cx.read_u8(this + FILE_NO);
                    let info = save_info(cx, this, file);
                    if std::env::var_os("SOR_PCSAVE_DEBUG").is_some() {
                        eprintln!("[saves] {info:?}");
                    }
                    let m = cx.m();
                    m.pc_save.file = Some(file);
                    m.pc_save.saved = Some(file);
                    m.pc_save.thumb_for = Some(file);
                    m.log.push(format!("[saves] game saved to file {} ({}, {})\n", file + 1, info.level, info.place));
                    m.pc_save.saved_info = Some(info);
                }
            }
            run(cx, addr, int, float, quiet)
        }
        LOAD_SUB02 => {
            let ok = no_error(cx, this);
            if ok && cx.read_u8(this + RNO2) == DONE_STEP {
                let file = cx.read_u8(this + FILE_NO);
                let m = cx.m();
                m.pc_save.file = Some(file);
                m.log.push(format!("[saves] playing from file {}", file + 1));
            }
            // Reading the save: no "Loading SHADOW OF ROME data. Do not
            // close the game or switch off your PC." and no "data loaded"
            // box (user asked Dec 18), unless F1 asks for them. An error
            // still shows, since it asks the player what to do.
            if ok && !cx.m().pc_save.show_card_messages {
                cx.write_u16(this + MSG_TIMER, 0);
                return run(cx, addr, int, float, true);
            }
            None
        }
        RESULT_TASK_INIT => {
            cx.m().pc_save.thumb_now = true;
            None
        }
        TITLE_TASK_INIT => {
            cx.m().pc_save.file = None;
            cx.m().pc_save.title_step = 0;
            cx.m().pc_save.title_left = None;
            None
        }
        crate::title_screen::TITLE_TRANS => {
            let step = cx.read_u8(this + 1);
            let ps = &mut cx.m().pc_save;
            ps.title_frames = ps.title_frames.wrapping_add(1);
            ps.title_step = step;
            if matches!(step, TITLE_STEP_CONTINUE | TITLE_STEP_NEW_GAME) {
                // Kept until the host takes it: the step lasts two ticks,
                // and fast loading runs several ticks per host frame.
                ps.title_left = Some(step);
            }
            None
        }
        TITLE_TO_CONTINUE => {
            let file = cx.read_u8(SAVELOAD + SYSTEM_FILE_NO) as i8;
            if file >= 0 && (file as u8) < FILES {
                cx.m().pc_save.file = Some(file as u8);
            }
            None
        }
        RESULT_SAVE_SCREEN => {
            if cx.m().pc_save.prompt_skipped {
                if cx.read_u8(this + RNO3) == 1 {
                    cx.write_u16(MESSAGE_ANSWER, 1);
                } else {
                    cx.m().pc_save.prompt_skipped = false;
                }
            }
            cx.m().pc_save.in_result = true;
            let r = call(cx, addr, int, float);
            cx.m().pc_save.in_result = false;
            r
        }
        COMPLETE_DEMO_MOVE_MAIN => {
            if cx.m().pc_save.prompt_skipped {
                if cx.read_u8(this + RNO2) == COMPLETE_DEMO_WAIT_STEP {
                    cx.write_u16(MESSAGE_ANSWER, 1);
                } else {
                    cx.m().pc_save.prompt_skipped = false;
                }
            }
            cx.m().pc_save.in_result = true;
            let r = call(cx, addr, int, float);
            cx.m().pc_save.in_result = false;
            r
        }
        MESSAGE_ASK
            if cx.m().pc_save.in_result
                && matches!(int.get(1).map(|&v| v as i16), Some(SAVE_PROMPT | SAVE_PROMPT_LAST)) =>
        {
            cx.write_u16(MESSAGE_ANSWER, 1);
            cx.m().pc_save.prompt_skipped = true;
            Some((0, Ps2F32::ZERO))
        }
        LOAD if std::env::var_os("SOR_TEST_SAVE_FROM_TITLE").is_some() => {
            // Test hook: the title's Load Game opens the save instead.
            let args = [int[0], 1];
            hook(cx, SAVE, &args, float)
        }
        _ => None,
    }
}

/// One step of the game's load for a pick, with no screen.
fn load_step(cx: &mut crate::Ctx, addr: u32, int: &[u64], float: &[Ps2F32]) -> Option<(u64, Ps2F32)> {
    let this = int.first().copied().unwrap_or(0) as u32;
    let r = call(cx, addr, int, float);
    let done = r.is_some_and(|r| r.0 != 0);
    if done || !no_error(cx, this) {
        // Done, or an error the player must see.
        let ps = &mut cx.m().pc_save;
        ps.auto = false;
        if done {
            ps.loading = None;
        } else {
            ps.load_error = true;
        }
    }
    r
}

/// What the save just written holds.
fn save_info(cx: &mut crate::Ctx, this: u32, file: u8) -> SaveInfo {
    let slot = u32::from(cx.read_u8(this + SLOT_NO) & 1);
    let at = this + INDEX + slot * INDEX_SIZE + u32::from(file) * INDEX_ENTRY;
    let e: Vec<u8> = (0..INDEX_ENTRY).map(|i| cx.read_u8(at + i)).collect();
    let list = if cx.read_u8(CFG_MESS_TYPE) != 0 { PLACE_LIST_EN } else { PLACE_LIST };
    let place = place_msg(&e)
        .and_then(|no| crate::pctext::message_text(cx, MESSAGE, list, u32::from(no)))
        .unwrap_or_default();
    let level = crate::difficulty::current(cx as &mut dyn Guest)
        .map(|l| l.name().to_string())
        .unwrap_or_else(|| base_level_name(e[1]).to_string());
    SaveInfo {
        file,
        time: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        level,
        place,
        play_frames: u32::from_le_bytes([e[8], e[9], e[10], e[11]]),
    }
}

fn no_error(cx: &mut crate::Ctx, this: u32) -> bool {
    cx.read_u8(this + ERR_PROC_FLAG) == 0
}

/// Whether the running save is making the first save file by itself.
fn making_file(cx: &mut crate::Ctx, this: u32) -> bool {
    cx.m().pc_save.creating && cx.m().pc_save.auto && cx.read_u16(this + ERR_NO) == ERR_NO_DATA
}

/// The file a save goes to without asking: the playthrough's, or for a
/// new one the first free file. `None` when all are used.
fn target(cx: &mut crate::Ctx, this: u32) -> Option<u8> {
    if std::env::var_os("SOR_TEST_SAVE_LIST").is_some() {
        return None;
    }
    if let Some(f) = cx.m().pc_save.file {
        return Some(f);
    }
    let slot = u32::from(cx.read_u8(this + SLOT_NO) & 1);
    let index = this + INDEX + slot * INDEX_SIZE;
    let free = (0..FILES).find(|&i| cx.read_u8(index + u32::from(i) * INDEX_ENTRY) == 0);
    if free.is_none() {
        if let Some(f) = shelve_oldest(cx) {
            // This playthrough's file from now on (the next calls of the
            // same save must not shelve again).
            cx.m().pc_save.file = Some(f);
            return Some(f);
        }
    }
    free
}

/// All ten files used and the shelf on: moves the save used longest ago
/// to the shelf, for a new playthrough to take its file.
fn shelve_oldest(cx: &mut crate::Ctx) -> Option<u8> {
    let root = cx.m().pc_save.shelf_root.clone()?;
    let m = cx.m();
    let card = m.plat.mc.cards[0].as_ref()?.nodes.get(crate::shelf::CARD_NODE)?.data.clone();
    let f = crate::shelf::oldest(&root, &card)?;
    match crate::shelf::put(&root, &card, f) {
        Ok(id) => {
            m.log.push(format!("[saves] all ten files used: save {} moved to the shelf ({id})\n", f + 1));
            Some(f)
        }
        Err(e) => {
            m.log.push(format!("[saves] could not move save {} to the shelf: {e}\n", f + 1));
            None
        }
    }
}

/// Runs a step, with its messages kept closed when `quiet`.
fn run(cx: &mut crate::Ctx, addr: u32, int: &[u64], float: &[Ps2F32], quiet: bool) -> Option<(u64, Ps2F32)> {
    let was = cx.m().quiet_messages;
    cx.m().quiet_messages = quiet;
    let r = call(cx, addr, int, float);
    cx.m().quiet_messages = was;
    r
}

fn call(cx: &mut crate::Ctx, addr: u32, int: &[u64], float: &[Ps2F32]) -> Option<(u64, Ps2F32)> {
    let f = *crate::registry().get(&addr)?;
    Some(f(cx, int, float))
}
