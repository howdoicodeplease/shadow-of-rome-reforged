//! Candidates for the tunables registry and the controller assumptions found
//! while porting this batch (engineering plan: gameplay constants become
//! named tunables; DualShock 2 assumptions are listed for the PC input
//! layer). Data only: nothing here changes behaviour. Values are as the
//! retail code has them; "frames" are 60 Hz ticks.

/// (original address, function, what the constant is).
pub const TUNABLE_CANDIDATES: &[(u32, &str, &str)] = &[
    (
        0x2a4b00,
        "ctrl02_kakashi_break",
        "Training scarecrow break counter (work +0x5d), published to 0x4be330.",
    ),
    (
        0x2aff00,
        "Pl03_init",
        "player type 03 height 185.0 (+0x300), weight 80 (+0x304), stun points max 1000 (+0x5e4), stun decrement -1 (+0x5e8), attribute 0x1001; life/vital and maxima from per-pad status table 0x4be348 (0x88-byte entries)",
    ),
    (
        0x2b22c0,
        "classCINESCO::move_out",
        "letterbox bars slide over 64 frames (counter +0x2); flag word 0x4ea16c bits 0x20000 (wanted) / 0x10000 (active)",
    ),
    (
        0x2b2360,
        "classCINESCO::move_in",
        "letterbox bars slide-in length 64 frames",
    ),
    (
        0x2b4b20,
        "em06_lose_run",
        "lose state sets value 50.0 at +0x9b0 and controller task 3",
    ),
    (
        0x2b4b80,
        "em2f_battle_run",
        "special attack (task 16) needs weapon id 225; guard counter >10 costs 6 and adds 60 to +0x9c3; waits 30 frames, attack task 6 60 frames; dash -1.0 / 10.0; +0x9c3 vs 361 check can never fire (byte)",
    ),
    (
        0x2b5870,
        "em06_battle_run",
        "near range 200.0 (XZ) picks the near d8 table (1,5,7 combo / 2 attack) vs far (1,4,7 / 2); waits 30 frames; attack task 6 lasts 60 frames; guard counter >10 forces attack; dash task 5 with -1.0 / 10.0",
    ),
    (
        0x2b5c10,
        "em06_normal_run",
        "idle wander 268 + (rng & 63) frames; move speed from table 0x4655f0 (5 floats per row, row = byte 0x4be304, column 2 or target +0x19)",
    ),
    (
        0x2b5d90,
        "em06_start_wait",
        "initial wait 200 frames; on global countdown == 180 the start timer is 180 minus 0..15 random frames (no random delay when sync flag 0x4b1d7c is set)",
    ),
    (
        0x2bded0,
        "classSCREFC::update_cross_fade",
        "cross-fade rate decreases by 1/frame per tick from 1.0.",
    ),
    (
        0x2c5350,
        "classSCREFC::update_random_noise",
        "noise reseeds every `wait` frames; grid cell = scale_x% of 64 x scale_y% of 32 texels over 512x224.",
    ),
    (
        0x2e2640,
        "classSCREFC::screfc_base",
        "cinemascope letterbox lines 32 and 192 (else 0..224).",
    ),
    (
        0x2e67e0,
        "efc1500_pckt_move",
        "flower petal: flutter 6*frac-3 per axis, random 0/1 lift, gravity -0.1633/frame, spin 13/frame, grows 16/frame to 384, fades by +0x7 once scratchpad timer 0x700002e0 hits 0",
    ),
    (
        0x2ebd10,
        "img_move_03",
        "Mission demo image timings (cut frames 16/32/64/96/112/128/131, scroll speeds 6/14/21/32/320, fade steps 128/256/2048) are hard-coded in img_move_00..09.",
    ),
    (
        0x2f08e0,
        "efc_em58_pckt_move",
        "em58 effect fade-in/wait/fade-out times come from table 0x4660f0 (+0xc/+0xe/+0x10, 0x20-byte entries).",
    ),
    (
        0x2f1520,
        "classSAVEDATA::gain_career",
        "career counter caps: 999999 default; 99999999 for entries 3 and 99; 160934400 for 39 and 135-137; 215999999 (~1000 h at 60 fps) for entry 1 (play time); same caps in set_career 0x2f1630",
    ),
    (
        0x2f1f10,
        "classSAVEDATA::pl_reset_sub",
        "initial per-mode record halves: 2048 (mode record 0), 512 (record 1), 1024 (others)",
    ),
    (
        0x2f4660,
        "efc1804_pckt_move",
        "particle life drops 1024/frame (alpha = life>>8), spin = 4x context rate per frame",
    ),
    (
        0x300180,
        "Em09_alert_off_check",
        "Global alert-off flag 0x4e7cff clears em09 suspicion level (+0x75f) and timer (+0x7c2).",
    ),
    (
        0x306670,
        "classWATER_SURFACE::param_set_default",
        "Water defaults: alpha 68, colours 0xfffefeff / 0x80606060, unit scale.",
    ),
    (
        0x30e560,
        "om40_move",
        "om40 breaks when hit (check kind bit 0 and model bits 0-1); its id is recorded in the destroyed-object bitmap 0x5524c4 so it stays broken (om40_init).",
    ),
    (
        0x318a20,
        "classWP_CHANGE::equip_ex_armor",
        "ex armour unlock flags 0x10000 (armour 2) / 0x4000 (armour 1) in 0x55223c; part ids 0x74/0x70 and 0x75/0x71/0x72.",
    ),
    (
        0x319b90,
        "efc1a01_pckt_move",
        "particle grows 1.5/frame; alpha fades in +15/frame to 127, then out -7/frame, dies below 8",
    ),
    (
        0x31f0f0,
        "efc1b00_pckt_move",
        "Effect 0x1b particle gravity 0.15 per frame (velocity y).",
    ),
    (
        0x328ac0,
        "classAVOID_OBJ_MAN::entry",
        "obstacle avoidance queue holds 64 entries per frame (48-byte entries, double-buffered)",
    ),
    (
        0x32e900,
        "RIGIDBODY_box_init",
        "box mass = 8*x*y*z*density, inertia = mass*4/12*(sum of squared other half-extents)",
    ),
    (
        0x32fdf0,
        "efc1c00_pckt_move",
        "Effect 0x1c particle gravity 0.8 per frame (velocity y).",
    ),
    (
        0x330e90,
        "efc1d00_pckt_move",
        "gravity 0.8 per frame on debris packets (0x3f4ccccd); alpha fades by 8/frame after life timer, packet dies below alpha 9.",
    ),
    (
        0x332f70,
        "em36_damage_set",
        "Damage kinds 5 and 15 set em36's reaction byte +0x71e to 3; all other kinds ignored.",
    ),
    (
        0x333090,
        "Em36_init",
        "em36 is invulnerable: mMuteki_flag 0xff, life and max life 0xffff.",
    ),
    (
        0x336b40,
        "em40_calc_trajectory",
        "thrown-object lob: horizontal distance clamped to [min,max] args, vertical speed (dy/t + g*t/2)",
    ),
    (
        0x34a900,
        "classPAUSE_MENU::init",
        "restart-area table 0x46faa0 {area, cursor, armour level}; menu tables 0x46fbb0/0x46fbd0/0x46fc00/0x46fc20.",
    ),
    (
        0x350e60,
        "classQUEUE::Queue_set",
        "64-slot LRU queue; when full the oldest entry's flag byte is forced to 1 and its slot recycled",
    ),
];

/// (original address, function, what is assumed about the DualShock 2).
pub const PAD_ASSUMPTIONS: &[(u32, &str, &str)] = &[
    (
        0x2aff00,
        "Pl03_init",
        "pad number byte (+0x6c2) indexes the per-pad status table at 0x4be348 (stride 0x88): assumes one status entry per controller port",
    ),
];
