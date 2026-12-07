---
description: "Identifiers in doc comments go in backticks"
condition:
  - "(?m)^[ \\t]*//[/!](?:[^`\\n]*`[^`\\n]*`)*[^`\\n]*?\\b(?:[a-z][a-z0-9]*_[a-z0-9_]*[a-z0-9]|[a-z]+[A-Z][A-Za-z0-9]*|[A-Za-z_][A-Za-z0-9_]*::[A-Za-z_][A-Za-z0-9_]*)\\b"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
interruptMode: never
---

`clippy::doc_markdown` rejects code identifiers in doc comments without backticks. It was the most frequent Clippy failure in past agent sessions.

```rust
/// Returns the `user_id` stored by `Config::load`.
```

This reminder fires on `snake_case`, `camelCase` and `path::item` words outside backticks; type names like `InjectError` need backticks too. Leave fenced code blocks and `<...>` URLs untouched.
