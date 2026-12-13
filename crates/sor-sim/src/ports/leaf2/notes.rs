//! Findings from batch 2 (leaf functions 0x208c90..0x2934f0) for the
//! engineering plan. Neither list changes behaviour: the ports keep every
//! original value. Curated from the translator's candidate lists plus the
//! retail code; engine constants (struct sizes, flags, π) are left out.

/// A constant the original code hard-wires that a tunables registry could
/// expose: function address, what it does, original value.
pub struct Tunable {
    pub func: u32,
    pub what: &'static str,
    pub value: &'static str,
}

/// A DualShock 2 assumption baked into ported code.
pub struct PadAssumption {
    pub func: u32,
    pub what: &'static str,
}

pub const TUNABLES: &[Tunable] = &[
    Tunable {
        func: 0x209340,
        what: "Cockpit item list: max distance an item is sorted by (`Item_sort`)",
        value: "10000.0",
    },
    Tunable {
        func: 0x21b1f0,
        what: "EFC06 fire children: vertical spawn offset",
        value: "2.4375",
    },
    Tunable {
        func: 0x220440,
        what: "Refraction parts: default rate",
        value: "0.01",
    },
    Tunable {
        func: 0x220440,
        what: "Refraction parts: screen params 0/1",
        value: "1792.0, 1936.0",
    },
    Tunable {
        func: 0x224bb0,
        what: "Scissor box check: margin per unit of box size",
        value: "50.0",
    },
    Tunable {
        func: 0x22e3c0,
        what: "EM control code `value_calc`: percentage divisor",
        value: "100.0",
    },
    Tunable {
        func: 0x251520,
        what: "Human AI step-around: task stop distance",
        value: "300.0",
    },
    Tunable {
        func: 0x25cff0,
        what: "Camera type 20: height above player",
        value: "160.0",
    },
    Tunable {
        func: 0x25cff0,
        what: "Camera type 20: orbit radius",
        value: "68.0",
    },
    Tunable {
        func: 0x25cff0,
        what: "Camera types 20/18/03: follow rate (`cam_rate_move`)",
        value: "0.3",
    },
    Tunable {
        func: 0x261db0,
        what: "Camera type 18: height offset",
        value: "100.0",
    },
    Tunable {
        func: 0x2671b0,
        what: "Camera type 02: position smoothing divisor",
        value: "4.0",
    },
    Tunable {
        func: 0x276d60,
        what: "Fog packet effect: scroll divisor / step",
        value: "800.0, 512.0",
    },
    Tunable {
        func: 0x27bf00,
        what: "EFC11 powder smoke: initial upward speed scale",
        value: "0.3",
    },
];

pub const PAD_ASSUMPTIONS: &[PadAssumption] = &[
    PadAssumption { func: 0x25cff0, what: "Camera type 20 reads held buttons 0x4000 and 0x8000 of `mPad_key_on` (Cross and Square in the standard libpad bit layout, if the game keeps it)" },
    PadAssumption { func: 0x25cff0, what: "Camera type 20 pitches by right-stick Y / 8 per tick (`mCam_analog_ry`, signed, centred at 0)" },
    PadAssumption { func: 0x261db0, what: "Camera type 18: right-stick dead zone |v| > 48 on a signed axis, then yaw/pitch by v / 4 per tick" },
    PadAssumption { func: 0x2671b0, what: "Camera type 02 turns by left-stick X and Y / 8 per tick" },
    PadAssumption { func: 0x2485b0, what: "Enemy com-attack prepare clears a controller trigger latch (`mCom_attack_ctrl_trg_c`)" },
];

/// Functions in this batch that `port-check` verifies only with zero-filled
/// objects (`zero[N]*` in `port_sigs.rs`): their real objects hold pointers
/// to further structures, which the tester cannot build yet, so random data
/// made the original trap. Each also matched on every non-trapping case with
/// mixed data. Re-test them once the tester can build object graphs.
pub const SHALLOW_VERIFIED: &[u32] = &[
    0x219960, 0x21edb0, 0x220440, 0x2207f0, 0x220a00, 0x221330, 0x221630, 0x2216c0, 0x2217f0,
    0x221850, 0x221960, 0x221a70, 0x221b90, 0x221ee0, 0x222230, 0x222890, 0x2228e0, 0x222b40,
    0x222d30, 0x223a60, 0x223a90, 0x23c0f0, 0x23ce70, 0x23d620, 0x23dde0, 0x243100, 0x266f20,
    0x268ad0, 0x26b190, 0x26b1f0, 0x27bf00, 0x289970, 0x28a120,
];
