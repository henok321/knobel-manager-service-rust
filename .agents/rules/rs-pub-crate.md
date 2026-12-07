---
description: "Inside a private module use pub, not pub(crate)"
condition:
  - "\\bpub\\(crate\\)"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
interruptMode: never
---

`clippy::redundant_pub_crate` fires on `pub(crate)` items inside a module that is already private: the module boundary limits visibility.

- Item in a private module (`mod foo;`): plain `pub`, or no `pub` when nothing outside the module uses it.
- In a `pub mod`, `pub(crate)` is the right choice; ignore this reminder there.
