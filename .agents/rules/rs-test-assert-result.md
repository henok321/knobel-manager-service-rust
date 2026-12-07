---
description: "Assert on the value, not on is_ok()/is_err() or matches!"
condition:
  - "assert!\\(\\s*[^;]*?\\.is_(?:ok|err)\\(\\)\\s*[,)]"
  - "assert!\\(\\s*matches!\\("
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

`assert!(x.is_ok())` hides the error on failure (`clippy::assertions_on_result_states`). `assert!(matches!(..))` prints only "assertion failed".

- Expect success: `let value = x.unwrap();` (tests may unwrap) or `assert_eq!(x, Ok(expected));`.
- Expect a specific error: `std::assert_matches!(x, Err(Error::NotFound { .. }));` (prints the value on failure).
- Need the error value: `let Err(err) = x else { panic!("expected error, got {x:?}") };`.
