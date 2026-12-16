# GitHub Workflows

## Overview

CI/CD pipeline configuration for the monorepo.

## Key Files

- `ci.yml` - Continuous integration workflow. Each job sets up Rust + Bun (`oven-sh/setup-bun`, version read from `packageManager` in `apps/web/package.json`) and runs one cargo gate, each of which covers both the Rust workspace and the React app in `apps/web` (xtask runs `bun install --frozen-lockfile` first): `build` (`cargo xtask build` = `cargo build --workspace` + `vite build`), `typecheck` (`cargo typecheck` = `cargo check` + `tsc -b`), `test` (`cargo test-all` = `cargo test --workspace` + Vitest), `lint` (`cargo lint-check` = clippy `-D warnings` + `rustfmt --check` + oxlint + `prettier --check`). Keep `packageManager` in step with `BUN_VERSION` in `generators/src/commands/render_deploy.rs` (what Render static sites build with).
- `audit.yml` - Nightly (07:00 UTC, plus manual `workflow_dispatch`) `cargo audit` of `Cargo.lock` against RustSec. On failure it opens a `cargo-audit`-labelled issue assigned to the repo owner (or comments on the existing open one), which is how the report reaches the maintainer's email. Close the issue once the advisories are fixed so the next failure opens a fresh one.

## Conventions

- Pin every third-party action to a full commit SHA with the version as a trailing comment (`uses: owner/repo@<sha> # v1.2.3`), never a tag or branch: tags and branches are mutable, so a compromised upstream can swap the code under them. Resolve a tag's SHA with `gh api repos/<owner>/<repo>/commits/<tag> --jq .sha`. `../dependabot.yml` keeps the pins current with a monthly grouped PR (7-day release cooldown) (and does the same for Cargo dependencies and `apps/web`'s bun dependencies).

## Auto-Update Instructions

After changes to files in this directory, run `/update-claude-md`.
