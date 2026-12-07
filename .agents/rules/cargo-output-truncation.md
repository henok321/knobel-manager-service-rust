---
description: "Do not pipe cargo diagnostics into tail/head; keep cargo's exit status"
condition:
  - "(?:^|[|;&(\\n]|\\\\n|\":\\s*\")\\s*(?:(?:env(?:\\s+-\\S+)*|export|exec|nice(?:\\s+-n\\s*\\S+)?|time|timeout(?:\\s+-\\S+)*\\s+\\S+|sudo(?:\\s+-\\S+(?:\\s+[^\\s-]\\S*)?)*)\\s+|(?:ba|z)?sh(?:\\s+-[a-z]+)*?\\s+-[a-z]*c\\s+)?(?:\\\\?[\"'])?(?:[A-Z_][A-Z0-9_]*=\\S*\\s+)*cargo\\s+(?:\\+\\S+\\s+)?(?:--?[a-z][\\w-]*(?:=\\S+|\\s+(?!(?:build|check|clippy|test|nextest|doc|bench|fmt|deny|llvm-cov|b|c|d|t)\\b)[^\\s\\-|;&]\\S*)?\\s+)*(?:build|check|clippy|test|nextest|doc|bench|fmt|deny|llvm-cov|b|c|d|t)\\b(?:(?:(?!\\\\n)[^|;&\\n])|>&|&>)*(?:\\|&?(?:(?!\\\\n)[^|;&\\n])*?)*\\|&?\\s*(?:tail|head)\\b"
scope: "tool:bash"
---

`| tail` cuts away the first error, which is the one that matters; `| head` hides how many follow. Both replace cargo's exit status with their own and invite a second identical cargo run.

Filter with `grep` instead, keep compile errors and the lint name (`index.html#<lint>`), and make the pipeline return cargo's exit status. `pipefail` alone is not enough: grep exits 1 when a clean run prints no diagnostics, so wrap it.

```bash
# one bash invocation: pipefail keeps cargo's status, `|| true` only absorbs grep's "no match",
# set -e stops at the first failing gate
set -eo pipefail
cargo clippy --all-targets -- -D warnings 2>&1 | { grep -E '^(error|warning)|-->|index\.html#' || true; }
cargo test <filter> 2>&1 | { grep -E '^(error|warning)|-->|test result|FAILED|panicked|^failures:|^---- |^assertion|^ +(left|right):' || true; }
```

The harness already truncates long output to an artifact you can read. `cargo run` is left out because some workflows trim program output on purpose; when the build or the program may fail, redirect to a file (`cargo run ... > /tmp/run.log 2>&1`) and read it instead.
