---
description: "Never weaken lints, thresholds or lint levels"
condition:
  - "(?m)^\\s*[a-z_]+\\s*=\\s*(?:\\{[^}\\n]*?\\blevel\\s*=\\s*)?\\\"allow\\\""
  - "(?m)^\\s*warnings\\s*=\\s*(?:\\{[^}\\n]*?\\blevel\\s*=\\s*)?\\\"(?:warn|allow)\\\""
  - "(?m)^\\s*unsafe_code\\s*=\\s*(?:\\{[^}\\n]*?\\blevel\\s*=\\s*)?\\\"(?:deny|warn|allow)\\\""
  - "threshold\\s*="
  - "(?m)^\\s*workspace\\s*=\\s*false\\b"
  - "(?m)^\\s*allow-[a-z-]+\\s*=\\s*true"
  - "(?m)^\\s*(?:[\\w.-]+\\.)?rustflags\\s*=[^\\n]*(?:-A|--allow|--cap-lints)"
  - "(?m)^\\s*\\\"(?:-A|--allow|--cap-lints)"
scope: ["tool:edit(Cargo.toml)", "tool:edit(clippy.toml)", "tool:edit(config.toml)", "tool:write(config.toml)"]
---

STOP. You are relaxing the lint contract.

The lint set, the `clippy.toml` thresholds and its `allow-*` switches are fixed, and `.cargo/config.toml` adds no `-A`/`--cap-lints` rustflags. A failing lint means the code changes, not the config.
Fix the code. If one item truly needs an exception, use `#[expect(clippy::<lint>, reason = "...")]` on that item.
Change lint config only when the user explicitly asks for it.
