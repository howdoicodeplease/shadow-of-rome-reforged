//! `c_enemy_plot`: enemy placement plot (`classENEMY_PLOT`): routes
//! ("emr" courses and nodes) and indicate areas.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classENEMY_PLOT::init()` at 0x3179c0.
///
/// Clears the course count/pointer, the indicate-area count and the five
/// per-group indicate-area id counts.
pub fn enemy_plot_init(g: &mut dyn Guest, plot: u32) {
    for off in [0u32, 4, 8, 16, 20, 24, 28, 32] {
        g.write_u32(plot.wrapping_add(off), 0);
    }
}

pub fn enemy_plot_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    enemy_plot_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Size of one indicate-area record.
const INDICATE_AREA_SIZE: u32 = 112;

/// Size of EE main RAM. A table walk of more than `EE_RAM_SIZE / stride`
/// records must leave RAM, where the original faults, so the loops below
/// stop there instead of spinning through billions of bad reads.
const EE_RAM_SIZE: u32 = 0x0200_0000;

/// Iteration bound for a table walk with records of `stride` bytes.
fn walk_limit(stride: u32) -> i32 {
    (EE_RAM_SIZE / stride) as i32
}

/// Guest address of the game's global random seed (`g_rng`).
pub const G_RNG: u32 = 0x004e_c270;

/// `classENEMY_PLOT::indicate_area_manage()` at 0x316680.
///
/// Releases indicate areas whose occupant (record +0xc) is gone: the
/// occupant's flag byte has bit 3 set, or its life (+0x382) is negative.
/// The area count (+0x8) is re-read after every record.
pub fn enemy_plot_indicate_area_manage(g: &mut dyn Guest, plot: u32) {
    let mut p = g.read_u32(plot.wrapping_add(12));
    if g.read_i32(plot.wrapping_add(8)) <= 0 {
        return;
    }
    let mut i = 0i32;
    loop {
        let q = g.read_u32(p.wrapping_add(12));
        if q != 0 && (g.read_u8(q) & 8 != 0 || g.read_i16(q.wrapping_add(898)) < 0) {
            g.write_u32(p.wrapping_add(12), 0);
        }
        i += 1;
        p = p.wrapping_add(INDICATE_AREA_SIZE);
        if i >= g.read_i32(plot.wrapping_add(8)) || i >= walk_limit(INDICATE_AREA_SIZE) {
            break;
        }
    }
}

pub fn enemy_plot_indicate_area_manage_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    enemy_plot_indicate_area_manage(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classENEMY_PLOT::rel_indicate_area_clear(int, int, classCHARACTER*)` at 0x3166f0.
///
/// Frees every indicate area of group `group` and sub-id `sub` (-1 = any)
/// held by `chara`. The area count (+0x8) is re-read after every record.
pub fn enemy_plot_rel_indicate_area_clear(
    g: &mut dyn Guest,
    plot: u32,
    group: i32,
    sub: i32,
    chara: u32,
) {
    let mut p = g.read_u32(plot.wrapping_add(12));
    if g.read_i32(plot.wrapping_add(8)) <= 0 {
        return;
    }
    let mut i = 0i32;
    loop {
        if g.read_u8(p.wrapping_add(1)) as i32 == group
            && (g.read_u8(p.wrapping_add(2)) as i32 == sub || sub == -1)
            && g.read_u32(p.wrapping_add(12)) == chara
        {
            g.write_u32(p.wrapping_add(12), 0);
        }
        i += 1;
        p = p.wrapping_add(INDICATE_AREA_SIZE);
        if i >= g.read_i32(plot.wrapping_add(8)) || i >= walk_limit(INDICATE_AREA_SIZE) {
            break;
        }
    }
}

pub fn enemy_plot_rel_indicate_area_clear_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    enemy_plot_rel_indicate_area_clear(g, i[0] as u32, i[1] as i32, i[2] as i32, i[3] as u32);
    (0, Ps2F32::ZERO)
}

/// Shared search of the two `free_indicate_area_get` variants: the first
/// unoccupied area of `group` / `sub` (-1 = any), or 0.
fn free_indicate_area_find(g: &mut dyn Guest, plot: u32, group: i32, sub: i32) -> u32 {
    let count = g.read_i32(plot.wrapping_add(8));
    let mut p = g.read_u32(plot.wrapping_add(12));
    for _ in 0..count.min(walk_limit(INDICATE_AREA_SIZE)) {
        if g.read_u8(p.wrapping_add(1)) as i32 == group
            && (g.read_u8(p.wrapping_add(2)) as i32 == sub || sub == -1)
            && g.read_u32(p.wrapping_add(12)) == 0
        {
            return p;
        }
        p = p.wrapping_add(INDICATE_AREA_SIZE);
    }
    0
}

/// `classENEMY_PLOT::free_indicate_area_get_opt(int, int, int)` at 0x316760.
///
/// Returns the first unoccupied indicate area of `group` / `sub` (-1 = any),
/// or 0. The third argument is unused.
pub fn enemy_plot_free_indicate_area_get_opt(
    g: &mut dyn Guest,
    plot: u32,
    group: i32,
    sub: i32,
    _opt: i32,
) -> u32 {
    free_indicate_area_find(g, plot, group, sub)
}

pub fn enemy_plot_free_indicate_area_get_opt_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = enemy_plot_free_indicate_area_get_opt(
        g,
        i[0] as u32,
        i[1] as i32,
        i[2] as i32,
        i[3] as i32,
    );
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classENEMY_PLOT::free_indicate_area_get(int, int)` at 0x3168c0.
///
/// Returns the first unoccupied indicate area of `group` / `sub` (-1 = any),
/// or 0.
pub fn enemy_plot_free_indicate_area_get(
    g: &mut dyn Guest,
    plot: u32,
    group: i32,
    sub: i32,
) -> u32 {
    free_indicate_area_find(g, plot, group, sub)
}

pub fn enemy_plot_free_indicate_area_get_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = enemy_plot_free_indicate_area_get(g, i[0] as u32, i[1] as i32, i[2] as i32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classENEMY_PLOT::emr_next_node_get(EMPLOT_EMR_NODE_WORK*)` at 0x3170c0.
///
/// Picks a random successor of a route node: steps the global seed
/// (`rng = ((rng << 1) + (rng >> 31) + 1) ^ 0x873ca9e5`) and returns link
/// `rng % count` from the table at +0x10 (count at +0x4), or 0 when the node
/// has no successors.
pub fn enemy_plot_emr_next_node_get(g: &mut dyn Guest, _plot: u32, node: u32) -> u32 {
    if g.read_u32(node.wrapping_add(4)) == 0 {
        return 0;
    }
    let rng = g.read_u32(G_RNG);
    let rng = (rng << 1).wrapping_add(rng >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(G_RNG, rng);
    let count = g.read_u32(node.wrapping_add(4));
    // divu by zero (only if the seed store aliased the count) leaves HI = rs.
    let k = rng.checked_rem(count).unwrap_or(rng);
    g.read_u32((k << 2).wrapping_add(node).wrapping_add(16))
}

pub fn enemy_plot_emr_next_node_get_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = enemy_plot_emr_next_node_get(g, i[0] as u32, i[1] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classENEMY_PLOT::node_work_get_id(EMPLOT_EMR_COURSE_WORK*, int)` at 0x3174a0.
///
/// Finds the node work (0x30-byte records at course +0x4, count at +0x2)
/// whose id halfword equals `id`; 0 if none.
pub fn enemy_plot_node_work_get_id(g: &mut dyn Guest, _plot: u32, course: u32, id: i32) -> u32 {
    let mut p = g.read_u32(course.wrapping_add(4));
    if p == 0 {
        return 0;
    }
    let count = g.read_i16(course.wrapping_add(2)) as i32;
    for _ in 0..count {
        if g.read_u16(p) as i32 == id {
            return p;
        }
        p = p.wrapping_add(48);
    }
    0
}

pub fn enemy_plot_node_work_get_id_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = enemy_plot_node_work_get_id(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classENEMY_PLOT::course_work_get_id(int)` at 0x317500.
///
/// Finds the course work (8-byte records at +0x4, count at +0x0) whose id
/// halfword equals `id`; 0 if none.
pub fn enemy_plot_course_work_get_id(g: &mut dyn Guest, plot: u32, id: i32) -> u32 {
    let mut p = g.read_u32(plot.wrapping_add(4));
    if p == 0 {
        return 0;
    }
    let count = g.read_i32(plot);
    for _ in 0..count.min(walk_limit(8)) {
        if g.read_u16(p) as i32 == id {
            return p;
        }
        p = p.wrapping_add(8);
    }
    0
}

pub fn enemy_plot_course_work_get_id_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = enemy_plot_course_work_get_id(g, i[0] as u32, i[1] as i32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// Guest address of the global `Enemy_plot` instance.
pub const ENEMY_PLOT: u32 = 0x0055_6a10;

/// `classENEMY_PLOT::emr_node_get(int, int)` at 0x3173c0.
///
/// Looks up node `node_id` of course `course_id` in the global `Enemy_plot`
/// (not `this`): first the course (8-byte records), then the node (0x30-byte
/// records, count re-read each step). Returns 0 when either is missing.
pub fn enemy_plot_emr_node_get(g: &mut dyn Guest, _plot: u32, course_id: i32, node_id: i32) -> u32 {
    let mut course = g.read_u32(ENEMY_PLOT.wrapping_add(4));
    if course != 0 {
        let num = g.read_i32(ENEMY_PLOT);
        let mut found = 0;
        for _ in 0..num.min(walk_limit(8)) {
            if g.read_u16(course) as i32 == course_id {
                found = course;
                break;
            }
            course = course.wrapping_add(8);
        }
        course = found;
    }
    if course == 0 {
        return 0;
    }
    let mut p = g.read_u32(course.wrapping_add(4));
    if p == 0 {
        return 0;
    }
    if g.read_i16(course.wrapping_add(2)) <= 0 {
        return 0;
    }
    let mut i = 0i32;
    loop {
        if g.read_u16(p) as i32 == node_id {
            return p;
        }
        i += 1;
        p = p.wrapping_add(48);
        if i >= g.read_i16(course.wrapping_add(2)) as i32 {
            return 0;
        }
    }
}

pub fn enemy_plot_emr_node_get_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = enemy_plot_emr_node_get(g, i[0] as u32, i[1] as i32, i[2] as i32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// Steps the global random seed as the game's `RAND_STEP` does and returns
/// the new value.
fn rand_step(g: &mut dyn Guest) -> u32 {
    let rng = g.read_u32(G_RNG);
    let rng = (rng << 1).wrapping_add(rng >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(G_RNG, rng);
    rng
}

/// `classENEMY_PLOT::emr_prev_node_get(EMPLOT_EMR_NODE_WORK*, int)` at 0x316f40.
///
/// Picks a random predecessor of `node` on course `course_id` (global
/// `Enemy_plot`): collects the ids of every node whose link list (byte ids
/// at +0x8, count +0x4) contains `node`'s id, steps the seed and returns the
/// node at index `ids[rng % n]` of the course's node array, or 0.
///
/// The original keeps the ids in a 4-entry stack array and overruns it when
/// more nodes link in; the port keeps them all, which reads back the same.
/// Link walks stop after `EE_RAM_SIZE` link bytes in total: real nodes hold
/// at most 0x28 links, and the original cannot finish a longer walk within
/// the tester's step limit.
pub fn enemy_plot_emr_prev_node_get(
    g: &mut dyn Guest,
    _plot: u32,
    node: u32,
    course_id: i32,
) -> u32 {
    let mut course = g.read_u32(ENEMY_PLOT.wrapping_add(4));
    if course != 0 {
        let num = g.read_i32(ENEMY_PLOT);
        let mut found = 0;
        for _ in 0..num.min(walk_limit(8)) {
            if g.read_u16(course) as i32 == course_id {
                found = course;
                break;
            }
            course = course.wrapping_add(8);
        }
        course = found;
    }
    if course == 0 {
        return 0;
    }
    let mut tmp = g.read_u32(course.wrapping_add(4));
    if tmp == 0 {
        return 0;
    }
    let mut ids: Vec<u16> = Vec::new();
    let mut budget = EE_RAM_SIZE;
    let mut i = 0i32;
    while i < g.read_i16(course.wrapping_add(2)) as i32 {
        let mut j = 0i32;
        while j < g.read_i32(tmp.wrapping_add(4)) && budget > 0 {
            budget -= 1;
            let link = g.read_u8(tmp.wrapping_add(j as u32).wrapping_add(8)) as u16;
            if link == g.read_u16(node) {
                ids.push(g.read_u16(tmp));
            }
            j += 1;
        }
        i += 1;
        tmp = tmp.wrapping_add(48);
    }
    if ids.is_empty() {
        return 0;
    }
    let rng = rand_step(g);
    let k = rng % ids.len() as u32;
    let base = g.read_u32(course.wrapping_add(4));
    base.wrapping_add(ids[k as usize] as u32 * 48)
}

pub fn enemy_plot_emr_prev_node_get_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = enemy_plot_emr_prev_node_get(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
