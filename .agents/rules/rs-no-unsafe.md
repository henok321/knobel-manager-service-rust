---
description: "unsafe is forbidden in this crate"
condition:
  - "\\bunsafe\\s*(?:\\{|fn\\b|impl\\b|trait\\b|extern\\b|\\()"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

`unsafe_code = "forbid"`. The build fails on any `unsafe`.

Find the safe API (std, an existing dependency, or a vetted crate that encapsulates the unsafe part). If none exists, stop and ask the user. Do not weaken the lint.
