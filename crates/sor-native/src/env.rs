//! Environment switches read in every picture.
//!
//! The renderer asks for some 60 `SOR_...` switches again and again, ~850
//! times a picture in a street. Each time the system searches the whole
//! environment (Windows behind a lock, after turning the name into UTF-16).
//! These answer from a table each thread keeps: the first look is the real
//! one, so a switch is what it was when the game started. Code that changes
//! a variable while running (tests) must read it with `std::env`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::env::VarError;
use std::ffi::OsString;

thread_local! {
    static SEEN: RefCell<HashMap<(usize, usize), Option<OsString>, Quick>> = RefCell::new(HashMap::default());
}

type Quick = std::hash::BuildHasherDefault<Mix>;

/// The key is an address and a length: mixing them is all it takes.
#[derive(Default)]
struct Mix(u64);

impl std::hash::Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_usize(b as usize);
        }
    }
    fn write_usize(&mut self, n: usize) {
        self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

/// `std::env::var_os`, looked up once a thread.
pub fn var_os(name: &'static str) -> Option<OsString> {
    SEEN.with_borrow_mut(|s| s.entry((name.as_ptr() as usize, name.len())).or_insert_with(|| std::env::var_os(name)).clone())
}

/// `std::env::var`, looked up once a thread.
pub fn var(name: &'static str) -> Result<String, VarError> {
    var_os(name).ok_or(VarError::NotPresent)?.into_string().map_err(VarError::NotUnicode)
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_as_the_system() {
        for _ in 0..2 {
            for n in ["PATH", "HOME", "SOR_NO_SUCH_SWITCH"] {
                assert_eq!(super::var_os(n), std::env::var_os(n));
                assert_eq!(super::var(n), std::env::var(n));
            }
        }
    }
}
