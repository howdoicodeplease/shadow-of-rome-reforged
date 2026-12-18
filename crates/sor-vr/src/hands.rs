//! Motion controllers: one action set for both hands, bound to the Valve
//! Index, Oculus/Meta Touch and the plain KHR simple controller profiles
//! (SteamVR remaps others, the Steam Frame's controllers included, onto
//! these). Read once per headset frame after `begin_frame`.

use openxr as xr;

/// One hand's state this frame. Positions are in the play space (metres,
/// x right, y up, z back), velocities in metres per second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// The controller is on and tracked.
    pub active: bool,
    pub position: Option<[f32; 3]>,
    pub orientation: Option<[f32; 4]>,
    pub velocity: Option<[f32; 3]>,
    pub stick: [f32; 2],
    pub trigger: f32,
    pub grip: f32,
    /// A / X (lower face button).
    pub primary: bool,
    /// B / Y (upper face button).
    pub secondary: bool,
    pub stick_click: bool,
    /// Menu button (Touch left menu, simple controller menu).
    pub menu: bool,
}

/// Both hands and the head, this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub left: Hand,
    pub right: Hand,
    /// Head position and orientation in the play space.
    pub head: Option<([f32; 3], [f32; 4])>,
    /// Where the eyes look, as tangents from the head's forward (x right,
    /// y up); `None` without eye tracking.
    pub gaze: Option<[f32; 2]>,
}

pub(crate) struct Actions {
    set: xr::ActionSet,
    paths: [xr::Path; 2],
    pose: xr::Action<xr::Posef>,
    stick: xr::Action<xr::Vector2f>,
    trigger: xr::Action<f32>,
    grip: xr::Action<f32>,
    primary: xr::Action<bool>,
    secondary: xr::Action<bool>,
    stick_click: xr::Action<bool>,
    menu: xr::Action<bool>,
    haptic: xr::Action<xr::Haptic>,
    spaces: [xr::Space; 2],
    /// Eye gaze (XR_EXT_eye_gaze_interaction), when the headset has it.
    gaze: Option<(xr::Action<xr::Posef>, xr::Space)>,
}

fn e(what: &'static str) -> impl Fn(xr::sys::Result) -> String {
    move |r| format!("OpenXR {what}: {r}")
}

impl Actions {
    pub(crate) fn new(instance: &xr::Instance, session: &xr::Session<xr::Vulkan>, eye_gaze: bool) -> Result<Actions, String> {
        let set = instance.create_action_set("gameplay", "Gameplay", 0).map_err(e("action set"))?;
        let path = |p: &str| instance.string_to_path(p).map_err(e("path"));
        let paths = [path("/user/hand/left")?, path("/user/hand/right")?];
        let pose = set.create_action::<xr::Posef>("hand_pose", "Hand pose", &paths).map_err(e("action"))?;
        let stick = set.create_action::<xr::Vector2f>("stick", "Thumbstick", &paths).map_err(e("action"))?;
        let trigger = set.create_action::<f32>("trigger", "Trigger", &paths).map_err(e("action"))?;
        let grip = set.create_action::<f32>("grip", "Grip", &paths).map_err(e("action"))?;
        let primary = set.create_action::<bool>("primary", "A / X", &paths).map_err(e("action"))?;
        let secondary = set.create_action::<bool>("secondary", "B / Y", &paths).map_err(e("action"))?;
        let stick_click = set.create_action::<bool>("stick_click", "Thumbstick click", &paths).map_err(e("action"))?;
        let menu = set.create_action::<bool>("menu", "Menu", &paths).map_err(e("action"))?;
        let haptic = set.create_action::<xr::Haptic>("haptic", "Vibration", &paths).map_err(e("action"))?;

        // Per profile: (action, input path under /user/hand/{left,right}).
        struct Actions0<'a> {
            inst: &'a xr::Instance,
            pose: &'a xr::Action<xr::Posef>,
            stick: &'a xr::Action<xr::Vector2f>,
            trigger: &'a xr::Action<f32>,
            grip: &'a xr::Action<f32>,
            primary: &'a xr::Action<bool>,
            secondary: &'a xr::Action<bool>,
            stick_click: &'a xr::Action<bool>,
            menu: &'a xr::Action<bool>,
            haptic: &'a xr::Action<xr::Haptic>,
        }
        let a = Actions0 {
            inst: instance,
            pose: &pose,
            stick: &stick,
            trigger: &trigger,
            grip: &grip,
            primary: &primary,
            secondary: &secondary,
            stick_click: &stick_click,
            menu: &menu,
            haptic: &haptic,
        };
        let suggest = |profile: &str, list: &[(&str, &str)]| {
            let mut b = Vec::new();
            for &(kind, input) in list {
                for hand in ["left", "right"] {
                    // "l:"/"r:" limit an input to one hand.
                    let (only, input) = match input.split_once(':') {
                        Some((h, rest)) => (Some(h), rest),
                        None => (None, input),
                    };
                    if only.is_some_and(|h| !hand.starts_with(h)) {
                        continue;
                    }
                    let Ok(p) = a.inst.string_to_path(&format!("/user/hand/{hand}/{input}")) else { continue };
                    b.push(match kind {
                        "pose" => xr::Binding::new(a.pose, p),
                        "stick" => xr::Binding::new(a.stick, p),
                        "trigger" => xr::Binding::new(a.trigger, p),
                        "grip" => xr::Binding::new(a.grip, p),
                        "primary" => xr::Binding::new(a.primary, p),
                        "secondary" => xr::Binding::new(a.secondary, p),
                        "stick_click" => xr::Binding::new(a.stick_click, p),
                        "menu" => xr::Binding::new(a.menu, p),
                        _ => xr::Binding::new(a.haptic, p),
                    });
                }
            }
            match a.inst.string_to_path(profile).map(|pp| a.inst.suggest_interaction_profile_bindings(pp, &b)) {
                Ok(Ok(())) => {}
                Ok(Err(r)) | Err(r) => log::warn!("sor-vr: bindings for {profile}: {r}"),
            }
        };
        suggest(
            "/interaction_profiles/valve/index_controller",
            &[
                ("pose", "input/grip/pose"),
                ("stick", "input/thumbstick"),
                ("trigger", "input/trigger/value"),
                ("grip", "input/squeeze/value"),
                ("primary", "input/a/click"),
                ("secondary", "input/b/click"),
                ("stick_click", "input/thumbstick/click"),
                ("haptic", "output/haptic"),
            ],
        );
        suggest(
            "/interaction_profiles/oculus/touch_controller",
            &[
                ("pose", "input/grip/pose"),
                ("stick", "input/thumbstick"),
                ("trigger", "input/trigger/value"),
                ("grip", "input/squeeze/value"),
                ("primary", "l:input/x/click"),
                ("primary", "r:input/a/click"),
                ("secondary", "l:input/y/click"),
                ("secondary", "r:input/b/click"),
                ("stick_click", "input/thumbstick/click"),
                ("menu", "l:input/menu/click"),
                ("haptic", "output/haptic"),
            ],
        );
        suggest(
            "/interaction_profiles/khr/simple_controller",
            &[("pose", "input/grip/pose"), ("trigger", "input/select/click"), ("menu", "input/menu/click"), ("haptic", "output/haptic")],
        );
        let gaze_action = if eye_gaze {
            let a = set.create_action::<xr::Posef>("eye_gaze", "Eye gaze", &[]).map_err(e("action"))?;
            let ok = instance
                .string_to_path("/user/eyes_ext/input/gaze_ext/pose")
                .and_then(|p| {
                    let prof = instance.string_to_path("/interaction_profiles/ext/eye_gaze_interaction")?;
                    instance.suggest_interaction_profile_bindings(prof, &[xr::Binding::new(&a, p)])
                });
            match ok {
                Ok(()) => Some(a),
                Err(r) => {
                    log::warn!("sor-vr: eye gaze bindings: {r}");
                    None
                }
            }
        } else {
            None
        };
        session.attach_action_sets(&[&set]).map_err(e("attach actions"))?;
        let gaze = match gaze_action {
            Some(a) => match a.create_space(session, xr::Path::NULL, xr::Posef::IDENTITY) {
                Ok(sp) => Some((a, sp)),
                Err(r) => {
                    log::warn!("sor-vr: eye gaze space: {r}");
                    None
                }
            },
            None => None,
        };
        let spaces = [
            pose.create_space(session, paths[0], xr::Posef::IDENTITY).map_err(e("hand space"))?,
            pose.create_space(session, paths[1], xr::Posef::IDENTITY).map_err(e("hand space"))?,
        ];
        Ok(Actions { set, paths, pose, stick, trigger, grip, primary, secondary, stick_click, menu, haptic, spaces, gaze })
    }

    pub(crate) fn read(
        &self,
        session: &xr::Session<xr::Vulkan>,
        base: &xr::Space,
        head: &xr::Space,
        t: xr::Time,
    ) -> Result<Hands, String> {
        session.sync_actions(&[xr::ActiveActionSet::new(&self.set)]).map_err(e("sync actions"))?;
        let mut out = Hands::default();
        for (i, hand) in [&mut out.left, &mut out.right].into_iter().enumerate() {
            let p = self.paths[i];
            let f = |a: &xr::Action<f32>| a.state(session, p).map(|s| if s.is_active { s.current_state } else { 0.0 }).unwrap_or(0.0);
            let b = |a: &xr::Action<bool>| a.state(session, p).map(|s| s.is_active && s.current_state).unwrap_or(false);
            hand.active = self.pose.is_active(session, p).unwrap_or(false);
            if let Ok(s) = self.stick.state(session, p) {
                if s.is_active {
                    hand.stick = [s.current_state.x, s.current_state.y];
                }
            }
            hand.trigger = f(&self.trigger);
            hand.grip = f(&self.grip);
            hand.primary = b(&self.primary);
            hand.secondary = b(&self.secondary);
            hand.stick_click = b(&self.stick_click);
            hand.menu = b(&self.menu);
            if let Ok((loc, vel)) = self.spaces[i].relate(base, t) {
                if loc.location_flags.contains(xr::SpaceLocationFlags::POSITION_VALID) {
                    let q = loc.pose.position;
                    hand.position = Some([q.x, q.y, q.z]);
                }
                if loc.location_flags.contains(xr::SpaceLocationFlags::ORIENTATION_VALID) {
                    let q = loc.pose.orientation;
                    hand.orientation = Some([q.x, q.y, q.z, q.w]);
                }
                if vel.velocity_flags.contains(xr::SpaceVelocityFlags::LINEAR_VALID) {
                    let v = vel.linear_velocity;
                    hand.velocity = Some([v.x, v.y, v.z]);
                }
            }
        }
        if let Some((a, sp)) = &self.gaze {
            if a.is_active(session, xr::Path::NULL).unwrap_or(false) {
                if let Ok(loc) = sp.locate(head, t) {
                    if loc.location_flags.contains(xr::SpaceLocationFlags::ORIENTATION_VALID) {
                        // The gaze ray is the pose's -z, here in head space.
                        let q = loc.pose.orientation;
                        let (x, y, z, w) = (q.x, q.y, q.z, q.w);
                        let d = [-(2.0 * (x * z + w * y)), -(2.0 * (y * z - w * x)), -(1.0 - 2.0 * (x * x + y * y))];
                        if d[2] < -0.2 {
                            out.gaze = Some([d[0] / -d[2], d[1] / -d[2]]);
                        }
                    }
                }
            }
        }
        if let Ok(loc) = head.locate(base, t) {
            let ok = xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
            if loc.location_flags.contains(ok) {
                let (p, q) = (loc.pose.position, loc.pose.orientation);
                out.head = Some(([p.x, p.y, p.z], [q.x, q.y, q.z, q.w]));
            }
        }
        Ok(out)
    }

    /// Vibrates one hand (0 left, 1 right).
    pub(crate) fn buzz(&self, session: &xr::Session<xr::Vulkan>, hand: usize, amplitude: f32, seconds: f32) {
        let v = xr::HapticVibration::new()
            .amplitude(amplitude.clamp(0.0, 1.0))
            .frequency(xr::FREQUENCY_UNSPECIFIED)
            .duration(xr::Duration::from_nanos((seconds.max(0.0) * 1e9) as i64));
        if let Err(r) = self.haptic.apply_feedback(session, self.paths[hand.min(1)], &v) {
            log::debug!("sor-vr: haptic: {r}");
        }
    }
}
