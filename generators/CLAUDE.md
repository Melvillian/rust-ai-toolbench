# Generators

## Overview

Code generation tool for scaffolding project files (e.g., Render deploy configs). Built with clap. The pure pieces (content builders, `render.yaml` append logic) live in the library (`src/lib.rs` → `src/commands/`) so they are unit-testable; `src/main.rs` is the thin CLI.

## Commands

- `cargo run -p generators -- render-deploy <app> [--static [--api <app>]] [--web <app>]` - Add a Render service entry (builds on demand)
- `cargo run -p generators -- remove-api` - Make the project a static site only (deletes `apps/api` and the web app's api demo)
- `cargo test -p generators` - Unit, property (`prop_*`) and end-to-end tests (temp dirs, no side effects)
- `cargo clippy -p generators --all-targets -- -D warnings` - Lint

## Conventions

- **Render service naming**: the `render-deploy` command names services `<repository-name>-<app-name>` (e.g. `rust-ai-toolbench-api`), not the bare app name. The repository name is the last path segment of the `origin` remote URL (`repo_name` / `repo_name_from_url`), falling back to the basename of the directory the generator is run from only when there is no remote — the directory name is wrong in worktrees and renamed clones. Render appends its own random suffix to the `.onrender.com` subdomain, so bare names like `api` yield unrecognizable domains like `api-mvqh.onrender.com`. See `service_name_for` in `src/commands/render_deploy.rs`.
- Static-site entries are for bun frontend apps (React + Vite by default): they set the `BUN_VERSION` env var (from the `BUN_VERSION` const — keep it in step with `packageManager` in `apps/web/package.json`), run `bun install --frozen-lockfile && bun run build` in `apps/<app>` (falling back to `npx --yes bun@$BUN_VERSION` if Render's environment has no bun), and publish `apps/<app>/dist` (see the `render-deploys` skill).
- `--api <app>` (static) / `--web <app>` (docker) wire a static site and its api to each other with `fromService` `envVarKey: RENDER_EXTERNAL_URL` references (`VITE_API_BASE_URL` / `ALLOWED_ORIGIN`); with `--api`, the build command fails early if `VITE_API_BASE_URL` is empty. Sibling apps must exist under `apps/`. `--static` without `--api` warns while `apps/api` exists.
- Service names are written quoted (`name: "repo-api"`, also in `fromService`) so YAML never reads one like `1e-5` as a number. An existing Dockerfile is never overwritten; an existing service entry (matched by its own 4-space-indented `name:` line, quoted or bare as earlier versions wrote it) is skipped.
- `remove-api` (`src/commands/remove_api.rs`) is the supported way to go static-only. It edits files by name (`WEB_API_FILES`, `HOME_PAGE`, the `"apps/api"` workspace member line): if you rename the web app's api demo, update it. It is idempotent, and CI's `static-only` job runs it and then every gate.
- The printed "next steps" are for the coding agent, which carries them out itself (including creating the Blueprint with the Render CLI); never point users at the Render dashboard.

## Dependencies

- **clap** - CLI argument parsing
- **anyhow** - error context in the binary
- Dev: **tempfile**, **serde_yaml** (parses generated entries in property tests), **hegeltest** (lib `hegel`)

## Auto-Update Instructions

After changes to files in this directory, run `/update-claude-md`.
