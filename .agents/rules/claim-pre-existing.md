---
description: "Prove a failure is pre-existing before calling it unrelated"
condition:
  - "(?i)(?:(?<![\\w/.-])pre-?existing(?![\\w-])|\\b(?:already (?:failing|broken|red)|(?:unrelated|not related|not caused) (?:to|by) (?:this|my|the|these|our) (?:changes?|commits?|prs?|diff)|unrelated (?:failures?|tests?|warnings?)|(?:also )?(?:fails?|failing|broken) (?:on|in) (?:main|master)|pre-?dates (?:this|my|the|these|our) (?:changes?|commits?|prs?)|nicht (?:von mir|durch (?:meine|diese) änderungen?)|(?:war|waren) (?:schon |bereits )?vorher (?:schon |bereits )?(?:rot|kaputt|da)))"
scope: "text"
interruptMode: never
---

You called a failure or warning pre-existing or unrelated. Past sessions used this claim hundreds of times, often without proof.

Prove it or drop it: run the same command at the merge base in a throwaway worktree and show both outputs.

```sh
base="$(mktemp -d)"
git worktree add --detach "$base" "$(git merge-base HEAD origin/HEAD)"
# run the same command in "$base"
git worktree remove --force "$base"
```

If `origin/HEAD` is missing, run `git remote set-head origin --auto` once. If you cannot prove it, fix the failure or report it as open. Never touch the user's unstaged changes to check.
