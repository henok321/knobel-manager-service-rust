---
description: "No success claim without command output for the current tree"
condition:
  - "(?i)\\b(?:should (?:now )?(?:work|pass|compile|be fixed)|(?:all |the )?(?:\\d+ )?(?:test suite|suite|tests?|builds?|checks?|gates?|lints?|clippy|fmt|rustfmt|formatting|ci|everything) (?:now |all )?(?:pass(?:es|ed)?|succeed(?:s|ed)?|compiles?|works?|(?:(?:is|are) (?:now )?)?(?:green|clean|passing|fixed))|it (?:now )?(?:works|compiles)|all green|the (?:bug|issue|problem) is (?:now )?fixed|sollte (?:jetzt )?(?:funktionieren|gehen|laufen|klappen|kompilieren)|alle (?:\\d+ )?(?:tests|checks|gates) (?:sind )?(?:jetzt )?(?:grün|bestanden)|(?:ist|sind) jetzt grün|(?:läuft|laufen|funktioniert) jetzt)\\b"
scope: "text"
interruptMode: never
---

Success needs evidence from a command run in this task against the current tree. An earlier passing run counts when no relevant file changed since.

Name the command and its result (`cargo test: 12 passed`). If you have no such output, run the command now, or name the exact blocker and the checks you attempted.
