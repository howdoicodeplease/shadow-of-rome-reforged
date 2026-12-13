//! Findings recorded while porting batch 4, for the tunables registry and
//! the input layer (see the engineering plan). Values are what the retail
//! code uses; names are suggestions. Frames are 60 Hz ticks.

/// A gameplay constant found in a ported function: a candidate entry for the
/// tunables registry.
pub struct Tunable {
    pub func: u32,
    pub name: &'static str,
    pub value: &'static str,
    pub note: &'static str,
}

/// Candidate gameplay constants.
pub const TUNABLES: &[Tunable] = &[
    Tunable { func: 0x35e520, name: "em22_guard_block_timer", value: "40", note: "frames of guard when the target has condition bit 0x80000000" },
    Tunable { func: 0x35e890, name: "em22_mode_life_ratios", value: "2/3, 1/3", note: "life fractions that move em22 to mode 1 and mode 2" },
    Tunable { func: 0x35ea70, name: "em22_target_down_range", value: "200.0", note: "max XZ distance to a downed target for the finisher (action 25)" },
    Tunable { func: 0x35ea70, name: "em22_target_down_rear_angle", value: "0x600 / 4096", note: "facing difference (about 135 degrees) for the finisher" },
    Tunable { func: 0x368fb0, name: "em43_alone_retarget_timer", value: "300 + rand%120", note: "frames before em43 switches to action 5" },
    Tunable { func: 0x3692d0, name: "em43_offensive_min_timer", value: "300", note: "attack timer floor while player state bits 0x42 are set" },
    Tunable { func: 0x376000, name: "em2e_player_search_range", value: "800.0 + margin(+0x9a8)", note: "em2e targets the player inside this" },
    Tunable { func: 0x376090, name: "em2e_dist_bands", value: "1200.0, 500.0, 170.0", note: "target distance bands 4/3/2/1" },
    Tunable { func: 0x378c30, name: "em2e_battle_timer_far_dist", value: "2500.0", note: "beyond it the battle timer counts down 10 per frame instead of 1" },
    Tunable { func: 0x3a4110, name: "em31_combi_step3_range", value: "600.0", note: "combi step 3 commits only below this distance" },
    Tunable { func: 0x3ab430, name: "zedged_timer_a_max", value: "720", note: "combo timer cap; full gives combo 4 (also ctrl26 0x3ab290..)" },
    Tunable { func: 0x3ab430, name: "zedged_timer_b_max", value: "1080", note: "full gives combo 7" },
    Tunable { func: 0x3ab430, name: "zedged_reload", value: "480", note: "shared timer reload when both edges are set" },
    Tunable { func: 0x3ab490, name: "zedged_near_dist", value: "600.0", note: "combo 1 when both are within, else combo 2" },
    Tunable { func: 0x3af420, name: "count_windows", value: "10 / 20", note: "domino and lift-off windows 10 frames, pressed and into-flame 20 (0x3af460)" },
    Tunable { func: 0x3affb0, name: "chain_timer_max", value: "table[0x4be304] * 3", note: "table at 0x4b1ac8 indexed by (probably) difficulty" },
    Tunable { func: 0x3bd400, name: "emf3_dist_bands", value: "300, 500, 700", note: "distance bands, refreshed every 2-4 frames" },
    Tunable { func: 0x3bd7b0, name: "emf3_guard", value: "window 20, dist 300", note: "guard closer than dist, else dodge 0x0e/0x0d at 50/50" },
    Tunable { func: 0x3bd9d0, name: "emf3_patience", value: "600", note: "frames; resets when the target attacks within 300" },
    Tunable { func: 0x3bf2d0, name: "shadow_defaults", value: "light (-0.25,-1,-0.25); panel D -2700, alpha 96; planner D -2, alpha 64; proj alpha 128", note: "classSHADOW::entry per-type defaults; 128 model slots" },
    Tunable { func: 0x3dc9e0, name: "cup_view_slide", value: "512 -> 256 at 8/frame", note: "cup screen slide-in" },
    Tunable { func: 0x3dad60, name: "paper_slide_frames", value: "30", note: "classPAPER slide" },
    Tunable { func: 0x3e8790, name: "ctrl33_event_height", value: "300.0", note: "height difference that raises event flag 0x4000" },
    Tunable { func: 0x3f7a80, name: "credit_hold", value: "30 (25 in 50 Hz mode)", note: "credits; line times scaled 5/6 when DAT_00551402 == 2 (port always uses 60 Hz mode)" },
    Tunable { func: 0x3fc910, name: "omc1_wait", value: "48 + (rand & 31)", note: "frames" },
    Tunable { func: 0x408e90, name: "emfa_oiuchi_cooldown", value: "240 + rand%180", note: "follow-up attack (action 0x1f) cooldown" },
    Tunable { func: 0x35e520, name: "game_rng", value: "seed @0x4ec270", note: "step ((s<<1)+(s>>31)+1) ^ 0x873ca9e5, inlined in many AI functions" },
];

/// Assumptions the ported code makes about the DualShock 2 (buttons,
/// pressure, sticks, vibration). None of batch 4's leaf functions read the
/// pad: they are AI, effects, arena control and draw-packet code.
pub const DUALSHOCK2_ASSUMPTIONS: &[(u32, &str)] = &[];
