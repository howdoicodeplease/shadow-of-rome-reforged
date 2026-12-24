//! The replacements read so far, each with the area it was last asked for
//! in: what areas left behind asked for goes again ([`Kept::trim`]). It
//! used to stay until the game closed, about 30 MB for a texture with all
//! its maps, and a few areas came to several GB.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

use sor_gs::tex::Replacement;

/// Kept for good: menu and HUD pictures.
const PINNED: u64 = u64::MAX;

struct Entry {
    rep: Option<Arc<Replacement>>,
    /// The area it was last asked for in, or [`PINNED`].
    area: u64,
}

pub(super) struct Kept<K> {
    map: HashMap<K, Entry>,
    area: u64,
}

impl<K: Copy + Eq + Hash + Ord> Kept<K> {
    pub(super) fn new() -> Kept<K> {
        Kept { map: HashMap::new(), area: 0 }
    }

    pub(super) fn new_area(&mut self) {
        self.area += 1;
    }

    /// What was read for `k` (Some(None): there is nothing), now in use by
    /// this area. That ends a pin: while an area loads, its own textures
    /// are drawn the menu's way for a picture or two.
    pub(super) fn get(&mut self, k: &K) -> Option<Option<Arc<Replacement>>> {
        let e = self.map.get_mut(k)?;
        e.area = self.area;
        Some(e.rep.clone())
    }

    pub(super) fn has(&self, k: &K) -> bool {
        self.map.contains_key(k)
    }

    pub(super) fn insert(&mut self, k: K, rep: Option<Arc<Replacement>>) {
        self.map.insert(k, Entry { rep, area: self.area });
    }

    pub(super) fn pin(&mut self, k: &K) {
        if let Some(e) = self.map.get_mut(k) {
            e.area = PINNED;
        }
    }

    pub(super) fn clear(&mut self) {
        self.map.clear();
    }

    /// Takes out what this area has not asked for, except `keep` bytes of
    /// it: `wanted` first, then the areas seen last. Gives what goes and
    /// the bytes of the rest.
    pub(super) fn trim(&mut self, keep: usize, wanted: &HashSet<K>) -> (Vec<Arc<Replacement>>, usize) {
        let mut old: Vec<(bool, u64, K, usize)> = self
            .map
            .iter()
            .filter(|(_, e)| e.area < self.area)
            .filter_map(|(k, e)| Some((!wanted.contains(k), u64::MAX - e.area, *k, e.rep.as_ref()?.bytes())))
            .collect();
        old.sort_unstable();
        let (mut stays, mut gone) = (0, Vec::new());
        for (_, _, k, bytes) in old {
            if stays + bytes <= keep {
                stays += bytes;
            } else {
                gone.extend(self.map.remove(&k).and_then(|e| e.rep));
            }
        }
        (gone, stays)
    }

    /// Bytes of this area's and the pinned ones, and of the others.
    pub(super) fn bytes(&self) -> [usize; 2] {
        let mut n = [0; 2];
        for e in self.map.values() {
            n[usize::from(e.area < self.area)] += e.rep.as_ref().map_or(0, |r| r.bytes());
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rep(id: u64, texels: usize) -> Option<Arc<Replacement>> {
        Some(Arc::new(Replacement { id, width: texels as u32, height: 1, texels: vec![0; texels], maps: Vec::new() }))
    }

    #[test]
    fn areas_left_behind_let_go_of_theirs() {
        let mut k = Kept::new();
        k.new_area();
        for id in 1..=4u64 {
            k.insert(id, rep(id, 10));
        }
        k.insert(9, None);
        k.pin(&4);
        // The same area: all of it is in use.
        assert_eq!((k.trim(0, &HashSet::new()).0.len(), k.bytes()), (0, [160, 0]));
        k.new_area();
        assert!(k.get(&1).is_some_and(|r| r.is_some()));
        assert_eq!(k.bytes(), [80, 80]);
        // Room for one: the one wanted next.
        let (gone, stays) = k.trim(40, &HashSet::from([3]));
        assert_eq!((gone.iter().map(|r| r.id).collect::<Vec<_>>(), stays), (vec![2], 40));
        // In use, pinned, wanted and known to have nothing: still there.
        assert!([1, 3, 4, 9].iter().all(|id| k.has(id)) && !k.has(&2));
        k.new_area();
        k.new_area();
        // The area seen last keeps its own before older ones.
        k.insert(5, rep(5, 10));
        k.new_area();
        let (gone, _) = k.trim(40, &HashSet::new());
        assert_eq!(gone.iter().map(|r| r.id).collect::<Vec<_>>(), [1, 3]);
        assert!(k.has(&5) && k.has(&4));
        // Drawn by an area after all: goes with it.
        k.get(&4);
        k.new_area();
        assert_eq!(k.trim(0, &HashSet::new()).0.len(), 2);
    }
}
