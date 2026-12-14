# CLAUDE.md

## Overview

Rust monorepo (Cargo workspace, edition 2024) with a React frontend. Rust stable via `rust-toolchain.toml`; Bun is required for the web app (Node.js is optional — bun stands in for it when absent).

**Frontend default: React.** `apps/web` is a React 19 + TypeScript + Vite SPA (React Router, Tailwind CSS v4, Vitest). Build all new frontend/UI work in React — extend `apps/web`, or add another bun app under `apps/` modelled on it. Do not use a Rust/WASM UI framework (Dioxus, Leptos, Yew) or another JS framework (Astro, Next, Svelte) unless the user explicitly asks for one. Rust stays the language for the API, CLI, and `packages/*`.

- `apps/*` — Thin executable wrappers. Each app's entrypoint should do minimal work: parse CLI args, set up a server, or mount the UI, then delegate to a package. Apps should not contain business logic. Rust apps are workspace members; `apps/web` is a bun project (not a cargo crate).
- `packages/*` — Importable library crates containing the actual logic. Each package exposes an interface that the corresponding app depends on. There is no standard interface shape; it depends on what the module does.
- `generators/` — Code generation CLI for scaffolding project files (e.g. Render deploy configs). A workspace member like the others, so `cargo build --workspace`/`typecheck`/`lint-check`/`test` all cover it.
- `xtask/` — Dev orchestration (`cargo xtask …`); the home of every root "script" that runs more than one process.

Cargo builds every workspace member in dependency order and refuses to build with a missing member, so there is no per-package script to forget. The cargo gates below are `xtask` commands that run the Rust workspace step **and** the matching `bun run <script>` in `apps/web` (after `bun install --frozen-lockfile`, a millisecond no-op when up to date), so they cover the React app too.

## Commands

Aliases are defined in `.cargo/config.toml`; see `xtask/CLAUDE.md` for what each spawns.

- `cargo build-all` - Build all packages and apps (`cargo build --workspace` + `bun run build` → `apps/web/dist`)
- `cargo dev` - Start api (:8080) and the Vite dev server with HMR (:5173) together (just the Vite dev server in a static-site-only project, which has no `apps/api`)
- `cargo dev-api` - Run the API server alone (auto-reload if `cargo-watch` is installed)
- `cargo dev-cli -- <args>` - Run the CLI app
- `cargo dev-web` - Run the Vite dev server alone
- `cargo docker-build-api` - Build the API Docker image (from the working tree)
- `cargo docker-start-api` - Run the API Docker image on port 8080
- `cargo start` - Build everything, then run the full stack from prod builds: api (:8080) + web via `cargo preview` (:4173, serves `apps/web/dist` and proxies `/api` to the api, so the bundle calls it same-origin). Without `apps/api`, just the preview
- `cargo test-all` - Run every test (`cargo test --workspace` + Vitest); `cargo test --workspace` for Rust only
- `cargo lint` - Lint and fix (clippy `--fix` + rustfmt + oxlint `--fix` + prettier `--write`)
- `cargo lint-check` - Lint check only (clippy `-D warnings` + `rustfmt --check` + oxlint + `prettier --check`)
- `cargo typecheck` - Typecheck everything (`cargo check --workspace --all-targets` + `tsc -b`)
- `cd apps/web && bun run <script>` - Run a web script directly (`dev`, `build`, `test`, `typecheck`, `lint`). Always `bun run test`, never `bun test` (that is Bun's own test runner, not Vitest)
- `cargo fmt --all` - Format code
- `cargo clean` - Remove target dir

## Render

- Use the **Render CLI** (`render`, authenticated by `RENDER_API_KEY`), not a Render MCP server. Pass `--output json --confirm` to every command so it runs non-interactively.
- Workspace: check that `render workspace current --output json` reports id `tea-cspvkb8gph6c73ft0hd0`; if not, run `render workspace set tea-cspvkb8gph6c73ft0hd0` before anything else.
- Useful commands: `render blueprints validate render.yaml` (check a blueprint locally), `render ea blueprints create --branch main` (uses the `origin` remote; always pass `--branch main`, since without it the Blueprint tracks the current branch and auto-syncs every later push to it) / `plan <exs-id>` / `approve <exs-id>` (blueprints are read from the pushed branch, so get `render.yaml` onto `main` first; review the plan before approving), `render services`, `render deploys list <srv-id>`, `render logs --resources <srv-id> --type build`.
- **Blueprint creation**: the coding agent creates and syncs the Blueprint itself with the CLI, with no dashboard step — see "Creating the Blueprint (CLI)" in the `render-deploys` skill (or run `/generate-render-deploy`). Approving creates billable services, so ask the user before running `create` and before `approve`. Deleting Blueprints or services is for the user only: never do it, and never tell the user to have an agent do it.
- **Service naming**: when adding a new service to `render.yaml`, name it `<repository-name>-<app-name>` (the generator takes the repository name from the `origin` remote) (e.g. `rust-ai-toolbench-api` for `apps/api` in this repo). Render appends its own random suffix to the `.onrender.com` subdomain — do not try to include or control the suffix in `render.yaml`. Generic names like `api` produce unrecognizable domains like `api-mvqh.onrender.com`.

### Deploy concepts

- Deploy concepts (the two project shapes, static site vs web service decision, blueprint patterns, wiring the site to its api, toolchain requirements, build order) live in the `render-deploys` skill.
- **Two first-class shapes**: (1) **static site only** — free; run `cargo run -p generators -- remove-api` to drop `apps/api` and the web app's api demo, then deploy one static site; (2) **static site + api** — the hybrid pattern below. Prefer (1) when nothing needs a server at request time.
- **Static-site-first**: frontend apps deploy as Render static sites by default (free, CDN-served). `apps/api` is API-only — it does NOT serve `apps/web`; in production the static site calls the api service directly at its public URL (`VITE_API_BASE_URL`, filled in by a `fromService` reference in `render.yaml`), and the api allows the site's origin via CORS (`ALLOWED_ORIGIN`) — the hybrid pattern.

## Claude API

`packages/claude-api` defaults to `claude-opus-5` with server-side fallbacks enabled (see its CLAUDE.md). Rust has no official Anthropic SDK, so it calls the REST API directly.
