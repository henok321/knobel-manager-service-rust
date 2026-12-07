---
description: "Add dependencies with cargo add, not versions from memory"
condition:
  - "(?m)^\\s*(?!(?:edition|version|rust-version|resolver|name)\\s*=)[a-z0-9_-]+\\s*=\\s*(?:\\{[^}\\n]*version\\s*=\\s*)?\"[\\^~=]?\\d"
scope: ["tool:edit(Cargo.toml)", "tool:write(Cargo.toml)"]
interruptMode: never
---

Dependency versions from memory are often stale or invented.

- Run `cargo add <crate>` (in a workspace: `cargo add -p <member> <crate>`); it resolves the newest version from the registry.
- Add `--no-default-features -F <features>` when the default feature set is broader than what you use.
- Ladder first: std, an existing dependency, a few lines of own code. A new crate is the last option.
- Then run `cargo deny check`.
