---
description: "std::env::set_var/remove_var are unsafe in Edition 2024"
condition:
  - "\\benv::(?:set_var|remove_var)\\b"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

`std::env::set_var` and `remove_var` are `unsafe` in Edition 2024, and `unsafe` is forbidden here. Agents hit this compile error (E0133) repeatedly.

- Read the environment once at startup into a typed config and pass it down.
- Child processes: `Command::new(..).env("KEY", value)`.
- Tests: call the function with explicit values instead of mutating the process environment.
