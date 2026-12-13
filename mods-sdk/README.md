# Mod SDK: script mods in Rust

`sor-mod-api` is a tiny `no_std` crate with safe bindings for the script
imports (memory, the hooked call, settings, log). `examples/gladiators-blessing`
is a complete mod.

## Build the sample

```sh
rustup target add wasm32-unknown-unknown
cd mods-sdk/examples/gladiators-blessing
cargo build --release --target wasm32-unknown-unknown
copy target\wasm32-unknown-unknown\release\gladiators_blessing.wasm mod\
```

Then copy the `mod` folder to `mods/gladiators-blessing` next to the game.
The repository already holds a built `gladiators_blessing.wasm`.

## Write your own

1. `cargo new --lib my-mod`, set `crate-type = ["cdylib"]`, add
   `sor-mod-api = { path = "<this folder>/sor-mod-api" }`, and an empty
   `[workspace]` table if the folder is inside the game's source tree.
2. Export hook functions: `#[no_mangle] pub extern "C" fn after_tick() { ... }`.
3. Name them in `mod.toml` under `[[hook]]` (see `docs/MODDING.md`).
4. Find functions to hook with `sor-modtool find TEXT`; member functions take
   `this` as `call::arg(0)`. Field offsets are in `crates/sor-types`
   (generated from the game's debug data).

```rust
#![no_std]
use sor_mod_api::{call, game, mem};

#[no_mangle]
pub extern "C" fn after_tick() {
    let pl = game::player(0);
    if pl != 0 {
        let max = mem::i16(pl + game::CH_LIFE_MAX);
        mem::set_i16(pl + game::CH_LIFE, max);
    }
}
```

Scripts are deterministic by design: no clock, files or network, and an
instruction budget per call.
