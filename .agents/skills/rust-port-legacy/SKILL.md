---
name: rust-port-legacy
description: Use when porting an existing service (Perl, Java, Node.js, Go) to Rust with behavior parity. Covers inventory, oracle pinning, acceptance harness, checkpoints and fingerprints, shadowing, parity traps per language and review checklist.
---

# Port a legacy service to Rust

Lessons from the formatd port (Perl FastCGI to Rust): a 35-case diff suite stayed green while stale data, sticky state, a serial server and HTTP-layer differences went unnoticed. The model checked parity against the clone it had copied the data from, and it never read the deployment config.

## 1. Inventory before the first line of code

Read the deployment artifacts, not only the code paths named in the task: Dockerfile, process manager or proxy config (for example `lighttpd.conf`), Kubernetes manifests, probe scripts. Write down as acceptance criteria:

- process model and concurrency (workers, threads, per-process state)
- probes, timeouts, request size limits
- what happens to one slow client while others are served

Have a human or a second model review this list before code exists.

## 2. Pin the oracle

1. Find the version that runs in production (package version in the running image), not whatever clone is at hand. Its remote must exist.
2. Record the SHAs in the repo (for example `xt/ORACLE`). The harness aborts when the oracle checkout differs.
3. Data copied from the original gets a check that re-extracts it from the pinned oracle and compares, plus a `--write` mode that regenerates it.

An oracle without an update path blocks the start. Report it.

## 3. Acceptance harness first, independent of the port

- Run the original as a container over HTTP, not through a shim. A single-worker variant makes stateful sequences comparable; restart both sides between sequences.
- Compare status, `Content-Type`, JSON values and JSON types exactly. Every allowed difference is an allowlist entry with a reason.
- No normalization that hides differences: no sorting or deduplicating lists, no string trimming outside a named field.
- Add a seeded generator for realistic and garbage input; minimize every mismatch into a fixed case.
- Harness self-checks: random free port, verify the started process is alive and is the one answering, count skips as failures.

The porting model may add cases. It may not loosen cases or add normalizations.

Tests ported from the original's suite: audit them for weakened assertions. Count the asserts per test in old and new and diff them; every missing or loosened one needs a reason.

## 4. Checkpoints and fingerprints

- Compare at every processing step (parse, validate, resolve settings, build the output), and inside a step piece by piece. The first step that differs locates the bug.
- Record each mismatch without content: step, piece, first differing byte, both lengths. This record is the fingerprint; one bug leaves the same fingerprint on every input it hits.
- Group mismatches by fingerprint and fix the largest group first. A fix can uncover groups the first one hid.
- From a fingerprint, write your own triggering input and reproduce the exact fingerprint before you edit. A different fingerprint means a wrong guess. After the fix, add a test that fails on the old code (red proof in `rust-ship-change`).

## 5. Shadowing live traffic

- Side effects run once: billing, rate limits, writes and outbound calls stay on the original; the port gets a dry path.
- Nondeterministic upstream output (a model, a clock, random IDs) is recorded from the original and replayed to the port; compare everything around it exactly.
- Log shapes, not user content: fingerprint plus request features (endpoint, flags), so mismatches group by kind.

## 6. Port exactly what the original does

Read the original's code for every behavior; never guess it. A guess found in one place triggers a search for more (skill `review-to-rule`). The same JSON value is not the same bytes: Perl `JSON::XS->ascii` writes an emoji as `\ud83d\ude00`, serde_json writes it raw.

Parity traps, checked against the docs (serde_json: map sorted by key unless `preserve_order`, escapes only control characters, `"` and `\`):

- Perl: a scalar last used as a string encodes as `"5"`, otherwise `5` ([JSON::PP](https://perldoc.perl.org/JSON::PP#MAPPING)).
- Perl: hash order is random per process; object order varies unless `->canonical` ([perlsec](https://perldoc.perl.org/perlsec#Algorithmic-Complexity-Attacks)).
- Perl: `undef` encodes as `null`, `""` as `""`; keep the distinction in the Rust type (`Option<String>`).
- Perl: `->utf8` switches octets vs characters; encoding twice double-encodes ([JSON::PP](https://perldoc.perl.org/JSON::PP)).
- Perl: `sprintf("%.2f", 2.675)` rounds the binary double to `2.67`, like Rust `{:.2}`; decimal rounding needs an explicit decimal type ([sprintf](https://perldoc.perl.org/functions/sprintf)).
- Java Jackson: null fields are written by default; property order is unspecified unless sorted or `@JsonPropertyOrder` ([MapperFeature](https://javadoc.io/static/com.fasterxml.jackson.core/jackson-databind/2.17.0/com/fasterxml/jackson/databind/MapperFeature.html)).
- Java: `Double.toString` prints `5.0`, and `1.0E7` from 1e7 upward and below 1e-3 ([Double](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/lang/Double.html)).
- Java: `BigDecimal.equals` compares scale (`2.0` != `2.00`); `toString` may use exponent form, `toPlainString` never ([BigDecimal](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/math/BigDecimal.html)).
- Java: default `Locale` and `TimeZone` come from the host and change `String.format` and date output ([Locale](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/util/Locale.html)).
- Java: `HashMap` order is unspecified; `String.length()` counts UTF-16 code units, an emoji is 2 ([String](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/lang/String.html)).
- Node.js: `JSON.stringify` uses exponent form from 1e21 and below 1e-6, writes `-0` as `0` and `NaN` as `null` ([MDN](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/JSON/stringify)).
- Node.js: integers above 2^53-1 lose precision, so parsed large IDs are already rounded ([ECMAScript](https://tc39.es/ecma262/multipage/numbers-and-dates.html)).
- Node.js: `String.length` counts UTF-16 code units; `Date.parse` reads a date-only ISO string as UTC, a date-time without offset as local time ([MDN](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Date/parse)).
- Go `encoding/json`: escapes `<`, `>`, `&` as `\u003c` etc. unless `SetEscapeHTML(false)`, and always escapes U+2028/U+2029 ([encoding/json](https://pkg.go.dev/encoding/json)).
- Go: a nil slice encodes as `null`, an empty one as `[]`; invalid UTF-8 becomes U+FFFD; map keys are sorted ([encoding/json](https://pkg.go.dev/encoding/json)).

## 7. Live original

While the original still changes, a CI check can require every change to the original's code to come with a matching change in the port or a recorded exemption.

## 8. Non-functional tests on Linux

Run in a Linux container (macOS socket behavior differs): stalled client, slow drip, 8 and 32 parallel clients against the original's throughput, DNS timeout/SERVFAIL/wrong ID/truncation, SIGTERM during a running request, oversized headers and bodies.

## 9. Review checklist

Reviewers check topology, slow clients, health under load, upstream errors (DNS, HTTP), shutdown and data freshness, not only the parsing quirks of the original.
