# xtask

## Overview

Dev orchestration binary invoked as `cargo xtask <task>` (alias in `.cargo/config.toml`). Pure cargo tasks are cargo aliases; anything that spawns several processes (dev servers, docker, the preview proxy) lives here. Library modules (`web`, `preview`, `process`, `skills`) hold the testable pieces; `main.rs` is the clap CLI. The React app in `apps/web` is a bun project, not a workspace member, so every gate here also runs the matching `bun run <script>` in `apps/web`.

## Aliases → what they run

| Alias                     | Runs                                                                 |
| ------------------------- | -------------------------------------------------------------------- |
| `cargo build-all`         | `cargo build --workspace` then `bun run build` in `apps/web` (static site lands in `apps/web/dist`) |
| `cargo dev`               | api (`cargo watch -x 'run -p api'` if installed, else `cargo run`) + `bun run dev` (Vite on :5173); just `bun run dev` without `apps/api` |
| `cargo dev-api`           | api only (errors without `apps/api`)                                 |
| `cargo dev-web [-- args]` | `bun run dev args` only                                              |
| `cargo dev-cli [-- args]` | `cargo run -p cli -- args`                                           |
| `cargo start`             | `build-all`, then release api (:8080) + `preview` (:4173) together; just `preview` without `apps/api` |
| `cargo preview`           | serves `apps/web/dist` with SPA fallback, proxies `/api` + `/health` to :8080 (a local build calls the api same-origin) |
| `cargo docker-build-api`  | `docker buildx build --platform linux/amd64 --load -t rust-ai-toolbench-api -f apps/api/Dockerfile .` (Render runs only linux/amd64; `buildx` so a missing plugin errors instead of falling back to the legacy builder) |
| `cargo docker-start-api`  | `docker run --rm --init --platform linux/amd64 -p 8080:80 rust-ai-toolbench-api` |
| `cargo lint-check`        | `cargo clippy --workspace --all-targets -- -D warnings` + `cargo fmt --all -- --check` + `bun run lint` |
| `cargo lint`              | `cargo clippy … --fix` + `cargo fmt --all` + `bun run lint:fix`       |
| `cargo typecheck`         | `cargo check --workspace --all-targets` + `bun run typecheck`         |
| `cargo test-all`          | `cargo test --workspace` + `bun run test` (Vitest)                    |
| `cargo xtask skills`      | vendors the agent skills pinned in `[workspace.metadata.skills]` (root `Cargo.toml`) into `.claude/skills/<name>` |

Concurrent tasks forward Ctrl-C to every child and stop all of them if one exits.

The api is optional: a static-site-only project removes `apps/api` (`generators remove-api`). `xtask::api::present` checks for `apps/api/Cargo.toml`; `dev` and `start` skip the api without it, and `dev-api` / `docker-*-api` fail with an explanation.

## Web app (bun) wiring

`xtask::web` checks `bun` is on PATH (failing with an install hint otherwise) and builds the argument lists. Every web step goes through `bun_script` in `main.rs`: `bun install --frozen-lockfile` (a ~10 ms no-op when `node_modules` is current; fails if `package.json` changed without updating `bun.lock`), then `bun run <script> [args]`. Scripts always go through `bun run` — `bun test` would start Bun's own test runner instead of Vitest. `dev`/`dev-web` run the install to completion before starting the long-lived Vite server.

## Vendored agent skills

`xtask::skills` reads the pins through `cargo metadata`. It validates every entry and refuses anything that could escape `.claude/skills`, be read by git as an option, or is not an exact `https://github.com/<owner>/<repo>` commit. It fetches each pin into a scratch directory under `target/`, refuses symlinks and submodules, and stages all of them before replacing any skill directory. Skills not in the manifest are left alone. To bump a skill, change its `rev` (every entry from that repo), run `cargo xtask skills`, and read the diff before committing. Design and limits: [docs/skills-vendoring-handoff.md](../docs/skills-vendoring-handoff.md).

## Commands

- `cargo test -p xtask` - unit tests (including `prop_*` property tests for the preview proxy) + the preview-server integration test
- `cargo clippy -p xtask --all-targets -- -D warnings` - Lint

Dev-dependencies: `hegeltest` (lib `hegel`, property tests). `serde_json` and `tempfile` are normal dependencies (used by `skills`).

## Auto-Update Instructions

After changes to files in this directory, run `/update-claude-md`.
