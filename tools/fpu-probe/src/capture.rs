//! Reads the probe's text output back from a PCSX2 log (or any text that
//! contains the `SORFP` lines) and checks it line by line.

use crate::cases::Case;
use crate::program::{FORMAT_VERSION, WORDS_PER_LINE};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub set: String,
    pub hash: u64,
    pub words: usize,
    pub lines: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    NoHeader,
    BadHeader(String),
    BadLine(usize, String),
    Checksum(usize),
    Conflict(usize),
    Missing(Vec<usize>),
    NoEnd,
    WrongTable { expected: u64, found: u64 },
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaptureError::NoHeader => write!(f, "no SORFP-BEGIN line found (was EE console logging on?)"),
            CaptureError::BadHeader(s) => write!(f, "unreadable header: {s}"),
            CaptureError::BadLine(n, s) => write!(f, "log line {n}: unreadable result line: {s}"),
            CaptureError::Checksum(i) => write!(f, "result line {i}: checksum mismatch (garbled line)"),
            CaptureError::Conflict(i) => write!(f, "result line {i} appears twice with different contents"),
            CaptureError::Missing(v) => write!(
                f,
                "{} result lines missing (first: {}); the run may not have finished",
                v.len(),
                v[0]
            ),
            CaptureError::NoEnd => write!(f, "no SORFP-END line: the run did not finish"),
            CaptureError::WrongTable { expected, found } => write!(
                f,
                "capture was made by a different probe build (table {found:016x}, this tool builds {expected:016x})"
            ),
        }
    }
}

impl std::error::Error for CaptureError {}

fn hex32(s: &str) -> Option<u32> {
    (s.len() == 8)
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
}

pub fn line_check(index: u32, words: &[u32]) -> u32 {
    words.iter().fold(index, |c, &w| c.rotate_left(5) ^ w)
}

/// Parse the probe output out of `text`. If the log holds several runs, the
/// last complete one wins.
pub fn parse(text: &str) -> Result<(Header, Vec<u32>), CaptureError> {
    let mut last: Option<Result<(Header, Vec<u32>), CaptureError>> = None;
    let mut cur: Option<(Header, BTreeMap<usize, Vec<u32>>)> = None;
    let mut err: Option<CaptureError> = None;

    for (n, raw) in text.lines().enumerate() {
        let n = n + 1;
        if let Some(p) = raw.find("SORFP-BEGIN") {
            let t: Vec<&str> = raw[p..].split_whitespace().collect();
            let header = (|| {
                if t.len() != 6 || t[1] != FORMAT_VERSION.to_string() {
                    return None;
                }
                Some(Header {
                    set: t[2].to_string(),
                    hash: u64::from_str_radix(t[3], 16).ok()?,
                    words: usize::from_str_radix(t[4], 16).ok()?,
                    lines: usize::from_str_radix(t[5], 16).ok()?,
                })
            })();
            match header {
                Some(h) => {
                    cur = Some((h, BTreeMap::new()));
                    err = None;
                }
                None => err = Some(CaptureError::BadHeader(raw.trim().to_string())),
            }
            continue;
        }
        if raw.contains("SORFP-END") {
            if let Some((h, map)) = cur.take() {
                last = Some(match err.take() {
                    Some(e) => Err(e),
                    None => assemble(h, map),
                });
            }
            continue;
        }
        let Some(p) = raw.find("SORFP ") else {
            continue;
        };
        let Some((_, map)) = cur.as_mut() else {
            continue;
        };
        if err.is_some() {
            continue;
        }
        let t: Vec<&str> = raw[p + 6..].split_whitespace().collect();
        let parsed: Option<Vec<u32>> = t.iter().map(|s| hex32(s)).collect();
        match parsed {
            Some(v) if v.len() == WORDS_PER_LINE + 2 => {
                let idx = v[0];
                let words = &v[1..=WORDS_PER_LINE];
                if line_check(idx, words) != v[WORDS_PER_LINE + 1] {
                    err = Some(CaptureError::Checksum(idx as usize));
                    continue;
                }
                if let Some(old) = map.insert(idx as usize, words.to_vec()) {
                    if old != words {
                        err = Some(CaptureError::Conflict(idx as usize));
                    }
                }
            }
            _ => err = Some(CaptureError::BadLine(n, raw.trim().to_string())),
        }
    }
    match (last, cur) {
        (Some(r), _) => r,
        (None, Some(_)) => Err(err.unwrap_or(CaptureError::NoEnd)),
        (None, None) => Err(err.unwrap_or(CaptureError::NoHeader)),
    }
}

fn assemble(h: Header, map: BTreeMap<usize, Vec<u32>>) -> Result<(Header, Vec<u32>), CaptureError> {
    let missing: Vec<usize> = (0..h.lines).filter(|i| !map.contains_key(i)).collect();
    if !missing.is_empty() {
        return Err(CaptureError::Missing(missing));
    }
    let mut words: Vec<u32> = map.into_values().take(h.lines).flatten().collect();
    words.truncate(h.words);
    Ok((h, words))
}

/// Split the result buffer into per-case outputs.
pub fn split(cases: &[Case], words: &[u32]) -> Vec<Vec<u32>> {
    let mut at = 0;
    cases
        .iter()
        .map(|c| {
            let out = words[at..at + c.out_len()].to_vec();
            at += c.slot_words();
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(i: u32, w: [u32; 8]) -> String {
        let mut s = format!("SORFP {i:08x}");
        for x in w {
            s += &format!(" {x:08x}");
        }
        s + &format!(" {:08x}", line_check(i, &w))
    }

    #[test]
    fn parses_noisy_log() {
        let text = [
            "random emulator noise".to_string(),
            "[EEout] SORFP-BEGIN 1 full 0123456789abcdef 0000000a 00000002".into(),
            line(1, [9; 8]),
            format!("EE: {}", line(0, [1, 2, 3, 4, 5, 6, 7, 8])),
            line(1, [9; 8]),
            "SORFP-END".into(),
        ]
        .join("\r\n");
        let (h, w) = parse(&text).unwrap();
        assert_eq!(h.hash, 0x0123_4567_89ab_cdef);
        assert_eq!(w, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 9]);
    }

    #[test]
    fn rejects_bad_check_and_gaps() {
        let mut bad = line(0, [1; 8]);
        bad.replace_range(7..8, "f");
        let text = format!("SORFP-BEGIN 1 full 00 00000008 00000001\n{bad}\nSORFP-END\n");
        assert!(matches!(
            parse(&text),
            Err(CaptureError::Checksum(_)) | Err(CaptureError::BadLine(..))
        ));
        let text = "SORFP-BEGIN 1 full 00 00000010 00000002\nSORFP-END\n";
        assert!(matches!(parse(text), Err(CaptureError::Missing(_))));
        assert_eq!(parse("nothing"), Err(CaptureError::NoHeader));
    }
}
