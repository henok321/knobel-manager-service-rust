---
description: "No println!/dbg!/todo!/unimplemented! in code"
condition:
  - "\\b(?:e?print(?:ln)?|dbg|todo|unimplemented)!\\("
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

Debug and placeholder macros fail the gate.

- Output for a CLI: `writeln!(io::stdout().lock(), ...)?` and return the `io::Result`.
- Diagnostics: use the project logger (`tracing`), not `eprintln!`/`dbg!`.
- A binary without a logger whose stderr log is part of the product: one `log` function holds the only `eprintln!` and the only `#[expect(clippy::print_stderr, reason = "...")]`. Never one suppression per call site.
- `todo!()`/`unimplemented!()`: finish the code now, or return a typed error. Do not ship a panic placeholder.
- Test mocks that must fail loudly on unwired paths may use `unimplemented!()`; re-issue the edit unchanged.
