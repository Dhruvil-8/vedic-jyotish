# Aeneas / Charon Rust refinement

This is the Lean 4.38 verification project for the pure-integer Rust mirrors in
`crates/jyotish-core/src/exact.rs` and `exact_dasha.rs`.

Current status: `lake build` is green and warning-free (Mathlib v4.38.0-rc2
cache installed, `.lake` ~7.8 GiB). `JyotishCore.lean` contains 28 generated
definitions (25 callable Rust functions plus closure/constants), no axioms.
All 25 callable functions now have compiled refinement proofs across four
files (`Refinement.lean`, `RefinementCore.lean`, `RefinementDasha.lean`,
`RefinementVarga.lean`): 36 public refinement theorems total.

## Tooling already installed globally

- Charon: `~/.local/charon` / `~/.local/bin/charon`
- Aeneas: `~/.local/aeneas` / `~/.local/bin/aeneas`
- Rust nightly: `nightly-2026-11-25` with `rustc-dev`, `llvm-tools`, `rust-src`, `miri`
- Lean: `leanprover/lean4:v4.38.0-rc2`
- Aeneas Lean backend path: `/home/delta/.local/aeneas/backends/lean`
  (override with `AENEAS_BACKEND_DIR` when building elsewhere/CI)

## Regenerate `JyotishCore.lean`

Use a fresh Charon target dir (after installing `miri`, cached artifacts from the
non-miri sysroot can confuse Cargo):

```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
export RUSTUP_TOOLCHAIN=nightly-2026-11-25
export CARGO_TARGET_DIR="$HOME/.cache/charon/target-vedic"

charon cargo --preset=aeneas --dest "$HOME/.local/aeneas-work/full" \
  --start-from jyotish_core::exact \
  --start-from jyotish_core::exact_dasha \
  -- -p jyotish-core

aeneas -backend lean -dest "$HOME/.local/aeneas-work/full-lean" \
  "$HOME/.local/aeneas-work/full/jyotish_core.llbc"

cp "$HOME/.local/aeneas-work/full-lean/JyotishCore.lean" lean-aeneas/JyotishCore.lean
```

## Build / prove

Mathlib cache is installed; rebuild with:

```bash
cd lean-aeneas
lake build
```

`lake exe cache get` is only needed again on a fresh machine. Note:
`lake build` alone can fetch Mathlib source, but building Mathlib from source
is not practical on a 6.7 GiB RAM machine; the precompiled cache is required.
