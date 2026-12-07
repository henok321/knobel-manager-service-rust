---
description: "Do not discard errors: let _ =, map_err(|_|), x.ok();, drop(fallible())"
condition:
  - "\\blet\\s+_\\s*=(?![^;]*\\?\\s*;)"
  - "\\.map_err\\(\\s*\\|_\\|"
  - "(?m)^[ \\t]*[^=\\n;]*\\.ok\\(\\)\\s*;"
  - "\\bdrop\\([^;\\n]*?\\w\\("
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
interruptMode: never
---

This may drop an error or an un-awaited future without a trace. `drop(fallible())` is the same discard: no lint catches it, reviewers do.

- Propagate with `?`, `match` on it, or log it at `warn` with context.
- `map_err`: keep the source, `map_err(|err| Error::Io { path, source: err })` or `Error::from`.
- A future must be awaited or spawned.
- If ignoring is correct, show it in code: `if let Err(err) = tx.send(x) { tracing::debug!(%err, "receiver gone during shutdown"); }`.
- Not affected: `let _ = fallible()?;`, `let x = y.ok();`, and dropping a guard, handle, sender or `JoinHandle` to release or detach it.
