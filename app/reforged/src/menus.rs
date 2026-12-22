//! Mouse in menus: point at an item to highlight it, click to choose it.
//!
//! Two ways to find the menu on screen and its cursor:
//!
//! - The title menu steps its cursor only when a key is pressed, so its
//!   task (`classTITLE_TASK::move_main`) is watched instead: when it is in
//!   its menu state, the cursor is `mCursor` in the task, and a hover writes
//!   it directly, as the game's own up/down step would.
//! - Other menus (pause, language, options) step their cursor every frame
//!   through `classPAD::input_data`; `sor-machine` reports each call and
//!   takes a cursor from us in place of the helper's result.
//!
//! - The game's own screens that keep their cursor in their task (the
//!   difficulty select, the Options pages, the pause menu, the game-over
//!   retry screen) are found by their main function running; their cursor
//!   byte is read and written directly (see [`Kind`]).
//!
//! A click sets the cursor and presses Cross, the game's own confirm (on
//! an Options value row, a click on the value's left or right half steps
//! it with Left or Right). Menus with no item positions listed here still
//! take a left click as Cross, and the wheel moves their cursor through
//! the d-pad.

use sor_machine::{Machine, MenuCall};

/// `classTITLE_TASK::move_main`.
const TITLE_MAIN: u32 = 0x0013_e950;
/// `classPALSELECT_TASK::task_move` (language select).
const LANGUAGE: u32 = 0x0032_ba00;

/// `classCONFIG::main` (the Options screen, from the title or pause menu).
const OPTIONS: u32 = 0x002f_b440;
/// `classPAUSE_MENU::main`.
const PAUSE_MAIN: u32 = 0x0034_9390;

/// `classMESSAGE::selcursor_disp`: draws a message window's choice
/// cursor, every frame a choice is open.
const CHOICE_CURSOR: u32 = 0x0021_5fb0;

/// `classGAMEOVER_TASK::move_main` (the retry screen).
const GAMEOVER: u32 = 0x002f_6210;

/// Menus that step their cursor through `input_data` every frame. While
/// one is up, clicks go to the menu and do not capture the mouse.
const MENU_CALLERS: &[u32] = &[
    LANGUAGE,
    0x0032_b600, // classPALSELECT_TASK::move_freq_select (50/60 Hz)
];

/// A game screen whose cursor lives in its task object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The title's difficulty select (`classTITLE_TASK`, mRno2 5):
    /// cursor `mCursor_pos` (+0x22), `mDifficulty_num` (+0x24) items.
    Difficulty,
    /// The Options list (`classCONFIG`, mSub_rno1 1): `mSel_category`
    /// (+0x8) of `mCategory_num` (+0xa).
    OptionsMain,
    /// An Options page (mSub_rno1 2): `mSel_id` (+0x9) of `mId_num`
    /// (+0xb); `mSel_category` says which page.
    OptionsPage,
    /// The pause menu (`classPAUSE_MENU`): `mSelect_no` (+0x5) of
    /// `mMenu_num` (+0x6).
    Pause,
    /// The retry screen (`classGAMEOVER_TASK`, mRno1 5): `mCursor` (+0xc),
    /// two items.
    GameOver,
    /// A choice in a message window (Yes / No and the like,
    /// `classMESSAGE`): `mNow_select_no` (+0x4f05) of `mSelect_num`
    /// (+0x4f04), each with its box in `mSel_info` (+0x4e7c).
    Choice,
}

impl Kind {
    /// Address of the cursor byte.
    fn cursor(self, this: u32) -> u32 {
        this.wrapping_add(match self {
            Kind::Difficulty => 0x22,
            Kind::OptionsMain => 0x8,
            Kind::OptionsPage => 0x9,
            Kind::Pause => 0x5,
            Kind::GameOver => 0xc,
            Kind::Choice => 0x4f05,
        })
    }

    fn count(self, m: &mut Machine, this: u32) -> i32 {
        let at = |m: &mut Machine, o: u32| m.ram.rd(this.wrapping_add(o)) as i8 as i32;
        match self {
            Kind::Difficulty => at(m, 0x24),
            Kind::OptionsMain => at(m, 0xa),
            Kind::OptionsPage => at(m, 0xb),
            Kind::Pause => m.ram.rd(this.wrapping_add(6)) as i32,
            Kind::GameOver => 2,
            Kind::Choice => m.ram.rd(this.wrapping_add(0x4f04)).min(8) as i32,
        }
    }

    /// Where the items are, for `n` of them (`None`: not measured).
    fn layout(self, m: &mut Machine, this: u32, n: i32) -> Option<Layout> {
        if self != Kind::Choice {
            return self.layout_fixed(n);
        }
        let (x, y) = (|v: f32| v / 512.0, |v: f32| v / 448.0);
        // MESS_SEL_INFO: pos_x, pos_y, end_x, end_y (i16) at +4, in the
        // message window's 512 x 448 screen.
        let mut b = [[0f32; 4]; 8];
        let rd16 = |m: &mut Machine, a: u32| (m.ram.rd(a) as u16 | (m.ram.rd(a.wrapping_add(1)) as u16) << 8) as i16 as f32;
        for (i, r) in b.iter_mut().enumerate().take(n.clamp(0, 8) as usize) {
            let e = this.wrapping_add(0x4e7c + 0x10 * i as u32);
            let (x0, y0) = (rd16(m, e.wrapping_add(4)), rd16(m, e.wrapping_add(6)));
            let (x1, y1) = (rd16(m, e.wrapping_add(8)), rd16(m, e.wrapping_add(10)));
            // A little slack at the sides (measured on a capture: the
            // boxes hug the text, and a choice's lines touch).
            *r = [x(x0.min(x1) - 8.0), y(y0.min(y1)), x(x0.max(x1) + 8.0), y(y0.max(y1))];
        }
        Some(Layout::Boxes(b))
    }

    /// The layouts that do not depend on game memory.
    fn layout_fixed(self, n: i32) -> Option<Layout> {
        // The game places these in a 512 x 448 screen; the picture is
        // 512 x 224 lines doubled, so y / 448 and x / 512.
        let (x, y) = (|v: f32| v / 512.0, |v: f32| v / 448.0);
        Some(match self {
            // Measured on a capture: Normal at line 175.5, Hard at 184
            // (of 224), centred.
            Kind::Difficulty => Layout::Column { y0: 175.5 / 224.0, step: 8.5 / 224.0, x0: 0.36, x1: 0.64 },
            // `select_trans`: bars at 118 + 28i, 24 high, x 118..394.
            Kind::OptionsMain => Layout::Column { y0: y(130.0), step: y(28.0), x0: x(112.0), x1: x(400.0) },
            // `category_trans`: same rows, full width.
            Kind::OptionsPage => Layout::Column { y0: y(130.0), step: y(28.0), x0: x(70.0), x1: x(440.0) },
            // `menu_trans`: items at 230 - 15n + 30i, centred.
            Kind::Pause => Layout::Column { y0: y(230.0 - 15.0 * n as f32), step: y(30.0), x0: 0.3, x1: 0.7 },
            // Measured on a capture (of 224 lines): CONTINUE at 117..124,
            // x 381..484; QUIT at 147..160, x 431..485; right-aligned.
            Kind::GameOver => {
                let z = [0.0; 4];
                let (xr, l) = (|v: f32| v / 512.0, |v: f32| v / 224.0);
                Layout::Boxes([
                    [xr(370.0), l(108.0), xr(496.0), l(135.0)],
                    [xr(370.0), l(140.0), xr(496.0), l(166.0)],
                    z, z, z, z, z, z,
                ])
            }
            Kind::Choice => return None,
        })
    }
}

/// On an Options page, the value column (from the label's end) and the
/// middle between its left and right arrows, as picture shares.
const VALUE_X0: f32 = 0.47;
const VALUE_MID: f32 = 0.70;

/// Ticks a menu stays "up" after it was last seen.
const LINGER: u64 = 10;

/// Where a menu's items are, in the game picture (0..1 each way; the
/// picture is the PS2 display, so this holds at any window size).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Layout {
    /// Items stacked top to bottom: first centre y, step, x band.
    Column { y0: f32, step: f32, x0: f32, x1: f32 },
    /// Items left to right: first centre x, step, half width, y band.
    Row { x0: f32, step: f32, half: f32, y0: f32, y1: f32 },
    /// Each item's own box (x0, y0, x1, y1); unused entries are empty.
    Boxes([[f32; 4]; 8]),
}

impl Layout {
    /// The item under `p`, counted from 0.
    fn hit(&self, p: (f32, f32), n: i32) -> Option<i32> {
        let (x, y) = p;
        match *self {
            Layout::Column { y0, step, x0, x1 } => {
                if x < x0 || x > x1 {
                    return None;
                }
                let i = ((y - y0) / step).round() as i32;
                ((0..n).contains(&i) && (y - (y0 + i as f32 * step)).abs() <= step * 0.6)
                    .then_some(i)
            }
            Layout::Row { x0, step, half, y0, y1 } => {
                if y < y0 || y > y1 {
                    return None;
                }
                let i = ((x - x0) / step).round() as i32;
                ((0..n).contains(&i) && (x - (x0 + i as f32 * step)).abs() <= half).then_some(i)
            }
            // Boxes may overlap a little (a choice's lines do): the one
            // whose middle is nearest wins.
            Layout::Boxes(b) => b
                .iter()
                .take(n.clamp(0, 8) as usize)
                .enumerate()
                .filter(|(_, r)| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3])
                .min_by(|a, b| {
                    let d = |r: &[f32; 4]| (y - (r[1] + r[3]) / 2.0).abs() + (x - (r[0] + r[2]) / 2.0).abs() * 0.01;
                    d(a.1).total_cmp(&d(b.1))
                })
                .map(|(i, _)| i as i32),
        }
    }
}

/// New Game / Load Game / Secrets of Rome / Options, centred under the
/// logo (measured on a captured title frame).
const TITLE_LAYOUT: Layout = Layout::Column {
    y0: 340.0 / 480.0,
    step: 20.0 / 480.0,
    x0: 0.30,
    x1: 0.70,
};

/// The menu on screen this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Menu {
    /// The title menu: its task's address.
    Title { this: u32 },
    /// A menu seen through `input_data`.
    Probe(MenuCall),
    /// A game screen with its cursor in its task object.
    Task { kind: Kind, this: u32 },
}

impl Menu {
    /// Cursor, first and last item.
    fn range(&self, m: &mut Machine) -> (i32, i32, i32) {
        match *self {
            Menu::Title { this } => {
                let n = m.ram.rd(this.wrapping_add(0x26)) as i8 as i32;
                (m.ram.rd(this.wrapping_add(0x22)) as i8 as i32, 0, n - 1)
            }
            Menu::Probe(c) => (c.cursor, c.min, c.max),
            Menu::Task { kind, this } => {
                let n = kind.count(m, this);
                (m.ram.rd(kind.cursor(this)) as i8 as i32, 0, n - 1)
            }
        }
    }

    fn layout(&self, m: &mut Machine, n: i32) -> Option<Layout> {
        match *self {
            Menu::Task { kind, this } => kind.layout(m, this, n),
            Menu::Title { .. } => Some(TITLE_LAYOUT),
            // Five flags with their names below.
            Menu::Probe(c) if c.caller == LANGUAGE && c.max - c.min == 4 => Some(Layout::Row {
                x0: 110.0 / 640.0,
                step: 105.0 / 640.0,
                half: 48.0 / 640.0,
                y0: 155.0 / 480.0,
                y1: 260.0 / 480.0,
            }),
            Menu::Probe(_) => None,
        }
    }
}

#[derive(Default)]
pub struct MenuMouse {
    /// Pointer in the game picture (0..1), when it is over the window.
    pub pos: Option<(f32, f32)>,
    moved: bool,
    clicked: bool,
    /// The menu seen last and the tick it was seen.
    menu: Option<(Menu, u64)>,
    /// Ticks left to hold Cross for a click.
    confirm: u8,
    /// Ticks to wait before pressing Cross.
    confirm_delay: u8,
    /// What a click presses: Cross, or Left / Right on a value.
    confirm_button: u16,
    /// Ticks the Options and pause screens' main functions last ran.
    options_seen: Option<u64>,
    pause_seen: Option<u64>,
    /// Item under the pointer last tick, for logging changes.
    last_item: Option<i32>,
    /// The PC difficulty list (`crate::difficulty`) is drawn over the
    /// game's difficulty select: the pointer goes to it, not to the game's
    /// rows. `overlay_input` is this tick's (moved, clicked) for it.
    pub difficulty_overlay: bool,
    pub overlay_input: (bool, bool),
    /// Online co-op: the pointer does not move the game's cursors (what
    /// one PC alone writes would make the two games drift apart).
    pub online: bool,
    /// The PC save list (`crate::save_browser`) is up over the title: the
    /// pointer goes to it.
    pub browser_overlay: bool,
    /// The PC title screen's rows (first row's middle, step; shares of
    /// the window height), in place of the game's title and difficulty
    /// layouts.
    pub title_rows: Option<(f32, f32)>,
    /// The PC pause menu's rows (`crate::pause_screen`; shares of the menu
    /// picture), in place of the game's layout.
    pub pause_rows: Option<crate::pause_screen::Rows>,
    /// The pause menu shows one of its screens (Memo, Stats, Profile,
    /// Salvo List, Map), not its list.
    pause_screen: bool,
    /// Leave the game's Options screen (its list's OK) as soon as its
    /// list is up: the PC settings were shown in its place.
    leave_options: bool,
    /// Resume the game from the pause menu (its Continue row) as soon as
    /// the list is up.
    resume_pause: bool,
}

impl MenuMouse {
    /// A choice in a message window is up (Yes / No and the like).
    pub fn choice_up(&self, tick: u64) -> bool {
        self.menu.is_some_and(|(m, t)| matches!(m, Menu::Task { kind: Kind::Choice, .. }) && tick.saturating_sub(t) <= LINGER)
    }

    /// True while a menu is up: clicks go to it, not to the pad bindings.
    pub fn active(&self, tick: u64) -> bool {
        self.menu.is_some_and(|(_, t)| tick.saturating_sub(t) <= LINGER)
    }

    /// True while the game's own Options screen (`classCONFIG::main`) is
    /// up; the PC settings pages join it there.
    pub fn options_active(&self, tick: u64) -> bool {
        self.options_seen.is_some_and(|t| tick.saturating_sub(t) <= LINGER)
    }

    /// True while the game's pause menu (`classPAUSE_MENU::main`) is up and
    /// its Options page is not.
    pub fn pause_active(&self, tick: u64) -> bool {
        !self.options_active(tick) && self.pause_seen.is_some_and(|t| tick.saturating_sub(t) <= LINGER)
    }

    /// True while one of the pause menu's own screens (Memo, Stats,
    /// Profile, Salvo List, Map) is open in place of its list.
    pub fn pause_screen_open(&self, tick: u64) -> bool {
        self.pause_screen && self.pause_active(tick)
    }

    /// True while the cursor of the title menu or the pause menu is on
    /// its Options row, waiting for a choice: confirming there would start
    /// the game's Options screen.
    pub fn on_options_row(&self, m: &mut Machine, tick: u64) -> bool {
        if !self.active(tick) {
            return false;
        }
        match self.menu {
            // classTITLE_TASK: mRno0..2 = 1, 1, 2 on the main list;
            // mMenu_tbl (+0x28) by mCursor (+0x22); 3 = Options.
            Some((Menu::Title { this }, _)) => {
                let mut r = |o: u32| m.ram.rd(this.wrapping_add(o));
                (r(0), r(1), r(2)) == (1, 1, 2) && {
                    let cur = r(0x22) as i8;
                    (0..8).contains(&cur) && r(0x28 + cur as u32) == 3
                }
            }
            // classPAUSE_MENU: mSub_rno0/1 = 1, 0 on the list; the row's
            // _PAUSE_MENU_TBL (mpMenu_tbl +0x10, 4 bytes each) menu_id 2 =
            // Options.
            Some((Menu::Task { kind: Kind::Pause, this }, _)) => {
                let r = |m: &mut Machine, o: u32| m.ram.rd(this.wrapping_add(o));
                if (r(m, 0), r(m, 1)) != (1, 0) {
                    return false;
                }
                let sel = r(m, 5) as u32;
                let tbl = (0..4).fold(0u32, |a, i| a | (r(m, 0x10 + i) as u32) << (8 * i));
                tbl != 0 && m.ram.rd(tbl.wrapping_add(4 * sel)) == 2
            }
            _ => false,
        }
    }

    /// Drops a pending click-confirm (it was taken by the PC settings).
    pub fn cancel_confirm(&mut self) {
        self.confirm = 0;
        self.confirm_delay = 0;
    }

    /// True while the title menu is up (`SOR_OPTIONS_TEST`).
    pub fn title_up(&self, tick: u64) -> bool {
        self.active(tick) && matches!(self.menu, Some((Menu::Title { .. }, _)))
    }

    /// The menu taking input with its cursor, first and last row (play
    /// test).
    pub fn test_cursor(&self, m: &mut Machine, tick: u64) -> Option<(String, i32, i32, i32)> {
        if !self.active(tick) {
            return None;
        }
        let (menu, _) = self.menu?;
        let (c, a, b) = menu.range(m);
        Some((format!("{menu:?}"), c, a, b))
    }

    /// The menu taking input, for test logs.
    pub fn describe(&self) -> String {
        format!("{:?}", self.menu.map(|m| m.0))
    }

    /// True while the game's Options list (not one of its pages) is up and
    /// taking input.
    pub fn options_list_up(&self, tick: u64) -> bool {
        self.active(tick) && matches!(self.menu, Some((Menu::Task { kind: Kind::OptionsMain, .. }, _)))
    }

    /// Resumes the game from its pause menu: picks Continue as soon as
    /// the list is up.
    pub fn resume_pause(&mut self) {
        self.resume_pause = true;
    }

    /// Closes the game's Options screen: picks its OK as soon as its list
    /// is up.
    pub fn leave_options(&mut self) {
        self.leave_options = true;
    }

    pub fn moved_to(&mut self, p: Option<(f32, f32)>) {
        if p != self.pos {
            self.moved = true;
        }
        self.pos = p;
    }

    pub fn click(&mut self) {
        self.clicked = true;
        self.moved = true;
    }

    /// Before a frame: moves the cursor to the item under the pointer.
    /// Returns pad buttons to add this tick (Cross for a click).
    pub fn before_frame(&mut self, m: &mut Machine, tick: u64) -> u16 {
        for f in [TITLE_MAIN, OPTIONS, PAUSE_MAIN, GAMEOVER, CHOICE_CURSOR] {
            if !m.menu.watch.contains(&f) {
                m.menu.watch.push(f);
            }
        }
        m.menu.calls.clear();
        m.menu.seen = None;
        m.menu.set = None;
        let mut buttons = 0;
        if self.confirm_delay > 0 {
            self.confirm_delay -= 1;
        } else if self.confirm > 0 {
            self.confirm -= 1;
            buttons |= self.confirm_button;
        }
        let (moved, clicked) = (self.moved, self.clicked);
        self.moved = false;
        self.clicked = false;
        self.overlay_input = (false, false);
        if self.browser_overlay {
            self.overlay_input = (moved, clicked);
            return buttons;
        }
        if !self.active(tick) || self.online {
            return buttons;
        }
        let Some((menu, _)) = self.menu else { return buttons };
        if let (true, Menu::Task { kind: Kind::OptionsMain, this }) = (self.leave_options, menu) {
            // OK is the list's last row.
            let n = Kind::OptionsMain.count(m, this);
            if n > 0 {
                m.ram.wr(Kind::OptionsMain.cursor(this), (n - 1) as i8 as u8);
                self.confirm_delay = 0;
                self.confirm = 2;
                self.confirm_button = crate::input::btn::CROSS;
                println!("reforged: leaving the game's Options screen (PC settings shown instead)");
            }
            self.leave_options = false;
            return buttons;
        }
        if let (true, Menu::Task { kind: Kind::Pause, this }) = (self.resume_pause, menu) {
            // classPAUSE_MENU on its list (mSub_rno0/1 = 1, 0): the row whose
            // _PAUSE_MENU_TBL menu_id is 0 (Continue).
            if (m.ram.rd(this), m.ram.rd(this.wrapping_add(1))) == (1, 0) {
                let tbl = (0..4).fold(0u32, |a, i| a | (m.ram.rd(this.wrapping_add(0x10 + i)) as u32) << (8 * i));
                let n = m.ram.rd(this.wrapping_add(6)) as u32;
                if let Some(row) = (0..n.min(16)).find(|&r| m.ram.rd(tbl.wrapping_add(4 * r)) == 0) {
                    m.ram.wr(this.wrapping_add(5), row as u8);
                    self.confirm_delay = 0;
                    self.confirm = 2;
                    self.confirm_button = crate::input::btn::CROSS;
                    println!("reforged: resuming the game (pause menu Continue)");
                }
                self.resume_pause = false;
            }
            return buttons;
        }
        if self.difficulty_overlay && matches!(menu, Menu::Task { kind: Kind::Difficulty, .. }) {
            self.overlay_input = (moved, clicked);
            return buttons;
        }
        if let Menu::Task { kind: Kind::Pause, this } = menu {
            // The list takes the pointer only while it waits for a choice
            // (mSub_rno0/1 = 1, 0). Once a row is chosen its cursor also
            // says which screen runs: moving it then would switch the game
            // to another screen half way through. On a screen a click is
            // the game's confirm.
            if (m.ram.rd(this), m.ram.rd(this.wrapping_add(1))) != (1, 0) {
                if clicked && self.pause_screen {
                    self.confirm_delay = 0;
                    self.confirm = 2;
                    self.confirm_button = crate::input::btn::CROSS;
                }
                return buttons;
            }
        }
        let (cursor, min, max) = menu.range(m);
        let n = max - min + 1;
        let layout = match (menu, self.title_rows) {
            (Menu::Title { .. } | Menu::Task { kind: Kind::Difficulty, .. }, Some((y0, step))) => {
                Some(Layout::Column { y0, step, x0: 0.25, x1: 0.75 })
            }
            _ => match (menu, self.pause_rows) {
                (Menu::Task { kind: Kind::Pause, .. }, Some(r)) => Some(Layout::Column { y0: r.y0, step: r.step, x0: r.x0, x1: r.x1 }),
                _ => menu.layout(m, n),
            },
        };
        let item = match (layout, self.pos) {
            (Some(l), Some(p)) => l.hit(p, max - min + 1).map(|i| min + i),
            _ => None,
        };
        if item != self.last_item {
            self.last_item = item;
            if let Some(i) = item {
                println!("reforged: pointer on menu item {i} ({menu:?})");
            }
        }
        if let Some(i) = item.filter(|&i| moved && i != cursor) {
            match menu {
                Menu::Title { this } => m.ram.wr(this.wrapping_add(0x22), i as i8 as u8),
                Menu::Probe(c) => m.menu.set = Some(MenuCall { cursor: i, ..c }),
                Menu::Task { kind, this } => m.ram.wr(kind.cursor(this), i as i8 as u8),
            }
        }
        if clicked && (item.is_some() || layout.is_none()) {
            // A probed menu takes the new cursor during this frame, so
            // Cross waits a tick; the others are written already.
            let probed = matches!(menu, Menu::Probe(_));
            self.confirm_delay = u8::from(probed && item.is_some_and(|i| i != cursor));
            self.confirm = 2;
            self.confirm_button = crate::input::btn::CROSS;
            // An Options value row (Subtitles to Violence pages): a click
            // on the value steps it, left half down, right half up.
            if let (Menu::Task { kind: Kind::OptionsPage, this }, Some((x, _))) = (menu, self.pos) {
                let page = m.ram.rd(this.wrapping_add(8)) as i8;
                if (0..=4).contains(&page) && x >= VALUE_X0 {
                    self.confirm_button =
                        if x < VALUE_MID { crate::input::btn::LEFT } else { crate::input::btn::RIGHT };
                }
            }
        }
        buttons
    }

    /// After a frame: notes which menu is up.
    pub fn after_frame(&mut self, m: &mut Machine, tick: u64) {
        // The Options and pause screens are found by their task's main
        // function running (they step their cursor in helpers, so the
        // input_data probe does not name them).
        let was = (self.options_active(tick), self.pause_active(tick));
        if m.menu.calls.iter().any(|c| c.0 == OPTIONS) {
            self.options_seen = Some(tick);
        }
        if m.menu.calls.iter().any(|c| c.0 == PAUSE_MAIN) {
            self.pause_seen = Some(tick);
        }
        let now = (self.options_active(tick), self.pause_active(tick));
        if now != was {
            match now {
                (true, _) => println!("reforged: game Options screen up (PC tabs shown)"),
                (_, true) => println!("reforged: pause menu up (PC tabs shown)"),
                _ => println!("reforged: game menu closed"),
            }
        }
        let last = |m: &Machine, f: u32| m.menu.calls.iter().rev().find(|c| c.0 == f).map(|c| c.1);
        if let Some(this) = last(m, PAUSE_MAIN) {
            // mTrans_flag: 1 draws the list, 2 the chosen row's screen.
            self.pause_screen = m.ram.rd(this.wrapping_add(4)) == 2;
        }
        // A choice in a message window sits over whatever opened it.
        if let Some(this) = last(m, CHOICE_CURSOR) {
            if m.ram.rd(this.wrapping_add(0x4f04)) > 1 {
                self.menu = Some((Menu::Task { kind: Kind::Choice, this }, tick));
                return;
            }
        }
        // The Options screen first: from the pause menu both run.
        if let Some(this) = last(m, OPTIONS) {
            let kind = match m.ram.rd(this.wrapping_add(5)) {
                1 => Some(Kind::OptionsMain),
                2 => Some(Kind::OptionsPage),
                _ => None,
            };
            if let Some(kind) = kind {
                self.menu = Some((Menu::Task { kind, this }, tick));
                return;
            }
        } else if let Some(this) = last(m, PAUSE_MAIN) {
            if m.ram.rd(this.wrapping_add(6)) > 0 {
                self.menu = Some((Menu::Task { kind: Kind::Pause, this }, tick));
                return;
            }
        }
        if let Some(this) = last(m, GAMEOVER) {
            if m.ram.rd(this.wrapping_add(2)) == 5 {
                self.menu = Some((Menu::Task { kind: Kind::GameOver, this }, tick));
                return;
            }
        }
        if let Some(this) = last(m, TITLE_MAIN) {
            // mRno2 == 2 and mRno3 == 1: the menu is up and taking input;
            // mRno2 == 5: the difficulty select.
            let (r2, r3) = (m.ram.rd(this.wrapping_add(2)), m.ram.rd(this.wrapping_add(3)));
            if r2 == 2 && r3 == 1 {
                self.menu = Some((Menu::Title { this }, tick));
                return;
            }
            if r2 == 5 && r3 == 1 {
                self.menu = Some((Menu::Task { kind: Kind::Difficulty, this }, tick));
                return;
            }
        }
        if let Some(c) = m.menu.seen.filter(|c| MENU_CALLERS.contains(&c.caller)) {
            self.menu = Some((Menu::Probe(c), tick));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_hit_their_items() {
        assert_eq!(TITLE_LAYOUT.hit((0.5, 340.0 / 480.0), 4), Some(0));
        assert_eq!(TITLE_LAYOUT.hit((0.5, 399.0 / 480.0), 4), Some(3));
        assert_eq!(TITLE_LAYOUT.hit((0.5, 440.0 / 480.0), 4), None);
        assert_eq!(TITLE_LAYOUT.hit((0.1, 340.0 / 480.0), 4), None);
        let row = Layout::Row { x0: 110.0 / 640.0, step: 105.0 / 640.0, half: 48.0 / 640.0, y0: 0.32, y1: 0.54 };
        assert_eq!(row.hit((530.0 / 640.0, 0.4), 5), Some(4));
        assert_eq!(row.hit((215.0 / 640.0, 0.4), 5), Some(1));
        assert_eq!(row.hit((0.5, 0.9), 5), None);
    }

    #[test]
    fn game_screens_hit_their_rows() {
        // Difficulty: Normal and Hard measured at lines 175.5 and 184.
        let d = Kind::Difficulty.layout_fixed(2).unwrap();
        assert_eq!(d.hit((0.5, 175.5 / 224.0), 2), Some(0));
        assert_eq!(d.hit((0.5, 184.0 / 224.0), 2), Some(1));
        assert_eq!(d.hit((0.5, 150.0 / 224.0), 2), None);
        // Options list: Subtitles bar at 118..142, OK (8th) at 314..338.
        let o = Kind::OptionsMain.layout_fixed(8).unwrap();
        assert_eq!(o.hit((0.5, 125.0 / 448.0), 8), Some(0));
        assert_eq!(o.hit((0.5, 330.0 / 448.0), 8), Some(7));
        assert_eq!(o.hit((0.1, 130.0 / 448.0), 8), None);
        // An Options page: rows reach across the panel.
        let p = Kind::OptionsPage.layout_fixed(3).unwrap();
        assert_eq!(p.hit((0.8, 186.0 / 448.0), 3), Some(2));
        assert_eq!(p.hit((0.8, 250.0 / 448.0), 3), None);
        // Pause, 4 items: first at 170, then every 30.
        let q = Kind::Pause.layout_fixed(4).unwrap();
        assert_eq!(q.hit((0.5, 170.0 / 448.0), 4), Some(0));
        assert_eq!(q.hit((0.5, 260.0 / 448.0), 4), Some(3));
        let b = Layout::Boxes([[0.1, 0.1, 0.2, 0.2], [0.3, 0.1, 0.4, 0.2], [0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4]]);
        assert_eq!(b.hit((0.35, 0.15), 2), Some(1));
        assert_eq!(b.hit((0.25, 0.15), 2), None);
        // A dialogue choice (captured): lines at 344..368 and 364..388.
        let mut c = [[0.0; 4]; 8];
        c[0] = [40.0 / 512.0, 344.0 / 448.0, 228.0 / 512.0, 368.0 / 448.0];
        c[1] = [40.0 / 512.0, 364.0 / 448.0, 304.0 / 512.0, 388.0 / 448.0];
        let c = Layout::Boxes(c);
        assert_eq!(c.hit((0.2, 355.0 / 448.0), 2), Some(0));
        assert_eq!(c.hit((0.2, 367.0 / 448.0), 2), Some(1));
        assert_eq!(c.hit((0.5, 376.0 / 448.0), 2), Some(1));
        assert_eq!(c.hit((0.5, 356.0 / 448.0), 2), None);
        // Game Over: CONTINUE at line 120, QUIT at 153, on the right.
        let g = Kind::GameOver.layout_fixed(2).unwrap();
        assert_eq!(g.hit((430.0 / 512.0, 120.0 / 224.0), 2), Some(0));
        assert_eq!(g.hit((460.0 / 512.0, 153.0 / 224.0), 2), Some(1));
        assert_eq!(g.hit((0.3, 120.0 / 224.0), 2), None);
    }
}
