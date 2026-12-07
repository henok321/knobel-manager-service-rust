---
name: rust-kani-proof
description: Use when a pure function must be proven for all inputs (offset/length/budget arithmetic, bounds, rate limits, money, small state machines). Covers writing Kani harnesses, reading counterexamples and the cargo-mutants pairing.
---

# Prove a pure function with Kani

[Kani](https://model-checking.github.io/kani/) model-checks Rust with CBMC: every input value at once, not the ones a test happens to sample. Opt-in per function: a proof is written where a wrong value causes damage, not for every change; existing harnesses are verified by running the manual `kani.yml` workflow (`.github/workflows/kani.yml`).

## Install

```sh
cargo install --locked kani-verifier --version 0.68.0   # must match the pin in .github/workflows/kani.yml
cargo kani setup
```

On a machine without GitHub access, fetch the bundle the workflow pins and skip the download: the release URL and its sha256 are in `.github/workflows/kani.yml`, then `cargo kani setup --use-local-bundle <file>`.

## When Kani fits

- Pure functions where a wrong value causes damage: offset/length/budget arithmetic, slice and page bounds, rate limits, money.
- Small state machines, parsers over short byte slices, encode/decode roundtrips.
- Integer overflow in release builds is the main bug class: `overflow-checks` is off, so `offset + limit` wraps silently and unit tests rarely hit `u32::MAX`. `unsafe` is forbidden in this starter, so UB checks on your own code are rarely what you need; Kani runs them anyway on everything it reaches.

## When Kani does not fit

CBMC does not scale through heap-heavy code: `String`/`format!`, `HashMap`, serde, I/O, async, unbounded loops. Use unit tests or proptest there.

## How

- A module the binary does not use is declared `#[cfg(any(test, kani))] mod <name>;` in the crate root (`src/main.rs`, or `src/lib.rs` in a library). A `#[cfg(test)]` gate on the harness module compiles the harnesses nowhere; in this starter the denied lint set usually fails such a module as dead code even before `cargo kani`, and when it still compiles, `cargo kani` exits 0 with "No proof harnesses (functions with #[kani::proof]) were found to verify.": check the output for `Complete - N successfully verified harnesses`. The manual `kani.yml` workflow runs every compiled harness and fails when fewer harnesses run than `#[kani::proof]` attributes exist in the source, so a harness behind a wrong cfg gate fails the run.
- Harness module next to the function, compiled only by `cargo kani`: `#[cfg(kani)] mod verification`.
- `kani::any()` for every input, `kani::assume` to restrict them, `#[kani::unwind(n)]` for loops.
- One harness: `cargo kani --harness <name>`.
- A failing harness prints the failed check and its `file:line`; `cargo kani -Z concrete-playback --concrete-playback=print` also turns the offending input into a unit test (`-Z` is still required on the pinned 0.68.0, which exits 2 with: The --concrete-playback option is unstable and requires -Z concrete-playback to be used).
- The `kani` crate is injected by `cargo kani`, not a Cargo dependency.
- Harness bodies are checked by `cargo kani` and rustc lints only, never by Clippy (the `kani` crate exists only under `cargo kani`): keep them to `kani::any()`, `assert!` and arithmetic.

## Always also unit tests

- Kani harnesses do not run under `cargo test`, and their own mutants are equivalent under it: keep them out via an anchored `exclude_re` in `.cargo/mutants.toml`, for example `"^src/<module>\\.rs:.*verification::"`. An unanchored `verification::` exempts that module name in every file.
- A return type `cargo-mutants` can replace (any `Default` type): write unit tests that kill the replacement. Prefer such a type over a bare tuple, so mutation testing stays real.
- A return type it cannot replace (for example `std::ops::Range`): only the whole-body replacement is unviable; in-body mutants it can still build (for example operators, match guards and deleted match arms) stay viable, so unit tests must kill them. `cargo mutants` prints "No mutants were viable" only when every mutant of the run is unviable. If no mutant builds, this run gives no mutation-test evidence.

## Template

A paging helper `page_range(start, end, total)` with unit tests and its `#[kani::proof]` harnesses: the bounds (`start <= end <= total`, `end - start <= limit`, no panic) and a per-item oracle that pins the offset, all for every `u32` input. Gate the module with `#[cfg(any(test, kani))]` so only tests and `cargo kani` compile it.
