#!/bin/sh
# Diff-scoped mutation run, shared by the pull_request workflow (.github/workflows/mutants-diff.yml):
# sh .github/mutants-in-diff.sh <base-ref>   (in CI: the pull_request event's base SHA; the workflow
# checks out with fetch-depth: 0 so the merge base exists). A missed mutant exits nonzero, so the job
# fails; check the smoke suite before changing the selection.
# --in-diff ignores test-only changes, so files whose tests changed are mutated whole. Heuristic, not a
# guarantee: a test change is a tests path, a hunk whose header names `mod tests`, or a changed assert/test attribute/cfg
# line. A unit-test module X/tests.rs belongs to X.rs or X/mod.rs (src/tests.rs to src/main.rs or src/lib.rs);
# a tests.rs whose owner file does not exist, like a change under tests/, prints a notice naming the file:
# the full-workspace run is the manual Mutants workflow (.github/workflows/mutants.yml), never a pull request.
set -euf # -f: the globs below are cargo-mutants and git patterns, not shell patterns
[ $# -eq 1 ] || { echo "usage: $0 <base-ref>" >&2; exit 2; }
base=$(git merge-base "$1" HEAD) || { echo "usage: $0 <base-ref> - no merge base of '$1' and HEAD; is the clone shallow? (fetch-depth: 0 in CI)" >&2; exit 2; }
diff=$(mktemp)
trap 'rm -f "$diff"' EXIT
# -c core.quotePath=false --no-color --no-ext-diff --src-prefix/--dst-prefix: color.diff, quoted
# non-ASCII paths or an external diff driver in a user config would strip or mangle the a/ b/ the awk parses.
git -c core.quotePath=false diff --no-color --no-ext-diff --src-prefix=a/ --dst-prefix=b/ "$base" HEAD -- '*.rs' > "$diff"
# One mutant per job, each in its own build copy. MUTANTS_JOBS when set must be a positive integer;
# anything else, including a set-but-empty value, exits 2. Unset means all cores but two, clamped 4..8.
if [ "${MUTANTS_JOBS+x}" = x ]; then
  case $MUTANTS_JOBS in
    ''|*[!0-9]*|0*) echo "usage: MUTANTS_JOBS must be a positive integer (digits only, no leading zero), got '$MUTANTS_JOBS'" >&2; exit 2 ;;
  esac
  jobs=$MUTANTS_JOBS
else
  jobs=$(($(getconf _NPROCESSORS_ONLN) - 2))
  [ "$jobs" -ge 4 ] || jobs=4
  [ "$jobs" -le 8 ] || jobs=8
fi
globs=
# shellcheck disable=SC2013 # each word is a file path from git; splitting on whitespace is the point
for f in $(awk '
  /^(---|\+\+\+) [ab]\// { f = substr($2, 3); if (f ~ /(^|\/)tests(\/|\.rs$)/) print f; next }
  /^@@.*@@.*mod tests/ || /^[-+][^-+]?.*(assert|#\[(test|ignore|should_panic|cfg))/ { print f }
' "$diff" | sort -u); do
  case $f in
    tests/*|*/tests/*)
      echo "notice: '$f' is test-only, so this run mutates nothing for it. Full run: gh workflow run mutants.yml --ref <branch>"
      ;;
    */tests.rs)
      case $f in
        # A crate-root tests.rs belongs to main.rs or lib.rs, not to src.rs (which never exists).
        src/tests.rs|*/src/tests.rs) stem=${f%tests.rs}; owners="${stem}main.rs ${stem}lib.rs" ;;
        *) stem=${f%/tests.rs}; owners="${stem}.rs ${stem}/mod.rs" ;;
      esac
      found=
      for c in $owners; do
        if [ -e "$c" ]; then found="$found $c"; fi
      done
      if [ -n "$found" ]; then
        globs="$globs$found"
      else # no owner file: the tests.rs is not wired into a module, so no run mutates anything for it
        echo "notice: '$f' is not wired into a module, so this run mutates nothing for it; wire it in or delete it"
      fi
      ;;
    *) globs="$globs $f" ;;
  esac
done
# --in-diff and --file intersect, so the whole-file mutants get their own run and leave the diff.
set --
for g in $globs; do set -- "$@" ":(exclude,glob)$g"; done
git -c core.quotePath=false diff --no-color --no-ext-diff --src-prefix=a/ --dst-prefix=b/ "$base" HEAD -- '*.rs' "$@" > "$diff"
# --workspace: the root Cargo.toml is a package, so without it member crates are never mutated.
cargo mutants --no-shuffle --jobs "$jobs" --workspace --in-diff "$diff"
[ -n "$globs" ] || exit 0
set --
for g in $globs; do set -- "$@" --file "$g"; done
cargo mutants --no-shuffle --jobs "$jobs" --workspace "$@"
