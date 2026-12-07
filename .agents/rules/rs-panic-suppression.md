---
description: "Do not silence panic lints; release builds abort the whole process"
condition:
  - "#!?\\[(?:expect|allow)\\(\\s*clippy::(?:panic|panic_in_result_fn|expect_used|unwrap_used|get_unwrap|unwrap_in_result|indexing_slicing|string_slice|unreachable|todo|unimplemented)\\b"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

STOP. You are silencing a panic lint. The release profile sets `panic = "abort"`: one panic kills the whole process and every request it serves, not just the current one.

- Request, connection or loop code: handle the error. Log it, drop that connection or item, continue serving.
- Startup: `fn main() -> Result<(), E>` (or `ExitCode`) and `?`. A failed bind or signal setup returns an error instead of panicking.
- Indexing: `.get(..)`, `split_first`, `split_once`, iterators.
- Data embedded with `include_str!`: parse it in a unit test so a broken file fails `cargo test`; then one `#[expect(clippy::expect_used, reason = "embedded data, parsed in test X")]` on the loader is acceptable.

Suppress only where a panic is impossible or must end the process, and name that reason.
