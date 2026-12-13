//! `fullscreen.csv`: the UI textures that are full-screen pictures or
//! strips of one (512 wide, 256 or more tall), for 16:9 versions.

use std::collections::BTreeMap;
use std::path::Path;

use crate::textures::{place, Found};

pub fn write(found: &BTreeMap<u64, Found>, dir: &Path) -> Result<(), String> {
    let mut csv = String::from("id,folder,width,height,image0_file,original_name,part,picture,palette,pictures_in_file\n");
    for f in found.values() {
        let folder = place(&f.sources);
        if !folder.starts_with("ui/") || f.image.width < 512 || f.image.height < 256 {
            continue;
        }
        let s = &f.sources[0];
        let n = f.sources.iter().filter(|x| x.file == s.file && x.part == s.part).count();
        csv.push_str(&format!(
            "{:016x},{folder},{},{},{:04},{},{},{},{},{n}\n",
            f.image.id,
            f.image.width,
            f.image.height,
            s.file,
            s.name.replace(',', "_"),
            s.part,
            s.pix,
            s.palette
        ));
    }
    std::fs::write(dir.join("fullscreen.csv"), csv).map_err(|e| e.to_string())
}
