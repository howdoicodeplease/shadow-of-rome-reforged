# native/: groundwork for the native renderer

A Cargo workspace of its own, so nothing here is built by the main workspace
or touches the game yet. The plan is [`docs/PLAN.md`](docs/PLAN.md).

```sh
cargo test --manifest-path native/Cargo.toml        # 29 tests; GPU tests skip without an adapter
cargo run  --manifest-path native/Cargo.toml -p native-diff -- REF_DIR TEST_DIR --out diff
```

- `sor-native`: systems and modes, hook table, draw items, packet ownership,
  `SORNAT1` recording, CPU reference of the VU1 model maths, and a wgpu
  backend (model and sprite pipelines) that draws into `sor-render`'s
  targets.
- `native-diff`: image diff with heat maps and per-system limits.

When Phase 0 of the plan starts, `sor-native` moves to `crates/` and
`native-diff` to `tools/`, and both join the main workspace.
