---
description: "Do not weaken a test to make it pass"
condition:
  - "#\\[ignore\\b"
  - "assert!\\(\\s*true\\s*[,)]"
  - "#\\[should_panic\\s*\\]"
  - "#\\[cfg\\(\\s*(?:false|any\\(\\s*\\))\\s*\\)\\]"
scope: ["tool:edit(*.rs)", "tool:write(*.rs)"]
---

A red test is evidence. Fix the code, not the test.

- `#[ignore]` or `#[cfg(false)]` on a test hides it; `assert!(true)` checks nothing. Make the test pass or delete it in a commit that says why.
- `#[should_panic]` passes on any panic, including the wrong one: add `expected = "<message part>"`, or better, return a `Result` and assert the error value.
- A test that is too slow for every run: `#[ignore = "<reason>"]` plus a CI step that runs it with `--include-ignored`; re-issue the edit.

This regex sees only these markers, not a deleted or loosened assertion. The pull_request workflow (`.github/workflows/mutants-diff.yml`) mutates through `.github/mutants-in-diff.sh`: the file under test whole when a heuristic detects a test change inside a source file or a `tests.rs` with an existing owner file; an ownerless `tests.rs` or any `tests/` change prints a notice naming the file and the diff-scoped run continues, because the whole-workspace run is the manual Mutants workflow. The heuristic can miss some, so PR review still reads every test change.
