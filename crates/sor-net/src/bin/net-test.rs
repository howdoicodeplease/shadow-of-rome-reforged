//! Headless online test: two of these (host and client) play the same
//! saved moment over UDP on this machine, each pressing its own player's
//! scripted buttons, through a connection that delays and drops packets
//! on purpose. `--role offline` plays both scripts on one machine with no
//! network. All three must end with the same RAM checksum for every
//! frame.
//!
//! net-test --partial IMG RANGES --elf ELF --snap-in F.sorsnap --coop 2
//!   --role host|client|offline --port P --peer HOST:PORT
//!   --press F:HEX (this side's player) [--press-other F:HEX (offline: P2)]
//!   --frames N [--delay MS --jitter MS --loss PCT --input-delay D]
//!   [--sums FILE]
//!   [--me K --peers K=HOST:PORT,..] (3-4 players, full mesh)
//!   [--empty K] (a kept seat: the host plays slot K with an unplugged pad,
//!   the others list it as the host's; offline: K unplugged)
//!   [--quit-at F] (this side drops out at frame F: no goodbye)
//!   [--live N] (N pictures between steps, each worked out by a trial: the
//!   sums must not change; prints how the trials compare with the steps)

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ggrs::{DesyncDetection, PlayerType, SessionBuilder, UdpNonBlockingSocket};
use sor_machine::disc::{FileDisc, PartialDisc};
use sor_machine::{Boot, BootOptions};
use sor_net::lobby::Link;
use sor_net::lossy::{Conditions, Lossy};
use sor_net::session::Cfg;
use sor_net::{NetGame, NetInput};
use sor_platform::cdvd::Disc;
use sor_platform::pad::PadInput;

fn die(m: &str) -> ! {
    eprintln!("net-test: {m}");
    std::process::exit(1);
}

/// Buttons held at frame `f` (a press lasts 6 frames, as in sor-boot).
fn held(p: &[(i64, u16)], f: i64) -> u16 {
    p.iter().filter(|x| x.0 <= f && f < x.0 + 6).fold(0, |a, x| a | x.1)
}

/// `--live`: what the trials between steps said, against the steps.
#[derive(Debug, Default)]
struct LiveTest {
    trials: u64,
    refused: u64,
    /// Game memory differed after a trial.
    not_undone: u64,
    steps: u64,
    /// Steps played with other inputs than the trials had: this PC's own
    /// player's (must be 0), someone else's (a guess).
    own_wrong: u64,
    other_wrong: u64,
    /// After steps with the same inputs and no going back: models compared,
    /// and those that ended somewhere else, cameras too.
    models: u64,
    off: u64,
    camera_off: u64,
    run_us: u64,
    /// `SOR_LIVE_SAY`: each difference, printed.
    say: bool,
}

type Said = (sor_machine::live::Poses, sor_machine::live::Poses, Vec<Option<NetInput>>);

impl LiveTest {
    fn trials<A>(&mut self, net: &NetGame<A>, boot: &mut Boot, n: u32) -> Option<Said>
    where
        A: Clone + PartialEq + Eq + std::hash::Hash + Send + Sync + std::fmt::Debug + 'static,
    {
        use sor_machine::live::Scope;
        let mut out: Option<Said> = None;
        for k in 0..n {
            let scope = if k == 0 { Scope::Wide } else { Scope::Near };
            let check = self.trials % 16 == 0;
            let was = check.then(|| sor_machine::rewind::deep_hashes(boot)).map(|d| (d, state(boot)));
            let r = net.live(boot, scope);
            if check && was != Some((sor_machine::rewind::deep_hashes(boot), state(boot))) {
                self.not_undone += 1;
            }
            let Some((p, st)) = r else {
                self.refused += 1;
                return None;
            };
            self.trials += 1;
            self.run_us += st.run_us + st.undo_us;
            match out.as_mut() {
                None => out = Some((p.clone(), p, net.next_inputs()?)),
                Some(o) => o.1 = p,
            }
        }
        out
    }

    fn compare(&mut self, boot: &mut Boot, said: Said, played: Option<Vec<Option<NetInput>>>, back: bool, me: usize) {
        self.steps += 1;
        let Some(played) = played else { return };
        let same = |k: usize| said.2.get(k) == played.get(k);
        self.own_wrong += u64::from(!same(me));
        let others = (0..played.len()).filter(|&k| k != me).all(same);
        self.other_wrong += u64::from(!others);
        if back || !others || !same(me) || !boot.live_ready() {
            return;
        }
        let now = boot.drawn();
        let far = |a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]| a.iter().flatten().zip(b.iter().flatten()).fold(0.0f32, |w, (x, y)| w.max((x - y).abs()));
        for (which, p) in [("wide", &said.0), ("near", &said.1)] {
            for (k, j) in &p.models {
                self.models += 1;
                self.off += u64::from(now.models.get(k) != Some(j));
                if self.say && now.models.get(k) != Some(j) {
                    let d = now.models.get(k).map(|n| n.iter().zip(j).fold(0.0f32, |w, (a, b)| w.max(far(a, b))));
                    println!("SAY {} {which} model {k:#x} off {d:?}", boot.frames);
                }
            }
            if self.say && (p.wc, p.ws) != (now.wc, now.ws) {
                println!("SAY {} {which} camera off {}", boot.frames, far(&p.ws, &now.ws));
            }
            self.camera_off += u64::from((p.wc, p.ws) != (now.wc, now.ws));
        }
    }
}

/// Main memory's and the frame regions' contents, hashed.
fn state(boot: &mut Boot) -> (u64, u64) {
    let Some(m) = boot.machine() else { return (0, 0) };
    let f = m.ram.frame_pages().iter().flat_map(|(a, p)| std::iter::once(u64::from(*a)).chain(p.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().expect("8 bytes"))))).fold(7u64, |h, v| (h ^ v).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29));
    (sor_machine::rewind::ram_checksum(&m.ram.main), f)
}

fn main() {
    let mut it = std::env::args().skip(1);
    let (mut iso, mut partial, mut elf, mut snap) = (None::<PathBuf>, None::<(PathBuf, PathBuf)>, None::<PathBuf>, None::<PathBuf>);
    let (mut coop, mut role, mut port, mut peer) = (2u8, String::from("offline"), 7000u16, None::<SocketAddr>);
    let (mut mine, mut other) = (Vec::<(i64, u16)>::new(), Vec::<(i64, u16)>::new());
    let (mut frames, mut delay, mut jitter, mut loss, mut input_delay) = (600i32, 0u64, 0u64, 0u32, 2usize);
    let mut sums_out = None::<PathBuf>;
    // --lobby PORT (host: reliable port to listen on) or HOST:PORT (client):
    // the client gets the game to start from over it instead of --snap-in.
    let mut lobby = None::<String>;
    // --pre N: the host (and offline) play N frames alone before the
    // session, so the friend joins a running game.
    let mut pre = 0u32;
    let mut me_arg = None::<usize>;
    let mut mesh: Vec<(usize, SocketAddr)> = Vec::new();
    let mut empty: Vec<usize> = Vec::new();
    let mut quit_at = None::<i32>;
    let mut live_n = 0u32;
    // --join: the missing players come in at the first frame (all sides).
    let mut join_now = false;
    let mut play = None::<PathBuf>;
    let mut warp = None::<(u64, u16)>;
    let press = |v: String| -> (i64, u16) {
        let (f, b) = v.split_once(':').unwrap_or_else(|| die("press F:HEX"));
        (f.parse().unwrap_or_else(|_| die("press frame")), u16::from_str_radix(b, 16).unwrap_or_else(|_| die("press hex")))
    };
    while let Some(a) = it.next() {
        let mut v = || it.next().unwrap_or_else(|| die(&format!("{a} needs a value")));
        match a.as_str() {
            "--iso" => iso = Some(v().into()),
            "--partial" => {
                let i = v();
                partial = Some((i.into(), v().into()))
            }
            // An installed game\ folder in place of --iso.
            "--play" => play = Some(PathBuf::from(v())),
            "--elf" => elf = Some(v().into()),
            "--snap-in" => snap = Some(v().into()),
            "--coop" => coop = v().parse().unwrap_or(2),
            "--role" => role = v(),
            "--port" => port = v().parse().unwrap_or(7000),
            "--peer" => peer = Some(v().parse().unwrap_or_else(|_| die("--peer HOST:PORT"))),
            "--press" => mine.push(press(v())),
            "--press-other" => other.push(press(v())),
            "--frames" => frames = v().parse().unwrap_or(600),
            "--delay" => delay = v().parse().unwrap_or(0),
            "--jitter" => jitter = v().parse().unwrap_or(0),
            "--loss" => loss = v().parse().unwrap_or(0),
            "--input-delay" => input_delay = v().parse().unwrap_or(2),
            "--sums" => sums_out = Some(v().into()),
            "--lobby" => lobby = Some(v()),
            "--warp" => {
                // --warp N:AREA (hex): N frames into --pre, go to an area.
                let v = v();
                let (f, a) = v.split_once(':').unwrap_or_else(|| die("--warp N:AREA"));
                warp = Some((f.parse().unwrap_or(0), u16::from_str_radix(a, 16).unwrap_or_else(|_| die("--warp area"))));
            }
            "--pre" => pre = v().parse().unwrap_or(0),
            "--me" => me_arg = v().parse().ok(),
            "--peers" => {
                for p in v().split(',') {
                    let (k, a) = p.split_once('=').unwrap_or_else(|| die("--peers K=HOST:PORT,.."));
                    mesh.push((k.parse().unwrap_or_else(|_| die("peer slot")), a.parse().unwrap_or_else(|_| die("peer address"))));
                }
            }
            "--empty" => empty.push(v().parse().unwrap_or_else(|_| die("--empty K"))),
            "--quit-at" => quit_at = v().parse().ok(),
            "--join" => join_now = true,
            "--live" => live_n = v().parse().unwrap_or(1),
            o => die(&format!("unknown argument {o}")),
        }
    }
    let disc: Box<dyn Disc + Send> = match (&iso, &partial) {
        (Some(p), _) => Box::new(FileDisc::open(p).unwrap_or_else(|e| die(&format!("{e}")))),
        (None, Some((i, r))) => Box::new(PartialDisc::open(i, r).unwrap_or_else(|e| die(&format!("{e}")))),
        _ => match &play {
            Some(p) => Box::new(sor_install::ExtractedDisc::open(p).unwrap_or_else(|e| die(&e))),
            None => die("give --iso, --play or --partial"),
        },
    };
    let elf = elf.map(|p| std::fs::read(p).unwrap_or_else(|e| die(&format!("elf: {e}"))));
    let mut boot = Boot::new(disc, elf, BootOptions::default()).unwrap_or_else(|e| die(&e));
    let coop_h = sor_machine::coop::install(boot.machine().expect("machine"));
    coop_h.lock().expect("coop").want = coop;
    // The game's mods as the PC game installs them. Their state on the
    // host (SOR_COOP_MODE, SOR_COOP_STATS, SOR_NET_PARRY) must reach the
    // client with the game.
    let host_side = role != "client";
    let modes = sor_machine::coop_modes::install(boot.machine().expect("machine"));
    let stats = sor_machine::coop_stats::install(boot.machine().expect("machine"));
    // Team Fights (SOR_TEAMS, on the host): the client only has the hooks.
    let teams = boot.machine().and_then(sor_machine::team_fights::from_env);
    if let Some(h) = teams.as_ref().filter(|_| !host_side) {
        sor_machine::team_fights::lock(h).stop();
    }
    // The arena's tutorial boxes stay shut, as the PC game has them.
    if std::env::var("SOR_ARENA_TIPS").is_ok_and(|v| v == "0") {
        sor_machine::arena_tips::install(boot.machine().expect("machine"));
    }
    let parry = sor_machine::parry::Handle::default();
    sor_machine::parry::install(boot.machine().expect("machine"), parry.clone());
    if host_side {
        if let Ok(v) = std::env::var("SOR_COOP_MODE") {
            modes.lock().expect("mode").mode = if v == "versus" { sor_machine::coop_modes::Mode::Versus } else if v == "teams" { sor_machine::coop_modes::Mode::Teams } else { sor_machine::coop_modes::Mode::Waves };
        }
        stats.lock().expect("stats").enabled = std::env::var_os("SOR_COOP_STATS").is_some();
        if let Some(lv) = std::env::var("SOR_NET_PARRY").ok().and_then(|v| v.parse().ok()) {
            parry.set(sor_machine::parry::Timing::from_u32(lv));
        }
    }
    coop_h.lock().expect("coop").join_now = join_now;
    let joining = role == "client" && lobby.is_some();
    let mut link = None;
    let mut lobby_peer = None::<SocketAddr>;
    let mut start_data = Vec::new();
    if joining {
        let addr: SocketAddr = lobby.as_deref().unwrap_or_default().parse().unwrap_or_else(|_| die("--lobby HOST:PORT"));
        let t = Instant::now();
        let (l, slot, cfg, data, host_udp) = sor_net::lobby::join(addr, "client", port).unwrap_or_else(|e| die(&e));
        boot.net_restore(&data).unwrap_or_else(|e| die(&format!("game from host: {e}")));
        let mut l = l;
        l.send(&sor_net::lobby::Msg::Ready).unwrap_or_else(|e| die(&e));
        println!("{role}: joined as slot {slot} ({} players), {} KB game in {:.2}s, at frame {}", cfg.players, data.len() / 1024, t.elapsed().as_secs_f64(), boot.frames);
        link = Some(l);
        lobby_peer = Some(host_udp);
    } else {
        let snap = snap.unwrap_or_else(|| die("--snap-in needed"));
        let data = std::fs::read(&snap).unwrap_or_else(|e| die(&format!("{e}")));
        boot.restore(&data).unwrap_or_else(|e| die(&format!("snapshot: {e}")));
        println!("{role}: loaded {} at frame {}", snap.display(), boot.frames);
        start_data = data;
        if pre > 0 {
            for n in 0..pre {
                if let (Some((_, area)), Some(m)) = (warp.filter(|w| w.0 == n as u64), boot.machine()) {
                    let ok = sor_machine::debug::warp(m, sor_machine::debug::Place { area, ..Default::default() });
                    println!("{role}: warp to {area:03x} {}", if ok { "asked" } else { "refused" });
                }
                // (--press before the first online frame, counted back
                // from it: frame -N.)
                let p1 = NetInput::pad(&PadInput { buttons: held(&mine, n as i64 - pre as i64), ..Default::default() });
                let mut ins = vec![Some(p1); 2];
                ins.resize(coop as usize, None);
                if let Some(m) = boot.machine() {
                    sor_net::input::apply(m, &ins);
                }
                boot.frame();
            }
            start_data = boot.net_snapshot().unwrap_or_else(|e| die(&format!("net snapshot: {e}")));
            boot.net_align();
            println!("{role}: played {pre} frames alone, now at {}", boot.frames);
        } else {
            // Straight from the file: wrap it as an online start.
            let mut w = sor_platform::Writer::new();
            w.buf.extend_from_slice(b"SORNET01");
            w.bytes(&start_data);
            w.bytes(&[]);
            start_data = w.buf;
        }
    }
    if role == "host" {
        if let Some(lp) = &lobby {
            let lp: u16 = lp.parse().unwrap_or_else(|_| die("--lobby PORT"));
            let listener = std::net::TcpListener::bind(("0.0.0.0", lp)).unwrap_or_else(|e| die(&format!("listen: {e}")));
            let data = std::mem::take(&mut start_data);
            let cfg = sor_net::lobby::SessionConfig { players: coop, input_delay: input_delay as u8, ..Default::default() };
            let t = Instant::now();
            let (l, udp, name) = sor_net::lobby::host_accept(&listener, 1, &cfg, port, &data, Duration::from_secs(60)).unwrap_or_else(|e| die(&e));
            println!("{role}: {name} joined from {udp}, sent {} KB ({} KB packed) in {:.2}s", data.len() / 1024, sor_net::lobby::pack(&data).len() / 1024, t.elapsed().as_secs_f64());
            link = Some(l);
            lobby_peer = Some(udp);
        }
    }
    let _link = link;
    {
        let st = stats.lock().expect("stats");
        let md = modes.lock().expect("mode");
        println!("{role}: at start mode {:?}, kills counting {}, parry {:?}", md.mode, st.enabled, parry.timing());
    }

    let mut sums: BTreeMap<i32, u64> = BTreeMap::new();
    let mut deep: BTreeMap<i32, [u64; 5]> = BTreeMap::new();
    let t0 = Instant::now();
    if role == "mispredict" {
        // One process, GGRS's job by hand: player 2's input is learned
        // `delay` frames late (guessed as its last known meanwhile); a
        // wrong guess goes back and plays the frames again.
        let lag = delay.max(1) as i64;
        let mut rw = sor_machine::rewind::Rewind::new(lag as usize + 4);
        let mut keys: BTreeMap<i64, u64> = BTreeMap::new();
        let mut used2: BTreeMap<i64, u16> = BTreeMap::new();
        let mut backs = 0;
        let run = |boot: &mut Boot, f: i64, b2: u16| {
            let p1 = NetInput::pad(&PadInput { buttons: held(&mine, f), ..Default::default() });
            let p2 = NetInput::pad(&PadInput { buttons: b2, ..Default::default() });
            if let Some(m) = boot.machine() {
                sor_net::input::apply(m, &[Some(p1), Some(p2)]);
            }
            boot.frame();
        };
        for cur in 0..frames as i64 {
            let known = cur - lag;
            let guess = |f: i64| if f <= known { held(&other, f) } else if known >= 0 { held(&other, known) } else { 0 };
            if known >= 0 && used2.get(&known).is_some_and(|&u| u != held(&other, known)) {
                let g = (known..cur).find(|f| used2.get(f).is_some_and(|&u| u != guess(*f))).unwrap_or(known);
                rw.load(&mut boot, keys[&g]).unwrap_or_else(|e| die(&e));
                backs += 1;
                for h in g..cur {
                    if h > g {
                        rw.save(&mut boot).ok();
                        keys.insert(h, boot.frames);
                        sums.insert(h as i32, rw.checksum());
                    }
                    used2.insert(h, guess(h));
                    run(&mut boot, h, guess(h));
                }
            }
            match rw.save(&mut boot) {
                Ok(()) => {
                    keys.insert(cur, boot.frames);
                    sums.insert(cur as i32, rw.checksum());
                }
                Err(_) => {
                    sums.remove(&(cur as i32));
                }
            }
            used2.insert(cur, guess(cur));
            run(&mut boot, cur, guess(cur));
        }
        println!("mispredict: {backs} rollbacks");
    } else if role == "offline" {
        let mut rw = sor_machine::rewind::Rewind::new(2);
        for f in 0..frames {
            if rw.save(&mut boot).is_ok() {
                sums.insert(f, rw.checksum());
                deep.insert(f, sor_machine::rewind::deep_hashes(&mut boot));
            }
            let p1 = NetInput::pad(&PadInput { buttons: held(&mine, f as i64), ..Default::default() });
            let p2 = NetInput::pad(&PadInput { buttons: held(&other, f as i64), ..Default::default() });
            let mut ins = vec![Some(p1), Some(p2)];
            ins.resize(coop as usize, Some(NetInput::pad(&PadInput { buttons: 0, ..Default::default() })));
            // (Online the first `input_delay` frames are GGRS's blank
            // input, a plugged pad.)
            for &k in &empty {
                if k < ins.len() && f >= input_delay as i32 {
                    ins[k] = Some(NetInput::away());
                }
            }
            coop_h.lock().expect("coop").away = sor_net::session::away_mask(&ins);
            if let Some(m) = boot.machine() {
                sor_net::input::apply(m, &ins);
            }
            boot.frame();
        }
    } else {
        let peer = lobby_peer.or(peer).unwrap_or_else(|| die("--peer needed"));
        let me = me_arg.unwrap_or(if role == "host" { 0 } else { 1 });
        let sock = UdpNonBlockingSocket::bind_to_port(port).unwrap_or_else(|e| die(&format!("bind: {e}")));
        let c = Conditions { delay: Duration::from_millis(delay), jitter: Duration::from_millis(jitter), loss };
        let sock = Lossy::new(sock, c, 0x5eed ^ port as u64);
        let mut b = SessionBuilder::<Cfg<SocketAddr>>::new()
            .with_num_players(coop as usize)
            .unwrap()
            .with_input_delay(input_delay)
            .with_max_prediction_window(8)
            .with_desync_detection_mode(DesyncDetection::On { interval: 10 });
        for k in 0..coop as usize {
            let t = if k == me || (me == 0 && empty.contains(&k)) {
                PlayerType::Local
            } else if let Some(a) = mesh.iter().find(|p| p.0 == k) {
                PlayerType::Remote(a.1)
            } else {
                // Two players, or a kept seat: the host's.
                PlayerType::Remote(peer)
            };
            b = b.add_player(t, k).unwrap_or_else(|e| die(&format!("{e}")));
        }
        let sess = b.start_p2p_session(sock).unwrap_or_else(|e| die(&format!("{e}")));
        let mut net = NetGame::new(sess, coop as usize, 12);
        if me == 0 {
            net.empty = empty.clone();
        }
        net.coop = Some(coop_h.clone());
        let mut last_away = 0u8;
        net.sums = Some(BTreeMap::new());
        net.deep = Some(BTreeMap::new());
        net.used = Some(BTreeMap::new());
        net.set_delay(input_delay);
        let mut lt = LiveTest { say: std::env::var_os("SOR_LIVE_SAY").is_some(), ..Default::default() };
        boot.live_watch(live_n > 0);
        boot.live_fx_watch(live_n > 0 && std::env::var_os("SOR_LIVE_FX").is_some());
        let tick = Duration::from_micros(16_667);
        let mut next = Instant::now();
        let mut idle = 0u32;
        loop {
            let cur = net.sess.current_frame();
            let confirmed = net.sess.confirmed_frame();
            if confirmed >= frames {
                break;
            }
            let f = cur as i64 + input_delay as i64;
            // Past the end only empty input (the other side may still need frames).
            let bt = if cur < frames + 30 { held(&mine, f) } else { 0 };
            let input = NetInput::pad(&PadInput { buttons: bt, ..Default::default() });
            if quit_at.is_some_and(|q| cur >= q) {
                // Drops out: no goodbye, the others time it out.
                println!("{role}: dropping out at frame {cur}");
                std::process::exit(0);
            }
            let said = if live_n > 0 { lt.trials(&net, &mut boot, live_n) } else { None };
            let st = if cur < frames + 30 {
                net.step(&mut boot, &[(me, input)]).unwrap_or_else(|e| die(&e))
            } else {
                net.sess.poll_remote_clients();
                sor_net::Step { waiting: true, ..Default::default() }
            };
            for l in net.log.drain(..) {
                println!("{role}: {l}");
            }
            let away = coop_h.lock().expect("coop").away;
            if away != last_away {
                println!("{role}: frame {cur}: away players {away:#x}");
                last_away = away;
            }
            if let (Some(said), false) = (said, st.waiting) {
                let played = net.used.as_ref().and_then(|u| u.get(&cur)).cloned();
                lt.compare(&mut boot, said, played, st.resim > 0, me);
            }
            if st.waiting {
                idle += 1;
                if idle > 60 * 30 {
                    die("no progress for 30 s");
                }
            } else {
                idle = 0;
            }
            next += tick;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else if now - next > tick * 4 {
                next = now;
            }
        }
        // Stay a moment so the other side gets the last inputs.
        for _ in 0..120 {
            net.sess.poll_remote_clients();
            std::thread::sleep(Duration::from_millis(16));
        }
        sums = net.sums.take().unwrap_or_default();
        deep = net.deep.take().unwrap_or_default();
        if let Some(u) = net.used.take() {
            let text: String = u.range(..frames).map(|(f, v)| format!("{f} {}\n", v.iter().map(|i| i.map_or("--".into(), |i| format!("{:04x}", i.buttons))).collect::<Vec<_>>().join(" "))).collect();
            std::fs::write(format!("/tmp/coop/w/used-{role}.txt"), text).ok();
        }
        if live_n > 0 {
            println!("{role}: LIVE {lt:?}");
        }
        let s = net.stats;
        println!(
            "{role}: {} frames, {} rollbacks ({} frames replayed, most {} at once), {} waits, {} lockstep, {} desyncs",
            s.frames, s.rollbacks, s.resim, s.max_resim, s.waits, s.lockstep, s.desyncs
        );
    }
    {
        let st = coop_h.lock().expect("coop");
        println!("{role}: players made {:?}, away {:#x}", st.made, st.away);
        if let Some(m) = boot.machine() {
            let _ = m;
        }
    }
    if let Some(h) = &teams {
        let mut s = sor_machine::team_fights::lock(h);
        for l in s.log.drain(..) {
            println!("{role}: {l}");
        }
        println!("{role}: teams round {} score {:?} standing {:?}, {} ticks left", s.round, s.score, s.standing, s.left);
    }
    println!("{role}: done in {:.1}s", t0.elapsed().as_secs_f64());
    let text: String = sums.range(..frames).map(|(f, s)| format!("{f} {s:016x}\n")).collect();
    if let Some(p) = sums_out {
        let d: String = deep.range(..frames).map(|(f, s)| format!("{f} {:016x} {:016x} {:016x} {:016x} {:016x}\n", s[0], s[1], s[2], s[3], s[4])).collect();
        std::fs::write(p.with_extension("deep"), d).ok();
        std::fs::write(p, text).unwrap_or_else(|e| die(&format!("{e}")));
    }
}
