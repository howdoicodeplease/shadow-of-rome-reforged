//! `printf` and `sprintf` from the game's newlib.
//!
//! `sprintf` matters: the game builds file and memory card names with it,
//! so its output must be byte-identical to the original. The formatter here
//! follows newlib's `vfprintf` for the conversions C code uses (`d i u o x X
//! c s p f F e E g G %`, flags `- + space # 0`, width and precision,
//! including `*`, and the `h l ll` length modifiers; this newlib reads
//! `hh` as `h`). `tests/oracle_printf.rs`
//! compares it with the original routine on `ee-oracle`.
//!
//! Variadic arguments arrive as the EE passes them: one 64-bit register (or
//! stack slot) each, integers sign-extended, a `double` as its 64 bits.
//!
//! Not reproduced: newlib lazily initialises its reentrancy structure on
//! the first call (stores into its own globals); nothing in the game reads
//! that structure.

use crate::mem::{read_cstr, write_cstr, GuestMem};

/// Formats `fmt` with `args`, reading `%s` strings from guest memory.
pub fn format(m: &mut dyn GuestMem, fmt: &[u8], args: &[u64]) -> Vec<u8> {
    format_counted(m, fmt, args).0
}

/// [`format`], plus the count newlib's `vfprintf` returns. The two differ
/// in one case, a quirk of this newlib that the oracle test pins: `%f`
/// with precision 0 (no `#`) of a non-zero value that rounds to 0 sizes
/// its field as if a decimal point followed the `0`. The point is not
/// printed, but the field is padded one less and counted one more.
pub fn format_counted(m: &mut dyn GuestMem, fmt: &[u8], args: &[u64]) -> (Vec<u8>, usize) {
    let mut out = Vec::new();
    let mut phantom_total = 0usize;
    let mut ai = 0usize;
    let next = |ai: &mut usize| -> u64 {
        let v = args.get(*ai).copied().unwrap_or(0);
        *ai += 1;
        v
    };
    let mut i = 0;
    while i < fmt.len() {
        let c = fmt[i];
        i += 1;
        if c != b'%' {
            out.push(c);
            continue;
        }
        // Flags.
        let (mut left, mut plus, mut space, mut alt, mut zero) =
            (false, false, false, false, false);
        while i < fmt.len() {
            match fmt[i] {
                b'-' => left = true,
                b'+' => plus = true,
                b' ' => space = true,
                b'#' => alt = true,
                b'0' => zero = true,
                _ => break,
            }
            i += 1;
        }
        // Width.
        let mut width = 0usize;
        if fmt.get(i) == Some(&b'*') {
            i += 1;
            let w = next(&mut ai) as i32;
            if w < 0 {
                left = true;
            }
            width = w.unsigned_abs() as usize;
        } else {
            while let Some(d @ b'0'..=b'9') = fmt.get(i) {
                width = width * 10 + usize::from(d - b'0');
                i += 1;
            }
        }
        // Precision.
        let mut prec: Option<usize> = None;
        if fmt.get(i) == Some(&b'.') {
            i += 1;
            if fmt.get(i) == Some(&b'*') {
                i += 1;
                let p = next(&mut ai) as i32;
                prec = (p >= 0).then_some(p as usize);
            } else {
                let mut p = 0usize;
                while let Some(d @ b'0'..=b'9') = fmt.get(i) {
                    p = p * 10 + usize::from(d - b'0');
                    i += 1;
                }
                prec = Some(p);
            }
        }
        // Length.
        let mut len = 0i8; // -1 h, 0 int, 1 l, 2 ll
        loop {
            match fmt.get(i) {
                // This newlib predates `hh`: a second `h` changes nothing.
                Some(b'h') => len = -1,
                Some(b'l') => len = if len == 1 { 2 } else { 1 },
                Some(b'q') | Some(b'L') => len = 2,
                _ => break,
            }
            i += 1;
        }
        let Some(&conv) = fmt.get(i) else {
            break;
        };
        i += 1;

        let mut body: Vec<u8>;
        let mut sign: &[u8] = b"";
        let mut prefix: &[u8] = b"";
        let numeric;
        match conv {
            b'd' | b'i' => {
                let raw = next(&mut ai);
                // `long` is 64 bits on the EE, like `long long`.
                let v: i64 = match len {
                    -1 => i64::from(raw as i16),
                    1 | 2 => raw as i64,
                    _ => i64::from(raw as i32),
                };
                sign = if v < 0 {
                    b"-"
                } else if plus {
                    b"+"
                } else if space {
                    b" "
                } else {
                    b""
                };
                body = digits(v.unsigned_abs(), 10, false, prec);
                numeric = true;
            }
            b'u' | b'o' | b'x' | b'X' | b'p' => {
                let raw = next(&mut ai);
                let v: u64 = match (conv, len) {
                    (b'p', _) => u64::from(raw as u32),
                    (_, -1) => u64::from(raw as u16),
                    (_, 1 | 2) => raw,
                    _ => u64::from(raw as u32),
                };
                let (base, upper) = match conv {
                    b'o' => (8, false),
                    b'x' | b'p' => (16, false),
                    b'X' => (16, true),
                    _ => (10, false),
                };
                body = digits(v, base, upper, prec);
                if conv == b'p' || (alt && v != 0 && base == 16) {
                    prefix = if upper { b"0X" } else { b"0x" };
                }
                if alt && base == 8 && body.first() != Some(&b'0') {
                    body.insert(0, b'0');
                }
                numeric = true;
            }
            b'c' => {
                body = vec![next(&mut ai) as u8];
                numeric = false;
            }
            b's' => {
                let p = next(&mut ai) as u32;
                body = if p == 0 {
                    b"(null)".to_vec()
                } else {
                    read_cstr(m, p)
                };
                if let Some(pr) = prec {
                    body.truncate(pr);
                }
                numeric = false;
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                let v = f64::from_bits(next(&mut ai));
                sign = if v.is_sign_negative() && !v.is_nan() {
                    b"-"
                } else if plus {
                    b"+"
                } else if space {
                    b" "
                } else {
                    b""
                };
                body = float(v.abs(), conv, prec.unwrap_or(6), alt);
                numeric = v.is_finite();
            }
            b'%' => {
                out.push(b'%');
                continue;
            }
            b'n' => {
                let p = next(&mut ai) as u32;
                m.write_u32(p, out.len() as u32);
                continue;
            }
            other => {
                // newlib prints an unknown conversion character as itself.
                out.push(other);
                continue;
            }
        }
        let mut phantom = 0usize;
        if matches!(conv, b'f' | b'F') && prec == Some(0) && !alt && body == b"0" {
            let raw = args.get(ai.wrapping_sub(1)).copied().unwrap_or(0);
            if f64::from_bits(raw) != 0.0 {
                phantom = 1;
            }
        }
        phantom_total += phantom;
        let content = sign.len() + prefix.len() + body.len() + phantom;
        let pad = width.saturating_sub(content);
        // The 0 flag is ignored with '-' and, for integers, with a precision.
        let int_conv = matches!(conv, b'd' | b'i' | b'u' | b'o' | b'x' | b'X' | b'p');
        let zero_pad = zero && !left && numeric && !(int_conv && prec.is_some());
        if !left && !zero_pad {
            out.extend(std::iter::repeat(b' ').take(pad));
        }
        out.extend_from_slice(sign);
        out.extend_from_slice(prefix);
        if zero_pad {
            out.extend(std::iter::repeat(b'0').take(pad));
        }
        out.extend_from_slice(&body);
        if left {
            out.extend(std::iter::repeat(b' ').take(pad));
        }
    }
    let n = out.len() + phantom_total;
    (out, n)
}

fn digits(mut v: u64, base: u64, upper: bool, prec: Option<usize>) -> Vec<u8> {
    let set: &[u8; 16] = if upper {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut d = Vec::new();
    while v > 0 {
        d.push(set[(v % base) as usize]);
        v /= base;
    }
    let min = prec.unwrap_or(1);
    while d.len() < min {
        d.push(b'0');
    }
    d.reverse();
    d
}

fn float(v: f64, conv: u8, prec: usize, alt: bool) -> Vec<u8> {
    let upper = conv.is_ascii_uppercase();
    if v.is_infinite() {
        return if upper {
            b"INF".to_vec()
        } else {
            b"inf".to_vec()
        };
    }
    if v.is_nan() {
        return if upper {
            b"NAN".to_vec()
        } else {
            b"nan".to_vec()
        };
    }
    let s = match conv | 0x20 {
        b'f' => {
            let mut s = format!("{v:.prec$}");
            if alt && prec == 0 {
                s.push('.');
            }
            s
        }
        b'e' => exp(v, prec, alt),
        _ => {
            // %g: precision 0 counts as 1; choose by the exponent of the
            // value rounded to `p` significant digits.
            let p = prec.max(1);
            let x = if v == 0.0 {
                0
            } else {
                let e = exp(v, p - 1, false);
                e[e.find('e').map_or(0, |k| k + 1)..]
                    .parse::<i32>()
                    .unwrap_or(0)
            };
            let mut s = if x < -4 || x >= p as i32 {
                exp(v, p - 1, alt)
            } else {
                let decimals = (p as i32 - 1 - x).max(0) as usize;
                format!("{v:.decimals$}")
            };
            if !alt {
                s = strip_zeros(&s);
            }
            s
        }
    };
    let s = if upper { s.to_uppercase() } else { s };
    s.into_bytes()
}

/// `d.ddde±XX` with at least two exponent digits.
fn exp(v: f64, prec: usize, alt: bool) -> String {
    let s = format!("{v:.prec$e}");
    let (mant, e) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let mut mant = mant.to_string();
    if alt && prec == 0 {
        mant.push('.');
    }
    format!(
        "{mant}e{}{:02}",
        if e < 0 { '-' } else { '+' },
        e.unsigned_abs()
    )
}

fn strip_zeros(s: &str) -> String {
    let (mant, tail) = match s.find('e') {
        Some(k) => (&s[..k], &s[k..]),
        None => (s, ""),
    };
    let mant = if mant.contains('.') {
        mant.trim_end_matches('0').trim_end_matches('.')
    } else {
        mant
    };
    format!("{mant}{tail}")
}

/// `sprintf(buf, fmt, ...)`: writes the string and its NUL, returns the
/// length. `args` are the variadic arguments after `fmt`.
pub fn sprintf(m: &mut dyn GuestMem, buf: u32, fmt: u32, args: &[u64]) -> i32 {
    let f = read_cstr(m, fmt);
    let (s, n) = format_counted(m, &f, args);
    write_cstr(m, buf, &s);
    n as i32
}

/// `printf(fmt, ...)`: the text for the log, and its length (the result).
pub fn printf(m: &mut dyn GuestMem, fmt: u32, args: &[u64]) -> (Vec<u8>, i32) {
    let f = read_cstr(m, fmt);
    let (s, n) = format_counted(m, &f, args);
    (s, n as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::PagedMem;

    fn f(fmt: &str, args: &[u64]) -> String {
        let mut m = PagedMem::new();
        write_cstr(&mut m, 0x9000, b"hello");
        String::from_utf8(format(&mut m, fmt.as_bytes(), args)).unwrap()
    }

    #[test]
    fn integers() {
        assert_eq!(
            f("%d|%5d|%-5d|%05d", &[(-12i64) as u64, 42, 42, 42]),
            "-12|   42|42   |00042"
        );
        assert_eq!(f("%+d % d %.3d", &[5, 5, 5]), "+5  5 005");
        assert_eq!(
            f("%x %X %#x %08x %o %#o", &[255, 255, 255, 0xbeef, 8, 8]),
            "ff FF 0xff 0000beef 10 010"
        );
        assert_eq!(f("%u", &[(-1i64) as u64]), "4294967295");
        assert_eq!(f("%hd %hhu", &[0x1_ffff, 0x1ff]), "-1 511");
        assert_eq!(f("%lld", &[u64::MAX]), "-1");
        assert_eq!(f("%p", &[0x4c_9230]), "0x4c9230");
        assert_eq!(f("%*d|%-*d", &[4, 7, 3, 7]), "   7|7  ");
        assert_eq!(f("%.0d|", &[0]), "|");
    }

    #[test]
    fn strings_and_chars() {
        assert_eq!(
            f(
                "[%s] [%.3s] [%8s] [%c]",
                &[0x9000, 0x9000, 0x9000, u64::from(b'Z')]
            ),
            "[hello] [hel] [   hello] [Z]"
        );
        assert_eq!(f("%s", &[0]), "(null)");
        assert_eq!(f("100%%", &[]), "100%");
    }

    #[test]
    fn floats() {
        let d = |x: f64| x.to_bits();
        assert_eq!(f("%f", &[d(1.5)]), "1.500000");
        assert_eq!(
            f("%.2f|%8.3f|%-8.1f|", &[d(3.25), d(-2.5), d(0.25)]),
            "3.25|  -2.500|0.2     |"
        );
        assert_eq!(f("%e", &[d(12345.678)]), "1.234568e+04");
        assert_eq!(
            f("%g %g %g", &[d(0.0001), d(100000.0), d(1e6)]),
            "0.0001 100000 1e+06"
        );
        assert_eq!(f("%g", &[d(0.00001234)]), "1.234e-05");
        assert_eq!(f("%05.1f", &[d(-1.25)]), "-01.2");
    }

    #[test]
    fn newlib_zero_precision_quirk() {
        // Pinned by tests/oracle_printf.rs against the original.
        let mut m = PagedMem::new();
        let d = |x: f64| x.to_bits();
        assert_eq!(
            format_counted(&mut m, b"%.0f", &[d(0.1)]),
            (b"0".to_vec(), 2)
        );
        assert_eq!(
            format_counted(&mut m, b"%4.0f", &[d(-0.3)]),
            (b" -0".to_vec(), 4)
        );
        assert_eq!(
            format_counted(&mut m, b"%.0f", &[d(0.0)]),
            (b"0".to_vec(), 1)
        );
        assert_eq!(
            format_counted(&mut m, b"%.0f", &[d(0.7)]),
            (b"1".to_vec(), 1)
        );
    }

    #[test]
    fn sprintf_writes_nul_and_returns_length() {
        let mut m = PagedMem::new();
        write_cstr(&mut m, 0x100, b"AREA%03d.BIN");
        assert_eq!(sprintf(&mut m, 0x200, 0x100, &[7]), 11);
        assert_eq!(read_cstr(&mut m, 0x200), b"AREA007.BIN");
        assert_eq!(m.read_u8(0x20b), 0);
    }
}
