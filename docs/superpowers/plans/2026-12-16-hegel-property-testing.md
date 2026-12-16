# Hegel Property Testing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Hegel property tests to the Rust workspace (deterministic in PR CI, randomized nightly), fix the three behaviours they expose, and vendor the Hegel agent skill with a monthly sync PR.

**Architecture:** Properties are `#[hegel::test]` functions named `prop_*` inside the existing `#[cfg(test)] mod tests` of each file. PR CI needs no change: `CI=true` makes Hegel deterministic at 100 cases. A scheduled workflow reruns `prop_` tests with a random seed and 5,000 cases and files an issue on failure. A shell script copies the upstream skill into `.claude/skills/`; a monthly workflow runs it and opens a PR.

**Tech Stack:** Rust 2024, `hegeltest` 0.54 (lib name `hegel`), `serde_yaml` 0.9 (dev-only in `generators`), GitHub Actions, `gh` CLI, bash.

**Spec:** `docs/superpowers/specs/2026-12-16-hegel-property-testing-design.md`

**Starting state:** the working tree already holds an uncommitted spike: `hegeltest = "0.54"` in the root `Cargo.toml`, the dev-dependency in `packages/common-lib/Cargo.toml`, the `Cargo.lock` update, and two properties in `packages/common-lib/src/math/round_to.rs` (one fails). Task 1 builds on it.

## Global Constraints

- `hegeltest = "0.54"` in `[workspace.dependencies]`; crates take it as `hegeltest = { workspace = true }` under `[dev-dependencies]` only.
- Property tests are named `prop_*`, live in the existing `#[cfg(test)] mod tests`, and import `use hegel::TestCase;` and `use hegel::generators as gs;`. No new files under `tests/`.
- Never raise `test_cases` in an attribute. Lowering is allowed only for filesystem properties (`test_cases = 50`).
- Never loosen a property, add a tolerance, or narrow a generator without a comment beside it giving the reason.
- Pinned counterexamples use `#[hegel::explicit_test_case(name = value)]` below `#[hegel::test]`. Literals must carry a type suffix (`310_u32`, `1.0_f64`); an unsuffixed integer is rejected at run time as a type mismatch. Never commit `#[hegel::reproduce_failure(...)]`.
- No `.hegel` directory may be tracked. Delete any that a local run creates before committing.
- Workspace lints apply to tests: `unsafe_code = "forbid"`, clippy `all` + `pedantic` with `-D warnings`. Where a lint must be allowed in a test, use `#[allow(...)]` on the smallest item with a one-line reason comment.
- GitHub Actions are pinned to full commit SHAs with a trailing version comment. Reuse the SHAs already in `.github/workflows/ci.yml` and `audit.yml`; add no new third-party action.
- The vendored skill directories are exact upstream copies and are never edited by hand.
- A property that fails during this work is handled by the spec's triage rule (section 3), and every such finding is listed in the final summary to the user.
- Local property runs: unset `CI` (`env -u CI …`), otherwise Hegel switches to its deterministic CI profile.

## Review Focus

1. **Negative values in the unit formatters.** `format_seconds(Some(-5.0))` prints `-5000ms` today. Expected: the magnitude's formatting with a leading `-` (`-5s`). Pinned in Task 2.
2. **Service names where one is a prefix of another** (`r-a`, `r-ab`) in `render.yaml`. Expected: each is added once and neither masks the other. Pinned in Task 4 by drawing app names from a two-letter alphabet.
3. **`ALLOWED_ORIGIN` made only of separators and blanks** (`" , ,"`). Expected: `Ok` with no origins. Pinned in Task 6.
4. **Upstream skill repository changes shape** (a skill directory missing, or a symlink inside it). Expected: the sync script exits non-zero and leaves the local copies untouched. Pinned in Task 8.
5. **Nightly job fails before any test runs** (compile error), or its output is very large. Expected: an issue is still filed, with a placeholder or a truncated tail. Pinned in Task 7.

---

### Task 1: Dependency wiring and the `round_to` fix

**Files:**
- Modify: `Cargo.toml` (already has `hegeltest = "0.54"`; leave it)
- Modify: `packages/common-lib/Cargo.toml` (already has the dev-dependency; leave it)
- Modify: `.gitignore`
- Modify: `.github/dependabot.yml`
- Modify: `packages/common-lib/src/math/round_to.rs`

**Interfaces:**
- Produces: `pub fn round_to(value: f64, significant_digits: u32) -> f64` with the contract below. Task 2 relies on: finite input gives finite output; the result is the `f64` nearest a decimal with at most `significant_digits` digits; `significant_digits >= 16` returns the input unchanged.

- [ ] **Step 1: Replace the two spike properties in `round_to.rs` with these**

```rust
use hegel::TestCase;
use hegel::generators as gs;

#[hegel::test]
#[hegel::explicit_test_case(value = 1.0_f64, digits = 310_u32)]
fn prop_finite_input_gives_finite_output(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
    let digits = tc.draw(gs::integers::<u32>());
    assert!(round_to(value, digits).is_finite());
}

#[hegel::test]
fn prop_sign_symmetric(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
    let digits = tc.draw(gs::integers::<u32>());
    assert_eq!(round_to(-value, digits).to_bits(), (-round_to(value, digits)).to_bits());
}

#[hegel::test]
#[hegel::explicit_test_case(value = 9.528804310112839e-269_f64, digits = 1_u32)]
fn prop_rounding_is_idempotent(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
    let digits = tc.draw(gs::integers::<u32>());
    let once = round_to(value, digits);
    assert_eq!(round_to(once, digits), once);
}

#[hegel::test]
fn prop_within_half_unit_of_last_kept_digit(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
    let digits = tc.draw(gs::integers::<u32>().min_value(1).max_value(15));
    tc.assume(value != 0.0);
    let unit = 10_f64.powf(value.abs().log10().floor() - f64::from(digits - 1));
    tc.assume(unit.is_finite() && unit > 0.0);
    let error = (round_to(value, digits) - value).abs();
    // Slack: `value * scale` is one floating-point multiplication, whose error
    // reaches half a unit of the 15th digit and shrinks tenfold per digit fewer.
    let slack = 0.5 * 10_f64.powi(i32::try_from(digits).unwrap() - 15);
    assert!(error <= unit * (0.5 + slack) * (1.0 + 1e-9));
}

#[hegel::test]
fn prop_sixteen_or_more_digits_returns_input(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
    let digits = tc.draw(gs::integers::<u32>().min_value(16));
    assert_eq!(round_to(value, digits).to_bits(), value.to_bits());
}

#[test]
fn rounding_that_would_overflow_returns_input() {
    assert_eq!(round_to(f64::MAX, 3), f64::MAX);
}
```

- [ ] **Step 2: Run them and confirm the failures**

Run: `env -u CI cargo test -p common-lib --lib round_to`
Expected: FAIL in `prop_finite_input_gives_finite_output` (`value = 1.0`, `digits = 310`) and `prop_rounding_is_idempotent`; `rounding_that_would_overflow_returns_input` fails with `inf`.

- [ ] **Step 3: Rewrite `round_to`**

Signature unchanged. This algorithm was run against the five properties at 100,000 cases three times and against the existing unit tests; use it as written.

```rust
/// `f64` carries 15 significant decimal digits reliably; from 16 up, the
/// value is already as precise as requested.
const MAX_ROUNDABLE_DIGITS: u32 = 15;

pub fn round_to(value: f64, significant_digits: u32) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    if value < 0.0 {
        return -round_to(-value, significant_digits);
    }
    let digits = significant_digits.max(1);
    if digits > MAX_ROUNDABLE_DIGITS {
        return value;
    }
    let magnitude_digits = value.log10().floor();
    let scale = 10_f64.powf(f64::from(digits - 1) - magnitude_digits);
    let scaled = value * scale;
    // JS-style half-up rounding where the arithmetic fits in f64; otherwise
    // let the decimal formatting below do the rounding.
    let candidate = if scale.is_finite() && scale > 0.0 && scaled.is_finite() {
        js_compat::round(scaled) / scale
    } else {
        value
    };
    // Snap to the f64 nearest the decimal with `digits` digits. `10^n` from
    // `powf` is inexact, so the division above can be one ulp off; snapping is
    // what makes a second application a no-op.
    let snapped = format!("{candidate:.precision$e}", precision = (digits - 1) as usize)
        .parse::<f64>()
        .unwrap_or(value);
    if snapped.is_finite() { snapped } else { value }
}
```

Update the doc comment to state: ties round up as in JavaScript; 16 or more digits return the input unchanged; a rounding whose result would not be finite returns the input unchanged.

- [ ] **Step 4: Run the tests**

Run: `env -u CI HEGEL_DATABASE=disabled HEGEL_TEST_CASES=20000 cargo test -p common-lib --lib`
Expected: PASS, every test in the crate.

- [ ] **Step 5: Ignore the failure database and isolate Hegel in Dependabot**

`.gitignore`: add `.hegel` and `**/.hegel`, matching the file's existing two-line style.

`.github/dependabot.yml`, cargo `groups`: add `hegel` first, and exclude it from the existing group.

```yaml
    groups:
      # Hegel is 0.x and breaks APIs in "minor" releases, so it gets its own PR.
      hegel:
        patterns: ["hegeltest*"]
      cargo-minor-patch:
        update-types: [minor, patch]
        exclude-patterns: ["hegeltest*"]
```

- [ ] **Step 6: Lint and commit**

Run: `cargo clippy -p common-lib --all-targets -- -D warnings && cargo fmt --all -- --check`
Expected: no output from either.

```bash
git add Cargo.toml Cargo.lock .gitignore .github/dependabot.yml packages/common-lib docs/superpowers
git commit -m "Add Hegel property tests for round_to and fix the overflow and drift they found"
```

---

### Task 2: Unit rollover, negative values, and formatter properties

**Files:**
- Modify: `packages/common-lib/src/formatters/format_unit.rs`
- Modify: `packages/common-lib/src/formatters/format_bytes.rs`, `format_count.rs`, `format_seconds.rs`
- Modify: `packages/common-lib/src/math/format.rs`, `format_percentage.rs`
- Modify: `packages/common-lib/src/js_compat.rs` (module doc only)

**Interfaces:**
- Consumes: `round_to` from Task 1.
- Produces, in `format_unit.rs`: `#[cfg(test)] pub(crate) fn assert_output_matches_input(output: &str, value: f64, units: &[Unit])`, used by the three unit formatters' tests.

- [ ] **Step 1: Add the test helper and `format_unit` properties**

`assert_output_matches_input` splits `output` into the longest leading run of `[0-9.]` (the number) and the rest (the notation), then asserts: the notation equals exactly one `Unit::notation` in `units`; `|number * unit.value - value| <= 0.005 * value` (3 significant digits); and, when a larger unit precedes it in `units`, `number < larger.value / unit.value`.

In `format_unit.rs` tests, using the file's existing `UNITS` table:

```rust
#[hegel::test]
fn prop_never_panics(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>());
    let digits = tc.draw(gs::integers::<u32>());
    let _ = format_unit(value, digits, UNITS);
    let _ = format_unit(value, digits, &[]);
}

#[hegel::test]
fn prop_negative_mirrors_positive(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().min_value_exclusive(0.0).max_value(1e18));
    assert_eq!(format_unit(-value, 3, UNITS), format!("-{}", format_unit(value, 3, UNITS)));
}

#[hegel::test]
fn prop_output_matches_input_to_three_digits(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().min_value(0.0).max_value(1e18));
    assert_output_matches_input(&format_unit(value, 3, UNITS), value, UNITS);
}
```

- [ ] **Step 2: Add the per-formatter properties**

In each of `format_bytes.rs`, `format_count.rs`, `format_seconds.rs` (with that file's unit table and function):

```rust
#[hegel::test]
fn prop_never_panics(tc: TestCase) {
    let _ = format_bytes(tc.draw(gs::optional(gs::floats::<f64>())));
}

#[hegel::test]
fn prop_output_matches_input_to_three_digits(tc: TestCase) {
    let value = tc.draw(gs::floats::<f64>().min_value(0.0).max_value(1e18));
    assert_output_matches_input(&format_bytes(Some(value)), value, BYTE_UNITS);
}
```

Add example tests that pin the three fixed behaviours:
`format_bytes(Some(999.9)) == "1KB"`, `format_bytes(Some(1125.0)) == "1.13KB"` (tie still rounds up), `format_seconds(Some(59.99)) == "1m"`, `format_seconds(Some(-5.0)) == "-5s"`, `format_seconds(Some(604_799.0)) == "1w"`.

In `format.rs`: `prop_never_panics` over `gs::optional(gs::floats::<f64>())`, and `prop_output_parses_back`: for `value` in `-1e15..=1e15`, the output with `,` removed parses to within `0.0005` of `value`.

In `format_percentage.rs`: `prop_never_panics` over `gs::floats::<f64>()`, and `prop_output_parses_back`: for `value` in `-1e12..=1e12`, the output minus its trailing `%` parses to within `0.05 * (1.0 + 1e-9)` of `value`.

- [ ] **Step 3: Run and confirm the failures**

Run: `env -u CI cargo test -p common-lib --lib formatters`
Expected: FAIL in `prop_output_matches_input_to_three_digits` (number part not below the next unit's ratio), `prop_negative_mirrors_positive`, and the new example tests.

- [ ] **Step 4: Rewrite `format_unit`**

Signature unchanged. Verified with the properties above.

```rust
pub fn format_unit(value: f64, significant_digits: u32, units: &[Unit]) -> String {
    if value < 0.0 {
        return format!("-{}", format_unit(-value, significant_digits, units));
    }
    let mut index = units
        .iter()
        .position(|unit| value >= unit.value)
        .unwrap_or(units.len().saturating_sub(1));
    loop {
        let unit = units.get(index).copied().unwrap_or(FALLBACK_UNIT);
        let scaled = round_to(value / unit.value, significant_digits);
        // Rounding can reach the next unit (999.9 → 1000): move up to it.
        match index.checked_sub(1).and_then(|larger| units.get(larger)) {
            Some(larger) if scaled >= larger.value / unit.value => index -= 1,
            _ => return format!("{}{}", js_compat::number_to_string(scaled), unit.notation),
        }
    }
}
```

Update its doc comment for the rollover and for negative values. Reword the module doc of `js_compat.rs` from "byte-for-byte the same output" to say the port matches the TypeScript library except where a property test showed the original was wrong, and name the three cases (`round_to` overflow and drift, unit rollover, negative values).

- [ ] **Step 5: Run the tests**

Run: `env -u CI HEGEL_DATABASE=disabled HEGEL_TEST_CASES=20000 cargo test -p common-lib --lib`
Expected: PASS. If `prop_output_parses_back` fails for `format` or `format_percentage`, apply the triage rule.

- [ ] **Step 6: Lint and commit**

Run: `cargo clippy -p common-lib --all-targets -- -D warnings && cargo fmt --all -- --check`

```bash
git add packages/common-lib
git commit -m "Roll formatted values over to the next unit and format negatives by magnitude"
```

---

### Task 3: `sum` and distribution properties

**Files:**
- Modify: `packages/common-lib/src/math/sum.rs`, `normalize_distribution.rs`, `cumulative_distribution.rs`

**Interfaces:** none.

- [ ] **Step 1: Write the properties**

`sum.rs`:

```rust
#[hegel::test]
fn prop_matches_exact_integer_sum(tc: TestCase) {
    let ints = tc.draw(gs::vecs(gs::integers::<i32>()).max_size(1000));
    let floats: Vec<f64> = ints.iter().map(|&n| f64::from(n)).collect();
    let exact: i64 = ints.iter().map(|&n| i64::from(n)).sum();
    // At most 1000 * 2^31 < 2^53, so the cast is exact.
    #[allow(clippy::cast_precision_loss)]
    let expected = exact as f64;
    assert_eq!(sum(&floats), expected);
}
```

In both distribution files, with `positive = gs::floats::<f64>().min_value(1e-6).max_value(1e6)` and `values = tc.draw(gs::vecs(positive).min_size(1).max_size(64))`:

- `normalize_distribution.rs`, `prop_normalises_to_unit_sum`: output length equals input length; every entry is in `0.0..=1.0`; `(sum(&out) - 1.0).abs() <= 1e-9`.
- `cumulative_distribution.rs`, `prop_is_running_sum_of_normalised`: output length equals input length; entries never decrease; `(last - 1.0).abs() <= 1e-9`; entry `i` is within `1e-9` of the sum of the first `i + 1` entries of `normalize_distribution(&values)`.
- Both files, `prop_never_panics`: `gs::vecs(gs::floats::<f64>()).max_size(64)`, call the function, assert the output length equals the input length.

- [ ] **Step 2: Run**

Run: `env -u CI HEGEL_DATABASE=disabled HEGEL_TEST_CASES=20000 cargo test -p common-lib --lib math`
Expected: PASS. A failure is a finding: apply the triage rule.

- [ ] **Step 3: Lint and commit**

Run: `cargo clippy -p common-lib --all-targets -- -D warnings && cargo fmt --all -- --check`

```bash
git add packages/common-lib
git commit -m "Add property tests for sum and the distribution helpers"
```

---

### Task 4: `generators` properties

**Files:**
- Modify: `generators/Cargo.toml` (dev-dependencies: `hegeltest.workspace = true`, `serde_yaml.workspace = true`)
- Modify: `generators/src/commands/render_deploy.rs`, `generators/src/commands/remove_api.rs`

**Interfaces:** none.

- [ ] **Step 1: Write the properties in `render_deploy.rs`**

Generators used below:
- `render_name = gs::from_regex("[a-z0-9]([a-z0-9-]{0,20}[a-z0-9])?").fullmatch(true)`
- `repo_segment = gs::from_regex("[A-Za-z0-9._-]{1,30}").fullmatch(true)`, followed by `tc.assume(!name.ends_with(".git") && name != ".")`
- `tiny_name = gs::from_regex("[ab]{1,3}").fullmatch(true)` (forces prefix collisions; Review Focus 2)

Properties:
- `prop_repo_name_round_trips_through_every_url_shape`: draw `owner` and `name` from `repo_segment`; for each of `git@github.com:{owner}/{name}` and `https://github.com/{owner}/{name}`, with and without `.git`, with and without a trailing `/`, assert `repo_name_from_url(&url) == Some(name.clone())`.
- `prop_repo_name_never_panics_and_is_clean`: `url = tc.draw(gs::text())`; if the result is `Some(name)`, assert `!name.is_empty()` and that it contains neither `/` nor `:`.
- `prop_static_entry_is_one_valid_service`: draw `repo`, `app` and an optional `api` from `render_name`; `service = service_name_for(&repo, &app)`; parse `format!("services:\n{}", static_site_entry(&app, &service, api_service.as_deref()))` as `serde_yaml::Value`; assert `services` is a sequence of length 1, `services[0]["name"].as_str() == Some(&service)`, and, when `api` is set, exactly one `envVars` item has `key == "VITE_API_BASE_URL"` and `fromService.name` equal to `service_name_for(&repo, &api)`.
- `prop_docker_entry_is_one_valid_service`: the same for `docker_service_entry`, with `ALLOWED_ORIGIN` and the `web` sibling.
- `prop_append_twice_is_a_no_op` with `#[hegel::test(test_cases = 50)]`: in a `tempfile::tempdir()`, draw `repo` and `app` from `tiny_name` and a `bool` for the kind; the first `append_to_render_yaml` returns `Written`, the second returns `AlreadyPresent`, and the file bytes are identical after the second call.
- `prop_append_distinct_apps_keeps_every_service` with `#[hegel::test(test_cases = 50)]`: draw `apps = gs::vecs(tiny_name).min_size(1).max_size(5).unique(true)` and one `repo`; append each in order; after each append the previous file content (trimmed at the end) is a prefix of the new content; at the end the file parses as YAML and the list of service names equals `apps` mapped through `service_name_for`, in order, with no duplicates.

- [ ] **Step 2: Write the properties in `remove_api.rs`**

- `prop_without_api_demo_is_idempotent_on_any_text`: `text = tc.draw(gs::text())`; `without_api_demo(&without_api_demo(&text)) == without_api_demo(&text)`.
- `prop_without_api_demo_removes_every_demo_line`: build `contents` from `gs::vecs(...)` of lines, each drawn with `gs::sampled_from` from `"import { ApiHello } from '../components/ApiHello'"`, `"      <ApiHello />"`, `""`, `"  <h1>Home</h1>"`, joined with `\n`, plus a drawn `bool` for a trailing newline. Assert the output has no line that, trimmed, starts with `import { ApiHello }` or equals `<ApiHello />`; that applying the function again changes nothing; and that the output ends with `\n` exactly when the input did.

- [ ] **Step 3: Run**

Run: `env -u CI HEGEL_DATABASE=disabled HEGEL_TEST_CASES=5000 cargo test -p generators --lib`
Expected: PASS. A failure is a finding: apply the triage rule.

- [ ] **Step 4: Lint and commit**

Run: `cargo clippy -p generators --all-targets -- -D warnings && cargo fmt --all -- --check`

```bash
git add generators Cargo.lock
git commit -m "Add property tests for the Render blueprint generators"
```

---

### Task 5: `claude-api` type round-trips

**Files:**
- Modify: `packages/claude-api/Cargo.toml` (dev-dependency `hegeltest`; add `features = ["serde_json"]` only if a generator needs it)
- Modify: `packages/claude-api/src/types.rs`

**Interfaces:** none.

- [ ] **Step 1: Write generators and properties in the `types.rs` test module**

One `#[hegel::composite]` generator per type that derives both `Serialize` and `Deserialize`: `Role`, `MessageParam`, `Tool`, `Fallbacks`, `ContentBlock`, `StopReason`, `Usage`, `Message`. Each composite takes `tc: &hegel::TestCase` and returns the type, drawing every field over its full domain (`gs::text()` for strings, `gs::optional(...)` for options, `gs::sampled_from` or `hegel::one_of!` for enum variants, including the `#[serde(other)]` variants). Do not add derives to the production types.

One property per type, named `prop_<type_in_snake_case>_round_trips`:

```rust
let value = tc.draw(message());
let json = serde_json::to_value(&value).unwrap();
assert_eq!(serde_json::from_value::<Message>(json).unwrap(), value);
```

Plus `prop_message_deserialise_never_panics`: `text = tc.draw(gs::text())`; `let _ = serde_json::from_str::<Message>(&text);`.

- [ ] **Step 2: Run**

Run: `env -u CI HEGEL_DATABASE=disabled HEGEL_TEST_CASES=5000 cargo test -p claude-api --lib types`
Expected: PASS. A round-trip failure (the `#[serde(other)]` variants and `skip_serializing_if` fields are the likely places) is a finding: apply the triage rule.

- [ ] **Step 3: Lint and commit**

Run: `cargo clippy -p claude-api --all-targets -- -D warnings && cargo fmt --all -- --check`

```bash
git add packages/claude-api Cargo.lock
git commit -m "Add serde round-trip property tests for the Claude API types"
```

---

### Task 6: `apps/api` and `xtask` properties

**Files:**
- Modify: `apps/api/Cargo.toml`, `xtask/Cargo.toml` (dev-dependency `hegeltest.workspace = true`)
- Modify: `apps/api/src/app.rs`, `xtask/src/preview.rs`

**Interfaces:** none.

- [ ] **Step 1: Write the properties in `app.rs`**

- `prop_parse_allowed_origins_never_panics`: `raw = tc.draw(gs::optional(gs::text()))`; `let _ = parse_allowed_origins(raw.as_deref());`.
- `prop_parse_allowed_origins_returns_the_origins_in_order`: draw `origins = gs::vecs(origin).max_size(5)` where `origin = gs::from_regex("https?://[a-z0-9]([a-z0-9.-]{0,20}[a-z0-9])?(:[1-9][0-9]{0,3})?").fullmatch(true)`. Build the raw string by wrapping each origin in padding drawn with `gs::sampled_from` from `""`, `" "`, `"\t"`, appending zero to two `/`, and inserting, between entries, a separator drawn from `","`, `",,"`, `", ,"`. Assert the result is `Ok` and equals the origins converted with `HeaderValue::from_str`.
- Example test (Review Focus 3): `parse_allowed_origins(Some(" , ,")).unwrap().is_empty()`.

- [ ] **Step 2: Write the properties in `preview.rs`**

- `prop_proxy_target_joins_base_and_path_once`: `slashes` in `0..=3`; `path = gs::from_regex("/[a-z0-9/_.-]{0,30}").fullmatch(true)`; `query = gs::optional(gs::from_regex("[a-z0-9=&]{0,20}").fullmatch(true))`. With `base = format!("http://localhost:8080{}", "/".repeat(slashes))`, assert `proxy_target(&base, &path, query.as_deref())` equals `http://localhost:8080{path}` followed by `?{query}` exactly when the query is `Some` and non-empty.
- `prop_should_proxy_rejects_near_misses`: `suffix = gs::from_regex("[a-z0-9_-]{1,10}").fullmatch(true)`; assert `!should_proxy(&format!("/api{suffix}"))` and `!should_proxy(&format!("/health{suffix}"))`.
- `prop_should_proxy_accepts_everything_under_api`: `rest = tc.draw(gs::text())`; assert `should_proxy(&format!("/api/{rest}"))`.

- [ ] **Step 3: Run**

Run: `env -u CI HEGEL_DATABASE=disabled HEGEL_TEST_CASES=5000 cargo test -p api -p xtask prop_`
Expected: PASS. A failure is a finding: apply the triage rule.

- [ ] **Step 4: Lint and commit**

Run: `cargo clippy -p api -p xtask --all-targets -- -D warnings && cargo fmt --all -- --check`

```bash
git add apps/api xtask Cargo.lock
git commit -m "Add property tests for origin parsing and the preview proxy"
```

---

### Task 7: Nightly deep run

**Files:**
- Create: `.github/workflows/property-tests.yml`

**Interfaces:** none.

- [ ] **Step 1: Write the workflow**

Copy the three `uses:` lines (checkout, `dtolnay/rust-toolchain`, `Swatinem/rust-cache`) with their SHAs from `ci.yml`.

```yaml
name: property-tests

# Nightly randomized run of the Hegel property tests (`prop_*`). Pull requests
# run the same tests with a fixed seed and 100 cases; this run uses a fresh
# seed and 5,000 cases, so it is what finds new counterexamples.
on:
  schedule:
    - cron: "30 7 * * *" # 07:30 UTC daily
  workflow_dispatch:

env:
  CARGO_TERM_COLOR: always
  # Override Hegel's CI profile, which fixes the seed.
  HEGEL_DERANDOMIZE: "false"
  HEGEL_TEST_CASES: "5000"

permissions:
  contents: read
  issues: write

jobs:
  property-tests:
    runs-on: ubuntu-latest
    timeout-minutes: 10
    steps:
      # checkout, Setup Rust, Cache cargo: as in ci.yml

      # Bash steps run with `-eo pipefail`, so the step fails if cargo does.
      - name: Property tests
        run: cargo test --workspace --color never prop_ 2>&1 | tee property-tests.txt

      - name: Report failure
        if: failure()
        # env GH_TOKEN and RUN_URL, and the script, follow audit.yml's
        # "Report advisories" step with these differences:
        #   label:  property-tests (color B60205, description
        #           "Counterexamples from the nightly property-test run")
        #   title:  "property tests: nightly run failed"
        #   body:   a sentence linking the run, then a fenced block holding
        #           `tail -c 60000 property-tests.txt`, or
        #           "No test output; see the run log." when the file is
        #           missing or empty, then one line: "Triage: see the
        #           Property tests section of packages/CLAUDE.md."
```

Write the `Report failure` step out in full in the file; the comment above is the specification, not the file's content. `if: failure()` covers a compile error and a timeout as well as a failed test (Review Focus 5).

- [ ] **Step 2: Check the body-building script locally**

Extract the body-building lines into a shell session and run them twice: once with no `property-tests.txt`, once with a 200,000-byte file.
Expected: `body.md` contains the placeholder in the first case; in the second, `wc -c body.md` is under 65,000.

- [ ] **Step 3: Run the workflow's test command locally**

Run: `CI=true HEGEL_DERANDOMIZE=false HEGEL_TEST_CASES=5000 cargo test --workspace prop_`
Expected: PASS, in well under a minute after compilation. Run it three times.

- [ ] **Step 4: Commit**

```bash
git add .github/workflows/property-tests.yml
git commit -m "Run the property tests nightly with a random seed and report failures as an issue"
```

---

### Task 8: Vendored Hegel skill and monthly sync

**Files:**
- Create: `scripts/sync-hegel-skill.sh` (executable)
- Create: `.claude/skills/hegel/` and `.claude/skills/hegel-review/` (by running the script)
- Create: `.claude/skills/hegel/UPSTREAM`, `.claude/skills/hegel/LICENSE` (written by the script)
- Create: `.github/workflows/sync-hegel-skill.yml`

**Interfaces:**
- Produces: `scripts/sync-hegel-skill.sh`, no arguments. Environment: `HEGEL_SKILL_REPO` (default `hegeldev/hegel-skill`), `GH_TOKEN` or an existing `gh` login. Exit 0 on success or no-op; non-zero on any error, with the local copies untouched. When `GITHUB_OUTPUT` is set it appends `changed=true|false`, `old=<sha>`, `new=<sha>`.

- [ ] **Step 1: Write the script**

`#!/usr/bin/env bash` with `set -euo pipefail`. Run from the repository root (resolve it from the script's own path). Behaviour, in order:

1. `cutoff`: the UTC time seven days ago in ISO 8601, working on both GNU and BSD `date`:
   `date -u -d '7 days ago' +%FT%TZ 2>/dev/null || date -u -v-7d +%FT%TZ`.
2. `new`: `gh api "repos/$HEGEL_SKILL_REPO/commits?sha=main&until=$cutoff&per_page=1" --jq '.[0].sha // empty'`. Empty means no commit is old enough: report `changed=false` and exit 0.
3. `old`: the `commit:` value in `.claude/skills/hegel/UPSTREAM`, or empty if the file is absent. If `old == new`: report `changed=false`, exit 0.
4. Download `repos/$HEGEL_SKILL_REPO/tarball/$new` with `gh api` into a fresh `mktemp -d` directory and extract it there with `tar -xzf … --strip-components=1`. The archive is untrusted input: extract only into that new empty directory.
5. Validate before touching the repo (Review Focus 4): `skills/hegel/SKILL.md` and `skills/hegel-review/SKILL.md` must both exist as regular files, and `find skills/hegel skills/hegel-review ! -type f ! -type d` must print nothing (no symlinks or special files). Otherwise print an error naming what is wrong and exit 1.
6. Replace `.claude/skills/hegel` and `.claude/skills/hegel-review` with the two extracted directories (remove, then copy). Copy the archive's `LICENSE` to `.claude/skills/hegel/LICENSE`. Write `.claude/skills/hegel/UPSTREAM`:

   ```
   repository: hegeldev/hegel-skill
   commit: <new sha>
   Synced by scripts/sync-hegel-skill.sh. Do not edit these files by hand.
   ```

   (the `repository:` line carries `$HEGEL_SKILL_REPO`).
7. Report `changed=true`, `old`, `new`; print one line `hegel skill: <old or "none"> -> <new>`.

Remove the temporary directory with a `trap` on exit.

- [ ] **Step 2: Vendor the skill by running it, then check it is a no-op**

Run: `scripts/sync-hegel-skill.sh && scripts/sync-hegel-skill.sh && git status --short .claude/skills`
Expected: the first run prints `hegel skill: none -> <sha>`; the second prints nothing new and changes nothing; `git status` lists only new files under `.claude/skills/hegel` and `.claude/skills/hegel-review`. Read the vendored files in full before committing them: they are instructions agents will follow.

- [ ] **Step 3: Check the failure path**

Run: `HEGEL_SKILL_REPO=hegeldev/hegel scripts/sync-hegel-skill.sh; echo "exit=$?"; git status --short .claude/skills`
Expected: an error that `skills/hegel/SKILL.md` is missing, `exit=1`, and `git status` unchanged from Step 2.

- [ ] **Step 4: Write the workflow**

`.github/workflows/sync-hegel-skill.yml`: triggers `schedule` (`0 8 1 * *`) and `workflow_dispatch`; permissions `contents: write`, `pull-requests: write`, `issues: write`; one job on `ubuntu-latest`, `timeout-minutes: 5`; `GH_TOKEN: ${{ github.token }}` in `env`. Steps:

1. Checkout (SHA from `ci.yml`).
2. `id: sync`, run `scripts/sync-hegel-skill.sh`.
3. If `steps.sync.outputs.changed == 'true'`: set the git identity to `github-actions[bot]` (`41898282+github-actions[bot]@users.noreply.github.com`), `git checkout -B chore/sync-hegel-skill`, `git add .claude/skills`, commit `Sync the vendored Hegel skill to <first 12 chars of new>`, `git push --force origin chore/sync-hegel-skill`.
4. Same condition: write the PR body to a file. It contains: the compare link `https://github.com/hegeldev/hegel-skill/compare/<old>...<new>` (or a link to the commit when `old` is empty); the sentence "These files are instructions that coding agents in this repository follow. Read the diff before merging."; and "This PR was opened by a workflow token, so CI did not run on it. Close and reopen it to start the checks."
5. Same condition: if `gh pr list --head chore/sync-hegel-skill --state open --json number --jq '.[0].number'` is empty, run `gh pr create --base main --head chore/sync-hegel-skill --title "Sync the vendored Hegel skill" --body-file …`. If that command fails, fall back: `gh label create hegel-skill-sync --color 0E8A16 --description "Vendored Hegel skill updates" --force`, then open an issue with that label (or comment on the open one) saying an update is ready on the branch, that the repository setting "Allow GitHub Actions to create and approve pull requests" is off, and giving the link `${{ github.server_url }}/${{ github.repository }}/compare/main...chore/sync-hegel-skill?expand=1`. The step succeeds in both cases.

- [ ] **Step 5: Commit**

```bash
git add scripts/sync-hegel-skill.sh .claude/skills/hegel .claude/skills/hegel-review .github/workflows/sync-hegel-skill.yml
git commit -m "Vendor the Hegel agent skill and sync it monthly by pull request"
```

---

### Task 9: Agent guidance and the full gates

**Files:**
- Modify: `packages/CLAUDE.md`, `CLAUDE.md`, `.github/workflows/CLAUDE.md`
- Modify: `packages/common-lib/CLAUDE.md`, `packages/claude-api/CLAUDE.md`, `generators/CLAUDE.md`, `apps/api/CLAUDE.md`, `xtask/CLAUDE.md`

**Interfaces:** none.

- [ ] **Step 1: Add the "Property tests" section to `packages/CLAUDE.md`**

Place it before "Verification before considering a new package done". It must state, in this order and in under 30 lines:
- New or changed pure logic gets a property test; the `hegel` skill in `.claude/skills/hegel/` explains how to choose properties, and this section overrides it where they differ.
- The conventions from the Global Constraints above: `prop_` prefix, placement, imports, full-domain generators, value-pinning oracles, never raising `test_cases`, typed literals in `explicit_test_case`.
- Case counts: PR CI runs 100 deterministic cases; the nightly `property-tests` workflow runs 5,000 random ones. The skill's "thousands per property" is met by the nightly run.
- The triage rule (spec section 3) as four numbered lines, including "a property that fails locally on untouched code is a finding, not flakiness".
- Commands: `env -u CI cargo test --workspace prop_` and the deep run `env -u CI HEGEL_TEST_CASES=5000 cargo test --workspace prop_`.
- One line on stateful logic: model user actions as rules and "must never happen" statements as invariants with `#[hegel::state_machine]`.

- [ ] **Step 2: Update the other `CLAUDE.md` files**

- Root `CLAUDE.md`, under "Commands", at most three lines: property tests are the `prop_*` tests, run by `cargo test --workspace prop_`; see `packages/CLAUDE.md`.
- `.github/workflows/CLAUDE.md`, "Key Files": one entry each for `property-tests.yml` and `sync-hegel-skill.yml`, in the style of the `audit.yml` entry (trigger, what it runs, how it reports, what to do with the issue or PR).
- Each crate `CLAUDE.md` listed above: add `hegeltest` (and `serde_yaml` for `generators`) to its dev-dependency list, and mention the property tests where it lists test commands. `packages/common-lib/CLAUDE.md` also gets the reworded parity note from Task 2.

Then run the `/update-claude-md` skill, as those files instruct, and keep only changes consistent with this step.

- [ ] **Step 3: Run every gate**

Run, from the repository root:

```bash
cargo build-all && cargo typecheck && cargo test-all && cargo lint-check
CI=true cargo test --workspace 2>&1 | grep "^test result" > /tmp/run1.txt
CI=true cargo test --workspace 2>&1 | grep "^test result" > /tmp/run2.txt
diff <(sed 's/finished in.*//' /tmp/run1.txt) <(sed 's/finished in.*//' /tmp/run2.txt)
for i in 1 2 3; do env -u CI HEGEL_DATABASE=disabled HEGEL_TEST_CASES=5000 cargo test --workspace prop_ || break; done
git ls-files | grep -c '\.hegel/' ; find . -name .hegel -not -path './target/*'
```

Use the session's scratch directory in place of `/tmp`. Expected: the four gates pass; `diff` prints nothing; the loop passes three times; the count is `0` and `find` prints nothing (delete any `.hegel` directory it lists). Then time `cargo test --workspace` on a warm build with and without the filter `--skip prop_`; the difference must be under 5 seconds.

- [ ] **Step 4: Commit**

```bash
git add -A '*.md'
git commit -m "Document the property-test conventions and the two new workflows"
```

- [ ] **Step 5: Report**

Tell the user: every finding the properties produced beyond the three in the spec and how each was triaged; that both new workflows can only be exercised after merge (run each once with `workflow_dispatch`); and that the sync PR needs the repository setting "Allow GitHub Actions to create and approve pull requests", which they said they would turn on.
