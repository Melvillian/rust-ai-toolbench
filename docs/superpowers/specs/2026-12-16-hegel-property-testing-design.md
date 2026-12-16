# Hegel property testing — design

**Date:** 2026-12-16
**Status:** approved 2026-12-16

Add [Hegel](https://hegel.dev/) property-based tests to the Rust workspace so
that bugs in pure logic are found automatically, at a machine cost small enough
that nobody is tempted to switch it off. Vendor Hegel's agent skill into the
repo so every agent and every machine gets the same guidance, and keep that
copy current with a monthly pull request.

## Why

The template's tests are hand-picked examples. They check the inputs the author
thought of. A two-property spike on `round_to` found two failures in under a
second that no example test covers (see "Spike findings"). The repo is a
template that AI agents extend, so the testing pattern it ships is the pattern
every project cloned from it inherits.

## Goals

- Property tests run in the existing `cargo test-all` gate with no workflow
  change, deterministically, adding at most a few seconds.
- A scheduled job explores new random inputs every night and reports failures
  as a GitHub issue with a minimal counterexample.
- Agents working in the repo know when to write a property, how to write one in
  this codebase, and what to do when one fails.
- The Hegel skill lives in the repo as plain files, updated by PR once a month.

## Non-goals

- Coverage-guided fuzzing. Hegel has none outside Antithesis; `cargo-fuzz` is a
  separate tool and is not part of this work.
- Property tests for the HTTP clients (`claude-api` client, `openai-summarizer`).
  Each case would start a `wiremock` server, which is the expensive path.
- Stateful (state-machine) tests. The template has no stateful domain logic
  yet. The agent guidance names the pattern so it is used when such logic
  arrives.
- Property tests for `apps/web` (TypeScript).

## Anti-goals

- A property test that is weakened, narrowed or deleted to make a failure go
  away. A failing property is a finding until shown otherwise.
- Flaky pull-request CI. PR runs must give the same result on every run of the
  same commit.
- Case counts hard-coded upward in test attributes. They would make every PR
  pay the nightly price.

## Facts this design rests on

Verified in the spike on this repo (macOS, 10 cores, rustc 1.99.1,
`hegeltest` 0.54.7) unless marked "docs".

| Fact | Evidence |
|---|---|
| Hegel is an in-process Rust dev-dependency: no Python, no server, no build-time download | docs, and the build log |
| Clean build of `common-lib` tests goes from 4.8 s to 14.8 s wall (10.7 s to 38 s CPU), once per cache | measured |
| 100 cases of a float property: 0.01 s, 8.6 MB peak memory | measured |
| 5,000 cases: 0.62 s, 19 MB peak memory | measured |
| `#[hegel::test]` code passes `unsafe_code = "forbid"`, clippy pedantic `-D warnings`, and rustfmt | measured |
| With `CI=true` the seed is fixed per test and the failure database is off | measured: same counterexample 3 of 3 |
| `HEGEL_DERANDOMIZE=false` overrides that on CI | measured: 3 different inputs of 3 |
| Settings compiled into the attribute beat environment variables | docs |
| The local failure database is written to `<package dir>/.hegel/` | measured |
| A `reproduce_failure` blob only replays on the Hegel version that made it | docs |
| Hegel is beta, releases about weekly, and breaks APIs in `0.x` minor releases | changelog |
| `hegeldev/hegel-skill` is MIT, about 15 KB of markdown, two skills: `hegel` and `hegel-review` | GitHub API |

## Approaches

1. **Inline properties, two tiers (chosen).** Properties sit beside the
   existing unit tests. PR CI runs them at Hegel's default 100 cases with a
   fixed seed. A nightly job runs the same tests with a random seed and 5,000
   cases. Trade-off: one more scheduled workflow to own.
2. **High case counts on every PR.** One tier, simplest to explain. Rejected:
   the PR seed is fixed, so more cases on the same seed find little that the
   first run did not, and every PR gets slower.
3. **Separate soak binaries (`#[hegel::main]`).** Rejected: that mode runs one
   case per process and is built for Antithesis. It costs the most and adds
   nothing for about 4,000 lines of mostly pure code.

The user picked approach 1.

## Design

### 1. Dependency

- Root `Cargo.toml`, `[workspace.dependencies]`: `hegeltest = "0.54"`. The
  caret range on a `0.x` version admits only `0.54.z`, so a breaking minor
  never arrives by `cargo update`.
- Each crate that gets properties adds `hegeltest = { workspace = true }` under
  `[dev-dependencies]`. Nothing depends on it at build or release time.
- `.github/dependabot.yml`, cargo ecosystem: add a group `hegel` with
  `patterns: ["hegeltest*"]`, placed before `cargo-minor-patch`, and add
  `exclude-patterns: ["hegeltest*"]` to `cargo-minor-patch`. Dependabot labels
  `0.54 → 0.55` a "minor" update; this keeps that breaking bump in its own PR,
  where the deterministic property tests judge it.
- `.gitignore`: ignore `.hegel` directories at any depth.

### 2. Conventions for property tests

- They live in the existing `#[cfg(test)] mod tests` of the file under test. No
  new integration-test files: each one is another binary to link.
- Function names start with `prop_`. The nightly job selects them with the
  test-name filter `prop_`.
- Imports: `use hegel::TestCase;` and `use hegel::generators as gs;`.
- One property per test.
- Generators cover the function's whole documented input domain, hostile values
  included (NaN, infinities, subnormals, empty input, extreme sizes). Where a
  property only holds on a subset, build members of that subset directly and
  keep a separate whole-domain "does not panic" property. Avoid `tc.assume` and
  `.filter` as the main way to reach a subset.
- Bound collection sizes where values are materialised (`max_size`), not the
  value domain.
- Never raise `test_cases` in the attribute. Lowering it is allowed, and is the
  intended tool for a property that touches the filesystem: because compiled-in
  settings beat the environment, such a test stays cheap at night too.
- Prefer oracles that pin the value (a round-trip, an exact reference
  computation, a stated bound) over "does not crash". Crash-freedom is the
  weakest check and is only the floor.

### 3. Failure triage rule

When a property fails, locally or in the nightly job:

1. Decide from evidence (doc comments, sibling functions, callers) whether the
   code or the test is wrong.
2. Code is wrong: fix it, and pin the shrunk counterexample with
   `#[hegel::explicit_test_case(name = value, ...)]` below `#[hegel::test]`,
   using the names Hegel printed. If that attribute cannot express the value,
   add a plain `#[test]` with the concrete input. Do not commit
   `reproduce_failure` blobs: they stop replaying when Hegel is upgraded.
3. Test is wrong: fix the property and say in the commit message what the wrong
   assumption was.
4. Never loosen a property, add a tolerance, or narrow a generator without a
   written reason in the code next to it.

A property that fails locally on code nobody touched is a finding, not
flakiness: local runs use a random seed by design.

### 4. Initial properties

Ranked by expected yield. The builder writes the exact assertions; each bullet
is the contract to pin. This list is the whole scope of this change (author's
call): the vendored skill's own "cover every public module" and
adversarial-review steps are not run as part of it.

**`packages/common-lib` (math and formatters), highest yield**

- `round_to`: finite input gives finite output for every `u32` digit count;
  `round_to(-x, d) == -round_to(x, d)`; the result differs from the input by at
  most half a unit of the last kept digit; applying it twice equals applying it
  once (see "Decision"). Author's call for the extremes: whenever the rounding cannot be carried out in `f64` (the
  scale factor, the scaled value or the result is not finite, for example
  `round_to(f64::MAX, 3)`), return the input unchanged. Then "finite in, finite
  out" holds everywhere and the half-unit bound holds trivially there.
- `sum`: for vectors of integer-valued floats (drawn as `i32`, length 0 to
  1,000) the result equals the exact integer sum. This is an exact oracle and
  exercises the split recursion at every length.
- `normalize_distribution`, `cumulative_distribution`: for non-empty vectors of
  positive values in `1e-6..=1e6`, the output has the input's length, every
  entry is in `[0, 1]`, the normalised entries sum to 1 within `1e-9`, the
  cumulative entries never decrease and end within `1e-9` of 1, and the
  cumulative output equals the running sum of the normalised output. Separately:
  no panic for any `f64` values at any length up to 64.
- `format_unit`, `format_bytes`, `format_count`, `format_seconds`, `format`,
  `format_percentage`: no panic for any `f64`, including `None` where accepted.
  For finite non-negative input up to `1e18`, the output is a decimal number
  followed by a unit from that formatter's table, and number × unit scale is
  within 0.5 % of the input (3 significant digits). The number part is below
  the ratio to the next larger unit, i.e. `999.9` bytes must not print as
  `1000B` (see "Decision"). This rule lives in `format_unit`, so it covers
  every formatter: `59.99` seconds would print `1m`, not `60s`.

**`generators` (Render blueprint output)**

- `repo_name_from_url`: for a generated owner and repository name placed into
  each supported URL shape (ssh, https, with and without `.git`, with and
  without a trailing slash) the result is exactly the repository name. For any
  string at all: no panic, and a `Some` result is non-empty and contains
  neither `/` nor `:`.
- `static_site_entry`, `docker_service_entry`: for names drawn from the Render
  service-name alphabet (lowercase letters, digits, hyphens), the entry placed
  under `services:` parses as YAML into exactly one service whose `name` is the
  given service name, and whose sibling wiring names the given sibling.
- `append_to_render_yaml` (temp directory, `test_cases` lowered to 50):
  appending the same app twice returns `AlreadyPresent` the second time and
  leaves the file byte-identical; appending several distinct apps yields a file
  that parses, contains every service name once, and keeps earlier content as a
  prefix.
- `without_api_demo`: applying it twice equals applying it once, for arbitrary
  text.

**`packages/claude-api` (types only)**

- Every type that implements both `Serialize` and `Deserialize` survives
  `to_value` then `from_value` unchanged.
- Deserialising a response type from arbitrary JSON never panics.
- Build generators in the test module with `#[hegel::composite]`; do not add
  derives to the production type definitions.

**`apps/api` and `xtask`, lowest yield, one or two properties each**

- `parse_allowed_origins`: no panic for any string; a list of valid origins
  joined by commas with arbitrary surrounding whitespace and trailing slashes
  comes back as exactly those origins in order.
- `proxy_target`: for a base with any number of trailing slashes and a path
  starting with `/`, the result is the trimmed base, then the path, then
  `?query` only when the query is non-empty. `should_proxy` is false for
  near-misses such as `/apix` and `/healthz`.

Left out on purpose as trivial or derived: `to_camel_case`, `service_name_for`,
`object_helpers`, `error_to_string`, `env`, `sleep`.

### 5. Pull-request CI

No workflow change. `cargo test-all` already runs `cargo test --workspace`.
GitHub sets `CI=true`, so Hegel uses a fixed seed per test, 100 cases, and no
database. The `static-only` job runs the same tests a second time; that is
accepted.

### 6. Nightly deep run

New workflow `.github/workflows/property-tests.yml`, modelled on `audit.yml`.

- Triggers: `schedule` (daily, 07:30 UTC) and `workflow_dispatch`.
- Permissions: `contents: read`, `issues: write`. `timeout-minutes: 10`.
- Steps: checkout, Rust toolchain, `Swatinem/rust-cache`, then
  `cargo test --workspace prop_` with `HEGEL_DERANDOMIZE=false` and
  `HEGEL_TEST_CASES=5000`, output captured to a file. Plain cargo, not xtask:
  the job needs no Bun.
- On failure: open an issue labelled `property-tests`, assigned to the repo
  owner, or comment on the open one, with the tail of the output (which
  contains the shrunk counterexample) and a link to the run. Same mechanism and
  de-duplication as `audit.yml`. Keep the body under GitHub's issue size limit.
- Actions pinned to full commit SHAs, per `.github/workflows/CLAUDE.md`.

### 7. Vendored Hegel skill, synced monthly

- `.claude/skills/hegel/` and `.claude/skills/hegel-review/` hold exact copies
  of `skills/hegel/` and `skills/hegel-review/` from `hegeldev/hegel-skill`.
- `.claude/skills/hegel/UPSTREAM` records the source repository and the commit
  SHA the copies came from. A copy of the upstream `LICENSE` sits beside it.
- The copies are never edited by hand; the sync overwrites them. Repo-specific
  guidance goes in `CLAUDE.md` files (section 8).
- `scripts/sync-hegel-skill.sh` does the copy, using `gh` and `tar`:
  1. Find the newest upstream commit on `main` that is at least 7 days old (the
     commits API's `until` parameter). The 7 days match the Dependabot cooldown.
  2. If it equals the SHA in `UPSTREAM`, exit with no change.
  3. Download that commit's tarball into a temporary directory, replace the two
     skill directories, rewrite `UPSTREAM` and `LICENSE`.
  The same script performs the first vendoring during implementation.
- `.github/workflows/sync-hegel-skill.yml`: `schedule` on the 1st of each month
  and `workflow_dispatch`; permissions `contents: write`,
  `pull-requests: write`. It runs the script and, if the tree changed, pushes
  branch `chore/sync-hegel-skill` and opens a PR, or updates the open one. The
  PR body links the upstream compare view between the old and new SHA. It uses
  the preinstalled `gh` CLI, so no new third-party action is added.
- Requirements and limits:
  - Opening the PR needs the repo setting "Allow GitHub Actions to create and
    approve pull requests". It was off in this repo when this was written; the
    user will turn it on themselves. It starts off in every repo created from
    this template. The builder does not change it. Author's call: the workflow must work
    either way. It always pushes the branch. If `gh pr create` is refused, it
    opens an issue labelled `hegel-skill-sync` (or comments on the open one)
    containing the compare link `…/compare/main...chore/sync-hegel-skill?expand=1`,
    so the owner opens the PR in one click. The workflow therefore also needs
    `issues: write`. A PR opened by a person triggers `ci.yml` normally.
  - A PR opened with the workflow's own token does not trigger `ci.yml`. The
    change is markdown only, and `main` has no branch protection today. The PR
    body says to close and reopen the PR if checks are wanted.
  - Skill text is instructions agents will follow. The PR is the review point,
    and its body says so.

### 8. Documentation

- `packages/CLAUDE.md`: a "Property tests" section holding the conventions
  (section 2), the triage rule (section 3), and a pointer to the `hegel` skill.
  It states that this repo's conventions override the skill where they differ
  (author's call). The known difference: the skill asks for thousands of cases
  per property; here that is the nightly job's work, and attributes never raise
  the count.
  One line on stateful tests: when a crate has stateful domain logic (accounts,
  balances, sessions), model the user actions as rules and the "must never
  happen" statements as invariants with `#[hegel::state_machine]`.
- Root `CLAUDE.md`: at most three lines under "Commands" naming the `prop_`
  filter and pointing to `packages/CLAUDE.md`. The root file was trimmed
  recently and should stay short.
- `.github/workflows/CLAUDE.md`: entries for the two new workflows.
- `CLAUDE.md` of each crate that gains the dev-dependency: list it.
- Then run `/update-claude-md`, as those files instruct.

## Decision: inherited behaviour that a property contradicts

`common-lib` was ported from a TypeScript library and `js_compat.rs` aims for
byte-for-byte equal output. Properties contradict three behaviours:

| Behaviour | Status |
|---|---|
| `round_to(1.0, 310)` returns NaN (the scale factor overflows) | reproduced by the spike |
| `round_to(9.528804310112839e-269, 1)` returns `1e-268`, and rounding that again returns `1.0000000000000001e-268` (`10f64.powf(n)` is not an exact power of ten, so the division drifts by one unit in the last place) | reproduced by the spike |
| `format_bytes(Some(999.9))` prints `1000B`, not `1KB` | from reading the code, not yet run |

Decided by the user: fix all three. This is a template for new Rust projects
and nothing is known to depend on matching the TypeScript output for these
inputs. The builder picks the fix; the property defines done.

The three are coupled. The formatters call `round_to`, so its overflow reaches
them: by the same arithmetic `format_seconds(Some(5e-324))` prints `NaNms`
(derived by hand, not yet run). Fix `round_to` first.

The fix touches `round_to.rs` and `format_unit.rs`, and rewords the
"byte-for-byte" claim in `js_compat.rs` and `packages/common-lib/CLAUDE.md` to
say where the port now deliberately differs.

Either way, the two spike properties cannot stay as they are: PR CI is
deterministic and would fail on every run.

## Refinements found while planning

Trying the fixes against the properties (100,000 cases, three runs) settled
three details:

- `round_to` returns the input unchanged for 16 or more significant digits.
  `f64` carries 15 decimal digits reliably, and the "apply twice" property
  cannot hold beyond that.
- The half-unit bound carries a stated slack of `0.5 × 10^(digits − 15)` units
  for the floating-point error of one multiplication. It is negligible below
  12 digits. Ties still round up, as in JavaScript.
- A fourth behaviour is fixed with the unit rollover: negative values are
  formatted by magnitude with a leading `-`. `format_seconds(Some(-5.0))`
  printed `-5000ms`; it now prints `-5s`.

## Acceptance

- `cargo build-all`, `cargo typecheck`, `cargo test-all`, `cargo lint-check`
  pass.
- `CI=true cargo test --workspace` run twice gives identical results.
- `HEGEL_DERANDOMIZE=false HEGEL_TEST_CASES=5000 cargo test --workspace prop_`
  passes three times in a row locally, or every failure is triaged under
  section 3.
- The property tests add under 5 s to a warm local `cargo test --workspace`.
- `scripts/sync-hegel-skill.sh` run locally produces the vendored skill
  directories and is a no-op on a second run.
- No `.hegel` directory is tracked by git.
- After merge, a manual run of each new workflow succeeds; for the sync
  workflow, success means a PR or the fallback issue, or a clean no-op when
  nothing changed upstream. Scheduled and manually dispatched workflows only
  run from the default branch, so this check cannot happen before merge.

## Left to the builder

- Exact generator definitions and assertion wording for each property.
- Which `hegeltest` cargo features to enable (for example `serde_json`), only
  if a property needs them.
- The fixes for behaviours the user decides to fix.
- Wording of the `CLAUDE.md` additions, within the limits in section 8.
- Shell details of the sync script and both workflows.
- Whether any property in section 4 turns out to restate its implementation and
  should be dropped; say so in the PR description if one is.
