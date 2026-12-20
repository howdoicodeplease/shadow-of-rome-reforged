//! The automatic settings test: `reforged --settings-test SNAPSHOT`.
//!
//! Plays the real game (real window, real renderer, the same code a key
//! press in the F1 menu runs) from an F5 snapshot and switches every
//! setting through its values, one step at a time:
//!
//! - `rows`: each row on every tab through each of its values (sliders
//!   sampled), starting from the default settings each time; a row that
//!   needs another one on (greyed out) gets that one turned on first.
//! - `setups`: each of the Setup presets (Original ... Max).
//! - `pairs`: combinations of the Display and Advanced rows chosen so that
//!   every pair of values of two rows appears together at least once.
//! - `random`: random settings across every tab.
//!
//! For each step the settings are applied, the snapshot is loaded, the
//! game runs `--frames` game frames and the shown picture is read back
//! twice. A step fails on a crash, a hang, a game that stops advancing, a
//! black or blank (one colour) picture where the defaults show one, a
//! Vulkan / Direct3D 12 validation error or a Rust panic in its log.
//!
//! The parent process makes the plan, starts the game as a child with
//! `SOR_SETTINGS_TEST=OUT` (see `game::settings_test_run`), restarts it
//! after a crash or hang at the next step, and writes `OUT/summary.txt`
//! and `OUT/report.html` with every step's picture. The settings live in
//! `OUT/config` (the player's own `display.ini` etc. are never touched),
//! with no memory card.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::display::Display;
use crate::input::Controls;
use crate::pad::PadOptions;
use crate::settings_menu::{test_needs, test_rows, test_setups, Ctx, SettingsMenu, TestRow};

/// Field separator inside a plan action.
const SEP: char = '\u{1f}';

/// One thing a step does before its pictures.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Every row back to its default value.
    Defaults,
    /// A Setup preset, by name.
    Setup(String),
    /// A row (by key) stepped until it shows this value.
    Set(String, String),
    /// One press to the right on a row (the game's own Options rows, whose
    /// values only the running game knows).
    Press(String),
}

impl Act {
    fn text(&self) -> String {
        match self {
            Act::Defaults => "defaults".into(),
            Act::Setup(s) => format!("setup{SEP}{s}"),
            Act::Set(k, v) => format!("set{SEP}{k}{SEP}{v}"),
            Act::Press(k) => format!("press{SEP}{k}"),
        }
    }

    fn parse(t: &str) -> Option<Act> {
        let f: Vec<&str> = t.split(SEP).collect();
        Some(match f.as_slice() {
            ["defaults"] => Act::Defaults,
            ["setup", s] => Act::Setup((*s).into()),
            ["set", k, v] => Act::Set((*k).into(), (*v).into()),
            ["press", k] => Act::Press((*k).into()),
            _ => return None,
        })
    }

    /// Readable, for the report.
    pub fn show(&self) -> String {
        match self {
            Act::Defaults => "defaults".into(),
            Act::Setup(s) => format!("Setup = {s}"),
            Act::Set(k, v) => format!("{k} = {v}"),
            Act::Press(k) => format!("{k}: next value"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Step {
    pub phase: String,
    pub name: String,
    pub acts: Vec<Act>,
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    /// Each row's default value, in the order they are put back.
    pub defaults: Vec<(String, String)>,
    pub steps: Vec<Step>,
    /// Notes for the report (rows that could not be tested, coverage).
    pub notes: Vec<String>,
    /// Rows that show what other rows add up to (the graphics preset's
    /// Custom): never stepped back to their default directly.
    pub derived: Vec<String>,
}

impl Plan {
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let mut t = String::from("# reforged settings test plan (made by --settings-test)\n");
        for (k, v) in &self.defaults {
            let _ = writeln!(t, "default\t{k}{SEP}{v}");
        }
        for n in &self.notes {
            let _ = writeln!(t, "note\t{}", n.replace(['\t', '\n'], " "));
        }
        for k in &self.derived {
            let _ = writeln!(t, "derived\t{k}");
        }
        for s in &self.steps {
            let acts: Vec<String> = s.acts.iter().map(Act::text).collect();
            let _ = writeln!(t, "step\t{}\t{}\t{}", s.phase, s.name.replace('\t', " "), acts.join("\t"));
        }
        std::fs::write(path, t)
    }

    pub fn read(path: &Path) -> Result<Plan, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut p = Plan::default();
        for l in text.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            match f.first().copied() {
                Some("default") if f.len() == 2 => {
                    if let Some((k, v)) = f[1].split_once(SEP) {
                        p.defaults.push((k.into(), v.into()));
                    }
                }
                Some("note") if f.len() >= 2 => p.notes.push(f[1].into()),
                Some("derived") if f.len() == 2 => p.derived.push(f[1].into()),
                Some("step") if f.len() >= 3 => p.steps.push(Step {
                    phase: f[1].into(),
                    name: f[2].into(),
                    acts: f[3..].iter().filter_map(|a| Act::parse(a)).collect(),
                }),
                _ => {}
            }
        }
        Ok(p)
    }
}

// ----------------------------------------------------------------------
// Settings state the test steps through (scratch in the parent, the
// game's own in the child).

/// The settings a step changes, and the menu whose `adjust` changes them.
pub struct State<'a> {
    pub menu: &'a mut SettingsMenu,
    pub display: &'a mut Display,
    pub controls: &'a mut Controls,
    pub pad: &'a mut PadOptions,
}

impl State<'_> {
    pub fn value(&mut self, row: &TestRow) -> String {
        let menu = &*self.menu;
        let ctx = Ctx { display: self.display, controls: self.controls, pad: self.pad, device: None };
        menu.test_value(row.item, &ctx)
    }

    pub fn needs(&mut self, row: &TestRow) -> Option<&'static str> {
        let ctx = Ctx { display: self.display, controls: self.controls, pad: self.pad, device: None };
        test_needs(row.item, &ctx)
    }

    pub fn set(&mut self, row: &TestRow, want: &str) -> (bool, crate::settings_menu::Effects) {
        let item = row.item;
        let menu = &mut *self.menu;
        let mut ctx = Ctx { display: self.display, controls: self.controls, pad: self.pad, device: None };
        menu.test_set(item, want, &mut ctx)
    }

    pub fn press(&mut self, row: &TestRow) -> crate::settings_menu::Effects {
        let item = row.item;
        let menu = &mut *self.menu;
        let mut ctx = Ctx { display: self.display, controls: self.controls, pad: self.pad, device: None };
        menu.test_press(item, 1, &mut ctx)
    }

    pub fn setup(&mut self, i: usize) -> crate::settings_menu::Effects {
        let menu = &mut *self.menu;
        let mut ctx = Ctx { display: self.display, controls: self.controls, pad: self.pad, device: None };
        menu.test_setup(i, &mut ctx)
    }

    /// Every row back to its default (a few passes: a row that needs
    /// another one on is put back while that one still is, then the other
    /// is). Returns the rows left different.
    pub fn defaults(&mut self, rows: &[TestRow], defaults: &[(String, String)], fx: &mut crate::settings_menu::Effects) -> Vec<String> {
        for _ in 0..4 {
            let mut changed = false;
            // Children first: they can only be set while their parent is on.
            for (k, v) in defaults.iter().rev() {
                let Some(row) = rows.iter().find(|r| &r.key == k) else { continue };
                if self.value(row) != *v && self.needs(row).is_none() {
                    let (ok, f) = self.set(row, v);
                    fx.merge(f);
                    changed |= ok;
                }
            }
            if !changed {
                break;
            }
        }
        defaults
            .iter()
            .filter(|(k, v)| rows.iter().find(|r| &r.key == k).is_some_and(|r| self.value(r) != *v && self.needs(r).is_none()))
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// Runs a step's actions. Returns the effects to hand to the game and
    /// what could not be done.
    pub fn apply(&mut self, rows: &[TestRow], defaults: &[(String, String)], acts: &[Act]) -> (crate::settings_menu::Effects, Vec<String>) {
        let mut fx = crate::settings_menu::Effects::default();
        let mut problems = Vec::new();
        let setups = test_setups();
        let mut pending: Vec<(String, String)> = Vec::new();
        for a in acts {
            match a {
                Act::Defaults => {
                    let left = self.defaults(rows, defaults, &mut fx);
                    if !left.is_empty() {
                        problems.push(format!("not back to default: {}", left.join(", ")));
                    }
                }
                Act::Setup(s) => match setups.iter().position(|x| x == s) {
                    Some(i) => fx.merge(self.setup(i)),
                    None => problems.push(format!("no setup {s}")),
                },
                Act::Set(k, v) => match rows.iter().find(|r| &r.key == k) {
                    Some(row) => {
                        let (ok, f) = self.set(row, v);
                        fx.merge(f);
                        if !ok {
                            pending.push((k.clone(), v.clone()));
                        }
                    }
                    None => problems.push(format!("no row {k}")),
                },
                Act::Press(k) => match rows.iter().find(|r| &r.key == k) {
                    Some(row) => fx.merge(self.press(row)),
                    None => problems.push(format!("no row {k}")),
                },
            }
        }
        // Rows that needed one set later in the list: try them again.
        for _ in 0..3 {
            if pending.is_empty() {
                break;
            }
            let before = pending.len();
            pending.retain(|(k, v)| {
                let Some(row) = rows.iter().find(|r| &r.key == k) else { return false };
                let (ok, f) = self.set(row, v);
                fx.merge(f);
                !ok
            });
            if pending.len() == before {
                break;
            }
        }
        let mut greyed = Vec::new();
        for (k, v) in pending {
            let row = rows.iter().find(|r| r.key == k);
            match row.and_then(|r| self.needs(r)) {
                // Combinations pick values for rows that need another one
                // that the same combination turned off: expected.
                Some(_) if acts.len() > 4 => greyed.push(k),
                Some(n) => problems.push(format!("could not set {k} = {v} (needs {n})")),
                // In a mix, rows can hold each other back (a dead zone
                // past where full tilt starts): noted, not a failure.
                None if acts.len() > 4 => problems.push(format!("info: could not set {k} = {v} in this mix")),
                None => problems.push(format!("could not set {k} = {v}")),
            }
        }
        if !greyed.is_empty() {
            problems.push(format!("info: {} rows left as they were (greyed out by another row in this mix)", greyed.len()));
        }
        (fx, problems)
    }
}

// ----------------------------------------------------------------------
// The plan

/// A small deterministic random source (xorshift), so a plan is the same
/// every time.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Every value a row shows, from where it is: right until it wraps or
/// stops, then left from the start for sliders. The row is put back.
fn values_of(st: &mut State, row: &TestRow) -> Vec<String> {
    values_and_back(st, row).0
}

/// `values_of`, and whether the row could be put back to where it was
/// (false for rows that show what other rows add up to, such as the
/// graphics preset's Custom).
fn values_and_back(st: &mut State, row: &TestRow) -> (Vec<String>, bool) {
    let start = st.value(row);
    let mut vals = vec![start.clone()];
    for _ in 0..400 {
        let _ = st.press(row);
        let v = st.value(row);
        if v == start || vals.last() == Some(&v) {
            break;
        }
        if vals.contains(&v) {
            break;
        }
        vals.push(v);
    }
    let _ = st.set(row, &start);
    // Below the start (sliders that stop at their ends).
    let mut below = Vec::new();
    {
        let item = row.item;
        for _ in 0..400 {
            let menu = &mut *st.menu;
            let mut ctx = Ctx { display: st.display, controls: st.controls, pad: st.pad, device: None };
            let _ = menu.test_press(item, -1, &mut ctx);
            let v = st.value(row);
            if vals.contains(&v) || below.contains(&v) {
                break;
            }
            below.push(v);
        }
    }
    let (back, _) = st.set(row, &start);
    below.reverse();
    below.extend(vals);
    (below, back)
}

/// At most `n` values: both ends, the default and evenly spaced ones.
fn sample(vals: &[String], default: &str, n: usize) -> Vec<String> {
    if vals.len() <= n {
        return vals.to_vec();
    }
    let mut pick: Vec<usize> = vec![0, vals.len() - 1];
    if let Some(d) = vals.iter().position(|v| v == default) {
        pick.push(d);
    }
    let mut k = 1;
    while pick.len() < n && k < n {
        pick.push(k * (vals.len() - 1) / (n - 1));
        k += 1;
    }
    pick.sort_unstable();
    pick.dedup();
    pick.into_iter().map(|i| vals[i].clone()).collect()
}

/// Rows (and values) that, set first, let `row` be changed. Tried in
/// turn: rows named in its "needs" text, then every row, then the setups.
fn enable(st: &mut State, rows: &[TestRow], row: &TestRow, depth: u32) -> Option<Vec<Act>> {
    let Some(why) = st.needs(row) else { return Some(Vec::new()) };
    if depth > 3 {
        return None;
    }
    let why_l = why.to_lowercase();
    let mut cands: Vec<&TestRow> = rows
        .iter()
        .filter(|r| r.key != row.key)
        .filter(|r| {
            let l = crate::settings_test::label_of(&r.key).to_lowercase();
            !l.is_empty() && why_l.contains(&l)
        })
        .collect();
    let named = cands.len();
    let named_keys: Vec<String> = cands.iter().map(|c| c.key.clone()).collect();
    cands.extend(rows.iter().filter(|r| r.key != row.key && !named_keys.contains(&r.key)));
    for (i, c) in cands.into_iter().enumerate() {
        let start = st.value(c);
        // Rows the text names may need their own parent on (depth).
        let mut pre = Vec::new();
        if st.needs(c).is_some() {
            if i >= named {
                continue;
            }
            match enable(st, rows, c, depth + 1) {
                Some(p) => {
                    let _ = st.apply(rows, &[], &p);
                    pre = p;
                }
                None => continue,
            }
        }
        for v in values_of(st, c) {
            let _ = st.set(c, &v);
            if st.needs(row).is_none() {
                pre.push(Act::Set(c.key.clone(), v));
                return Some(pre);
            }
        }
        let _ = st.set(c, &start);
    }
    None
}

/// The label part of a row key ("Display/Fog" -> "Fog").
pub fn label_of(key: &str) -> &str {
    let l = key.split_once('/').map_or(key, |x| x.1);
    l.split(" #").next().unwrap_or(l)
}

/// Which phases and how many values.
#[derive(Debug, Clone)]
pub struct PlanOpts {
    pub phases: Vec<String>,
    /// Values per slider in the rows phase.
    pub slider_values: usize,
    /// Values per row in the pairs phase.
    pub pair_values: usize,
    pub random: usize,
    /// Only rows whose key contains one of these (empty: all).
    pub only: Vec<String>,
}

impl Default for PlanOpts {
    fn default() -> Self {
        PlanOpts {
            phases: ["rows", "setups", "pairs", "random"].map(String::from).to_vec(),
            slider_values: 4,
            pair_values: 3,
            random: 12,
            only: Vec::new(),
        }
    }
}

/// Makes the plan on scratch settings in `dir` (empty: the defaults).
pub fn make_plan(dir: &Path, o: &PlanOpts) -> Plan {
    let _ = std::fs::create_dir_all(dir);
    let mut display = Display::load(dir);
    let mut controls = Controls::load(dir);
    let mut pad = PadOptions::default();
    let mut menu = SettingsMenu::new();
    menu.show(vec![(1920, 1080)], (1920, 1080), false, 0);
    menu.open = false;
    let mut st = State { menu: &mut menu, display: &mut display, controls: &mut controls, pad: &mut pad };
    let rows = test_rows();
    let mut plan = Plan::default();
    for r in &rows {
        let v = st.value(r);
        plan.defaults.push((r.key.clone(), v));
    }
    // Rows that show what other rows add up to: left out of "defaults".
    for r in &rows {
        // The game's own options are the running game's (a snapshot load
        // puts them back): not ours to reset either.
        if crate::settings_menu::test_live_only(r.item) || !values_and_back(&mut st, r).1 {
            plan.derived.push(r.key.clone());
        }
    }
    plan.defaults.retain(|(k, _)| !plan.derived.contains(k));
    let defaults = plan.defaults.clone();
    let wanted = |r: &TestRow| o.only.is_empty() || o.only.iter().any(|w| r.key.to_lowercase().contains(&w.to_lowercase()));
    let has = |p: &str| o.phases.iter().any(|x| x == p);
    plan.steps.push(Step { phase: "base".into(), name: "Default settings".into(), acts: vec![Act::Defaults] });
    // Each row's values, from the defaults (with what it needs on).
    let mut all_vals: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut pre_of: BTreeMap<String, Vec<Act>> = BTreeMap::new();
    // Each row's value once what it needs is on (where "back" returns to).
    let mut start_of: BTreeMap<String, String> = BTreeMap::new();
    for r in &rows {
        let _ = st.apply(&rows, &defaults, &[Act::Defaults]);
        let pre = match enable(&mut st, &rows, r, 0) {
            Some(p) => p,
            None => {
                plan.notes.push(format!("{}: not tested, needs {} and nothing found turns that on", r.key, st.needs(r).unwrap_or("?")));
                continue;
            }
        };
        let _ = st.apply(&rows, &defaults, &pre);
        let start = st.value(r);
        let vals = values_of(&mut st, r);
        all_vals.insert(r.key.clone(), vals);
        pre_of.insert(r.key.clone(), pre);
        start_of.insert(r.key.clone(), start);
    }
    let _ = st.apply(&rows, &defaults, &[Act::Defaults]);
    if has("rows") {
        for r in rows.iter().filter(|r| wanted(r)) {
            let def = defaults.iter().find(|d| d.0 == r.key).map(|d| d.1.clone()).unwrap_or_default();
            let pre = pre_of.get(&r.key).cloned();
            let Some(pre) = pre else { continue };
            let vals = all_vals.get(&r.key).cloned().unwrap_or_default();
            if crate::settings_menu::test_live_only(r.item) && vals.len() <= 1 {
                // The game's own options: only the running game has them.
                for n in 1..=3 {
                    let mut acts = vec![Act::Defaults];
                    acts.extend((0..n).map(|_| Act::Press(r.key.clone())));
                    plan.steps.push(Step { phase: "rows".into(), name: format!("{}: press {n}", r.key), acts });
                }
                continue;
            }
            if vals.len() <= 1 {
                plan.notes.push(format!("{}: only one value ({def}), nothing to switch", r.key));
                continue;
            }
            let pre_names: Vec<String> = pre.iter().map(Act::show).collect();
            let with = if pre_names.is_empty() { String::new() } else { format!(" (with {})", pre_names.join(", ")) };
            let start = start_of.get(&r.key).cloned().unwrap_or(def.clone());
            let mut seen = HashSet::new();
            let mut last: Option<Vec<Act>> = None;
            for v in sample(&vals, &start, if vals.len() > 6 { o.slider_values } else { 6 }) {
                if v == start || !seen.insert(v.clone()) {
                    continue;
                }
                let mut acts = vec![Act::Defaults];
                acts.extend(pre.iter().cloned());
                acts.push(Act::Set(r.key.clone(), v.clone()));
                last = Some(acts.clone());
                plan.steps.push(Step { phase: "rows".into(), name: format!("{} = {v}{with}", r.key), acts });
            }
            // And back, from the last value (switching off must work too).
            if let Some(mut acts) = last {
                if plan.derived.contains(&r.key) {
                    acts.push(Act::Defaults);
                } else {
                    acts.push(Act::Set(r.key.clone(), start.clone()));
                }
                plan.steps.push(Step { phase: "rows".into(), name: format!("{} back to {start}", r.key), acts });
            }
        }
    }
    if has("setups") {
        for s in test_setups() {
            plan.steps.push(Step { phase: "setups".into(), name: format!("Setup {s}"), acts: vec![Act::Defaults, Act::Setup(s.into())] });
        }
    }
    if has("pairs") {
        // Display and Advanced rows (graphics, renderer, look).
        let prows: Vec<&TestRow> = rows.iter().filter(|r| (r.tab == 0 || r.tab == 7) && wanted(r) && all_vals.get(&r.key).is_some_and(|v| v.len() > 1)).collect();
        let vals: Vec<Vec<String>> = prows
            .iter()
            .map(|r| {
                let def = defaults.iter().find(|d| d.0 == r.key).map(|d| d.1.clone()).unwrap_or_default();
                sample(&all_vals[&r.key], &def, o.pair_values)
            })
            .collect();
        let combos = pairwise(&vals, 0x5eed_5e77);
        let mut covered = 0usize;
        let total: usize = (0..vals.len()).map(|a| (a + 1..vals.len()).map(|b| vals[a].len() * vals[b].len()).sum::<usize>()).sum();
        let mut got: HashSet<(usize, usize, usize, usize)> = HashSet::new();
        for (n, c) in combos.iter().enumerate() {
            let mut acts = vec![Act::Defaults];
            acts.extend(c.iter().enumerate().map(|(i, &v)| Act::Set(prows[i].key.clone(), vals[i][v].clone())));
            // What the combination really ends up as (rows a greyed one
            // needs may be off in it).
            let _ = st.apply(&rows, &defaults, &acts);
            let real: Vec<Option<usize>> = prows.iter().enumerate().map(|(i, r)| {
                let v = st.value(r);
                vals[i].iter().position(|x| *x == v)
            }).collect();
            for a in 0..real.len() {
                for b in a + 1..real.len() {
                    if let (Some(x), Some(y)) = (real[a], real[b]) {
                        if got.insert((a, x, b, y)) {
                            covered += 1;
                        }
                    }
                }
            }
            plan.steps.push(Step { phase: "pairs".into(), name: format!("Combination {} of {}", n + 1, combos.len()), acts });
        }
        let _ = st.apply(&rows, &defaults, &[Act::Defaults]);
        plan.notes.push(format!(
            "pairs: {} combinations of {} Display/Advanced rows ({} values each at most) cover {covered} of {total} value pairs ({:.1}%; the rest need a greyed-out row on)",
            combos.len(),
            prows.len(),
            o.pair_values,
            100.0 * covered as f64 / total.max(1) as f64
        ));
    }
    if has("random") {
        let mut rng = Rng(0x0dd_ba11);
        let rrows: Vec<&TestRow> = rows.iter().filter(|r| wanted(r) && all_vals.get(&r.key).is_some_and(|v| v.len() > 1)).collect();
        for n in 0..o.random {
            let mut acts = vec![Act::Defaults];
            for r in &rrows {
                let v = &all_vals[&r.key];
                acts.push(Act::Set(r.key.clone(), v[rng.below(v.len())].clone()));
            }
            plan.steps.push(Step { phase: "random".into(), name: format!("Random settings {} of {}", n + 1, o.random), acts });
        }
    }
    plan.steps.push(Step { phase: "base".into(), name: "Default settings again".into(), acts: vec![Act::Defaults] });
    plan
}

/// Combinations (one value index per row) in which every pair of values
/// of two rows appears at least once: greedy, best of 24 random
/// candidates per combination.
pub fn pairwise(vals: &[Vec<String>], seed: u64) -> Vec<Vec<usize>> {
    let n = vals.len();
    let mut left: HashSet<(usize, usize, usize, usize)> = HashSet::new();
    for a in 0..n {
        for b in a + 1..n {
            for x in 0..vals[a].len() {
                for y in 0..vals[b].len() {
                    left.insert((a, x, b, y));
                }
            }
        }
    }
    let mut rng = Rng(seed | 1);
    let mut out = Vec::new();
    while !left.is_empty() && out.len() < 400 {
        let mut best: Option<(usize, Vec<usize>)> = None;
        for _ in 0..24 {
            // Start from an uncovered pair, fill the rest greedily in a
            // random order.
            let mut c: Vec<Option<usize>> = vec![None; n];
            if let Some(&(a, x, b, y)) = left.iter().nth(rng.below(left.len())) {
                c[a] = Some(x);
                c[b] = Some(y);
            }
            let mut order: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                order.swap(i, rng.below(i + 1));
            }
            for &r in &order {
                if c[r].is_some() {
                    continue;
                }
                let mut pick = (0, rng.below(vals[r].len()));
                for v in 0..vals[r].len() {
                    let gain = (0..n)
                        .filter(|&o| o != r)
                        .filter_map(|o| c[o].map(|w| (o, w)))
                        .filter(|&(o, w)| {
                            let k = if r < o { (r, v, o, w) } else { (o, w, r, v) };
                            left.contains(&k)
                        })
                        .count();
                    if gain > pick.0 {
                        pick = (gain, v);
                    }
                }
                c[r] = Some(pick.1);
            }
            let c: Vec<usize> = c.into_iter().map(|x| x.unwrap_or(0)).collect();
            let mut gain = 0;
            for a in 0..n {
                for b in a + 1..n {
                    if left.contains(&(a, c[a], b, c[b])) {
                        gain += 1;
                    }
                }
            }
            if best.as_ref().is_none_or(|b| gain > b.0) {
                best = Some((gain, c));
            }
        }
        let Some((gain, c)) = best else { break };
        if gain == 0 {
            break;
        }
        for a in 0..n {
            for b in a + 1..n {
                left.remove(&(a, c[a], b, c[b]));
            }
        }
        out.push(c);
    }
    out
}

// ----------------------------------------------------------------------
// The parent: runs the game until every step has a result.

pub struct Args {
    pub snapshot: PathBuf,
    pub out: PathBuf,
    pub game: Option<PathBuf>,
    pub opts: PlanOpts,
    /// Game frames before each picture.
    pub frames: u32,
    pub api: Option<String>,
    pub validation: bool,
    /// Keep the results so far (continue a stopped run).
    pub resume: bool,
    /// Only make the plan.
    pub plan_only: bool,
    pub max_restarts: u32,
    /// Seconds with no progress before a step counts as hung.
    pub timeout: u64,
}

pub fn parse(it: &mut dyn Iterator<Item = String>, snapshot: String) -> Args {
    let mut a = Args {
        snapshot: snapshot.into(),
        out: PathBuf::new(),
        game: None,
        opts: PlanOpts::default(),
        frames: 60,
        api: None,
        validation: false,
        resume: false,
        plan_only: false,
        max_restarts: 60,
        timeout: 150,
    };
    let rest: Vec<String> = it.collect();
    let mut i = 0;
    while i < rest.len() {
        let v = rest.get(i + 1).cloned().unwrap_or_default();
        match rest[i].as_str() {
            "--out" => a.out = PathBuf::from(&v),
            "--game" => a.game = Some(PathBuf::from(&v)),
            "--phases" => a.opts.phases = v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            "--only" => a.opts.only = v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            "--random" => a.opts.random = v.parse().unwrap_or(a.opts.random),
            "--pair-values" => a.opts.pair_values = v.parse().unwrap_or(a.opts.pair_values).max(2),
            "--frames" => a.frames = v.parse().unwrap_or(a.frames).max(2),
            "--api" => a.api = Some(v.clone()),
            "--timeout" => a.timeout = v.parse().unwrap_or(a.timeout).max(20),
            "--validation" => {
                a.validation = true;
                i += 1;
                continue;
            }
            "--resume" => {
                a.resume = true;
                i += 1;
                continue;
            }
            "--plan-only" => {
                a.plan_only = true;
                i += 1;
                continue;
            }
            "--quick" => {
                a.opts.slider_values = 3;
                a.opts.pair_values = 2;
                a.opts.random = 4;
                i += 1;
                continue;
            }
            other => eprintln!("settings test: ignoring {other}"),
        }
        i += 2;
    }
    a
}

/// One result line of `progress.txt`.
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub status: String,
    pub detail: String,
}

fn read_progress(path: &Path) -> (BTreeMap<usize, Outcome>, Option<usize>) {
    let mut done = BTreeMap::new();
    let mut begun = None;
    if let Ok(f) = std::fs::File::open(path) {
        for l in std::io::BufReader::new(f).lines().map_while(Result::ok) {
            let f: Vec<&str> = l.splitn(4, '\t').collect();
            match f.as_slice() {
                ["begin", n] => begun = n.parse().ok(),
                ["end", n, st, rest] => {
                    if let Ok(n) = n.parse::<usize>() {
                        done.insert(n, Outcome { status: (*st).into(), detail: (*rest).into() });
                        if begun == Some(n) {
                            begun = None;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    (done, begun)
}

fn append(path: &Path, line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

/// `reforged --settings-test SNAPSHOT [--out DIR] [--game DIR|ISO] [--api vulkan|dx12] [--validation]
/// [--phases rows,setups,pairs,random] [--only TEXT,..] [--frames N] [--quick] [--resume] [--plan-only]`
pub fn run(a: Args) -> Result<bool, String> {
    let snapshot = std::fs::canonicalize(&a.snapshot).map_err(|e| format!("{}: {e}", a.snapshot.display()))?;
    let out = if a.out.as_os_str().is_empty() {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        crate::display::game_folder().join("settings-test").join(format!("run-{secs}"))
    } else {
        a.out.clone()
    };
    std::fs::create_dir_all(out.join("shots")).map_err(|e| format!("{}: {e}", out.display()))?;
    let out = std::fs::canonicalize(&out).unwrap_or(out);
    let config = out.join("config");
    let progress = out.join("progress.txt");
    let plan_path = out.join("plan.txt");
    if !a.resume {
        let _ = std::fs::remove_dir_all(&config);
        let _ = std::fs::remove_file(&progress);
    }
    std::fs::create_dir_all(&config).map_err(|e| format!("{}: {e}", config.display()))?;
    // A window, not the whole screen.
    let ini = config.join("display.ini");
    if !ini.exists() {
        let _ = std::fs::write(&ini, "mode = windowed\n");
    }
    // The game's mods (texture packs, materials, wide art) as in play.
    link_mods(&config);
    let plan = if a.resume && plan_path.exists() {
        Plan::read(&plan_path)?
    } else {
        // Made on a copy of the starting settings.
        let scratch = out.join("plan-scratch");
        let _ = std::fs::remove_dir_all(&scratch);
        let _ = std::fs::create_dir_all(&scratch);
        let _ = std::fs::copy(&ini, scratch.join("display.ini"));
        let p = make_plan(&scratch, &a.opts);
        let _ = std::fs::remove_dir_all(&scratch);
        p.write(&plan_path).map_err(|e| format!("{}: {e}", plan_path.display()))?;
        p
    };
    println!("settings test: {} steps ({}), plan in {}", plan.steps.len(), phase_counts(&plan), plan_path.display());
    for n in &plan.notes {
        println!("settings test: note: {n}");
    }
    if a.plan_only {
        return Ok(true);
    }
    let game = match &a.game {
        Some(g) => std::fs::canonicalize(g).unwrap_or(g.clone()),
        None => crate::launcher::data_dir(),
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut restarts = 0;
    let mut run_n = 0;
    let mut last_exit = String::from("not started");
    loop {
        let (done, begun) = read_progress(&progress);
        if let Some(b) = begun {
            // The last run stopped inside a step.
            append(&progress, &format!("end\t{b}\tCRASH\tthe game stopped during this step ({last_exit}; run-{run_n:02}.log)"));
            continue;
        }
        if done.len() >= plan.steps.len() || (0..plan.steps.len()).all(|i| done.contains_key(&i)) {
            break;
        }
        if restarts > a.max_restarts {
            println!("settings test: stopped after {restarts} restarts");
            break;
        }
        run_n += 1;
        let log_path = out.join(format!("run-{run_n:02}.log"));
        let log = std::fs::File::create(&log_path).map_err(|e| format!("{}: {e}", log_path.display()))?;
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("--play").arg(&game).arg("--no-saves").current_dir(&config);
        if let Some(api) = &a.api {
            cmd.arg("--api").arg(api);
            if api == "dx12" {
                cmd.env("SOR_DX12", "1").env("SOR_DX12_FORCE", "1");
            }
        }
        if a.validation {
            cmd.env("RHI_VK_VALIDATION", "1").env("RHI_DX12_VALIDATION", "1");
        }
        cmd.env("SOR_SETTINGS_TEST", &out)
            .env("SOR_SETTINGS_SNAP", &snapshot)
            .env("SOR_SETTINGS_FRAMES", a.frames.to_string())
            .env("SOR_SETTINGS_STUCK", (a.timeout * 2 / 5).to_string())
            // A VR headset is never started by the test.
            .env("SOR_HEADLESS", "1")
            .env("RUST_BACKTRACE", "1")
            .stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log);
        println!("settings test: starting the game (run {run_n}, {} of {} steps done)", done.len(), plan.steps.len());
        let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
        // Watch it: no new progress line for a while = hung.
        let mut last_len = std::fs::metadata(&progress).map(|m| m.len()).unwrap_or(0);
        let mut last_change = Instant::now();
        let mut first = true;
        let status = loop {
            if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                break Some(s);
            }
            std::thread::sleep(Duration::from_millis(500));
            let len = std::fs::metadata(&progress).map(|m| m.len()).unwrap_or(0);
            if len != last_len {
                last_len = len;
                last_change = Instant::now();
                first = false;
            }
            // Boot takes longer than a step.
            let limit = if first { a.timeout.max(240) } else { a.timeout };
            if last_change.elapsed() > Duration::from_secs(limit) {
                let _ = child.kill();
                let _ = child.wait();
                let (_, begun) = read_progress(&progress);
                match begun {
                    Some(b) => append(&progress, &format!("end\t{b}\tHANG\tno progress for {limit} s: the game was stopped")),
                    None => {
                        let (done, _) = read_progress(&progress);
                        let next = (0..plan.steps.len()).find(|i| !done.contains_key(i)).unwrap_or(0);
                        append(&progress, &format!("begin\t{next}"));
                        append(&progress, &format!("end\t{next}\tHANG\tthe game never got to this step in {limit} s (boot or snapshot load)"));
                    }
                }
                break None;
            }
        };
        if let Some(s) = status {
            last_exit = exit_text(&s);
            let (done, begun) = read_progress(&progress);
            let finished = (0..plan.steps.len()).all(|i| done.contains_key(&i));
            if !finished && begun.is_none() && !s.success() {
                // Died between steps (boot): blame the next one.
                let next = (0..plan.steps.len()).find(|i| !done.contains_key(i)).unwrap_or(0);
                append(&progress, &format!("begin\t{next}"));
                append(&progress, &format!("end\t{next}\tCRASH\tthe game exited ({last_exit}) before this step finished; run-{run_n:02}.log"));
            } else if !finished && begun.is_none() {
                let next = (0..plan.steps.len()).find(|i| !done.contains_key(i)).unwrap_or(0);
                append(&progress, &format!("begin\t{next}"));
                append(&progress, &format!("end\t{next}\tCRASH\tthe game closed ({last_exit}) before this step; run-{run_n:02}.log"));
            }
        }
        restarts += 1;
    }
    let ok = report(&out, &plan, start.elapsed())?;
    Ok(ok)
}

/// How the game ended, in words (a crash's signal or Windows code).
fn exit_text(s: &std::process::ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = s.signal() {
            let name = match sig {
                11 => "segmentation fault",
                6 => "abort",
                9 => "killed",
                7 => "bus error",
                4 => "illegal instruction",
                _ => "signal",
            };
            return format!("{name}, signal {sig}");
        }
    }
    match s.code() {
        Some(c) if c as u32 == 0xC000_0005 => "access violation 0xC0000005".into(),
        Some(c) if c as u32 == 0xC000_0409 => "stack buffer overrun / fail-fast 0xC0000409".into(),
        Some(c) if c as u32 == 0xC000_00FD => "stack overflow 0xC00000FD".into(),
        Some(c) if c == 101 => "Rust panic (exit 101)".into(),
        Some(c) if c < 0 || c > 255 => format!("exit code 0x{:08X}", c as u32),
        Some(c) => format!("exit code {c}"),
        None => "ended by a signal".into(),
    }
}

fn phase_counts(plan: &Plan) -> String {
    let mut c: Vec<(String, usize)> = Vec::new();
    for s in &plan.steps {
        match c.iter_mut().find(|x| x.0 == s.phase) {
            Some(x) => x.1 += 1,
            None => c.push((s.phase.clone(), 1)),
        }
    }
    c.iter().map(|(p, n)| format!("{n} {p}")).collect::<Vec<_>>().join(", ")
}

/// `config\mods` -> the game's own `mods` folder.
fn link_mods(config: &Path) {
    let mods = crate::display::game_folder().join("mods");
    let link = config.join("mods");
    if link.exists() || !mods.is_dir() {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&mods)
            .stdout(std::process::Stdio::null())
            .status();
    }
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(&mods, &link);
    }
}

/// Lines in a run log that mean something went wrong.
fn is_error_line(l: &str) -> bool {
    l.contains("Validation Error")
        || l.contains("VUID-")
        || l.contains("panicked at")
        || l.contains("D3D12 ERROR")
        || l.contains("DEVICE_LOST")
        || l.contains("DeviceLost")
        || l.contains("ERROR_DEVICE")
}

/// Error lines per step, from the run logs ("settings test: begin N"
/// marks where a step starts).
fn log_errors(out: &Path) -> BTreeMap<usize, Vec<String>> {
    let mut m: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut logs: Vec<PathBuf> = std::fs::read_dir(out)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("run-") && n.to_string_lossy().ends_with(".log"))).collect())
        .unwrap_or_default();
    logs.sort();
    for p in logs {
        let Ok(text) = std::fs::read(&p) else { continue };
        let text = String::from_utf8_lossy(&text);
        let mut cur: Option<usize> = None;
        for l in text.lines() {
            if let Some(rest) = l.strip_prefix("settings test: begin ") {
                cur = rest.split_whitespace().next().and_then(|n| n.parse().ok());
                continue;
            }
            if let Some(rest) = l.strip_prefix("settings test: end ") {
                if rest.split_whitespace().next().and_then(|n| n.parse::<usize>().ok()) == cur {
                    // Errors after the end belong to the next step's set-up.
                }
                continue;
            }
            if is_error_line(l) {
                if let Some(c) = cur {
                    let v = m.entry(c).or_default();
                    if v.len() < 4 {
                        v.push(l.chars().take(300).collect());
                    } else if v.len() == 4 {
                        v.push("...".into());
                    }
                }
            }
        }
    }
    m
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Writes `summary.txt` and `report.html`. True when nothing failed.
fn report(out: &Path, plan: &Plan, took: Duration) -> Result<bool, String> {
    let (done, _) = read_progress(&out.join("progress.txt"));
    let errs = log_errors(out);
    let mut rows: Vec<(usize, &Step, String, String)> = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (i, s) in plan.steps.iter().enumerate() {
        let o = done.get(&i).cloned().unwrap_or(Outcome { status: "NOT RUN".into(), detail: String::new() });
        let mut status = o.status.clone();
        let mut detail = o.detail.clone();
        if let Some(e) = errs.get(&i) {
            if status == "ok" || status == "note" {
                status = "ERRORS".into();
            }
            detail = format!("{detail} | log: {}", e.join(" / "));
        }
        *counts.entry(status.clone()).or_default() += 1;
        rows.push((i, s, status, detail));
    }
    let bad = |st: &str| !matches!(st, "ok" | "note");
    let nbad = rows.iter().filter(|r| bad(&r.2)).count();
    let mut t = String::new();
    let _ = writeln!(t, "Settings test: {} steps, {} with problems ({}), took {:.0} min", rows.len(), nbad, counts.iter().map(|(k, v)| format!("{v} {k}")).collect::<Vec<_>>().join(", "), took.as_secs_f64() / 60.0);
    let _ = writeln!(t, "Steps: {}", phase_counts(plan));
    for n in &plan.notes {
        let _ = writeln!(t, "Note: {n}");
    }
    let _ = writeln!(t);
    for (i, s, st, d) in rows.iter().filter(|r| bad(&r.2)) {
        let _ = writeln!(t, "{st:8} step {i:4} [{}] {}  -- {d}", s.phase, s.name);
    }
    let _ = writeln!(t);
    let _ = writeln!(t, "All steps:");
    for (i, s, st, d) in &rows {
        let _ = writeln!(t, "{st:8} step {i:4} [{}] {}  -- {d}", s.phase, s.name);
    }
    std::fs::write(out.join("summary.txt"), &t).map_err(|e| e.to_string())?;
    // The HTML report: problems first, then every step with its picture.
    let mut h = String::from("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Settings test</title><style>body{font:14px system-ui,sans-serif;background:#16161a;color:#ddd;margin:20px}table{border-collapse:collapse}td{border-bottom:1px solid #333;padding:4px 8px;vertical-align:top}img{width:240px;display:block}.bad{color:#ff6b5b;font-weight:bold}.ok{color:#7c7}h1,h2{font-weight:600}.d{color:#999;font-size:12px;max-width:640px}</style></head><body>");
    let _ = write!(h, "<h1>Settings test</h1><p>{} steps, <span class=\"{}\">{} with problems</span> ({}); took {:.0} min.</p>", rows.len(), if nbad > 0 { "bad" } else { "ok" }, nbad, esc(&counts.iter().map(|(k, v)| format!("{v} {k}")).collect::<Vec<_>>().join(", ")), took.as_secs_f64() / 60.0);
    for n in &plan.notes {
        let _ = write!(h, "<p class=\"d\">{}</p>", esc(n));
    }
    for (title, only_bad) in [("Problems", true), ("Every step", false)] {
        let _ = write!(h, "<h2>{title}</h2><table>");
        for (i, s, st, d) in rows.iter().filter(|r| !only_bad || bad(&r.2)) {
            let shot = format!("shots/{i:04}.png");
            let img = if out.join(&shot).exists() { format!("<a href=\"{shot}\"><img src=\"{shot}\" loading=\"lazy\"></a>") } else { String::new() };
            let acts: Vec<String> = s.acts.iter().map(Act::show).collect();
            let _ = write!(
                h,
                "<tr><td>{i}</td><td>{img}</td><td><span class=\"{}\">{}</span><br><b>{}</b> <span class=\"d\">[{}]</span><div class=\"d\">{}</div><div class=\"d\">{}</div></td></tr>",
                if bad(st) { "bad" } else { "ok" },
                esc(st),
                esc(&s.name),
                esc(&s.phase),
                esc(d),
                esc(&acts.join("; "))
            );
        }
        h.push_str("</table>");
    }
    h.push_str("</body></html>");
    std::fs::write(out.join("report.html"), h).map_err(|e| e.to_string())?;
    println!("{}", t.lines().take(40).collect::<Vec<_>>().join("\n"));
    println!("settings test: report in {}", out.join("report.html").display());
    Ok(nbad == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_reads_back() {
        let p = Plan {
            defaults: vec![("Display/Fog".into(), "Light".into())],
            steps: vec![Step { phase: "rows".into(), name: "Fog = Heavy".into(), acts: vec![Act::Defaults, Act::Setup("Max".into()), Act::Set("Display/Fog".into(), "Heavy".into()), Act::Press("Game/Subtitles".into())] }],
            notes: vec!["a note".into()],
            derived: vec!["Display/Graphics style".into()],
        };
        let path = std::env::temp_dir().join(format!("sor-settings-plan-{}.txt", std::process::id()));
        p.write(&path).unwrap();
        let q = Plan::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(q.defaults, p.defaults);
        assert_eq!(q.steps.len(), 1);
        assert_eq!(q.steps[0].acts, p.steps[0].acts);
        assert_eq!(q.notes, p.notes);
    }

    #[test]
    fn pairwise_covers_every_pair() {
        let vals: Vec<Vec<String>> = (0..12).map(|i| (0..(2 + i % 3)).map(|v| v.to_string()).collect()).collect();
        let c = pairwise(&vals, 7);
        for a in 0..vals.len() {
            for b in a + 1..vals.len() {
                for x in 0..vals[a].len() {
                    for y in 0..vals[b].len() {
                        assert!(c.iter().any(|t| t[a] == x && t[b] == y), "pair {a}={x} {b}={y} missing");
                    }
                }
            }
        }
        // Far fewer than every combination.
        assert!(c.len() < 30, "{} combinations", c.len());
    }

    /// The whole plan on default settings: every row walks, every step's
    /// settings can be applied and put back to the defaults, without a
    /// panic (no game, no GPU).
    #[test]
    fn every_step_applies_and_resets() {
        let dir = std::env::temp_dir().join(format!("sor-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let plan = make_plan(&dir, &PlanOpts::default());
        assert!(plan.steps.len() > 100, "{} steps", plan.steps.len());
        let mut display = Display::load(&dir);
        let mut controls = Controls::load(&dir);
        let mut pad = PadOptions::default();
        let mut menu = SettingsMenu::new();
        menu.show(vec![(1920, 1080)], (1920, 1080), false, 0);
        let mut st = State { menu: &mut menu, display: &mut display, controls: &mut controls, pad: &mut pad };
        let rows = test_rows();
        let mut problems = Vec::new();
        for s in &plan.steps {
            let (_, p) = st.apply(&rows, &plan.defaults, &s.acts);
            // Rows whose value only the running game has are fine here.
            problems.extend(p.into_iter().filter(|x| !x.starts_with("info:")).map(|x| format!("{}: {x}", s.name)));
            let mut fx = Default::default();
            let left = st.defaults(&rows, &plan.defaults, &mut fx);
            if !left.is_empty() {
                problems.push(format!("{}: not back to default: {}", s.name, left.join(", ")));
            }
        }
        for n in &plan.notes {
            println!("note: {n}");
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
    }
}
