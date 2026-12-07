---
description: "Use std/modern Rust instead of legacy crates and macros"
condition:
  - "lazy_static!"
  - "#\\[async_trait"
  - "\\bextern\\s+crate\\b"
  - "\\btry!\\("
  - "(?m)^\\s*(?:lazy_static|async-trait|once_cell|chrono)\\s*="
scope: ["tool:edit(*.rs)", "tool:write(*.rs)", "tool:edit(Cargo.toml)", "tool:write(Cargo.toml)"]
---

Legacy pattern detected. Newest stable Rust covers it:

- `lazy_static!`, `once_cell::sync::Lazy`: `std::sync::LazyLock`.
- `once_cell::sync::OnceCell`: `std::sync::OnceLock`.
- `once_cell::unsync::Lazy` / `OnceCell`: `std::cell::LazyCell` / `std::cell::OnceCell` (not `Sync`, never in a `static`).
- `#[async_trait]`: native `async fn` in traits. For `dyn` dispatch, return `Pin<Box<dyn Future<Output = T> + Send + '_>>`.
- `extern crate`: delete it; Edition 2024 does not need it.
- `try!(x)`: `x?`.
- `chrono`: unmaintained (RUSTSEC-2026-0543, `cargo deny` fails). Use `jiff`; `time` where a library needs it (sqlx `time` feature).
