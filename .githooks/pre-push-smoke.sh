#!/bin/sh
# Regression test for the pre-push fmt/Clippy gate (.githooks/pre-push), the mutant selection
# (.github/mutants-in-diff.sh), its notice and usage lines, and every cargo-mutants run's exit status.
# Builds a scratch git repo per case, stubs `cargo` to echo its args (and optionally dirty a
# tracked file) and `git fetch` to count calls, runs the target of the case with its real script,
# and compares the exit status, the invocations, the working-tree state and the fetch count with
# the expected ones.
# Usage: sh .githooks/pre-push-smoke.sh .githooks/pre-push .github/mutants-in-diff.sh
#        exit 0 when all cases match
set -eu
hook=$(realpath "$1")
script=$(realpath "$2")
smoke=
bin=$(mktemp -d "${TMPDIR:-/tmp}/prepush-smoke.XXXXXX")
trap 'rm -rf "$bin" "$smoke"' EXIT
cat > "$bin/cargo" <<'STUB'
#!/bin/sh
# SMOKE_FMT_DIRTY=1: fmt modifies a tracked file instead of formatting (case j)
# SMOKE_FIX_DIRTY=1: clippy --fix modifies a tracked file in addition to fixing (case k)
if [ "${SMOKE_FMT_DIRTY:-0}" = 1 ] && [ "${1:-}" = fmt ]; then
  printf '\n// fmt dirty\n' >> "$(git ls-files '*.rs' | sed -n 1p)"
fi
if [ "${SMOKE_FIX_DIRTY:-0}" = 1 ] && [ "${1:-}" = clippy ]; then
  for a in "$@"; do
    if [ "$a" = --fix ]; then printf '\n// fix dirty\n' >> "$(git ls-files '*.rs' | sed -n 1p)"; fi
  done
fi
echo "cargo $*"
if [ "${SMOKE_FIX_FAIL:-0}" = 1 ] && [ "${1:-}" = clippy ]; then
  for a in "$@"; do
    if [ "$a" = --fix ]; then exit 1; fi
  done
fi
if [ "${SMOKE_DENY_FAIL:-0}" = 1 ] && [ "${1:-}" = clippy ]; then
  hasfix=0 hasdeny=0
  for a in "$@"; do
    if [ "$a" = --fix ]; then hasfix=1; fi
    if [ "$a" = -D ]; then hasdeny=1; fi
  done
  if [ "$hasfix" = 0 ] && [ "$hasdeny" = 1 ]; then exit 1; fi
fi
if [ "${SMOKE_FMT_FAIL:-0}" = 1 ] && [ "${1:-}" = fmt ]; then
  exit 1
fi
if [ "$1" = mutants ]; then
  # a case sets at most one of these: SMOKE_IN_DIFF_FAIL, SMOKE_FILE_FAIL or SMOKE_WS_FAIL (a bare
  # --workspace run); s/t arm the last as a tripwire the selector must never fire.
  case "$*" in
    *--in-diff*) [ "${SMOKE_IN_DIFF_FAIL:-0}" = 1 ] && exit 74 ;; # a real cargo-mutants exits nonzero when a mutant misses
  esac
  case "$*" in
    *--file*) [ "${SMOKE_FILE_FAIL:-0}" = 1 ] && exit 74 ;;
  esac
  case "$*" in
    *--in-diff*|*--file*) : ;;
    *--workspace*) [ "${SMOKE_WS_FAIL:-0}" = 1 ] && exit 74 ;;
  esac
fi

prev=
for a in "$@"; do
  if [ "$prev" = "--in-diff" ]; then
    echo "-- in-diff diff contains:"
    cat "$a"
  fi
  prev=$a
done
STUB
chmod +x "$bin/cargo"
cat > "$bin/git" <<'SHIM'
#!/bin/sh
if [ "$1" = fetch ]; then
  echo "git $*" >&2
  exit 0
fi
exec "$REAL_GIT" "$@"
SHIM
chmod +x "$bin/git"
cat > "$bin/getconf" <<'GETCONF'
#!/bin/sh
if [ "${SMOKE_CORES:-0}" != 0 ]; then
  echo "$SMOKE_CORES" # SMOKE_CORES pins the machine size; 0 runs the real getconf
  exit 0
fi
exec "$REAL_GETCONF" "$@"
GETCONF
chmod +x "$bin/getconf"
real_git=$(command -v git)
real_getconf=$(command -v getconf)
setup_repo() { # fresh scratch repo per case, origin on main, work branch checked out
  smoke=$(mktemp -d "${TMPDIR:-/tmp}/prepush-smoke.XXXXXX")
  git init -q "$smoke/repo"
  # a global commit.gpgsign=true would hang every scratch commit on the ssh agent (1Password).
  git -C "$smoke/repo" config commit.gpgsign false
  git -C "$smoke/repo" config user.email smoke@example.org
  git -C "$smoke/repo" config user.name smoke
  git -C "$smoke/repo" commit -q --allow-empty -m init
  git clone -q --bare "$smoke/repo" "$smoke/origin.git"
  git -C "$smoke/repo" remote add origin "$smoke/origin.git"
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  git -C "$smoke/repo" checkout -q -b work
}

case_a() { # plain src change: only --in-diff, diff keeps main.rs
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m a-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\nfn helper() {}\n' > "$smoke/repo/src/main.rs"
}
case_b() { # assert inside `mod tests`: --in-diff without main.rs, plus --file src/main.rs
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n\nmod tests {\n    fn t() {\n        assert_eq!(1, 1);\n    }\n}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m b-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\n\nmod tests {\n    fn t() {\n        assert_eq!(2, 2);\n    }\n}\n' > "$smoke/repo/src/main.rs"
}
case_c() { # src/foo/tests.rs with both owner files: --file src/foo.rs --file src/foo/mod.rs
  mkdir -p "$smoke/repo/src/foo"
  printf 'fn foo() {}\n' > "$smoke/repo/src/foo.rs"
  printf 'mod bar;\n' > "$smoke/repo/src/foo/mod.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m c-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn t() {}\n' > "$smoke/repo/src/foo/tests.rs"
}
case_d() { # tests/ path: notice + --in-diff over the test-only diff, no workspace run
  mkdir "$smoke/repo/tests"
  printf 'fn cli() {}\n' > "$smoke/repo/tests/cli.rs"
}
case_e() { # crate-root src/tests.rs, main.rs is the owner: --file src/main.rs
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m e-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn t() {}\n' > "$smoke/repo/src/tests.rs"
}
case_f() { # tests.rs with no owner file anywhere: notice + --in-diff, no workspace run
  mkdir -p "$smoke/repo/src/baz"
  printf 'fn t() {}\n' > "$smoke/repo/src/baz/tests.rs"
}
case_g() { # src/foo/tests.rs under hostile config (diff.noprefix, color.diff always): still --file src/foo.rs
  git -C "$smoke/repo" config diff.noprefix true
  git -C "$smoke/repo" config color.diff always
  git -C "$smoke/repo" config color.ui always
  mkdir -p "$smoke/repo/src/foo"
  printf 'fn foo() {}\n' > "$smoke/repo/src/foo.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m g-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn t() {}\n' > "$smoke/repo/src/foo/tests.rs"
}
case_h() { # non-ASCII tests/ path (core.quotePath would quote it): notice + --in-diff, no workspace run
  mkdir "$smoke/repo/tests"
  printf 'fn cli() {}\n' > "$smoke/repo/tests/café.rs"
}
case_i() { # changed #[cfg(test)] attribute: --file src/main.rs
  mkdir "$smoke/repo/src"
  printf '#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m i-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf '#[cfg(feature = "extra")]\nmod tests {\n    fn t() {}\n}\n' > "$smoke/repo/src/main.rs"
}
case_j() { # fmt dirties a tracked file: hook exits 1, fix stays, no cargo mutants
  fmt_dirty=1
  git -C "$smoke/repo" config color.ui always # hostile: the listing must stay uncolored
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
}
case_k() { # clippy --fix dirties a tracked file: hook exits 1, fix stays, no cargo mutants
  fix_dirty=1
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
}
case_l() { # origin unreachable, fmt dirties: exit 1 with no fetch, the hook never fetches
  fmt_dirty=1
  git -C "$smoke/repo" remote set-url origin "$smoke/does-not-exist.git"
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
}
case_m() { # clippy --fix fails: its own pre-push line, no mutation run
  fix_fail=1
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
}
case_n() { # clippy -D warnings fails: its own pre-push line, tree clean, no cargo mutants
  deny_fail=1
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
}
case_o() { # cargo fmt fails: its own pre-push line, no clippy, no cargo mutants
  fmt_fail=1
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
}
case_p() { # clean pass: hook exits 0 with the gate only, no cargo mutants, no fetch
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m p-base
  printf 'fn main() {}\nfn helper() {}\n' > "$smoke/repo/src/main.rs"
}
case_q() { # stubbed missed mutant in the --in-diff run (exit 74): the script must not swallow it
  diff_fail=1
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m q-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\nfn helper() {}\n' > "$smoke/repo/src/main.rs"
}
case_r() { # stubbed missed mutant in the --file run (exit 74): the script must not swallow it either
  file_fail=1
  mkdir -p "$smoke/repo/src/foo"
  printf 'fn foo() {}\n' > "$smoke/repo/src/foo.rs"
  printf 'mod bar;\n' > "$smoke/repo/src/foo/mod.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m r-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn t() {}\n' > "$smoke/repo/src/foo/tests.rs"
}
case_s() { # tests/ path with the workspace-run stub armed: a bare --workspace invocation would exit 74, exit 0 proves none runs
  ws_fail=1
  mkdir "$smoke/repo/tests"
  printf 'fn cli() {}\n' > "$smoke/repo/tests/cli.rs"
}
case_t() { # ownerless tests.rs with the workspace-run stub armed: exit 0, notice, no workspace run
  ws_fail=1
  mkdir -p "$smoke/repo/src/baz"
  printf 'fn t() {}\n' > "$smoke/repo/src/baz/tests.rs"
}
case_u() { # hunk header names mod tests, the added line has no test marker: the header signal alone selects main.rs whole
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n\nmod tests {\n    #[test]\n    fn t() {\n        assert_eq!(1, 1);\n    }\n}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m u-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\n\nmod tests {\n    #[test]\n    fn t() {\n        assert_eq!(1, 1);\n    }\n    fn setup() -> i32 { 3 }\n}\n' > "$smoke/repo/src/main.rs"
}
case_v() { # 5 cores with the stubbed getconf: cores-2 would be 3, the clamp on at least 4 wins
  cores=5
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m v-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\nfn helper() {}\n' > "$smoke/repo/src/main.rs"
}
case_w() { # 100 cores with the stubbed getconf: cores-2 would be 98, the clamp on at most 8 wins
  cores=100
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m w-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\nfn helper() {}\n' > "$smoke/repo/src/main.rs"
}
case_x() { # crate-root src/tests.rs, only lib.rs exists: --file src/lib.rs
  mkdir "$smoke/repo/src"
  printf 'pub fn lib() -> i32 { 1 }\n' > "$smoke/repo/src/lib.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m x-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn t() {}\n' > "$smoke/repo/src/tests.rs"
}
case_y() { # origin/main has moved past the base SHA the caller passes: selection must use the base, not main
  script_base=
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m y-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  script_base=$(git -C "$smoke/repo" rev-parse HEAD) # CI passes the event's base SHA, not a ref
  printf 'fn bar() {}\n' > "$smoke/repo/src/bar.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m bar
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\nfn helper() {}\n' > "$smoke/repo/src/main.rs"
}
case_z() { # MUTANTS_JOBS=16 on 100 stubbed cores: the override wins over the at-most-8 clamp
  cores=100
  mjobs=16
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m z-base
  git -C "$smoke/repo" push -q origin HEAD:refs/heads/main
  printf 'fn main() {}\nfn helper() {}\n' > "$smoke/repo/src/main.rs"
}
case_aa() { # MUTANTS_JOBS=0 with a tests/ change: usage error exit 2 before any notice or cargo run
  mjobs=0
  mkdir "$smoke/repo/tests"
  printf 'fn cli() {}\n' > "$smoke/repo/tests/cli.rs"
}
src_change_repo() {
  mkdir "$smoke/repo/src"
  printf 'fn main() {}\n' > "$smoke/repo/src/main.rs"
}
case_ab() { mjobs=; src_change_repo; } # MUTANTS_JOBS empty: a usage error, not the default clamp
case_ac() { mjobs=abc; src_change_repo; } # MUTANTS_JOBS=abc: usage error exit 2, no cargo invocation

run_case() { # run_case <a..ac> <hook|script>: prints exit status, invocations, tree state, fetch count
  setup_repo
  fmt_dirty=0
  fix_dirty=0
  fix_fail=0
  deny_fail=0
  fmt_fail=0
  diff_fail=0
  file_fail=0
  ws_fail=0
  cores=0
  mjobs=UNSET
  script_base=
  "case_$1"
  # mjobs: UNSET drops MUTANTS_JOBS from the environment, anything else (empty included) becomes its value.
  case $mjobs in
    UNSET) unset MUTANTS_JOBS ;;
    *) MUTANTS_JOBS=$mjobs ; export MUTANTS_JOBS ;;
  esac
  git -C "$smoke/repo" add -A
  git -C "$smoke/repo" commit -q -m "case $1"
  sha=$(git -C "$smoke/repo" rev-parse HEAD)
  printf 'refs/heads/work %s refs/heads/work 0000000000000000000000000000000000000000\n' "$sha" > "$smoke/refs"
  cd "$smoke/repo"
  status=0
  if [ "$2" = hook ]; then
    SMOKE_FMT_DIRTY=$fmt_dirty SMOKE_FIX_DIRTY=$fix_dirty SMOKE_FIX_FAIL=$fix_fail \
      SMOKE_DENY_FAIL=$deny_fail SMOKE_FMT_FAIL=$fmt_fail \
      SMOKE_IN_DIFF_FAIL=$diff_fail SMOKE_FILE_FAIL=$file_fail SMOKE_WS_FAIL=$ws_fail \
      REAL_GIT="$real_git" \
      PATH="$bin:$PATH" \
      sh "$hook" < "$smoke/refs" > "$smoke/out" 2>&1 || status=$?
  else
    # CI passes the pull_request event's base SHA, which may sit behind origin/main (case y).
    SMOKE_IN_DIFF_FAIL=$diff_fail SMOKE_FILE_FAIL=$file_fail SMOKE_WS_FAIL=$ws_fail \
      SMOKE_CORES=$cores REAL_GIT="$real_git" REAL_GETCONF="$real_getconf" \
      PATH="$bin:$PATH" \
      sh "$script" "${script_base:-origin/main}" < /dev/null > "$smoke/out" 2>&1 || status=$?
  fi
  cd - > /dev/null
  got=$(grep '^cargo mutants' "$smoke/out" || true)
  gate=$(grep '^cargo ' "$smoke/out" | grep -v '^cargo mutants' || true)
  fetches=$(grep -c '^git fetch' "$smoke/out" || true)
  tree=clean
  if [ -n "$(git -C "$smoke/repo" status --porcelain --untracked-files=all)" ]; then tree=dirty; fi
  msg=0
  if grep -q 'pre-push: fmt/Clippy changed files' "$smoke/out"; then msg=1; fi
  statusline=0
  if grep -q '^ M src/main.rs' "$smoke/out"; then statusline=1; fi
  prepush=$(grep -c '^pre-push:' "$smoke/out" || true)

  # files the --in-diff payload still names (the whole-file targets must be gone from it)
  payload=$(awk '/-- in-diff diff contains:/{f=1;next} /^cargo /{f=0} f && /^\+\+\+ b\//{sub(/^\+\+\+ b\//, ""); print}' "$smoke/out")
  notice=$(grep '^notice:' "$smoke/out" || true)
  usage=$(grep '^usage:' "$smoke/out" || true)
  rm -rf "$smoke"
  printf 'exit:%s\n%s\n' "$status" "$got"
  if [ -n "$gate" ]; then printf '%s\n' "$gate" | sed 's/^/gate:/'; fi
  printf 'tree:%s msg:%s statusline:%s prepush:%s fetch:%s\n' "$tree" "$msg" "$statusline" "$prepush" "$fetches"
  printf 'in-diff-files:%s\n' "${payload:+ $payload}"
  if [ -n "$notice" ]; then printf '%s\n' "$notice"; fi
  if [ -n "$usage" ]; then printf '%s\n' "$usage"; fi
}

fail=0
total=0
desc() { # desc <case>: one line saying what the case guarantees
  case $1 in
    a) echo 'script, plain src change: --in-diff only' ;;
    b) echo 'script, assert in mod tests: --in-diff + --file src/main.rs' ;;
    c) echo 'script, foo/tests.rs with owners: --file src/foo.rs --file src/foo/mod.rs' ;;
    d) echo 'script, tests/ path: notice + --in-diff, no workspace run' ;;
    e) echo 'script, crate-root src/tests.rs: --file src/main.rs' ;;
    f) echo 'script, ownerless tests.rs: notice + --in-diff, no workspace run' ;;
    g) echo 'script, hostile git config: --file src/foo.rs' ;;
    h) echo 'script, non-ASCII tests/ path: notice + --in-diff, no workspace run' ;;
    i) echo 'script, changed #[cfg] attribute: --file src/main.rs' ;;
    j) echo 'hook, fmt dirties tree: exit 1, fix stays, no mutants' ;;
    k) echo 'hook, clippy --fix dirties tree: exit 1, fix stays, no mutants' ;;
    l) echo 'hook, origin unreachable: exit 1, no fetch' ;;
    m) echo 'hook, clippy --fix fails: its own pre-push line, no mutants' ;;
    n) echo 'hook, clippy -D warnings fails: its own pre-push line, no mutants' ;;
    o) echo 'hook, cargo fmt fails: its own pre-push line, no clippy, no mutants' ;;
    p) echo 'hook, clean pass: gate only, no mutants, no fetch' ;;
    q) echo 'script, stubbed missed mutant in the --in-diff run: exits nonzero' ;;
    r) echo 'script, stubbed missed mutant in the --file run: exits nonzero' ;;
    s) echo 'script, tests/ change with the workspace-run stub armed: notice + --in-diff, exit 0' ;;
    t) echo 'script, ownerless tests.rs with the workspace-run stub armed: notice + --in-diff, exit 0' ;;
    u) echo 'script, hunk header names mod tests and the added line has no marker: --in-diff + --file src/main.rs' ;;
    v) echo 'script, 5 stubbed cores: the at-least-4 clamp wins, --jobs 4' ;;
    w) echo 'script, 100 stubbed cores: the at-most-8 clamp wins, --jobs 8' ;;
    x) echo 'script, crate-root src/tests.rs with only lib.rs: --file src/lib.rs' ;;
    y) echo 'script, base SHA behind origin/main: selects against the given base, not main' ;;
    z) echo 'script, MUTANTS_JOBS=16 on 100 stubbed cores: the override wins, --jobs 16' ;;
    aa) echo 'script, MUTANTS_JOBS=0 with a tests/ change: usage error exit 2 before any run' ;;
    ab) echo 'script, MUTANTS_JOBS empty: usage error exit 2, not the default clamp' ;;
    ac) echo 'script, MUTANTS_JOBS=abc: usage error exit 2, no cargo invocation' ;;
  esac
}
check_case() { # check_case <case> <got> <expected>: prints and counts the comparison
  what=$(desc "$1")
  if [ "$2" != "$3" ]; then
    echo "FAIL case $1 ($what)"
    echo "got:      $2"
    echo "expected: $3"
    fail=1
  else
    echo "PASS case $1 ($what)"
  fi
  total=$((total + 1))
}
expect() { # expect <case> <hook|script> <expected lines, jobs and diff path normalized>
  check_case "$1" "$(run_case "$1" "$2" | sed -E 's/ --jobs [0-9]+/ --jobs N/; s/( --in-diff )[^ ]*/\1<diff>/')" "$3"
}
expect_exact() { # expect_exact <case> <hook|script> <expected lines, only the diff path normalized (pins --jobs)>
  check_case "$1" "$(run_case "$1" "$2" | sed -E 's/( --in-diff )[^ ]*/\1<diff>/')" "$3"
}

expect a script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/main.rs'
expect b script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/main.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:'
expect c script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/foo.rs --file src/foo/mod.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/foo/tests.rs'
expect d script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: tests/cli.rs
notice: '\''tests/cli.rs'\'' is test-only, so this run mutates nothing for it. Full run: gh workflow run mutants.yml --ref <branch>'
expect e script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/main.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/tests.rs'
expect f script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/baz/tests.rs
notice: '\''src/baz/tests.rs'\'' is not wired into a module, so this run mutates nothing for it; wire it in or delete it'
expect g script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/foo.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/foo/tests.rs'
expect h script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: tests/café.rs
notice: '\''tests/café.rs'\'' is test-only, so this run mutates nothing for it. Full run: gh workflow run mutants.yml --ref <branch>'
expect i script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/main.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:'
expect j hook 'exit:1

gate:cargo fmt --all
gate:cargo clippy --fix --allow-dirty --workspace --all-targets --locked
tree:dirty msg:1 statusline:1 prepush:1 fetch:0
in-diff-files:'
expect k hook 'exit:1

gate:cargo fmt --all
gate:cargo clippy --fix --allow-dirty --workspace --all-targets --locked
tree:dirty msg:1 statusline:1 prepush:1 fetch:0
in-diff-files:'
expect l hook 'exit:1

gate:cargo fmt --all
gate:cargo clippy --fix --allow-dirty --workspace --all-targets --locked
tree:dirty msg:1 statusline:1 prepush:1 fetch:0
in-diff-files:'
expect m hook 'exit:1

gate:cargo fmt --all
gate:cargo clippy --fix --allow-dirty --workspace --all-targets --locked
tree:clean msg:0 statusline:0 prepush:1 fetch:0
in-diff-files:'
expect n hook 'exit:1

gate:cargo fmt --all
gate:cargo clippy --fix --allow-dirty --workspace --all-targets --locked
gate:cargo clippy --workspace --all-targets --locked -- -D warnings
tree:clean msg:0 statusline:0 prepush:1 fetch:0
in-diff-files:'
expect o hook 'exit:1

gate:cargo fmt --all
tree:clean msg:0 statusline:0 prepush:1 fetch:0
in-diff-files:'
expect p hook 'exit:0

gate:cargo fmt --all
gate:cargo clippy --fix --allow-dirty --workspace --all-targets --locked
gate:cargo clippy --workspace --all-targets --locked -- -D warnings
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:'
expect q script 'exit:74
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:'
expect r script 'exit:74
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/foo.rs --file src/foo/mod.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/foo/tests.rs'
expect s script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: tests/cli.rs
notice: '\''tests/cli.rs'\'' is test-only, so this run mutates nothing for it. Full run: gh workflow run mutants.yml --ref <branch>'
expect t script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/baz/tests.rs
notice: '\''src/baz/tests.rs'\'' is not wired into a module, so this run mutates nothing for it; wire it in or delete it'
expect u script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/main.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:'
expect_exact v script 'exit:0
cargo mutants --no-shuffle --jobs 4 --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/main.rs'
expect_exact w script 'exit:0
cargo mutants --no-shuffle --jobs 8 --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/main.rs'
expect x script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
cargo mutants --no-shuffle --jobs N --workspace --file src/lib.rs
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/tests.rs'
expect y script 'exit:0
cargo mutants --no-shuffle --jobs N --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/bar.rs
src/main.rs'
expect_exact z script 'exit:0
cargo mutants --no-shuffle --jobs 16 --workspace --in-diff <diff>
tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files: src/main.rs'
expect aa script 'exit:2

tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:
usage: MUTANTS_JOBS must be a positive integer (digits only, no leading zero), got '\''0'\'''
expect ab script 'exit:2

tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:
usage: MUTANTS_JOBS must be a positive integer (digits only, no leading zero), got '\'''\'''
expect ac script 'exit:2

tree:clean msg:0 statusline:0 prepush:0 fetch:0
in-diff-files:
usage: MUTANTS_JOBS must be a positive integer (digits only, no leading zero), got '\''abc'\'''
[ "$fail" = 0 ] || exit 1
echo "all $total cases match"
