---
name: rust-clippy-fix
description: Use when cargo clippy fails under the pedantic/nursery lint set, or after `rustup update stable` brings new lints. Fixes code without relaxing lints.
---

# Fix Clippy failures without relaxing lints

## 1. Get the full list once

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings 2>&1 | grep -oE 'index\.html#[a-z_]+' | sort | uniq -c | sort -rn
```

Fix the most frequent lint first. Do not rerun Clippy between single fixes when the output still lists the rest.

## 2. Let Clippy do mechanical fixes

```sh
cargo clippy --fix --allow-dirty --workspace --all-targets
```

Review the diff. Machine fixes are correct for style lints, not for logic.

## 3. Fix the rest by hand

Ordered by how often agents hit them in past sessions (1cli, sipclaw, datapls, about 1,900 Clippy runs).

| Lint | Fix |
|---|---|
| `doc_markdown` | backticks around identifiers in doc comments, URLs in `<...>` |
| `cognitive_complexity`, `too_many_lines` | split into named helpers, guard clauses |
| `assertions_on_result_states` | `unwrap()` in tests, `assert_eq!`, `std::assert_matches!`, `let Err(e) = .. else` |
| `redundant_pub_crate` | `pub` inside a private module |
| `needless_pass_by_value` | take `&T` / `&str` / `&[T]` |
| `missing_const_for_fn` | add `const` |
| `unwrap_used`, `expect_used` | `?`, `ok_or(..)?`, `let .. else` |
| `duration_suboptimal_units` | `Duration::from_mins` / `from_hours` |
| `unnecessary_literal_bound` | return `&'static str` |
| `redundant_clone` | drop the `.clone()`, move the value |
| `manual_let_else` | `let Some(x) = y else { return .. };` |
| `string_slice`, `indexing_slicing` | `.get(..)`, `split_once`, `strip_prefix`, iterators |
| `map_err_ignore`, `let_underscore_must_use` | keep the source error, handle or return the `Result` |
| `cast_*`, `as_conversions` | `T::try_from(x)?`, `T::from(x)` |
| `too_many_arguments` | group arguments into a struct |
| `print_stdout`, `dbg_macro` | `writeln!(io::stdout().lock(), ..)?`, logger |
| `struct_excessive_bools` | replace the bools with an enum |

## 4. Exception, only when the lint is wrong for this item

```rust
#[expect(clippy::cast_precision_loss, reason = "counts stay below 2^52")]
```

Smallest item, concrete reason. Never `#[allow]`, never a crate-level attribute, never a change to `Cargo.toml [workspace.lints]` or `clippy.toml`.

## 5. Verify

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Both exit 0. A toolchain-driven fix goes into its own commit: `chore: fix lints for rust <version>`.
