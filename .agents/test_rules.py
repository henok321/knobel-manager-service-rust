#!/usr/bin/env python3
"""Regression cases for the TTSR rules in .agents/rules. Needs `omp` on PATH.

Run after every rule change: python3 .agents/test_rules.py
Cases live in .agents/rule-cases/*.json; add new ones in a file named after the rule.
Each case: [rule, source ("text" or tool name), candidate path, snippet, should_trigger].
Bash snippets are the tool's JSON arguments, as OMP matches them.
"""
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CASES = [case for f in sorted((ROOT / ".agents/rule-cases").glob("*.json")) for case in json.loads(f.read_text())]


def triggered(case: list) -> bool:
    rule, source, path, snippet, _ = case
    args = ["omp", "ttsr", "test", "--rule", str(ROOT / ".agents/rules" / f"{rule}.md"), "--json"]
    args += ["--source", "text"] if source == "text" else ["--source", "tool", "--tool", source]
    if path:
        args += ["--path", str(ROOT / path)]
    out = subprocess.run([*args, snippet], capture_output=True, text=True, check=True, cwd=ROOT).stdout
    return bool(json.loads(out)["triggered"])


def main() -> int:
    with ThreadPoolExecutor(8) as pool:
        results = list(pool.map(triggered, CASES))
    failed = [(c, got) for c, got in zip(CASES, results) if got != c[4]]
    for (rule, _, _, snippet, want), _ in failed:
        print(f"FAIL {rule}: expected trigger={want}: {snippet[:80]!r}")
    print(f"{len(CASES) - len(failed)}/{len(CASES)} cases pass")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
