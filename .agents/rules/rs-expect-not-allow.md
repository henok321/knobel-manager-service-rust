---
description: "Suppress lints with #[expect(lint, reason)], never #[allow]"
condition:
  - "#!?\\[allow\\("
  - "#!\\[expect\\("
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

`#[allow]` does not compile here (`clippy::allow_attributes` is denied).

1. Fix the code first: narrower type, `TryFrom`, split the function, reduce visibility.
2. Only if the lint is wrong for this exact item: `#[expect(clippy::<lint>, reason = "<why this case is correct>")]` on the smallest item.
3. Never a crate-level `#![allow(...)]` or `#![expect(...)]`.
