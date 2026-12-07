---
description: "Numeric conversions via TryFrom/From, not as"
condition:
  - "\\bas\\s+(?:[ui](?:8|16|32|64|128|size)|f(?:32|64))\\b"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
interruptMode: never
---

Numeric `as` silently truncates, wraps or loses precision (`clippy::as_conversions`, `cast_*`).

- Lossless widening from fixed-width types: `u64::from(x)` or `x.into()`.
- `usize`/`isize` and narrowing: `u64::try_from(x)?`, `u32::try_from(x)?`. `From<usize> for u64` does not exist.
- Integer to float: `f64: From<u64>` does not exist. Where precision loss is acceptable (metrics, ratios), keep the cast with `#[expect(clippy::cast_precision_loss, reason = "...")]`; otherwise stay in integers.
- `as` in comments, strings or tests: ignore this reminder.
