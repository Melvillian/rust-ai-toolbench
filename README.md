# A Toolbench of Rust Apps & Packages To Start Off Your Web Services

This is a template for a Cargo-workspace monorepo that uses best practices for building Rust web services, with a [React](https://react.dev/) web frontend (TypeScript + Vite). It is the Rust counterpart of [typescript-ai-toolbench](https://github.com/Melvillian/typescript-ai-toolbench) and keeps the same shape: thin `apps/*`, logic in `packages/*`, a `generators/` scaffolder, one-command dev and prod flows, and Render deploy conventions.

## Setup

> **Using Claude Code?** Just run `/setup` — it checks all prerequisites, builds everything, and verifies your environment. No manual steps needed.

### Manual setup

Requires **Rust stable** (installed via [rustup](https://rustup.rs); `rust-toolchain.toml` pins the channel and components) and **[Bun](https://bun.com)** (for the React web app; Node.js is optional):

```bash
cargo build-all   # cargo build --workspace, then bun install + bun run build in apps/web
```

The cargo commands install the web app's dependencies (`bun install --frozen-lockfile`) automatically. See the [Environment variables](#environment-variables) section below for optional configuration.

## Features

- Cargo workspace with shared dependency versions and shared lints (clippy pedantic, `-D warnings`)
- Rust 2024 edition
- React 19 + TypeScript SPA (`apps/web`) built with Vite, with React Router and Tailwind CSS v4, deployed as a Render static site. **React is the default frontend library for this template.**
- Two first-class deploy shapes: a **static site only** (free on Render — `cargo run -p generators -- remove-api` drops the api) or a **static site + api**. Your coding agent (Claude Code, Codex, …) deploys either end to end with the `generate-render-deploy` skill (`/generate-render-deploy web` in Claude Code), creating the Render Blueprint from the CLI
- Single-command dev (`cargo dev`) and prod-build (`cargo start`) full-stack flows
- axum for the API server, tested without sockets via `tower::ServiceExt::oneshot`
- clap CLI
- Thin `reqwest` clients for the Anthropic Messages API and OpenAI chat completions, tested with `wiremock`
- rustfmt + clippy for Rust, Prettier + oxlint for TypeScript, VSCode format-on-save
- `cargo test-all` runs every test — `cargo test --workspace` plus Vitest + Testing Library for the React app (no network, no browser)
- GitHub Actions CI (build, typecheck, test, lint)
- `cargo xtask` for multi-process tasks; cargo aliases for everything else

## Commands

| Command                    | Description                                                                 |
| -------------------------- | --------------------------------------------------------------------------- |
| `cargo build-all`          | Build all packages and apps (+ `vite build` for the web app)                |
| `cargo dev`                | Start api (:8080) and the Vite dev server (:5173) together                  |
| `cargo dev-api`            | Run the API server (auto-reload with `cargo-watch` if installed)            |
| `cargo dev-cli -- <args>`  | Run the CLI app                                                             |
| `cargo dev-web`            | Run the Vite dev server                                                     |
| `cargo docker-build-api`   | Build the API Docker image                                                  |
| `cargo docker-start-api`   | Run the API Docker image on port 8080                                       |
| `cargo start`              | Build everything, then run the full stack: api (:8080) + web preview (:4173) |
| `cargo test-all`           | Run all tests (Rust + web)                                                  |
| `cargo test --workspace`   | Run Rust tests only                                                         |
| `cargo lint`               | Lint and fix (clippy + rustfmt + oxlint + Prettier)                         |
| `cargo lint-check`         | Lint check only                                                             |
| `cargo typecheck`          | Type check everything (`cargo check` + `tsc`)                               |
| `cargo fmt --all`          | Format code                                                                 |
| `cargo clean`              | Remove the target directory                                                 |

`cargo start` is the go-to full-stack command: it builds everything, then runs
the api (:8080) and the web app via `cargo preview` (:4173). The preview server
serves the production bundle from `apps/web/dist` and proxies `/api` to
the api, so the bundle calls it same-origin. In production the Render static
site calls the api service directly instead, at the URL baked in from
`VITE_API_BASE_URL` (see the `render-deploys` skill). In a static-site-only
project (no `apps/api`), `cargo dev` and `cargo start` run just the web app.

To run the full stack with the api in Docker instead (deploy parity), use two
terminals: `cargo docker-build-api && cargo docker-start-api` in one, then
`cargo preview` in the other — the preview proxy targets :8080, which the
Docker container publishes.

## Layout

```
apps/api               axum JSON API           packages/common-lib        formatters, math, env utils
apps/cli               clap CLI                packages/claude-api        Anthropic Messages API client
apps/web               React SPA (bun + Vite)  packages/openai-summarizer OpenAI summarizer
generators/            render-deploy scaffold  xtask/                     dev orchestration
```

## Environment variables

- `PORT` — API listen port; defaults to 8080 locally (no `.env` needed), and the Docker image sets 80 for production. Optionally override via `apps/api/.env` (see `apps/api/.env.example`)
- `OPENAI_API_KEY` — Required for OpenAI-powered features (used by `openai-summarizer` / `cli summarize`)
- `ANTHROPIC_API_KEY` — Required for `claude-api` calls
- `RENDER_API_KEY` — Optional, only needed for Render deployments
