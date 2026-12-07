---
description: "No .unwrap() in production code; propagate with ?"
condition:
  - "\\.unwrap\\(\\)"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
interruptMode: never
---

`.unwrap()` is denied outside tests (`clippy::unwrap_used`).

- Fallible call: return the error with `?`.
- `Option`: `.ok_or(Error::Missing)?`, `let Some(x) = .. else { return .. };`, or `.unwrap_or_default()` when a default is correct.
- Real invariant: `.expect("invariant: <why this cannot fail>")`.
- Inside `#[cfg(test)]` or `tests/`, `.unwrap()` is fine. Ignore this reminder there.
