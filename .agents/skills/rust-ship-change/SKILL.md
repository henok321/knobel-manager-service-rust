---
name: rust-ship-change
description: Use when a Rust change must be committed or handed off. Covers red proof for regression tests, gates, mutation testing, file-size splits, dependency checks, commit splitting and the Docker image.
---

# Ship a Rust change

## 1. Before the first edit

- Read `.agents/rules/rust.md`.
- Search for an existing helper: `rg 'fn <name_pattern>'`. Reuse it.

## 2. While editing

- Smallest proof first: `cargo test <filter>`.
- File near 500 lines: split it first. Move an inline `mod tests { .. }` to `src/<module>/tests.rs` and replace it with `#[cfg(test)] mod tests;`.
- New dependency: `cargo add <crate> --no-default-features -F <features>`, then `cargo deny check`.

## 3. Red proof for a bug fix

A regression test proves something only if it fails on the code without the fix. Test first:

1. Write the test with a unique name. No fix yet.
2. Run it by its full path inside its test binary: `cargo test tests::<name> -- --exact` for an inline `mod tests`, `cargo test <name> -- --exact` for a top-level `fn` in `tests/*.rs`. One test binary must print `running 1 test`; the others print `running 0 tests`. If every binary prints `running 0 tests`, the filter matched nothing and the proof is invalid, even though cargo reports `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out` and exits 0. The test must fail at the expected assertion, not on a compile error or a panic elsewhere.
3. Write the fix and run the same command: green.

Fix already written: prove it in a scratch worktree.

```sh
git diff -- <file> > /tmp/red.patch     # uncommitted fix; then delete every hunk except the test
git worktree add --detach ../red HEAD   # fix already committed: use the commit before it, diff against that
git -C ../red apply /tmp/red.patch
(cd ../red && cargo test tests::<name> -- --exact)   # step 2: must fail at the assertion
git -C ../red apply -R /tmp/red.patch   # remove refuses a dirty worktree
git worktree remove ../red
```

Test and fix in different files (test in `tests/*.rs`): `git stash push -- <fix paths>`, run step 2, `git stash pop`, run it green. With an inline `mod tests` the stash takes the test along; use the worktree.

## 4. Gates

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check        # only when Cargo.toml or Cargo.lock changed
docker build --platform linux/amd64 -t app .   # only when Dockerfile, Cargo.toml or the binary name changed
wc -l $(git diff --name-only -- '*.rs')
git diff "$(git merge-base origin/main HEAD)" > git.diff && cargo mutants --in-diff git.diff   # new files: git add -N <path> first
```

`--in-diff` mutates only changed non-test code. After changing tests, run `cargo mutants --file <the module under test>`. Every pull request that changes Rust code or its build inputs applies the same scoping: `.github/workflows/mutants-diff.yml` runs `sh .github/mutants-in-diff.sh <the pull_request event's base SHA>` (--in-diff, whole-file mutation for files whose unit tests changed, a notice for `tests/`-only and ownerless-`tests.rs` changes whose whole-workspace run is the manual Mutants workflow, then the diff-scoped run continues). The pre-push hook (enable with `git config core.hooksPath .githooks`) only gates the push on a clean tree with `cargo fmt` and Clippy and runs no mutants. Locally, reproduce the PR selection by running `sh .github/mutants-in-diff.sh` with your merge base as its argument. A surviving mutant means the tests do not tell that change apart, not that the code has a bug: add an assertion that does, or, for an equivalent mutant, an `exclude_re` entry with a comment in `.cargo/mutants.toml`.

All exit 0, every touched `.rs` file at or below 500 lines. Do not rerun a passing gate when no relevant file changed since.

## 5. Commit

- One topic per commit. Each commit passes the gates on its own.
- Check a split before committing:

```sh
git stash push -- <files for the next commit>
cargo clippy --workspace --all-targets --locked -- -D warnings
git stash pop
```

- Code that exists only for a later commit fails with `dead_code`. Put it in the commit that uses it.
- Conventional Commits, explicit paths: `git add <paths> && git commit -m "feat: ..."`.

## 6. Report

State which gates ran and their result. No "done" without gate output from the current turn.
