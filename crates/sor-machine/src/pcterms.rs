//! PC wording for the controller words in the game's messages.
//!
//! Tutorials and hints say "Press the R1 button", "the left analog stick
//! forward", "the SELECT button" and so on. The host hands over what each
//! of those is on the device in use ([`Machine::set_pc_terms`]): "the Left
//! Shift key", "the W key", "the Backspace key" on a keyboard, "the RB
//! button", "the View button" on an Xbox controller. The English text's
//! few slips ([`SLIPS`]) are put right at the same time. Every message list the game loads (`classMESSAGE::
//! set_data`) is then rewritten in place, and lists already loaded are
//! rewritten again (or put back) whenever that wording changes, such as
//! when a controller takes over.
//!
//! Messages are runs of 6-byte records (see [`crate::pctext`]); only the
//! text between control codes changes, so colours, icons, waits and choice
//! boxes stay the game's. A phrase may cross a line break ("R2" / "button")
//! and keeps one after its new words. A message is only rewritten when the
//! new text fits in its records (shorter forms are tried) and every
//! character is in the game's font; otherwise it stays as it was. A line
//! that becomes too long for the message window is wrapped again.
//! English only: other languages keep their wording.

use std::collections::HashMap;

use crate::mem::Ram;
use crate::Machine;

/// The game's one message system (`classMESSAGE`).
const MESSAGE: u32 = 0x004f_0830;
/// `classMESSAGE::mData[id]` (`classMESSDATA`, 0x34 bytes each).
const M_DATA: u32 = 0x4c64;
const MESSDATA_SIZE: u32 = 0x34;
const REC: u32 = 6;
const CODE_END: u8 = 0x01;
const CODE_NEWLINE: u8 = 0x03;
/// Text colour (its value in the second record).
const CODE_COLOUR: u8 = 0x11;
const MAX_RECS: u32 = 2048;

type Rec = [u8; 6];

/// What the controller words are on the device in use, by token: "R1",
/// "L1", "R2", "L2", "R3", "L3", "SELECT", "START" ("Left Shift key", "RB
/// button": as it follows "the"), "L1R1" (both at once), "DPAD" and "DPADS"
/// (the directional button, one and all), "UP", "DOWN", "DLEFT", "DRIGHT"
/// (it pressed that way), "MOVE" (the left stick), "CAMERA" (the right
/// stick), "FORWARD", "BACKWARD", "LEFT", "RIGHT" (the left stick pushed
/// that way), "STEER" (left or right), and "ICON0" to "ICON3": the noun
/// ("key" or "button") after a button icon (the icon code's value: 0
/// Triangle, 1 Square, 2 Cross, 3 Circle). A token left out keeps the
/// game's words. A value may hold shorter forms after tabs ("Left Shift
/// key\tLShift key\tLShift"): a message that has no room for the full words
/// takes the next form, for every phrase in it.
pub type Terms = HashMap<String, String>;

/// Whether the host's words are in use (for the drawing hooks).
static IN_USE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn in_use() -> bool {
    IN_USE.load(std::sync::atomic::Ordering::Relaxed)
}

/// One message as the game had it, and what was written over it.
#[derive(Clone)]
struct Saved {
    addr: u32,
    orig: Vec<Rec>,
    written: Vec<Rec>,
}

/// The rewritten messages of each loaded list, by (message system, list id).
#[derive(Default, Clone)]
pub struct State {
    lists: HashMap<(u32, u32), (Vec<Saved>, HashMap<u8, Rec>)>,
}

fn is_code(r: &Rec) -> bool {
    r[5] == 4 || r[1] != 0
}

fn is_newline(r: &Rec) -> bool {
    r[0] == CODE_NEWLINE && r[5] == 4 && r[1] == 0
}

fn read_rec(ram: &mut Ram, a: u32) -> Rec {
    let mut r = [0u8; 6];
    for (j, b) in r.iter_mut().enumerate() {
        *b = ram.rd(a.wrapping_add(j as u32));
    }
    r
}

fn rd32(ram: &mut Ram, a: u32) -> u32 {
    u32::from_le_bytes([0, 1, 2, 3].map(|k| ram.rd(a.wrapping_add(k))))
}

fn read_message(ram: &mut Ram, p: u32) -> Vec<Rec> {
    let mut v = Vec::new();
    for k in 0..MAX_RECS {
        let r = read_rec(ram, p.wrapping_add(k * REC));
        v.push(r);
        if r[0] == CODE_END && r[5] == 4 && r[1] == 0 {
            break;
        }
    }
    v
}

fn write_recs(ram: &mut Ram, p: u32, recs: &[Rec]) {
    for (k, r) in recs.iter().enumerate() {
        for (j, b) in r.iter().enumerate() {
            ram.wr(p.wrapping_add(k as u32 * REC + j as u32), *b);
        }
    }
}

/// What the rules below work on: a message as characters, colours, icons
/// and the other control codes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum It {
    Ch(char),
    /// Text colour: its two records.
    Colour(Rec, Rec),
    /// A button icon: its two records.
    Icon(Rec, Rec),
    Code(Rec),
    /// New words end here (only while rewriting).
    New(Fit),
}

/// What new words did to their line.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fit {
    Same,
    /// It is much shorter now.
    Shorter,
    /// Its line break went missing with the old words.
    NoBreak,
}

/// A button icon (its number in the second record).
const CODE_ICON: u8 = 0x32;

fn items(recs: &[Rec]) -> Vec<It> {
    let mut v = Vec::with_capacity(recs.len());
    let mut i = 0;
    while i < recs.len() {
        let r = recs[i];
        let second = recs.get(i + 1).filter(|n| r[1] == 0 && n[0] == r[0] && n[1] == 1 && n[5] == 4);
        v.push(match (is_code(&r), second) {
            _ if is_newline(&r) => It::Ch('\n'),
            (false, _) => It::Ch(char::from(r[0])),
            (true, Some(&n)) if r[0] == CODE_COLOUR => It::Colour(r, n),
            (true, Some(&n)) if r[0] == CODE_ICON => It::Icon(r, n),
            _ => It::Code(r),
        });
        i += if matches!(v.last(), Some(It::Colour(..) | It::Icon(..))) { 2 } else { 1 };
    }
    v
}

/// The records of `v`, or `None` when a character is not in the font.
fn records(v: &[It], glyphs: &HashMap<u8, Rec>) -> Option<Vec<Rec>> {
    let mut out = Vec::with_capacity(v.len() + 16);
    for it in v {
        match *it {
            It::Ch('\n') => out.push([CODE_NEWLINE, 0, 0, 0, 0, 4]),
            It::Ch('\u{a0}') => out.push(*glyphs.get(&b' ')?),
            It::Ch(c) => out.push(*glyphs.get(&u8::try_from(u32::from(c)).ok()?)?),
            It::Colour(a, b) | It::Icon(a, b) => out.extend([a, b]),
            It::Code(r) => out.push(r),
            It::New(_) => {}
        }
    }
    Some(out)
}

/// The game's phrases and what they become. In a phrase a space is any run
/// of spaces and line breaks, and colour changes on the way do not matter
/// ("[red]R1[brown] [red]button" is one phrase). In the new words `{R1}` is
/// what the host says for it (a rule with a word the host does not give is
/// left out), and `|` is where the phrase's own colour starts, for phrases
/// whose first words are plain text. First match wins, so longer phrases
/// come first.
const RULES: &[(&str, &str)] = &[
    ("L1 and R1 buttons", "{L1R1}"),
    ("left analog stick to the left or right", "{STEER}"),
    ("left analog stick forward", "{FORWARD}"),
    ("left analog stick backward", "{BACKWARD}"),
    ("left analog stick to the left", "{LEFT}"),
    ("left analog stick to the right", "{RIGHT}"),
    ("up on the directional button", "the |{UP}"),
    ("down on the directional button", "the |{DOWN}"),
    ("left on the directional button", "the |{DLEFT}"),
    ("right on the directional button", "the |{DRIGHT}"),
    ("use the directional button", "use the |{DPADS}"),
    ("with the directional button", "with the |{DPADS}"),
    ("directional buttons", "{DPADS}"),
    ("directional button", "{DPAD}"),
    ("right analog stick", "{CAMERA}"),
    ("left analog stick", "{MOVE}"),
    ("analog stick input", "{CAMERA} input"),
    ("R1 button", "{R1}"),
    ("L1 button", "{L1}"),
    ("R2 button", "{R2}"),
    ("L2 button", "{L2}"),
    ("R3 button", "{R3}"),
    ("L3 button", "{L3}"),
    ("SELECT button", "{SELECT}"),
    ("START button", "{START}"),
    (
        "The DUALSHOCK@2 analog controller is not connected. Please insert a DUALSHOCK@2 analog controller in controller port 1.",
        "The controller is not connected.\nPlease connect a controller, or use the\nkeyboard and mouse.",
    ),
];

/// Slips in the English text, put right. Each is made only if the message
/// has room for it.
const SLIPS: &[(&str, &str)] = &[
    ("button .", "button."),
    ("key .", "key."),
    ("button, to crouch", "button to crouch"),
    ("key, to crouch", "key to crouch"),
    ("the reigns", "the reins"),
    ("uneffective", "ineffective"),
    ("hinderance", "hindrance"),
    ("forseen", "foreseen"),
    ("predermined", "predetermined"),
    ("fell better", "feel better"),
    ("ad nauseum", "ad nauseam"),
    ("Maecenus", "Maecenas"),
    ("Achillies", "Achilles"),
    ("Saggittarius", "Sagittarius"),
    ("Longiness", "Longinus"),
    ("On who's authority", "On whose authority"),
    ("who's hits the finish line", "who hits the finish line"),
    ("Talk of the games are on", "Talk of the games is on"),
    ("less speeches", "fewer speeches"),
    ("news of Caesars' untimely", "news of Caesar's untimely"),
    ("everything single item", "every single item"),
    // The names of salvos and records, as in the list and as announced.
    ("Sillent", "Silent"),
    ("SILLENT", "SILENT"),
    ("Humter", "Hunter"),
    ("HUMTER", "HUNTER"),
    ("Gladiater", "Gladiator"),
    ("GLADIATER", "GLADIATOR"),
    ("ACHILLIES", "ACHILLES"),
    ("SAGGITTARIUS", "SAGITTARIUS"),
];

fn blank(c: char) -> bool {
    c == ' ' || c == '\n'
}

/// Where `pat` occurs in `v`, as a whole phrase: its start and end.
fn find(v: &[It], pat: &str) -> Option<(usize, usize)> {
    let p: Vec<char> = pat.chars().collect();
    let first = It::Ch(p[0]);
    'at: for i in (0..v.len()).filter(|&i| v[i] == first) {
        if let Some(It::Ch(c)) = i.checked_sub(1).map(|k| v[k]) {
            if c.is_alphanumeric() {
                continue;
            }
        }
        let mut k = i;
        for &c in &p {
            // Colour changes on the way.
            while matches!(v.get(k), Some(It::Colour(..))) {
                k += 1;
            }
            match v.get(k) {
                Some(It::Ch(h)) if c == ' ' && blank(*h) => {
                    let run = v[k..].iter().take_while(|x| matches!(x, It::Colour(..)) || matches!(x, It::Ch(h) if blank(*h))).count();
                    // The colour changes at its end belong to the next word.
                    k += run;
                }
                Some(It::Ch(h)) if *h == c => k += 1,
                _ => continue 'at,
            }
        }
        if !matches!(v.get(k), Some(It::Ch(c)) if c.is_alphanumeric()) {
            return Some((i, k));
        }
    }
    None
}

/// A space inside a key's name, where a line may not break.
const FIXED: &str = "\u{a0}";

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The new words of a rule, `{R1}` filled in with the host's words at this
/// `level` of shortness.
fn fill(to: &str, terms: &Terms, level: usize) -> Option<String> {
    let mut s = String::new();
    let mut rest = to;
    while let Some((a, b)) = rest.split_once('{') {
        let (key, after) = b.split_once('}')?;
        let forms: Vec<&str> = terms.get(key)?.split('\t').collect();
        s.push_str(a);
        // A key's name stays on one line.
        s.push_str(&forms[level.min(forms.len() - 1)].replace(' ', FIXED));
        rest = after;
    }
    s.push_str(rest);
    Some(s)
}

/// Puts `new` in place of `v[a..b]`, keeping the colours right.
fn replace(v: &mut Vec<It>, a: usize, b: usize, new: &str) {
    let colours: Vec<It> = v[a..b].iter().copied().filter(|x| matches!(x, It::Colour(..))).collect();
    let breaks = |s: &[It]| s.iter().filter(|x| **x == It::Ch('\n')).count();
    let letters = |s: &[It]| s.iter().filter(|x| matches!(x, It::Ch(_))).count();
    let fit = if breaks(&v[a..b]) > new.matches('\n').count() {
        Fit::NoBreak
    } else if letters(&v[a..b]) > new.chars().count() + 8 {
        Fit::Shorter
    } else {
        Fit::Same
    };
    let mut r: Vec<It> = Vec::new();
    let (plain, own) = new.split_once('|').unwrap_or((new, ""));
    r.extend(plain.chars().map(It::Ch));
    if new.contains('|') {
        r.extend(colours.first());
        r.extend(own.chars().map(It::Ch));
        r.extend(colours.last().filter(|_| colours.len() > 1));
    } else {
        r.extend(colours.last());
    }
    r.push(It::New(fit));
    v.splice(a..b, r);
}

/// "[icon] button": the noun of what the icon shows ("key" for a key), and
/// for "[icon] and [icon] buttons" one that suits both, or none.
fn icon_nouns(v: &mut Vec<It>, terms: &Terms) {
    let mut i = 0;
    while i < v.len() {
        let It::Icon(_, n) = v[i] else {
            i += 1;
            continue;
        };
        // Skips colours, and blanks.
        let words = |v: &[It], mut k: usize| {
            while matches!(v.get(k), Some(It::Colour(..))) || matches!(v.get(k), Some(It::Ch(c)) if blank(*c)) {
                k += 1;
            }
            k
        };
        let is = |v: &[It], k: usize, w: &str| {
            w.chars().enumerate().all(|(j, c)| v.get(k + j) == Some(&It::Ch(c)))
                && !matches!(v.get(k + w.len()), Some(It::Ch(c)) if c.is_alphanumeric())
        };
        let noun = |n: &Rec| terms.get(&format!("ICON{}", n[2])).map(String::as_str);
        let mut k = words(v, i + 1);
        let mut both = noun(&n);
        // "[icon] and [icon]", "[icon] or [icon]".
        for w in ["and", "or"] {
            if is(v, k, w) {
                let j = words(v, k + w.len());
                if let Some(It::Icon(_, m)) = v.get(j) {
                    both = both.zip(noun(m)).map(|(a, b)| if a == b { a } else { "" });
                    k = words(v, j + 1);
                }
                break;
            }
        }
        for (old, end) in [("buttons", "s"), ("button", "")] {
            if is(v, k, old) {
                match both {
                    Some("") => {
                        // Nothing suits both: the icons say enough.
                        let from = (i..k).rev().find(|&j| !matches!(v[j], It::Ch(c) if blank(c)) && !matches!(v[j], It::Colour(..))).unwrap_or(i) + 1;
                        let keep: Vec<It> = v[from..k].iter().copied().filter(|x| matches!(x, It::Colour(..))).collect();
                        v.splice(from..k + old.len(), keep);
                    }
                    Some(noun) if noun != "button" => {
                        v.splice(k..k + old.len(), noun.chars().chain(end.chars()).map(It::Ch));
                    }
                    _ => {}
                }
                break;
            }
        }
        i += 1;
    }
}

/// How wide an icon is, in the characters' units (their records' fifth
/// byte).
const ICON_WIDTH: u32 = 330;
/// The longest line of the game's own pages in a message window; new words
/// that make a line longer move its end to the next line.
const LINE_WIDTH: u32 = 4700;

/// Wraps the lines whose new words lost a line break or made them too
/// long, up to the end of their paragraph: an empty line or a control code.
fn wrap(v: &[It], glyphs: &HashMap<u8, Rec>) -> Vec<It> {
    let mut out = Vec::with_capacity(v.len());
    for part in v.chunk_by(|a, b| !matches!(a, It::Code(_)) && !matches!(b, It::Code(_))) {
        wrap_part(part, glyphs, &mut out);
    }
    out
}

fn wrap_part(v: &[It], glyphs: &HashMap<u8, Rec>, out: &mut Vec<It>) {
    let width = |x: &[It]| -> u32 {
        x.iter()
            .map(|i| match i {
                It::Ch('\u{a0}') => glyphs.get(&b' ').map_or(0, |r| u32::from(r[4])),
                It::Ch(c) => u8::try_from(u32::from(*c)).ok().and_then(|b| glyphs.get(&b)).map_or(0, |r| u32::from(r[4])),
                It::Icon(..) => ICON_WIDTH,
                _ => 0,
            })
            .sum()
    };
    let inked = |l: &[It]| l.iter().any(|x| matches!(x, It::Icon(..)) || matches!(x, It::Ch(c) if !blank(*c)));
    let lines: Vec<&[It]> = v.split(|x| *x == It::Ch('\n')).collect();
    let mut i = 0;
    while i < lines.len() {
        if i > 0 {
            out.push(It::Ch('\n'));
        }
        let l = lines[i];
        i += 1;
        let too_long = l.iter().any(|x| matches!(x, It::New(_))) && width(l) > LINE_WIDTH;
        // A line that got short takes words from the next, in mid-sentence.
        let open = l.iter().rev().find_map(|x| match x {
            It::Ch(c) if !blank(*c) => Some(c.is_alphanumeric() || *c == ','),
            _ => None,
        });
        let short = l.contains(&It::New(Fit::Shorter)) && open == Some(true);
        if !too_long && !short && !l.contains(&It::New(Fit::NoBreak)) {
            out.extend(l.iter().filter(|x| !matches!(x, It::New(_))));
            continue;
        }
        let first = i - 1;
        while i < lines.len() && inked(lines[i]) {
            i += 1;
        }
        let mut line: Vec<It> = Vec::new();
        let mut made = 1;
        for w in lines[first..i].iter().flat_map(|l| l.split(|x| *x == It::Ch(' '))) {
            let w: Vec<It> = w.iter().copied().filter(|x| !matches!(x, It::New(_))).collect();
            if inked(&line) && inked(&w) {
                if width(&line) + width(&[It::Ch(' ')]) + width(&w) > LINE_WIDTH {
                    out.append(&mut line);
                    out.push(It::Ch('\n'));
                    made += 1;
                } else {
                    line.push(It::Ch(' '));
                }
            }
            line.extend(w);
        }
        out.append(&mut line);
        // What follows on the page stays where it is.
        if i < lines.len() {
            let gone = lines[first..i].iter().flat_map(|l| l.iter()).filter(|x| **x == It::New(Fit::NoBreak)).count();
            out.extend((made..i - first + gone).map(|_| It::Ch('\n')));
        }
    }
}

/// Takes out colours that do not show: over the same colour, or over
/// another with nothing between them; and with `spaces` those at the end of
/// a line.
fn tidy(v: &mut Vec<It>, spaces: bool) {
    let mut i = 0;
    while i + 1 < v.len() {
        let gone = spaces && v[i] == It::Ch(' ') && v[i + 1] == It::Ch('\n') || matches!((v[i], v[i + 1]), (It::Colour(..), It::Colour(..)));
        if gone {
            v.remove(i);
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
    let mut now = None;
    v.retain(|x| match x {
        It::Colour(..) => now.replace(*x) != Some(*x),
        // Other codes may set a colour of their own.
        It::Code(_) => {
            now = None;
            true
        }
        _ => true,
    });
}

/// Rewrites one message. `None`: nothing to change, or it would not fit.
fn rewrite(recs: &[Rec], terms: &Terms, glyphs: &HashMap<u8, Rec>) -> Option<Vec<Rec>> {
    let levels = terms.values().map(|v| v.split('\t').count()).max().unwrap_or(1);
    let was = items(recs);
    let (v, out) = (0..levels)
        .find_map(|l| {
            let v = rewrite_at(&was, terms, l);
            if v == was {
                return Some((v, recs.to_vec()));
            }
            fitted(&v, recs.len(), glyphs)
        })
        .unwrap_or_else(|| (was.clone(), recs.to_vec()));
    // The slips, each if it fits.
    let (mut v, mut out) = (v, out);
    for &(old, new) in SLIPS {
        let mut t = v.clone();
        let mut any = false;
        while let Some((a, b)) = find(&t, old) {
            replace(&mut t, a, b, new);
            any = true;
        }
        if any {
            if let Some((t, o)) = fitted(&t, recs.len(), glyphs) {
                (v, out) = (t, o);
            }
        }
    }
    (out != recs).then_some(out)
}

/// `v` wrapped, and its records, if they fit in `room`.
fn fitted(v: &[It], room: usize, glyphs: &HashMap<u8, Rec>) -> Option<(Vec<It>, Vec<Rec>)> {
    let mut w = wrap(v, glyphs);
    tidy(&mut w, false);
    let out = records(&w, glyphs)?;
    if out.len() <= room {
        return Some((w, out));
    }
    tidy(&mut w, true);
    let out = records(&w, glyphs)?;
    (out.len() <= room).then_some((w, out))
}

fn rewrite_at(was: &[It], terms: &Terms, level: usize) -> Vec<It> {
    let mut v = was.to_vec();
    icon_nouns(&mut v, terms);
    for &(old, to) in RULES {
        let Some(new) = fill(to, terms, level) else { continue };
        // The words the host gives may hold the phrase itself ("R1 button").
        if new.replace(FIXED, " ") == old {
            continue;
        }
        for (old, new) in [(old.to_string(), new.clone()), (capital(old), capital(&new))] {
            // From the end, so new words are not looked at again.
            let mut from = 0;
            while let Some((a, b)) = find(&v[from..], &old) {
                let n = v.len();
                replace(&mut v, from + a, from + b, &new);
                from = from + b + v.len() - n;
            }
            if capital(&old) == old {
                break;
            }
        }
    }
    v
}

/// Whether a message has anything the rules look at.
fn touched(recs: &[Rec]) -> bool {
    let v = items(recs);
    let word = |p: &str| find(&v, p).is_some() || find(&v, &capital(p)).is_some();
    word("button") || word("buttons") || RULES.iter().chain(SLIPS).any(|(p, _)| word(p))
}

/// After `set_data(this, …, id)`: rewrites list `id` for the current terms.
pub fn after_set_data(m: &mut Machine, this: u32, id: u32) {
    if id > 15 {
        return;
    }
    let md = this.wrapping_add(M_DATA + id * MESSDATA_SIZE);
    let list = rd32(&mut m.ram, md + 4);
    let num = rd32(&mut m.ram, md + 8);
    // A new list replaces whatever this slot held.
    m.pc_terms_state.lists.remove(&(this, id));
    if list == 0 || num == 0 || num > 2000 {
        return;
    }
    let mut msgs: Vec<(u32, Vec<Rec>)> = Vec::new();
    for i in 0..num {
        let p = rd32(&mut m.ram, list + 4 * i);
        if p != 0 {
            let r = read_message(&mut m.ram, p);
            msgs.push((p, r));
        }
    }
    let mut glyphs: HashMap<u8, Rec> = HashMap::new();
    for (_, r) in &msgs {
        for r in r.iter().filter(|r| !is_code(r)) {
            glyphs.entry(r[0]).or_insert(*r);
        }
    }
    crate::pctext::add_sheet_glyphs(&mut glyphs);
    // Only messages the rules have something for are kept.
    let saved: Vec<Saved> = msgs
        .into_iter()
        .filter(|(_, r)| touched(r))
        .map(|(addr, orig)| Saved { written: orig.clone(), addr, orig })
        .collect();
    if saved.is_empty() {
        return;
    }
    m.pc_terms_state.lists.insert((this, id), (saved, glyphs));
    apply(m, Some((this, id)));
}

/// After a snapshot is loaded: the lists it holds were loaded in another
/// run, so they are read again, or the messages of that area would keep
/// the PS2's button names.
pub fn rescan(m: &mut Machine) {
    m.pc_terms_state.lists.clear();
    for id in 0..16 {
        let md = MESSAGE + M_DATA + id * MESSDATA_SIZE;
        let list = rd32(&mut m.ram, md + 4);
        let num = rd32(&mut m.ram, md + 8);
        // Only a list whose messages all lie in the game's memory.
        let end = crate::mem::RAM_SIZE as u32;
        let ok = list != 0 && num != 0 && num <= 2000 && list % 4 == 0 && list < end - 4 * num
            && (0..num).all(|i| rd32(&mut m.ram, list + 4 * i) < end - MAX_RECS * REC);
        if ok {
            after_set_data(m, MESSAGE, id);
        }
    }
}

/// Puts the game's own text in memory, for a snapshot (the next run may
/// use another device), until [`put_back`].
pub fn own_text(m: &mut Machine) -> Option<Terms> {
    let terms = m.pc_terms.take();
    if terms.is_some() {
        apply(m, None);
    }
    terms
}

/// After [`own_text`].
pub fn put_back(m: &mut Machine, terms: Option<Terms>) {
    m.pc_terms = terms;
    if m.pc_terms.is_some() {
        apply(m, None);
    }
}

/// Writes the current terms over the kept messages (of one list, or all),
/// or the game's own text back when there are none. A message the game
/// has changed since is left alone.
pub fn apply(m: &mut Machine, only: Option<(u32, u32)>) {
    IN_USE.store(m.pc_terms.is_some(), std::sync::atomic::Ordering::Relaxed);
    let terms = m.pc_terms.clone();
    let mut lists = std::mem::take(&mut m.pc_terms_state.lists);
    for (key, (saved, glyphs)) in lists.iter_mut() {
        if only.is_some_and(|o| o != *key) {
            continue;
        }
        for s in saved.iter_mut() {
            let now = (0..s.written.len()).map(|k| read_rec(&mut m.ram, s.addr + k as u32 * REC)).collect::<Vec<_>>();
            if now != s.written {
                continue;
            }
            let new = terms.as_ref().and_then(|t| rewrite(&s.orig, t, glyphs)).unwrap_or_else(|| s.orig.clone());
            if new != s.written {
                // Clear what the old text used beyond the new end, so the
                // records past the end code are the game's again.
                write_recs(&mut m.ram, s.addr, &s.orig);
                write_recs(&mut m.ram, s.addr, &new);
                s.written = new;
            }
        }
    }
    m.pc_terms_state.lists = lists;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `{` and `}` set red and brown, `#` is the Cross icon, `|` another
    /// code.
    fn enc(s: &str, glyphs: &mut HashMap<u8, Rec>) -> Vec<Rec> {
        let mut v = Vec::new();
        let pair = |k: u8, n: u8| [[k, 0, 0, 0, 0, 4], [k, 1, n, 0, 0, 4]];
        for c in s.chars() {
            match c {
                '\n' => v.push([CODE_NEWLINE, 0, 0, 0, 0, 4]),
                '|' => v.push([7, 0, 0, 0, 0, 4]),
                '#' => v.extend(pair(CODE_ICON, 2)),
                '%' => v.extend(pair(CODE_ICON, 1)),
                '{' => v.extend(pair(CODE_COLOUR, 9)),
                '}' => v.extend(pair(CODE_COLOUR, 0xc)),
                c => {
                    let r = [c as u8, 0, 0, 0, 90, 0];
                    glyphs.insert(c as u8, r);
                    v.push(r);
                }
            }
        }
        v.push([CODE_END, 0, 0, 0, 0, 4]);
        v
    }

    fn dec(r: &[Rec]) -> String {
        items(&r[..r.len() - 1])
            .iter()
            .map(|i| match i {
                It::Ch(c) => *c,
                It::Colour(_, n) => if n[2] == 9 { '{' } else { '}' },
                It::Icon(_, n) => if n[2] == 2 { '#' } else { '%' },
                _ => '|',
            })
            .collect()
    }

    /// Every letter known.
    fn all() -> HashMap<u8, Rec> {
        let mut g = HashMap::new();
        enc(&(' '..='z').filter(|c| !"#%{}|".contains(*c)).collect::<String>(), &mut g);
        g
    }

    fn now(s: &str, terms: &Terms) -> Option<String> {
        let mut g = all();
        let m = enc(s, &mut g);
        let out = rewrite(&m, terms, &g)?;
        assert!(out.len() <= m.len());
        Some(dec(&out))
    }

    fn terms() -> Terms {
        [
            ("R1", "Left Shift key\tLShift key\tLShift"),
            ("R2", "R key"),
            ("SELECT", "Backspace key"),
            ("MOVE", "WASD keys"),
            ("FORWARD", "W key"),
            ("BACKWARD", "S key"),
            ("CAMERA", "mouse"),
            ("STEER", "A or D key"),
            ("UP", "Up Arrow key"),
            ("DOWN", "Down Arrow key"),
            ("L1R1", "Q and Left Shift keys\tQ and LShift keys"),
            ("ICON1", "button"),
            ("ICON2", "key"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
    }

    #[test]
    fn a_sentence_start_stays_capitalised() {
        assert_eq!(now("Right analog stick: look around.", &terms()).unwrap(), "Mouse: look around.");
    }

    #[test]
    fn button_after_a_key_icon_is_a_key() {
        assert_eq!(now("Press the {#button} now.", &terms()).unwrap(), "Press the {#key} now.");
        // Two icons: a noun for both, or none when they differ.
        assert_eq!(now("Press # and #buttons now.", &terms()).unwrap(), "Press # and #keys now.");
        assert_eq!(now("press the {%} or {#button} to pry", &terms()).unwrap(), "press the {%} or {#} to pry");
    }

    /// Every message file in `SOR_MSG_DIR` (the game's `MSG1` files) with
    /// the words of `SOR_MSG_TERMS` ("R1=RB button" lines): prints what
    /// changes, what still names a PS2 control, and lines that are too long.
    #[test]
    #[ignore]
    fn message_files() {
        let (Some(dir), Some(terms)) = (std::env::var_os("SOR_MSG_DIR"), std::env::var_os("SOR_MSG_TERMS")) else { return };
        let t: Terms = std::fs::read_to_string(terms).unwrap().lines()
            .filter_map(|l| l.split_once('=')).map(|(a, b)| (a.to_string(), b.replace("\\t", "\t"))).collect();
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        files.sort();
        let mut seen = std::collections::HashSet::new();
        for f in files {
            let b = std::fs::read(&f).unwrap();
            if b.get(..4) != Some(&b"MSG1"[..]) {
                continue;
            }
            let recs: Vec<Rec> = b[0x40..].chunks_exact(6).map(|c| c.try_into().unwrap()).collect();
            let mut glyphs = HashMap::new();
            for r in recs.iter().filter(|r| !is_code(r)) {
                glyphs.entry(r[0]).or_insert(*r);
            }
            crate::pctext::add_sheet_glyphs(&mut glyphs);
            for (no, m) in recs.split_inclusive(|r| r[0] == CODE_END && r[5] == 4 && r[1] == 0).enumerate() {
                if !touched(m) || !seen.insert(m.to_vec()) {
                    continue;
                }
                let new = rewrite(m, &t, &glyphs);
                let show = |r: &[Rec]| items(r).iter().map(|i| match i {
                    It::Ch(c) => c.to_string(),
                    It::Icon(_, n) => format!("[{}]", n[2]),
                    It::Colour(_, n) => format!("{{{}}}", n[2]),
                    _ => String::new(),
                }).collect::<String>();
                println!("@@ {} {no}\nWAS {}\nNOW {}", f.file_name().unwrap().to_string_lossy(), show(m), new.as_deref().map_or("-".into(), show));
            }
        }
    }

    #[test]
    fn supra_attack_tutorial() {
        assert_eq!(
            now("Press the #{button} while holding the {R1 button}\nand pressing the {left analog stick} forward.", &terms()).unwrap(),
            "Press the #{key} while holding the {Left Shift key}\nand pressing the {W key}."
        );
    }

    #[test]
    fn directions_name_their_keys() {
        let t = terms();
        assert_eq!(now("Press the {left analog stick} to the left or right.", &t).unwrap(), "Press the {A or D key}.");
        assert_eq!(
            now("press up on the {directional button} to zoom in, and\ndown on the {directional button} to zoom out.", &t).unwrap(),
            "press the {Up Arrow key} to zoom in, and the\n{Down Arrow key} to zoom out."
        );
        assert_eq!(now("Hold both the {L1} and {R1 buttons} while", &t).unwrap(), "Hold both the {Q and Left Shift keys} while");
        assert_eq!(
            now("Press right on the {directional button} to drop\nthe item being held in the right hand.", &[("DRIGHT", "Right Arrow key")].map(|(a, b)| (a.to_string(), b.to_string())).into()).unwrap(),
            "Press the {Right Arrow key} to drop the item being\nheld in the right hand."
        );
        // A controller: only its own names.
        let pad: Terms = [("R1", "RB button"), ("DPAD", "D-pad"), ("ICON2", "button")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        assert_eq!(now("Press right on the  \n{directional button} and #button, {R1 button}.", &pad).unwrap(), "Press right on the  \n{D-pad} and #button, {RB button}.");
    }

    #[test]
    fn a_phrase_across_a_line_break_is_wrapped_again() {
        let t = terms();
        assert_eq!(now("press the {R2\nbutton} to switch\nthe view.\n\nNEXT", &t).unwrap(), "press the {R key} to switch the view.\n\n\n\nNEXT");
        // Too long for the window: the end moves to the next line.
        assert_eq!(
            now("Hold down the {R1 button}, then wait for it to go.\nThen let the thing go.     ", &t).unwrap(),
            "Hold down the {Left Shift key}, then wait for it to\ngo. Then let the thing go."
        );
    }

    #[test]
    fn slips_are_put_right() {
        let t = Terms::new();
        assert_eq!(now("pull on the reigns", &t).unwrap(), "pull on the reins");
        assert_eq!(now("Press {the SELECT button} .", &t).unwrap(), "Press {the SELECT button.}");
        // No room for one more letter.
        assert!(now("I had not forseen it", &t).is_none());
        assert!(now("Nothing here for a button.", &t).is_none());
    }

    #[test]
    fn a_name_and_button_coloured_apart_are_one_phrase() {
        assert_eq!(now("}Hold the {R1} {button}.", &terms()).unwrap(), "}Hold the {LShift key}.");
    }

    #[test]
    fn too_long_or_unknown_letters_stay() {
        let mut g = HashMap::new();
        let m = enc("the R1 button", &mut g);
        // No glyphs for "Left Shift key".
        assert!(rewrite(&m, &terms(), &g).is_none());
        enc("LeftShiftkey", &mut g);
        // No room for "Left Shift key" or "LShift key": the bare name.
        let m = enc("the R1 button", &mut g);
        assert_eq!(dec(&rewrite(&m, &terms(), &g).unwrap()), "the LShift");
    }
}
