//! What the drawing code asks for many times a picture, made cheap.
//!
//! - [`HashMap`] and [`HashSet`]: the standard library's own tables (it is
//!   built on hashbrown) with hashbrown's fast hasher in place of SipHash,
//!   which guards against made-up keys from the network. The renderer's
//!   keys are its own. As with the standard ones, the order of iteration is
//!   random and nothing may lean on it.
//! - [`env`]: environment switches (`SOR_...`) read from the system once.
//!   Several were read hundreds of times a picture, each time a search
//!   through the whole environment and a new `String`.

pub use hashbrown::hash_map;
pub use hashbrown::{HashMap, HashSet};

/// Environment switches, each read from the system the first time it is
/// asked for and kept. For switches that hold for the whole run: a value
/// the program itself sets later is not seen.
pub mod env {
    use std::cell::RefCell;
    use std::env::VarError;
    use std::sync::{OnceLock, RwLock};

    type Table = RwLock<crate::HashMap<&'static str, Option<&'static str>>>;

    fn table() -> &'static Table {
        static T: OnceLock<Table> = OnceLock::new();
        T.get_or_init(Table::default)
    }

    thread_local! {
        /// What this thread asked before, by where the name is: names are
        /// `'static`, so the same place is always the same name.
        static ASKED: RefCell<crate::HashMap<(usize, usize), Option<&'static str>>> = RefCell::default();
    }

    /// As [`std::env::var`] (a value that is not Unicode counts as not set).
    pub fn var(name: &'static str) -> Result<&'static str, VarError> {
        let at = (name.as_ptr() as usize, name.len());
        ASKED.with_borrow_mut(|t| *t.entry(at).or_insert_with(|| any(name))).ok_or(VarError::NotPresent)
    }

    /// As `std::env::var_os`.
    pub fn var_os(name: &'static str) -> Option<&'static str> {
        var(name).ok()
    }

    /// [`var`] for a name put together at run time.
    pub fn any(name: &str) -> Option<&'static str> {
        let known = table().read().unwrap_or_else(|e| e.into_inner()).get(name).copied();
        known.unwrap_or_else(|| read(name))
    }

    // Each name and value is kept for the whole run: a few hundred short
    // strings, once.
    #[cold]
    fn read(name: &str) -> Option<&'static str> {
        let v = std::env::var(name).ok().map(|v| &*v.leak());
        let mut t = table().write().unwrap_or_else(|e| e.into_inner());
        *t.entry(String::leak(name.to_owned())).or_insert(v)
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn same_as_the_system() {
            for (k, v) in std::env::vars() {
                assert_eq!(super::any(&k), Some(v.as_str()), "{k}");
                assert_eq!(super::any(&k), Some(v.as_str()), "{k}, asked again");
            }
            assert_eq!(super::var("PATH").ok(), super::any("PATH"));
            assert_eq!(super::var("PATH").ok(), super::any("PATH"));
            assert!(super::var("SOR_NOT_A_SWITCH").is_err());
            assert!(super::var_os("SOR_NOT_A_SWITCH").is_none());
        }
    }
}
