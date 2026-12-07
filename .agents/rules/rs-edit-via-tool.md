---
description: "Edit Rust files and Cargo/Clippy config with the edit tool, not shell writes"
condition:
  - "\\bsed\\b(?:'[^'\\n]*'|\\\\\"[^\"\\n]*?\\\\\"|\"[^\"\\n]*\"|[^|;&\\n])*?\\s(?:-[a-zA-Z]*i[a-zA-Z]*|--in-place)\\b(?:'[^'\\n]*'|\\\\\"[^\"\\n]*?\\\\\"|\"[^\"\\n]*\"|[^|;&\\n])*\\s(?:\\\\?[\"'])?(?!/tmp/|/private/tmp/|\\$TMPDIR|\\$\\{TMPDIR)[^\\s|;&\"'\\\\]*(?:\\.rs|Cargo\\.toml|clippy\\.toml|config\\.toml)(?=[\"'\\\\\\s;&|),}]|$)"
  - "\\bperl\\b(?:'[^'\\n]*'|\\\\\"[^\"\\n]*?\\\\\"|\"[^\"\\n]*\"|[^|;&\\n])*?\\s-[a-z0-9]*i[a-z0-9]*\\b(?:'[^'\\n]*'|\\\\\"[^\"\\n]*?\\\\\"|\"[^\"\\n]*\"|[^|;&\\n])*\\s(?:\\\\?[\"'])?(?!/tmp/|/private/tmp/|\\$TMPDIR|\\$\\{TMPDIR)[^\\s|;&\"'\\\\]*(?:\\.rs|Cargo\\.toml|clippy\\.toml|config\\.toml)(?=[\"'\\\\\\s;&|),}]|$)"
  - ">{1,2}\\s*(?:\\\\?[\"'])?(?!/tmp/|/private/tmp/|\\$TMPDIR|\\$\\{TMPDIR)[^\\s|;&\"'\\\\]*(?:\\.rs|Cargo\\.toml|clippy\\.toml|config\\.toml)(?=[\"'\\\\\\s;&|),}]|$)"
  - "\\b(?:cp|mv|install)\\b[^|;&\\n]*\\s(?:\\\\?[\"'])?(?!/tmp/|/private/tmp/|\\$TMPDIR|\\$\\{TMPDIR)[^\\s|;&\"'\\\\]*(?:\\.rs|Cargo\\.toml|clippy\\.toml|config\\.toml)(?:\\\\?[\"'])?(?=\\s*(?:$|[;&|\\n]|\\\\n|\"\\s*[,}]))"
  - "\\btee\\s+(?:[^\\s|;&\\\"']+\\s+)*?(?:\\\\?[\"'])?(?!/tmp/|/private/tmp/|\\$TMPDIR|\\$\\{TMPDIR)[^\\s|;&\"'\\\\]*(?:\\.rs|Cargo\\.toml|clippy\\.toml|config\\.toml)(?=[\"'\\\\\\s;&|),}]|$)"
  - "(?:\\|\\s*xargs\\s+(?:-\\S+\\s+(?:[^-\\s]\\S*\\s+)?)*|\\s-exec\\s+|\\s(?:-x|-X|--exec(?:-batch)?)\\s+)(?:sed|perl)\\b[^|;&\\n]*?\\s(?:-[a-z0-9]*i[a-z0-9]*\\b|--in-place\\b)"
scope: "tool:bash"
interruptMode: never
---

Shell writes to `.rs` files, `Cargo.toml`, `clippy.toml` or `.cargo/config.toml` (`sed -i`, `perl -i`, `>`/`>>` redirects, `tee`, `cp`/`mv` into the repo, `xargs sed -i`, `fd -x sed -i`; the batch forms fire for any file type) bypass the edit tool, its review and the rules that check code and lint config as it is written.

- Code and config changes: use the edit or write tool.
- Symbol renames: LSP rename (rust-analyzer) catches re-exports, trait impls and macros.
- Scratch experiments under `/tmp` are fine.
- A purely mechanical batch edit with `sed` (a rename, the same replacement in 3+ places) is acceptable; this reminder fires for it too. Run the Clippy gate right after and review `git diff`.
