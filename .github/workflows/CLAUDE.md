# GitHub Workflows

## Overview

CI/CD pipeline configuration for the monorepo.

## Key Files

- `ci.yml` - Continuous integration workflow. Each job sets up Rust + Bun (`oven-sh/setup-bun`, version read from `packageManager` in `apps/web/package.json`) and runs one cargo gate, each of which covers both the Rust workspace and the React app in `apps/web` (xtask runs `bun install --frozen-lockfile` first): `build` (`cargo xtask build` = `cargo build --workspace` + `vite build`), `typecheck` (`cargo typecheck` = `cargo check` + `tsc -b`), `test` (`cargo test-all` = `cargo test --workspace` + Vitest), `lint` (`cargo lint-check` = clippy `-D warnings` + `rustfmt --check` + oxlint + `prettier --check`). Keep `packageManager` in step with `BUN_VERSION` in `generators/src/commands/render_deploy.rs` (what Render static sites build with).
- `audit.yml` - Nightly (07:00 UTC, plus manual `workflow_dispatch`) `cargo audit` of `Cargo.lock` against RustSec. On failure it opens a `cargo-audit`-labelled issue assigned to the repo owner (or comments on the existing open one), which is how the report reaches the maintainer's email. Close the issue once the advisories are fixed so the next failure opens a fresh one.
- `property-tests.yml` - Nightly (07:30 UTC, plus manual `workflow_dispatch`) run of the Hegel property tests: plain `cargo test --workspace prop_` (no Bun) with `HEGEL_DERANDOMIZE=false` and `HEGEL_TEST_CASES=5000`, so each run tries a fresh seed (PR CI runs the same tests with a fixed seed and 100 cases). On any failure, including a compile error or the test step's 8-minute timeout (the job's own 10-minute limit would cancel it without a report), it opens a `property-tests`-labelled issue assigned to the repo owner (or comments on the open one) with the last 60 KB of output, which holds the shrunk counterexample. Triage it with the rule in `packages/CLAUDE.md` ("Property tests"), then close the issue.

## Conventions

- Pin every third-party action to a full commit SHA with the version as a trailing comment (`uses: owner/repo@<sha> # v1.2.3`), never a tag or branch: tags and branches are mutable, so a compromised upstream can swap the code under them. Resolve a tag's SHA with `gh api repos/<owner>/<repo>/commits/<tag> --jq .sha`. `../dependabot.yml` keeps the pins current with a monthly grouped PR (7-day release cooldown) (and does the same for Cargo dependencies and `apps/web`'s bun dependencies). `hegeltest` is kept out of the Cargo group in a `hegel` group of its own: it is `0.x`, so a "minor" bump can break its API, and the property tests should judge that bump alone.

## Auto-Update Instructions

After changes to files in this directory, run `/update-claude-md`.
