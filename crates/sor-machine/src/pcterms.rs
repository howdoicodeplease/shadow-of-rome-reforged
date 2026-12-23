//! PC wording for the controller words in the game's messages.
//!
//! Tutorials and hints say "Press the R1 button", "the left analog stick
//! forward", "the SELECT button" and so on. While keyboard and mouse are in
//! use, the host hands over what each of those means on the PC
//! ([`Machine::set_pc_terms`]): "the Left Shift key", "the W key", "the
//! Backspace key". Every message list the game loads (`classMESSAGE::
//! set_data`) is then rewritten in place, and lists already loaded are
//! rewritten again (or put back) whenever that wording changes, such as
//! when a controller takes over.
//!
//! Messages are runs of 6-byte records (see [`crate::pctext`]); only the
//! text between control codes changes, so colours, icons, waits and choice
//! boxes stay the game's. A phrase may cross a line break ("R2" / "button")
//! and keeps one after its new words. A message is only rewritten when the
//! new text fits in its records and every character is in the game's font
//! (taken from the list's own records); otherwise it stays as it was.
//! English only: other languages keep their wording.

use std::collections::HashMap;

use crate::mem::Ram;
use crate::Machine;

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

/// What the controller words mean on the PC, by token: "R1", "L1", "R2",
/// "L2", "R3", "L3", "SELECT", "START" (each "the Left Shift key" without
/// "the"), "DPAD" (the directional buttons), "MOVE" (the left stick),
/// "CAMERA" (the right stick), and "FORWARD", "BACKWARD", "LEFT", "RIGHT"
/// (the left stick pushed that way), and "ICON0" to "ICON3": the noun
/// ("key" or "button") for the word "button" after a button icon (the
/// icon code's value: 0 Triangle, 1 Square, 2 Cross, 3 Circle). A value may hold shorter forms after
/// tabs ("Left Shift key\tLShift key\tLShift"): a message that has no room
/// for the full words takes the next form, for every phrase in it.
pub type Terms = HashMap<String, String>;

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

/// Phrases and the token that replaces each; whitespace in a phrase also
/// matches a line break.
const PHRASES: &[(&str, &str)] = &[
    ("right analog stick", "CAMERA"),
    ("left analog stick", "MOVE"),
    ("directional buttons", "DPADS"),
    ("directional button", "DPAD"),
    ("R1 button", "R1"),
    ("L1 button", "L1"),
    ("R2 button", "R2"),
    ("L2 button", "L2"),
    ("R3 button", "R3"),
    ("L3 button", "L3"),
    ("SELECT button", "SELECT"),
    ("START button", "START"),
];

/// The buttons whose name and the word "button" may be coloured apart.
const BUTTONS: &[&str] = &["R1", "L1", "R2", "L2", "R3", "L3", "SELECT", "START"];

/// Directions that may follow "left analog stick" (in the next text run,
/// after its colour code): the stick pushed that way becomes one key.
const DIRECTIONS: &[(&str, &str)] =
    &[(" forward", "FORWARD"), (" backward", "BACKWARD"), (" to the left", "LEFT"), (" to the right", "RIGHT")];

/// Where `pat` occurs in `s` (whitespace in `pat` matching a space or a
/// line break): its start and end, and whether it crossed a line break.
fn find(s: &[char], pat: &str) -> Option<(usize, usize, bool)> {
    let p: Vec<char> = pat.chars().collect();
    'at: for i in 0..s.len() {
        if s.len() - i < p.len() {
            return None;
        }
        let mut nl = false;
        for (k, &c) in p.iter().enumerate() {
            let h = s[i + k];
            if c == ' ' && (h == ' ' || h == '\n') {
                nl |= h == '\n';
            } else if h != c {
                continue 'at;
            }
        }
        // A whole word: not in the middle of another one.
        let before = i == 0 || !s[i - 1].is_alphanumeric();
        let after = i + p.len() == s.len() || !s[i + p.len()].is_alphanumeric();
        if before && after {
            return Some((i, i + p.len(), nl));
        }
    }
    None
}

/// Rewrites the text runs of one message. `None`: nothing to change, or it
/// would not fit.
fn rewrite(recs: &[Rec], terms: &Terms, glyphs: &HashMap<u8, Rec>) -> Option<Vec<Rec>> {
    let levels = terms.values().map(|v| v.split('\t').count()).max().unwrap_or(1);
    (0..levels).find_map(|l| rewrite_at(recs, terms, glyphs, l))
}

fn rewrite_at(recs: &[Rec], terms: &Terms, glyphs: &HashMap<u8, Rec>, level: usize) -> Option<Vec<Rec>> {
    // Split into runs: codes, and text (characters and line breaks).
    enum Part {
        Code(Rec),
        Text(Vec<char>),
    }
    let mut parts: Vec<Part> = Vec::new();
    for r in recs {
        let ch = if is_newline(r) {
            Some('\n')
        } else if is_code(r) {
            None
        } else {
            Some(char::from(r[0]))
        };
        match (ch, parts.last_mut()) {
            (Some(c), Some(Part::Text(t))) => t.push(c),
            (Some(c), _) => parts.push(Part::Text(vec![c])),
            (None, _) => parts.push(Part::Code(*r)),
        }
    }
    let mut changed = false;
    // Arena tutorials colour a phrase word by word ("[red]R1[brown]
    // [red]button"): one phrase in one colour, as everywhere else.
    let colour = |parts: &[Part], end: usize| {
        parts[..end].iter().rev().find_map(|p| match p {
            Part::Code(r) if r[0] == CODE_COLOUR && r[1] == 1 => Some(r[2]),
            _ => None,
        })
    };
    let mut i = 0;
    while i < parts.len() {
        // The next two text runs, with only colour codes on the way.
        let next = |from: usize| {
            let n = from + parts[from..].iter().take_while(|p| matches!(p, Part::Code(r) if r[0] == CODE_COLOUR)).count();
            (n > from && n < parts.len()).then_some(n)
        };
        let split = match &parts[i] {
            Part::Text(t) if BUTTONS.iter().any(|b| t.ends_with(&b.chars().collect::<Vec<_>>())) => next(i + 1)
                .filter(|&s| matches!(&parts[s], Part::Text(t) if t[..] == [' ']))
                .and_then(|s| next(s + 1))
                .filter(|&b| matches!(&parts[b], Part::Text(t) if t.starts_with(&['b', 'u', 't', 't', 'o', 'n'])))
                .filter(|&b| colour(&parts, i) == colour(&parts, b)),
            _ => None,
        };
        if let Some(b) = split {
            let Part::Text(word) = parts.remove(b) else { unreachable!("matched above") };
            parts.drain(i + 1..b);
            if let Part::Text(t) = &mut parts[i] {
                t.push(' ');
                t.extend(word);
            }
        }
        i += 1;
    }
    // The icon drawn last before each text run (code 0x32, value in its
    // second record), with only codes between them.
    let mut icon: Option<u8> = None;
    for i in 0..parts.len() {
        match &parts[i] {
            Part::Code(r) => {
                if r[0] == 0x32 && r[1] == 1 {
                    icon = Some(r[2]);
                }
                continue;
            }
            Part::Text(_) => {}
        }
        // "[icon] button": the key's or mouse button's own noun.
        if let Some(noun) = icon.take().and_then(|v| terms.get(&format!("ICON{v}"))) {
            if let Part::Text(t) = &mut parts[i] {
                let lead = t.iter().take_while(|c| **c == ' ').count();
                if find(&t[lead..], "button").is_some_and(|(a, _, _)| a == 0) && noun != "button" {
                    t.splice(lead..lead + 6, noun.chars());
                    changed = true;
                }
            }
        }
        loop {
            let Part::Text(t) = &parts[i] else { break };
            // Also at the start of a sentence: "Left analog stick".
            let cap = |p: &str| {
                let mut c = p.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
            };
            let Some((a, b, nl, token, upper)) = PHRASES.iter().find_map(|&(p, tok)| {
                find(t, p)
                    .map(|(a, b, nl)| (a, b, nl, tok, false))
                    .or_else(|| find(t, &cap(p)).map(|(a, b, nl)| (a, b, nl, tok, true)))
            }) else {
                break;
            };
            let mut token = token;
            // "the left analog stick" + " forward" further on: one key.
            if token == "MOVE" && b == t.len() {
                let next = parts[i + 1..].iter().position(|p| matches!(p, Part::Text(_))).map(|k| i + 1 + k);
                if let Some(n) = next {
                    if let Part::Text(nt) = &parts[n] {
                        let ns: String = nt.iter().collect();
                        if let Some(&(w, dir)) = DIRECTIONS.iter().find(|(w, _)| ns.starts_with(w)) {
                            if terms.contains_key(dir) {
                                token = dir;
                                if let Part::Text(nt) = &mut parts[n] {
                                    nt.drain(..w.chars().count());
                                }
                            }
                        }
                    }
                }
            }
            let Some(new) = terms.get(token).map(|v| {
                let forms: Vec<&str> = v.split('\t').collect();
                forms[level.min(forms.len() - 1)]
            }) else {
                break;
            };
            let Part::Text(t) = &mut parts[i] else { break };
            let mut rep: Vec<char> = if upper { cap(new).chars().collect() } else { new.chars().collect() };
            if nl {
                rep.push('\n');
            }
            let at_end = b == t.len();
            t.splice(a..b, rep);
            // A line break kept at the end of a coloured phrase: the next
            // line should not start with the space that followed it.
            if nl && at_end {
                if let Some(Part::Text(nt)) = parts[i + 1..].iter_mut().find(|p| matches!(p, Part::Text(_))) {
                    if nt.first() == Some(&' ') {
                        nt.remove(0);
                    }
                }
            }
            changed = true;
            // Words that come out containing a phrase would loop: none do.
            if PHRASES.iter().any(|&(p, _)| new.contains(p)) {
                break;
            }
        }
    }
    if !changed {
        return None;
    }
    let mut out = Vec::with_capacity(recs.len());
    for p in parts {
        match p {
            Part::Code(r) => out.push(r),
            Part::Text(t) => {
                for c in t {
                    if c == '\n' {
                        out.push([CODE_NEWLINE, 0, 0, 0, 0, 4]);
                    } else {
                        let b = u8::try_from(u32::from(c)).ok()?;
                        out.push(*glyphs.get(&b)?);
                    }
                }
            }
        }
    }
    (out.len() <= recs.len()).then_some(out)
}

/// After `set_data(this, …, id)`: rewrites list `id` for the current terms.
pub fn after_set_data(m: &mut Machine, this: u32, id: u32) {
    if id > 15 {
        return;
    }
    let md = this.wrapping_add(M_DATA + id * MESSDATA_SIZE);
    let rd32 = |ram: &mut Ram, a: u32| u32::from_le_bytes([ram.rd(a), ram.rd(a + 1), ram.rd(a + 2), ram.rd(a + 3)]);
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
    // Only messages that name a controller part, or a button after an
    // icon, are kept.
    let saved: Vec<Saved> = msgs
        .into_iter()
        .filter(|(_, r)| {
            let s: String = r.iter().map(|r| if is_code(r) { ' ' } else { char::from(r[0]) }).collect();
            let s: Vec<char> = s.chars().collect();
            PHRASES.iter().any(|(p, _)| find(&s, p).is_some()) || find(&s, "button").is_some()
        })
        .map(|(addr, orig)| Saved { written: orig.clone(), addr, orig })
        .collect();
    if saved.is_empty() {
        return;
    }
    m.pc_terms_state.lists.insert((this, id), (saved, glyphs));
    apply(m, Some((this, id)));
}

/// Writes the current terms over the kept messages (of one list, or all),
/// or the game's own text back when there are none. A message the game
/// has changed since is left alone.
pub fn apply(m: &mut Machine, only: Option<(u32, u32)>) {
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

    fn enc(s: &str, glyphs: &mut HashMap<u8, Rec>) -> Vec<Rec> {
        let mut v = Vec::new();
        for c in s.chars() {
            match c {
                '\n' => v.push([CODE_NEWLINE, 0, 0, 0, 0, 4]),
                '|' => v.push([7, 0, 0, 0, 0, 4]),
                '#' => v.push([0x32, 1, 2, 0, 0, 4]),
                // Red and brown, as the arena tutorials' two-record codes.
                '{' | '}' => {
                    v.push([CODE_COLOUR, 0, 0, 0, 0, 4]);
                    v.push([CODE_COLOUR, 1, if c == '{' { 9 } else { 0xc }, 0, 0, 4]);
                }
                c => {
                    let r = [c as u8, 0, 0, 0, 10, 0];
                    glyphs.insert(c as u8, r);
                    v.push(r);
                }
            }
        }
        v.push([CODE_END, 0, 0, 0, 0, 4]);
        v
    }

    fn dec(r: &[Rec]) -> String {
        r.iter()
            .map(|r| if is_newline(r) { '\n' } else if is_code(r) { '|' } else { char::from(r[0]) })
            .collect::<String>()
            .trim_end_matches('|')
            .to_string()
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
            ("ICON2", "key"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
    }

    #[test]
    fn a_sentence_start_stays_capitalised() {
        let mut g = HashMap::new();
        enc("Mouse", &mut g);
        let m = enc("Right analog stick: look around.", &mut g);
        assert_eq!(dec(&rewrite(&m, &terms(), &g).unwrap()), "Mouse: look around.");
    }

    #[test]
    fn button_after_a_key_icon_is_a_key() {
        let mut g = HashMap::new();
        enc("key", &mut g);
        let m = enc("Press the |#|button|| now.", &mut g);
        assert_eq!(dec(&rewrite(&m, &terms(), &g).unwrap()), "Press the |\u{32}|key|| now.".replace('\u{32}', "|"));
    }

    /// Rewrites every list in a RAM dump (`SOR_PCTERMS_RAM`) with the
    /// default keyboard terms and prints the changed messages.
    #[test]
    #[ignore]
    fn ram_dump_preview() {
        let Some(path) = std::env::var_os("SOR_PCTERMS_RAM") else { return };
        let mut m = Machine::new();
        let b = std::fs::read(path).unwrap();
        m.ram.main[..b.len()].copy_from_slice(&b);
        let t: Terms = [
            ("R1", "Left Shift key\tL Shift key\tL Shift"),
            ("L1", "Q key\tQ key\tQ"),
            ("R2", "R key\tR key\tR"),
            ("L2", "Tab key\tTab key\tTab"),
            ("R3", "middle mouse button\tmiddle click"),
            ("L3", "C key\tC key\tC"),
            ("SELECT", "Backspace key\tBksp key\tBksp"),
            ("START", "Enter key\tEnter key\tEnter"),
            ("MOVE", "WASD keys\tWASD"),
            ("FORWARD", "W key\tW key\tW"),
            ("BACKWARD", "S key\tS key\tS"),
            ("LEFT", "A key\tA key\tA"),
            ("RIGHT", "D key\tD key\tD"),
            ("CAMERA", "mouse"),
            ("DPAD", "arrow key"),
            ("DPADS", "arrow keys"),
            ("ICON0", "key"),
            ("ICON1", "button"),
            ("ICON2", "button"),
            ("ICON3", "key"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        m.pc_terms = Some(t);
        for id in 0..16 {
            after_set_data(&mut m, 0x004f_0830, id);
        }
        for (_, (saved, _)) in &m.pc_terms_state.lists {
            for s in saved {
                println!("WAS {}\nNOW {}\n", dec(&s.orig), dec(&s.written));
            }
        }
    }

    #[test]
    fn supra_attack_tutorial() {
        let mut g = HashMap::new();
        // The glyph table needs every letter the new words use.
        enc("LeftShiftkeyWASDSBackspacemouseRr", &mut g);
        let m = enc(
            "Press the ||||button|| while holding the ||R1 button||\nand pressing the ||left analog stick|| forward.",
            &mut g,
        );
        let out = rewrite(&m, &terms(), &g).expect("rewritten");
        assert_eq!(dec(&out), "Press the ||||button|| while holding the ||Left Shift key||\nand pressing the ||W key||.");
    }

    #[test]
    fn a_phrase_across_a_line_break_keeps_it() {
        let mut g = HashMap::new();
        enc("Rkey", &mut g);
        let m = enc("press the ||R2\nbutton|| to switch", &mut g);
        assert_eq!(dec(&rewrite(&m, &terms(), &g).unwrap()), "press the ||R key\n||to switch");
        let m = enc("Press the ||SELECT button|| to bring up the map.", &mut g);
        // "Backspace key" is longer than "SELECT button" but the message
        // has room only if the glyphs are known: B, k are.
        enc("Backspacey", &mut g);
        assert_eq!(dec(&rewrite(&m, &terms(), &g).unwrap()), "Press the ||Backspace key|| to bring up the map.");
    }

    #[test]
    fn a_name_and_button_coloured_apart_are_one_phrase() {
        let mut g = HashMap::new();
        enc("LeftShiftkey", &mut g);
        let m = enc("}Hold the {R1} {button}.", &mut g);
        let out = rewrite(&m, &terms(), &g).expect("rewritten");
        assert_eq!(dec(&out), "||Hold the ||LShift key||.");
        assert!(out.len() <= m.len());
        // A name in another colour than "button" stays.
        let m = enc("}Hold the {R1} }button.", &mut g);
        assert!(rewrite(&m, &terms(), &g).is_none());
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
