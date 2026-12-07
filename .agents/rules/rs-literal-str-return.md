---
description: "Functions returning a string literal return &'static str"
condition:
  - "->\\s*&str\\s*\\{\\s*r?#*\\\""
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

A function that returns a string literal must say so: `fn name(&self) -> &'static str { "x" }` (`clippy::unnecessary_literal_bound`). Trait methods too, when every impl returns a literal.
