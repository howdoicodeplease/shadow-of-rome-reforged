//! WebAssembly script mods.
//!
//! A script is a `.wasm` module (write it in Rust, built for
//! `wasm32-unknown-unknown`, or any language that targets WebAssembly). It
//! runs in `wasmi`, a pure-Rust interpreter, inside the game's own call
//! order, with an instruction budget per call so a stuck script cannot hang
//! the game. Scripts see guest memory and the hooked call; they have no
//! file, network or clock access, so a script cannot make the game
//! non-deterministic.
//!
//! Imports, all in module `"sor"` (addresses and pointers are `i32`):
//!
//! | Function | What it does |
//! | --- | --- |
//! | `log(ptr, len)` | Writes a UTF-8 line to the game log, prefixed by the mod id |
//! | `read_u8/u16/u32(addr) -> i32`, `read_f32(addr) -> f32` | Guest memory loads |
//! | `write_u8/u16/u32(addr, v: i32)`, `write_f32(addr, v: f32)` | Guest memory stores |
//! | `read(addr, ptr, len)` / `write(addr, ptr, len)` | Bulk copies guest <-> script memory |
//! | `func() -> i32`, `caller() -> i32` | The hooked function and the function that called it |
//! | `arg(i) -> i64`, `set_arg(i, v: i64)` | Integer argument `i` (a0 = 0) |
//! | `farg(i) -> f32`, `set_farg(i, v: f32)` | Float argument `i` (f12 = 0) |
//! | `ret() -> i64`, `set_ret(v: i64)`, `fret() -> f32`, `set_fret(v: f32)` | Return value. In a `before` hook, setting it answers the call: the original does not run |
//! | `config_int(kptr, klen, default: i64) -> i64` | A setting from `mods.ini` / `[config]` |
//! | `config_float(kptr, klen, default: f32) -> f32` | |
//! | `config_bool(kptr, klen, default: i32) -> i32` | |
//! | `hook(addr, after: i32, nptr, nlen) -> i32` | From `init` only: calls export `name` before (0) or after (1) the function at `addr` |
//!
//! Exports: `memory`, optional `init()` (run once at load, no guest memory
//! yet), and the `() -> ()` functions named by hooks.

use std::collections::{BTreeMap, HashMap};

use sor_machine::hooks::{Call, CallHook, HookCx};
use sor_machine::Machine;
use sor_ps2::Ps2F32;
use wasmi::{Caller, Config, Engine, Extern, Instance, Linker, Module, Store, TypedFunc};

/// Instructions one script call may run (about a few ms in the interpreter).
pub const DEFAULT_FUEL: u64 = 50_000_000;

struct State {
    id: String,
    m: Option<Box<Machine>>,
    call: Option<Call>,
    config: BTreeMap<String, String>,
    /// Hooks asked for from `init`: (address, after, export name).
    pending: Vec<(u32, bool, String)>,
    in_init: bool,
}

impl State {
    fn rd<const N: usize>(&mut self, addr: i32) -> [u8; N] {
        match &mut self.m {
            Some(m) => m.ram.read_n::<N>(addr as u32),
            None => [0; N],
        }
    }
    fn wr<const N: usize>(&mut self, addr: i32, b: [u8; N]) {
        if let Some(m) = &mut self.m {
            m.ram.write_n::<N>(addr as u32, b);
        }
    }
}

fn mem_bytes(c: &mut Caller<'_, State>, ptr: i32, len: i32) -> Option<Vec<u8>> {
    let mem = c.get_export("memory").and_then(Extern::into_memory)?;
    let data = mem.data(&*c);
    let (p, l) = (ptr as u32 as usize, len as u32 as usize);
    data.get(p..p.checked_add(l)?).map(<[u8]>::to_vec)
}

fn mem_str(c: &mut Caller<'_, State>, ptr: i32, len: i32) -> String {
    mem_bytes(c, ptr, len)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

fn link(linker: &mut Linker<State>) -> Result<(), wasmi::errors::LinkerError> {
    const M: &str = "sor";
    linker.func_wrap(M, "log", |mut c: Caller<'_, State>, p: i32, l: i32| {
        let s = mem_str(&mut c, p, l);
        println!("[mod {}] {s}", c.data().id);
    })?;
    linker.func_wrap(M, "read_u8", |mut c: Caller<'_, State>, a: i32| -> i32 {
        i32::from(c.data_mut().rd::<1>(a)[0])
    })?;
    linker.func_wrap(M, "read_u16", |mut c: Caller<'_, State>, a: i32| -> i32 {
        i32::from(u16::from_le_bytes(c.data_mut().rd::<2>(a)))
    })?;
    linker.func_wrap(M, "read_u32", |mut c: Caller<'_, State>, a: i32| -> i32 {
        i32::from_le_bytes(c.data_mut().rd::<4>(a))
    })?;
    linker.func_wrap(M, "read_f32", |mut c: Caller<'_, State>, a: i32| -> f32 {
        f32::from_bits(u32::from_le_bytes(c.data_mut().rd::<4>(a)))
    })?;
    linker.func_wrap(M, "write_u8", |mut c: Caller<'_, State>, a: i32, v: i32| {
        c.data_mut().wr::<1>(a, [v as u8]);
    })?;
    linker.func_wrap(
        M,
        "write_u16",
        |mut c: Caller<'_, State>, a: i32, v: i32| {
            c.data_mut().wr::<2>(a, (v as u16).to_le_bytes());
        },
    )?;
    linker.func_wrap(
        M,
        "write_u32",
        |mut c: Caller<'_, State>, a: i32, v: i32| {
            c.data_mut().wr::<4>(a, v.to_le_bytes());
        },
    )?;
    linker.func_wrap(
        M,
        "write_f32",
        |mut c: Caller<'_, State>, a: i32, v: f32| {
            c.data_mut().wr::<4>(a, v.to_bits().to_le_bytes());
        },
    )?;
    linker.func_wrap(
        M,
        "read",
        |mut c: Caller<'_, State>, a: i32, p: i32, l: i32| {
            let Some(mem) = c.get_export("memory").and_then(Extern::into_memory) else {
                return;
            };
            let n = l.max(0) as usize;
            let mut buf = vec![0u8; n];
            if let Some(m) = &mut c.data_mut().m {
                for (i, b) in buf.iter_mut().enumerate() {
                    *b = m.ram.rd((a as u32).wrapping_add(i as u32));
                }
            }
            let _ = mem.write(&mut c, p as u32 as usize, &buf);
        },
    )?;
    linker.func_wrap(
        M,
        "write",
        |mut c: Caller<'_, State>, a: i32, p: i32, l: i32| {
            let Some(buf) = mem_bytes(&mut c, p, l) else {
                return;
            };
            if let Some(m) = &mut c.data_mut().m {
                for (i, b) in buf.iter().enumerate() {
                    m.ram.wr((a as u32).wrapping_add(i as u32), *b);
                }
            }
        },
    )?;
    linker.func_wrap(M, "func", |c: Caller<'_, State>| -> i32 {
        c.data().call.as_ref().map_or(0, |k| k.addr as i32)
    })?;
    linker.func_wrap(M, "caller", |c: Caller<'_, State>| -> i32 {
        c.data().call.as_ref().map_or(0, |k| k.caller as i32)
    })?;
    linker.func_wrap(M, "arg", |c: Caller<'_, State>, i: i32| -> i64 {
        c.data()
            .call
            .as_ref()
            .and_then(|k| k.int.get(i as usize).copied())
            .unwrap_or(0) as i64
    })?;
    linker.func_wrap(M, "set_arg", |mut c: Caller<'_, State>, i: i32, v: i64| {
        if let Some(k) = &mut c.data_mut().call {
            if let Some(x) = k.int.get_mut(i as usize) {
                *x = v as u64;
            }
        }
    })?;
    linker.func_wrap(M, "farg", |c: Caller<'_, State>, i: i32| -> f32 {
        c.data()
            .call
            .as_ref()
            .and_then(|k| k.float.get(i as usize).copied())
            .map_or(0.0, |f| f32::from_bits(f.to_bits()))
    })?;
    linker.func_wrap(M, "set_farg", |mut c: Caller<'_, State>, i: i32, v: f32| {
        if let Some(k) = &mut c.data_mut().call {
            if let Some(x) = k.float.get_mut(i as usize) {
                *x = Ps2F32::from_bits(v.to_bits());
            }
        }
    })?;
    linker.func_wrap(M, "ret", |c: Caller<'_, State>| -> i64 {
        c.data()
            .call
            .as_ref()
            .and_then(|k| k.ret)
            .map_or(0, |r| r.0 as i64)
    })?;
    linker.func_wrap(M, "fret", |c: Caller<'_, State>| -> f32 {
        c.data()
            .call
            .as_ref()
            .and_then(|k| k.ret)
            .map_or(0.0, |r| f32::from_bits(r.1.to_bits()))
    })?;
    linker.func_wrap(M, "set_ret", |mut c: Caller<'_, State>, v: i64| {
        if let Some(k) = &mut c.data_mut().call {
            let f = k.ret.map_or(Ps2F32::ZERO, |r| r.1);
            k.ret = Some((v as u64, f));
        }
    })?;
    linker.func_wrap(M, "set_fret", |mut c: Caller<'_, State>, v: f32| {
        if let Some(k) = &mut c.data_mut().call {
            let i = k.ret.map_or(0, |r| r.0);
            k.ret = Some((i, Ps2F32::from_bits(v.to_bits())));
        }
    })?;
    linker.func_wrap(
        M,
        "config_int",
        |mut c: Caller<'_, State>, p: i32, l: i32, d: i64| -> i64 {
            let k = mem_str(&mut c, p, l);
            c.data()
                .config
                .get(&k)
                .and_then(|v| parse_int(v))
                .unwrap_or(d)
        },
    )?;
    linker.func_wrap(
        M,
        "config_float",
        |mut c: Caller<'_, State>, p: i32, l: i32, d: f32| -> f32 {
            let k = mem_str(&mut c, p, l);
            c.data()
                .config
                .get(&k)
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(d)
        },
    )?;
    linker.func_wrap(
        M,
        "config_bool",
        |mut c: Caller<'_, State>, p: i32, l: i32, d: i32| -> i32 {
            let k = mem_str(&mut c, p, l);
            match c
                .data()
                .config
                .get(&k)
                .map(|v| v.trim().to_ascii_lowercase())
                .as_deref()
            {
                Some("true" | "1" | "yes" | "on") => 1,
                Some("false" | "0" | "no" | "off") => 0,
                _ => d,
            }
        },
    )?;
    linker.func_wrap(
        M,
        "hook",
        |mut c: Caller<'_, State>, a: i32, after: i32, p: i32, l: i32| -> i32 {
            let name = mem_str(&mut c, p, l);
            let st = c.data_mut();
            if !st.in_init || name.is_empty() {
                return 0;
            }
            st.pending.push((a as u32, after != 0, name));
            1
        },
    )?;
    Ok(())
}

pub fn parse_int(v: &str) -> Option<i64> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()
    } else {
        v.parse().ok()
    }
}

/// A loaded script with its hooks.
pub struct Script {
    id: String,
    store: Store<State>,
    before: HashMap<u32, (String, TypedFunc<(), ()>)>,
    after: HashMap<u32, (String, TypedFunc<(), ()>)>,
    fuel: u64,
    /// Set after a trap: the script stops running, the game goes on.
    dead: bool,
    pub trace: bool,
}

impl Script {
    /// Loads `wasm`, runs its `init`, and binds `hooks` (address, export
    /// before, export after) plus any it asked for from `init`.
    pub fn load(
        id: &str,
        wasm: &[u8],
        config: BTreeMap<String, String>,
        hooks: &[(u32, Option<String>, Option<String>)],
        fuel: Option<u64>,
    ) -> Result<Script, String> {
        let mut cfg = Config::default();
        cfg.consume_fuel(true);
        let engine = Engine::new(&cfg);
        let module = Module::new(&engine, wasm)
            .map_err(|e| format!("not a valid WebAssembly module: {e}"))?;
        let mut linker = Linker::new(&engine);
        link(&mut linker).map_err(|e| e.to_string())?;
        let mut store = Store::new(
            &engine,
            State {
                id: id.to_string(),
                m: None,
                call: None,
                config,
                pending: Vec::new(),
                in_init: true,
            },
        );
        let fuel = fuel.unwrap_or(DEFAULT_FUEL);
        store.set_fuel(fuel).map_err(|e| e.to_string())?;
        let instance: Instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|e| format!("instantiate: {e}"))?;
        if let Ok(init) = instance.get_typed_func::<(), ()>(&store, "init") {
            init.call(&mut store, ())
                .map_err(|e| format!("init: {e}"))?;
        }
        store.data_mut().in_init = false;
        let mut all: Vec<(u32, bool, String)> = Vec::new();
        for (a, b, af) in hooks {
            if let Some(b) = b {
                all.push((*a, false, b.clone()));
            }
            if let Some(af) = af {
                all.push((*a, true, af.clone()));
            }
        }
        all.append(&mut store.data_mut().pending);
        let mut s = Script {
            id: id.to_string(),
            store,
            before: HashMap::new(),
            after: HashMap::new(),
            fuel,
            dead: false,
            trace: false,
        };
        for (addr, after, name) in all {
            let f = instance
                .get_typed_func::<(), ()>(&s.store, &name)
                .map_err(|_| {
                    format!("no exported function `{name}` (fn {name}() with #[no_mangle])")
                })?;
            let map = if after { &mut s.after } else { &mut s.before };
            map.insert(addr, (name, f));
        }
        Ok(s)
    }

    pub fn hook_count(&self) -> usize {
        self.before.len() + self.after.len()
    }

    fn run(&mut self, cx: &mut HookCx<'_>, call: &mut Call, after: bool) {
        if self.dead {
            return;
        }
        let map = if after { &self.after } else { &self.before };
        let Some((name, f)) = map.get(&call.addr).cloned() else {
            return;
        };
        if self.trace {
            println!(
                "[mod {}] {} {:#x} from {:#x}: {name}",
                self.id,
                if after { "after" } else { "before" },
                call.addr,
                call.caller
            );
        }
        let store = &mut self.store;
        let fuel = self.fuel;
        let r = cx.with_machine(|m| {
            let st = store.data_mut();
            st.m = Some(m);
            st.call = Some(std::mem::replace(
                call,
                Call {
                    addr: 0,
                    caller: 0,
                    int: Vec::new(),
                    float: Vec::new(),
                    ret: None,
                },
            ));
            let _ = store.set_fuel(fuel);
            let r = f.call(&mut *store, ());
            let st = store.data_mut();
            if let Some(c) = st.call.take() {
                *call = c;
            }
            (st.m.take().expect("machine back from the script"), r)
        });
        if let Err(e) = r {
            eprintln!("[mod {}] script stopped in {name}: {e}", self.id);
            println!("[mod {}] script stopped in {name}: {e}", self.id);
            self.dead = true;
        }
    }
}

impl CallHook for Script {
    fn name(&self) -> &str {
        &self.id
    }
    fn addrs(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .before
            .keys()
            .chain(self.after.keys())
            .copied()
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        self.run(cx, call, false);
    }
    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        self.run(cx, call, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample mod from mods-sdk, built for wasm32.
    const SAMPLE: &[u8] = include_bytes!(
        "../../../mods-sdk/examples/gladiators-blessing/mod/gladiators_blessing.wasm"
    );

    #[test]
    fn sample_loads_and_binds() {
        let s = Script::load(
            "t",
            SAMPLE,
            BTreeMap::new(),
            &[(0x12e230, None, Some("after_tick".into()))],
            None,
        )
        .unwrap();
        assert_eq!(s.hook_count(), 1);
        assert_eq!(s.addrs(), vec![0x12e230]);
    }

    #[test]
    fn missing_export_is_an_error() {
        let e = Script::load(
            "t",
            SAMPLE,
            BTreeMap::new(),
            &[(0x100, Some("nope".into()), None)],
            None,
        )
        .err()
        .unwrap();
        assert!(e.contains("nope"), "{e}");
        assert!(Script::load("t", b"not wasm", BTreeMap::new(), &[], None).is_err());
    }

    #[test]
    fn ints() {
        assert_eq!(parse_int("0x10"), Some(16));
        assert_eq!(parse_int(" -3 "), Some(-3));
    }
}
