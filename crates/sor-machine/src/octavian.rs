//! PC option: skip Octavianus's stealth missions.
//!
//! The story is told by event scripts (`classEVENT`, `c_event.cpp`) that
//! the game picks per area and scene number (`EVENT_PRC_TBL` at
//! 0x45fd80). Each Octavianus mission starts with an event that switches
//! the player to Octavianus (`ev_player_change` with an id 0x10..0x1f) and
//! jumps into the mission's first area, and ends with an event that plays
//! the closing movie, switches back to Agrippa and makes the checkpoint
//! save or jumps on (`ev_cpsave_jmp`, `ev_area_jmp`, ...).
//!
//! Skipping does not fake any of that: the game is sent straight to the
//! mission's closing event, so its own script switches the player back,
//! raises the story counter (`classSAVEDATA` +0xf30), saves and moves on,
//! exactly as when the mission is played to the end.
//!
//! * [`Mode::Skip`]: the redirect happens before the mission's first area
//!   loads (`classGAME_TASK::task_init`), and the opening and closing
//!   events run with the game's own cutscene skip (event flag 0x800, what
//!   Start does in a cutscene).
//! * [`Mode::SkipKeepCutscenes`]: the opening event and the mission's
//!   first area's opening cutscene play; once Octavianus can move, the game
//!   takes the same door jump an event would (`Area` jump request flag
//!   0x1000000) to the closing event, which then plays normally.
//!
//! [`Mode::Play`] (the default) installs nothing: the original game.
//!
//! The host shows a recap card for the skipped mission when
//! [`Ctl::recap`] is set (see `app/reforged/src/octavian_recap.rs`).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

/// `classGLOBAL Global` and the fields used.
const GLOBAL: u32 = 0x004b_e200;
const SCENE_NO: u32 = GLOBAL + 0xe0;
const AREA_NO: u32 = GLOBAL + 0xe8;
const NEXT_AREA: u32 = GLOBAL + 0xea;
const DOOR_NO: u32 = GLOBAL + 0xf4;
const NEXT_DOOR: u32 = GLOBAL + 0xf5;
/// `classSAVEDATA` and its player id (`mPl_id`).
const SAVEDATA: u32 = 0x0055_1c00;
const PL_ID: u32 = SAVEDATA + 0xa68;
/// `classAREA` flags word (`0x4ea16c`): 0x40000000 = an event is running;
/// the jump requests the game task acts on.
const AREA_FLAGS: u32 = 0x004e_a16c;
const EVENT_RUNNING: u32 = 0x4000_0000;
const JUMP_REQ: u32 = 0x0100_0000;
const ANY_REQ: u32 = 0x0100_0000 | 0x8000 | 0x1000 | 0x800 | 0x80 | 0x20;

const EV_SCHEDULER_INIT: u32 = 0x002a_bce0;
const GAME_TASK_INIT: u32 = 0x0014_3dd0;
const GAME_CLEAR_CHECK: u32 = 0x0014_0c10;
const SET_SCENE_NO: u32 = 0x002f_24d0;
const GET_SCENE_NO: u32 = 0x002f_2490;
/// `classEVENT::ev_script_call` and the loaded sub-script table's size:
/// a closing event reached without its mission's areas can call a
/// sub-script (an in-engine camera/motion piece) that only those areas
/// load; the game would jump to address 0. Such a call is passed over.
const EV_SCRIPT_CALL: u32 = 0x002a_ab30;
const SCRIPT_COUNT: u32 = 0x004b_fa04;
const EV_PROC: u32 = 0x2b0;
/// `classEVENT` flags (+0x284): 0x800 = the cutscene is being skipped.
const EV_FLAGS: u32 = 0x284;
const EV_SKIP: u32 = 0x800;
/// `classEVENT::mpPrc_top`: the running script (0 = no event here).
const EV_PRC_TOP: u32 = 0x2ac;

/// `EVENT_PRC_TBL` (8-byte rows {area, scenes, script table}, ended by a
/// negative area) and `classSAVEDATA`'s scenario counter, which picks the
/// area's scene data (`Search_scene_info_tbl`) and which every event
/// raises to its own scenario number.
const EVENT_PRC_TBL: u32 = 0x0045_fd80;
const SCENARIO: u32 = SAVEDATA + 0xf30;

/// Frames Octavianus must have control before the keep-cutscenes jump.
const CONTROL_FRAMES: u32 = 20;

/// What the player chose (F1 > Game > Octavianus missions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Mode {
    /// The original game.
    #[default]
    Play,
    /// No gameplay and no cutscenes: a recap card instead.
    Skip,
    /// No gameplay; the opening and closing cutscenes still play.
    SkipKeepCutscenes,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "play" | "off" | "0" | "original" => Some(Mode::Play),
            "skip" | "1" => Some(Mode::Skip),
            "cutscenes" | "skip-keep-cutscenes" | "keep-cutscenes" | "2" => Some(Mode::SkipKeepCutscenes),
            _ => None,
        }
    }
    pub const ALL: [Mode; 3] = [Mode::Play, Mode::Skip, Mode::SkipKeepCutscenes];
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Play => "play",
            Mode::Skip => "skip",
            Mode::SkipKeepCutscenes => "cutscenes",
        }
    }
}

static MODE: AtomicU8 = AtomicU8::new(0);

/// The player's choice, read by the hook at every call (F1 changes it at
/// once).
pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Ordering::Relaxed);
}

pub fn mode() -> Mode {
    match MODE.load(Ordering::Relaxed) {
        1 => Mode::Skip,
        2 => Mode::SkipKeepCutscenes,
        _ => Mode::Play,
    }
}

static RECAP: AtomicBool = AtomicBool::new(true);
static COINS: AtomicBool = AtomicBool::new(true);

/// Whether a skipped mission ends with its recap card (the host reads
/// [`Ctl::recap`] only when this is on).
pub fn set_recap(on: bool) {
    RECAP.store(on, Ordering::Relaxed);
}

pub fn recap_on() -> bool {
    RECAP.load(Ordering::Relaxed)
}

/// Whether a skipped mission's Fortune Coins are added to Octavianus's
/// purse ([`Mission::coins`]).
pub fn set_coins(on: bool) {
    COINS.store(on, Ordering::Relaxed);
}

pub fn coins_on() -> bool {
    COINS.load(Ordering::Relaxed)
}

/// `classSCENARIO::mGold[1]`: Octavianus's Fortune Coins, counted in
/// silver (a gold coin is 16, `classSCENARIO::item_add` items 3 and 4),
/// capped at 99999 like the game does. Group 1 is what
/// `classSHOP::goods_get` and the pick-ups use while the player is
/// Octavianus (`Global` +0x138 kind 1).
pub const OCT_GOLD: u32 = SAVEDATA + 4;
const GOLD_CAP: i32 = 99_999;

/// An (area, scene) pair: where the game's event table keeps an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub area: u16,
    pub scene: i16,
}

const fn at(area: u16, scene: i16) -> Place {
    Place { area, scene }
}

/// No opening event (the mission is entered another way; see `entry`).
const NONE: Place = Place { area: 0xffff, scene: -1 };

/// One Octavianus mission, by the game's own events.
#[derive(Debug, Clone, Copy)]
pub struct Mission {
    /// Short id for logs and tests.
    pub id: &'static str,
    /// The recap card's heading.
    pub title: &'static str,
    /// The event that switches to Octavianus and jumps into the mission.
    pub start: Place,
    /// Where a loaded save made by the opening event resumes (the
    /// mission's first scene); such a load is skipped too.
    pub entry: &'static [Place],
    /// The events to send the game to, in order. The last is the closing
    /// event (the one that switches back to Agrippa); earlier ones are
    /// cutscenes in the middle of the mission, played only when the
    /// cutscenes are kept.
    pub stops: &'static [Place],
    /// Door to enter the closing event's area by.
    pub end_door: u8,
    /// What the mission shows and tells, for the recap card: from the
    /// game's own dialogue and story texts for these scenes.
    pub recap: &'static [&'static str],
    /// The Fortune Coins the mission's areas hold, in silver (gold = 16),
    /// counted from the game's own object, guard and item sets for those
    /// areas and scenes (`docs/OCTAVIANUS_SKIP.md`, coin census).
    pub coins: u16,
}

impl Mission {
    pub fn end(&self) -> Place {
        self.stops[self.stops.len() - 1]
    }
}

/// The missions, in story order. See `docs/OCTAVIANUS_SKIP.md` for how
/// each was found and checked. Octavianus is only ever chosen by an
/// event's `PLAYER_CHANGE` with an id 0x10..0x1f (and by area 0x70's
/// code on the way to the 0x20 one); these are all of them.
pub static MISSIONS: &[Mission] = &[
    Mission {
        id: "caesars-funeral",
        title: "Caesar's Funeral",
        start: at(0x050, 6),
        entry: &[],
        stops: &[at(0x0e8, 1)],
        end_door: 0,
        recap: &[
            "At Caesar's funeral in the Foro Romano, Cicero, the head of the Senate, names Agrippa's father Vipsanius as the assassin. Vipsanius cries out that he is innocent.",
            "Antonius is proclaimed Caesar's successor, as Caesar's will is said to wish.",
            "A Senator tells Octavianus he saw Vipsanius with Caesar's blood on his hands. The Senate will decide Vipsanius' fate the next day.",
            "Old Pansa, once Caesar's most trusted agent, owes his life to Octavianus' family. He offers to teach Octavianus the art of stealth and help him find the truth.",
        ],
        coins: 0,
    },
    Mission {
        id: "senate-meeting-hall",
        title: "The Senate Meeting",
        start: at(0x056, 4),
        entry: &[at(0x020, 0)],
        stops: &[at(0x0e5, 1)],
        end_door: 0,
        recap: &[
            "Wearing a borrowed Senator's toga, Octavianus slips into the Senate House while the meeting is under way.",
            "In the evidence room he finds a copy of a letter that warned Caesar of people in the Senate who wished him harm.",
            "The Senate sends Vipsanius to the prison at Syracuse to await execution.",
            "Maecenas, Antonius' secretary, proposes gladiatorial games across the provinces. The champion will become Vipsanius' executioner. Antonius approves.",
            "The Senate also agrees to the public execution of Vipsania, Agrippa's mother.",
        ],
        coins: 40,
    },
    Mission {
        id: "syracuse-prison",
        title: "Syracuse Prison",
        start: at(0x040, 0),
        entry: &[],
        stops: &[at(0x043, 3)],
        end_door: 0,
        recap: &[
            "Agrippa could not save his mother. She was put to death by Decius, a man known for his cruelty.",
            "A woman named Claudia comes to their aid and shows them the road to Syracuse prison.",
            "Octavianus goes in first, disguised as a guard, to clear a safe way. Together the two friends reach Vipsanius.",
            "Vipsanius swears he did not kill Caesar. He was there when Caesar died, and Caesar's last words were \"Et tu, Brute?\"",
            "The guards raise the alarm. Vipsanius stays behind so they can escape, and begs Agrippa to uncover the truth.",
        ],
        coins: 24,
    },
    Mission {
        id: "follow-cicero",
        title: "Following Cicero",
        start: at(0x020, 2),
        entry: &[],
        stops: &[at(0x0ef, 2)],
        end_door: 0,
        recap: &[
            "Pansa points out that Cicero, the head of the Senate, has a protege named Marcus Brutus.",
            "Octavianus tails Cicero through the Senate. He hears that Vipsanius' execution has been delayed by the games, and that Cicero wants a list of everyone protesting it.",
            "Cicero meets Marcus Brutus in secret. Marcus says he is glad Caesar is gone, and Cicero scolds him for slipping off to the taverns every night.",
            "Octavianus decides to follow Marcus to his tavern.",
        ],
        coins: 18,
    },
    Mission {
        id: "the-tavern",
        title: "The Tavern",
        start: at(0x023, 1),
        entry: &[],
        stops: &[at(0x024, 3), at(0x024, 4)],
        end_door: 0,
        recap: &[
            "Octavianus follows Marcus Brutus to his nightly drinking hole and gets inside.",
            "Marcus meets his friend Cassius, another official of the law. Their talk reveals details of the plot to kill Caesar.",
            "Cassius warns that many Senators believe Vipsanius is innocent and the truth will come out. He tells Marcus he must take responsibility. Marcus refuses.",
            "Octavianus follows them both into the quiet streets of the Roman night. Soon after, Cassius is murdered and his body disappears.",
        ],
        coins: 34,
    },
    Mission {
        id: "tail-maecenas",
        title: "Tailing Maecenas",
        start: at(0x064, 2),
        entry: &[at(0x020, 5)],
        stops: &[at(0x0b5, 1)],
        end_door: 0,
        recap: &[
            "Octavianus believes Maecenas knows something about Cassius' murder, and tails him from the square across Rome.",
            "The trail leads to Antonius' estate. The house once belonged to Pompeius, Caesar's sworn enemy; Antonius took it, though Caesar had ordered it returned to Pompeius' heirs.",
            "Octavianus slips inside the estate.",
        ],
        coins: 0,
    },
    Mission {
        id: "follow-maecenas",
        title: "Inside Antonius' Estate",
        start: at(0x0b5, 3),
        entry: &[at(0x0b5, 2), at(0x0b5, 4)],
        stops: &[at(0x0b5, 11)],
        end_door: 0,
        recap: &[
            "Searching the estate in disguise, Octavianus overhears one of Maecenas' men report that \"it\" now lies at the bottom of the Tiber.",
            "Antonius' treasurer complains that the games are draining Caesar's fortune. Maecenas says he only follows Antonius' orders.",
            "A Valcross commander, shamed because Agrippa killed one of his men, gets Antonius to put Agrippa in the coming chariot race.",
            "Maecenas sees through Octavianus' disguise. Asked why he hid Cassius' body and whether Marcus is the killer, he denies everything, says the news would only harm the games, and warns Octavianus to stop prying.",
        ],
        coins: 67,
    },
    Mission {
        id: "senate-offices",
        title: "Into the Senate House",
        start: at(0x065, 2),
        entry: &[at(0x020, 7)],
        stops: &[at(0x0e2, 1)],
        end_door: 0,
        recap: &[
            "Rome is in turmoil. Crowds demand the 300 sesterces Caesar left each citizen, and Senators are being murdered one after another.",
            "A list of suspected conspirators is posted all over the city with Marcus' name at the top, and Cicero is now confined in the Senate Offices.",
            "Octavianus gets past the guards and into the Senate House.",
        ],
        coins: 21,
    },
    // Started by the result of an arena fight (`STAGE_TBL` return flag 2:
    // `classRESULT_TASK::task_exit` switches to Octavianus), so found only
    // by where play begins.
    Mission {
        id: "senate-offices-2",
        title: "Cicero's Last Words",
        start: NONE,
        entry: &[at(0x0e7, 0)],
        stops: &[at(0x0e7, 1), at(0x0e7, 2)],
        end_door: 0,
        recap: &[
            "Disguised as a maid, Octavianus searches the Senate Offices, where Cicero is held as bait to draw out Marcus, who is still on the run.",
            "He finds Cicero mortally wounded. With his last breath Cicero says Vipsanius did not kill Caesar: it was \"them\", a \"congregation\". Marcus is one of them, yet innocent.",
            "His last words are \"Another Brutus...\"",
            "Octavianus is found beside the body, and is now wanted for Cicero's murder.",
        ],
        coins: 19,
    },
    Mission {
        id: "temple-square",
        title: "The Temple",
        start: at(0x090, 0),
        entry: &[],
        stops: &[at(0x091, 0), at(0x091, 2), at(0x091, 3)],
        end_door: 0,
        recap: &[
            "Octavianus goes to the temple outside Rome to meet Marcus Brutus.",
            "He warns Marcus that the real killer is silencing everyone who knows the truth: Cassius, then Cicero, who blamed Vipsanius to protect Marcus. Marcus is next. Marcus will not say who \"the other Brutus\" is.",
            "Octavianus tells Maecenas that a group of assassins killed Caesar and Vipsanius must be freed. Maecenas only cares that the games run smoothly, but will propose Vipsanius' release to Antonius if Octavianus brings proof.",
        ],
        coins: 6,
    },
    Mission {
        id: "decius-whereabouts",
        title: "Decius' Whereabouts",
        start: at(0x020, 9),
        entry: &[at(0x020, 10)],
        stops: &[at(0x0b7, 5)],
        end_door: 0,
        recap: &[
            "Rumour says Caesar's belongings, perhaps a journal that names his killers, are kept in Antonius' residence.",
            "Beneath the residence Octavianus finds Caesar's letter: the other Brutus is Decius.",
            "A servant tells him General Decius has just left for the temple outside the city.",
        ],
        coins: 40,
    },
    Mission {
        id: "marcus-last-moments",
        title: "Marcus' Last Moments",
        start: NONE,
        entry: &[at(0x093, 1)],
        stops: &[at(0x093, 2), at(0x093, 4), at(0x094, 2), at(0x094, 3)],
        end_door: 0,
        recap: &[
            "On the way to the temple, the pirate Sextus attacks, swearing revenge in Pompeius' name. Claudia stops him: Sextus is her brother.",
            "At the temple Octavianus finds Marcus dying. Marcus confirms the other Brutus is Decius Brutus, who used the Senators' hatred of Caesar's rule to build the conspiracy, only to seize power for himself.",
            "Marcus confesses he was Caesar's unacknowledged son. He joined the conspirators out of hurt, but could not kill his father.",
            "When Octavianus brings the evidence to Maecenas, Maecenas has him arrested so he cannot disrupt the games.",
        ],
        coins: 0,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// The mission's opening event ran: redirect at the next chance.
    Started(usize),
    /// Keep-cutscenes: counting frames of Octavianus control before the
    /// jump to stop `k`.
    InMission(usize, usize, u32),
    /// Sent to stop `k`; waiting for its event to run.
    Redirected(usize, usize),
}

/// Shared between the hook and the host.
#[derive(Debug)]
pub struct Ctl {
    state: State,
    /// Set when a skipped mission is over and the next area starts: the
    /// host shows its recap card (pausing the game) and
    /// takes it.
    pub recap: Option<&'static Mission>,
    /// Log lines for the host / headless runner.
    pub notes: Vec<String>,
    /// A stop's event is running: guard its sub-script calls.
    guard: bool,
    /// The skipped mission whose closing event ran: its recap is shown
    /// once the next area starts (after the closing cutscene and save).
    done: Option<&'static Mission>,
}

impl Default for Ctl {
    fn default() -> Self {
        Ctl { state: State::Idle, recap: None, notes: Vec::new(), guard: false, done: None }
    }
}

pub type Handle = Arc<Mutex<Ctl>>;

fn is_octavianus(id: u8) -> bool {
    id >> 4 == 1
}

/// The scenario number an event at `p` raises the counter to, capped
/// below its `scenario_next`: `classGAME_TASK::task_init` passes over a
/// scene whose `scenario_next` the counter has reached (seen already).
fn scenario_for(g: &mut dyn sor_sim::guest::Guest, p: Place) -> Option<i16> {
    for k in 0..512u32 {
        let row = EVENT_PRC_TBL + k * 8;
        let area = g.read_u16(row) as i16;
        if area < 0 {
            return None;
        }
        if area as u16 == p.area {
            let tbl = g.read_u32(row + 4);
            if tbl == 0 || p.scene < 0 {
                return None;
            }
            let e = tbl + p.scene as u32 * 12;
            let scen = g.read_u16(e + 4) as i16;
            let next = g.read_u16(e + 6) as i16;
            return Some(if next >= 0 { scen.min(next - 1) } else { scen });
        }
    }
    None
}

/// Before loading the area of the event at `to`: raise the scenario
/// counter to that event's number, as the mission's own events would have
/// on the way, so the area loads the data that event needs.
fn advance_scenario(g: &mut dyn sor_sim::guest::Guest, to: Place) {
    if let Some(n) = scenario_for(g, to) {
        if n > g.read_u16(SCENARIO) as i16 {
            g.write_u16(SCENARIO, n as u16);
        }
    }
}

struct Hook {
    ctl: Handle,
}

impl Hook {
    fn here(cx: &mut HookCx<'_>) -> Place {
        let g = cx.guest();
        at(g.read_u16(AREA_NO), g.read_u16(SCENE_NO) as i16)
    }
}

impl CallHook for Hook {
    fn name(&self) -> &str {
        "octavianus skip"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![EV_SCHEDULER_INIT, GAME_TASK_INIT, GAME_CLEAR_CHECK, EV_SCRIPT_CALL]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let mode = mode();
        if mode == Mode::Play {
            return;
        }
        let Ok(mut c) = self.ctl.lock() else { return };
        match call.addr {
            EV_SCRIPT_CALL => {
                if !c.guard {
                    return;
                }
                let ev = call.int.first().copied().unwrap_or(0) as u32;
                let g = cx.guest();
                let p = g.read_u32(ev.wrapping_add(EV_PROC));
                let id = u32::from(g.read_u8(p.wrapping_add(1)));
                if g.read_u32(SCRIPT_COUNT) <= id {
                    g.write_u32(ev.wrapping_add(EV_PROC), p.wrapping_add(2));
                    call.ret = Some((1, sor_ps2::Ps2F32::ZERO));
                    c.notes.push(format!("[octavian] sub-script {id} not loaded here: passed over\n"));
                }
            }
            GAME_TASK_INIT => {
                c.guard = false;
                if let Some(m) = c.done.take() {
                    if recap_on() {
                        c.recap = Some(m);
                    }
                }
                // The scene this area starts at: its saved progress, which
                // task_init is about to copy into Scene_no.
                let here = {
                    let g = cx.guest();
                    let area = g.read_u16(AREA_NO);
                    let (v, _) = g.call(GET_SCENE_NO, &[u64::from(SAVEDATA), u64::from(area)], &[]);
                    at(area, v as u16 as i16)
                };
                let pl = cx.guest().read_u8(PL_ID);
                // A loaded save that resumes at a mission's first scene.
                if c.state == State::Idle && is_octavianus(pl) {
                    if let Some(i) = MISSIONS.iter().position(|m| m.entry.contains(&here)) {
                        c.notes.push(format!("[octavian] {} resumed at {:03x}/{}\n", MISSIONS[i].id, here.area, here.scene));
                        c.state = State::Started(i);
                    }
                }
                // Arriving by the keep-cutscenes jump: the jump carries
                // the scene of the area left, so set the stop's scene.
                if let State::Redirected(i, k) = c.state {
                    let to = MISSIONS[i].stops[k];
                    if here.area == to.area && here.scene != to.scene {
                        let g = cx.guest();
                        g.write_u16(SCENE_NO, to.scene as u16);
                        g.call(SET_SCENE_NO, &[u64::from(SAVEDATA), u64::from(to.area), to.scene as u16 as u64], &[]);
                    }
                    return;
                }
                let State::Started(i) = c.state else { return };
                let m = &MISSIONS[i];
                if mode == Mode::Skip {
                    // Load the closing event's area instead of the mission.
                    let end = m.end();
                    let g = cx.guest();
                    advance_scenario(g, end);
                    g.write_u16(AREA_NO, end.area);
                    g.write_u8(DOOR_NO, m.end_door);
                    g.write_u16(SCENE_NO, end.scene as u16);
                    g.call(SET_SCENE_NO, &[u64::from(SAVEDATA), u64::from(end.area), end.scene as u16 as u64], &[]);
                    c.notes.push(format!("[octavian] {} skipped: loading {:03x}/{} instead of {:03x}/{}\n", m.id, end.area, end.scene, here.area, here.scene));
                    c.state = State::Redirected(i, m.stops.len() - 1);
                } else {
                    c.state = State::InMission(i, 0, 0);
                }
            }
            GAME_CLEAR_CHECK => {
                let State::InMission(i, k, n) = c.state else { return };
                let g = cx.guest();
                let flags = g.read_u32(AREA_FLAGS);
                let pl = g.read_u8(PL_ID);
                if flags & (EVENT_RUNNING | ANY_REQ) != 0 || !is_octavianus(pl) {
                    c.state = State::InMission(i, k, 0);
                    return;
                }
                if n + 1 < CONTROL_FRAMES {
                    c.state = State::InMission(i, k, n + 1);
                    return;
                }
                // Octavianus can move: take the door jump an event would.
                let m = &MISSIONS[i];
                let to = m.stops[k];
                advance_scenario(g, to);
                let area = g.read_u16(AREA_NO);
                if area == to.area {
                    // The jump stores Scene_no as this area's progress.
                    g.write_u16(SCENE_NO, to.scene as u16);
                } else {
                    g.call(SET_SCENE_NO, &[u64::from(SAVEDATA), u64::from(to.area), to.scene as u16 as u64], &[]);
                }
                g.write_u16(NEXT_AREA, to.area);
                g.write_u8(NEXT_DOOR, m.end_door);
                g.write_u32(AREA_FLAGS, flags | JUMP_REQ);
                c.notes.push(format!("[octavian] {} gameplay skipped: jump to {:03x}/{}\n", m.id, to.area, to.scene));
                c.state = State::Redirected(i, k);
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != EV_SCHEDULER_INIT {
            return;
        }
        let mode = mode();
        if mode == Mode::Play {
            return;
        }
        let Ok(mut c) = self.ctl.lock() else { return };
        let ev = call.int.first().copied().unwrap_or(0) as u32;
        let here = Self::here(cx);
        let g = cx.guest();
        if g.read_u32(ev.wrapping_add(EV_PRC_TOP)) == 0 {
            return;
        }
        let skip = mode == Mode::Skip;
        let mut cut = false;
        let pending = match c.state {
            State::Redirected(i, k) | State::InMission(i, k, _) => Some((i, k)),
            _ => None,
        };
        // A stop's event runs (sent there, or reached by the game itself).
        let reached = pending.and_then(|(i, k)| MISSIONS[i].stops[k..].iter().position(|&p| p == here).map(|j| (i, k + j)));
        if let Some((i, k)) = reached {
            let m = &MISSIONS[i];
            c.notes.push(format!("[octavian] {} event {:03x}/{} runs\n", m.id, here.area, here.scene));
            if k + 1 == m.stops.len() {
                c.state = State::Idle;
                c.done = Some(m);
                // Before the closing event's checkpoint save, so the save
                // holds them.
                if coins_on() && m.coins > 0 {
                    let had = g.read_u32(OCT_GOLD) as i32;
                    let now = had.saturating_add(i32::from(m.coins)).min(GOLD_CAP).max(had);
                    g.write_u32(OCT_GOLD, now as u32);
                    c.notes.push(format!("[octavian] {} Fortune Coins: {had} + {} = {now}\n", m.id, m.coins));
                }
            } else {
                c.state = State::InMission(i, k + 1, 0);
            }
            c.guard = true;
            cut = skip;
        } else if let Some(i) = MISSIONS.iter().position(|m| m.start == here) {
            c.notes.push(format!("[octavian] {} opening event at {:03x}/{}\n", MISSIONS[i].id, here.area, here.scene));
            c.state = State::Started(i);
            cut = skip;
        }
        if cut {
            let f = g.read_u32(ev.wrapping_add(EV_FLAGS));
            g.write_u32(ev.wrapping_add(EV_FLAGS), f | EV_SKIP);
        }
    }
}

/// Adds the hook. It does nothing while [`mode`] is [`Mode::Play`] (the
/// default): the original game, bit for bit.
pub fn install(m: &mut crate::Machine) -> Handle {
    let ctl: Handle = Arc::new(Mutex::new(Ctl::default()));
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(Hook { ctl: Arc::clone(&ctl) }));
    ctl
}
