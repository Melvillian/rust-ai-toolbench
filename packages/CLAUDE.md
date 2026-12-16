# packages/

Importable Rust library crates containing the actual logic. Each package exposes an interface that a corresponding app (or another package) depends on. There is no standard interface shape; it depends on what the module does.

## Required shape for every package

Every crate under `packages/` MUST:

1. Be listed in the root `Cargo.toml` `[workspace] members` and, for path use by siblings, in `[workspace.dependencies]` (`name = { path = "packages/<name>" }`). Cargo builds workspace members in dependency order and refuses to build with a missing member, so every package is covered by `cargo build --workspace`, `cargo typecheck`, `cargo test --workspace`, and `cargo lint-check` with no per-package script to forget.
2. Use `[lints] workspace = true` and inherit package metadata from `[workspace.package]`.
3. Use `thiserror` enums for errors (no `anyhow` in libraries).
4. Keep external I/O behind an injectable base URL / client so tests run without network (see `claude-api`, `openai-summarizer` + `wiremock`).
5. Prefer no default async-runtime dependency so the crate stays usable from any runtime (or none) — gate runtime-specific helpers behind a feature (see `common-lib`'s `tokio` feature). The React frontend (`apps/web`) is TypeScript and does not consume these crates; it talks to them only through `apps/api`.
6. Have a `CLAUDE.md` describing its purpose, commands, and dependencies.

## Property tests

New or changed pure logic gets a [Hegel](https://hegel.dev/) property test (`hegeltest` dev-dependency, lib name `hegel`). The `hegel` skill (`.claude/skills/hegel/`) explains how to choose properties; where it and this section differ, this section wins.

- Name them `prop_*` and put them in the file's existing `#[cfg(test)] mod tests` (no new `tests/` files). Import `use hegel::TestCase;` and `use hegel::generators as gs;`. One property per test.
- Generators cover the whole documented domain, hostile values included (NaN, infinities, subnormals, empty, extreme sizes). For a property that holds on a subset, build subset members directly and keep a whole-domain "does not panic" property; avoid `tc.assume`/`.filter` as the main route. Bound sizes where values are materialised (`max_size`), not the value domain.
- Prefer oracles that pin the value (round-trip, exact reference, stated bound) over "does not crash".
- Never raise `test_cases` in the attribute; lower it (`test_cases = 50`) only for properties that touch the filesystem.
- Case counts: PR CI (`CI=true`) runs 100 deterministic cases per property; the nightly `property-tests` workflow runs 5,000 with a fresh seed. That nightly run is how the skill's "thousands of cases per property" is met.
- Pin a counterexample with `#[hegel::explicit_test_case(name = value)]` below `#[hegel::test]`, using the names Hegel printed; literals need a type suffix (`310_u32`, `1.0_f64`). If the attribute cannot express the value, add a plain `#[test]`. Never commit `#[hegel::reproduce_failure(...)]`: it stops replaying after a Hegel upgrade.
- Stateful logic (accounts, balances, sessions): model user actions as rules and "must never happen" statements as invariants with `#[hegel::state_machine]`.

When a property fails (locally or in the nightly issue):

1. Decide from evidence (doc comments, sibling functions, callers) whether the code or the test is wrong. A property that fails locally on untouched code is a finding, not flakiness: local runs use a random seed.
2. Code wrong: fix it and pin the shrunk counterexample as above.
3. Test wrong: fix the property and say in the commit message what the wrong assumption was.
4. Never loosen a property, add a tolerance, or narrow a generator without a comment beside it giving the reason.

Run them with `env -u CI cargo test --workspace prop_`; the deep run is `env -u CI HEGEL_TEST_CASES=5000 cargo test --workspace prop_`. Unset `CI` locally, or Hegel switches to its fixed-seed CI profile. Local runs write a failure database to `<package>/.hegel/` (git-ignored).

## Verification before considering a new package done

```bash
cargo build --workspace && cargo typecheck && cargo test -p <package-name> && cargo clippy -p <package-name> --all-targets -- -D warnings
```

## Auto-Update Instructions

After changes to files in this directory, run `/update-claude-md`.
