---
description: Rust code bar for every .rs and Cargo.toml change. Lints, errors, types, deps, security, tests.
globs:
  - "**/*.rs"
  - "**/Cargo.toml"
---

# Rust

Newest stable, Edition 2024. If a rule is wrong for a concrete case, say why, propose the better path, then apply it.

## Lints

- The lint set in `Cargo.toml [workspace.lints]` is fixed. Fix the code, not the config.
- Cargo's own lints are denied too (`[workspace.lints.cargo]`): an unused dependency or a manifest mistake fails the build. Remove the dependency; only a version pin for a transitive dependency moves to `[target.'cfg(false)'.dependencies]`.
- Fix order for a lint: change the code, narrow the type (`TryFrom`, newtype, `NonZero*`), split the function, reduce visibility. Only then `#[expect(clippy::lint, reason = "...")]` on the smallest item.
- `too_many_lines`, `too_many_arguments`, `cognitive_complexity` mean: split the function or group arguments into a struct.
- Lint config lives in `Cargo.toml`, never as `#![...]` attributes in `main.rs` or `lib.rs`.

## Errors

- Library code: an error `enum` per module. Implement `Display` and `Error` by hand, or use `thiserror` once there are several variants.
- Binary code: `fn main() -> Result<(), E>` or `ExitCode`. Startup failures (bind, signal setup) return an error, not a panic. Add `anyhow` only when context chains pay for it.
- Propagate with `?`. No `.unwrap()` outside tests. `.expect("invariant: ...")` only for a real, documented invariant.
- Release builds use `panic = "abort"`: one panic ends the whole process. Request, connection and loop code never panics; it handles the error and continues. Do not silence `panic`, `expect_used` or `indexing_slicing` there.
- Never discard a `Result` with `let _ =`, `.ok()` or `drop(fallible())`. Handle it, log it, or return it.

## Types

- States are enums, not `bool` or `String`. Domain IDs and units are newtypes.
- Parse at the boundary into validated types, then trust the type inside.
- Numeric conversion: `u32::try_from(x)?`, `From`/`Into` for lossless. No `as` between numeric types.
- Minimal visibility: `pub` only with a caller outside the module. Inside a private module write `pub`, not `pub(crate)` (`redundant_pub_crate`).
- A function returning a string literal returns `&'static str`.

## Modern Rust

- Let chains: `if let Some(a) = x && let Some(b) = y { ... }`.
- The never type `!` is stable in all type positions since 1.100, and `Infallible` is an alias of `!`; a function that never returns declares `-> !` (`loop { std::hint::spin_loop() }` passes, a bare `loop {}` trips `clippy::empty_loop`).
- `str::trim_prefix` / `trim_suffix` (1.100) when the affix is optional; `strip_prefix` / `strip_suffix` when its absence matters.
- `Option::map_or_default(f)` / `Result::map_or_default(f)` (1.98) instead of `.map(f).unwrap_or_default()`.
- `if let` guards in match arms: `Some(s) if let Ok(n) = s.parse::<u32>() => ..`.
- `std::mem::DropGuard::new(value, |v| ..)` plus `DropGuard::dismiss(guard)` for cleanup or rollback on every return path, including `?`, instead of a one-off `Drop` type. Release builds abort on a panic, so no guard runs then.
- Native `async fn` in traits, no `async-trait`. `std::sync::LazyLock`, no `lazy_static`/`once_cell`.
- Async closures `async || {}`. `Future`/`IntoFuture` are in the prelude.
- Inline format args: `format!("{name}")`.
- `Duration::from_mins` / `from_hours` instead of large `from_secs` values.
- Edition 2024: `std::env::set_var`/`remove_var` are `unsafe`. Read the environment once into a config, use `Command::env` for child processes.
- `#[expect]` over `#[allow]`: it fails when the lint no longer fires.

## Code shape

- Flat over nested: guard clauses and early returns.
- No abstraction with one implementation, no trait for one type, no config for a constant.
- Borrow before clone. `&str` and `&[T]` parameters. `Cow<'_, str>` when ownership is optional.
- Iterators over index loops. `Vec::with_capacity` when the size is known.
- Files at or below 500 lines. Move a large inline `mod tests` to `src/<module>/tests.rs` first.
- Five or more parameters: group them into a struct. Positional argument lists break at every call site when they change.
- English for code and comments. Comment only non-obvious logic.
- Doc comments: every identifier in backticks (`user_id`, `Config::load`). `doc_markdown` is the lint agents trip most.

## Dependencies

- Ladder: std, then an existing dependency, then a few lines of own code, then a new crate.
- Add with `cargo add <crate>`, never a version from memory. Use `default-features = false` and enable only the features you use.
- `.cargo/config.toml` holds back versions younger than 3 days. Override only on user request, for one crate: `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update <crate> --precise <version>`.
- Run `cargo deny check` after every dependency change: it also rejects crates that std replaces. Commit `Cargo.lock`.

## Security

- No secrets, tokens or personal data in source, tests, logs or error strings.
- Validate all external input at the boundary. Fail closed.
- Outbound HTTP: explicit timeouts, no automatic redirects to user-supplied hosts.
- Container runs as non-root on distroless. Do not add a shell or package manager to the runtime image.

## Network services

- One slow or silent client must not block other requests or the health endpoint: per-connection threads or async tasks, and a deadline for the whole request, not only per read.
- Block on `accept`; no sleep-and-poll loops.
- Before writing a service, read its deployment artifacts (Dockerfile, process manager or proxy config, Kubernetes manifests) and write down process model, concurrency, probes and timeouts as acceptance criteria.

## Tests

- Unit tests in the same file (`#[cfg(test)] mod tests`), integration tests in `tests/`.
- Test through the public API. Real types over mocks.
- Integration tests drive the binary or the public interface (`tests/cli.rs`), never internals: they must survive a rewrite unchanged.
- Failure messages show the difference: value, step, input.
- Assert on values, not states: `assert_eq!(x, Ok(v))` or `std::assert_matches!(x, Err(Error::NotFound { .. }))`, never `assert!(x.is_ok())`. `assert_matches` is not in the prelude: path-qualify it or `use std::assert_matches;`. It prints the value on failure.
- Narrowest proof first: `cargo test <filter>`. Run the full suite only for cross-module risk or before handoff.
- Every test sets up its own state. A test that passes only because an earlier test left state behind is broken.
- Socket-level code gets at least one test over a real socket, not only over constructed request values.
- A pure function where a wrong value causes damage is a candidate for a Kani proof, skill `rust-kani-proof`; harnesses do not run under `cargo test`, so prefer a return type `cargo-mutants` can replace and unit tests that kill the replacement, and see the skill for the fallback.
