# CLAUDE.md

## Overview

Rust monorepo (Cargo workspace, edition 2024) with a React frontend. Rust stable via `rust-toolchain.toml`; Bun is required for the web app (Node.js is optional — bun stands in for it when absent).

**Frontend default: React.** `apps/web` is a React 19 + TypeScript + Vite SPA (React Router, Tailwind CSS v4, Vitest). Build all new frontend/UI work in React — extend `apps/web`, or add another bun app under `apps/` modelled on it. Do not use a Rust/WASM UI framework (Dioxus, Leptos, Yew) or another JS framework (Astro, Next, Svelte) unless the user explicitly asks for one. Rust stays the language for the API, CLI, and `packages/*`.

- `apps/*` — Thin executable wrappers. Each app's entrypoint should do minimal work: parse CLI args, set up a server, or mount the UI, then delegate to a package. Apps should not contain business logic. Rust apps are workspace members; `apps/web` is a bun project (not a cargo crate).
- `packages/*` — Importable library crates containing the actual logic. Each package exposes an interface that the corresponding app depends on. There is no standard interface shape; it depends on what the module does.
- `generators/` — Code generation CLI for scaffolding project files (e.g. Render deploy configs). A workspace member like the others, so `cargo build --workspace`/`typecheck`/`lint-check`/`test` all cover it.
- `xtask/` — Dev orchestration (`cargo xtask …`); the home of every root "script" that runs more than one process.

## Commands

- `cargo dev` starts Vite (:5173) and the API (:8080) if present. `cargo start` runs production builds locally.
- `cargo build-all`, `cargo test-all`, `cargo typecheck`, and `cargo lint-check` cover Rust and React. `cargo lint` applies fixes.
- For Rust tests alone, run `cargo test --workspace`. For Vitest in `apps/web`, use `bun run test`, never `bun test`.
- Property tests (Hegel) are the `prop_*` tests: `env -u CI cargo test --workspace prop_`. Conventions and failure triage: [packages/CLAUDE.md](packages/CLAUDE.md#property-tests).

See [xtask/CLAUDE.md](xtask/CLAUDE.md) for all [Cargo aliases](.cargo/config.toml), including individual apps, preview, and Docker.

## Agent skills

Every repo skill lives in `.agents/skills/<name>/SKILL.md`. That is the shared location that Codex and other agents read. Claude Code only reads `.claude/skills`, so `.claude/skills` is a symlink to `../.agents/skills`. Put new skills in `.agents/skills`, and never make `.claude/skills` a real directory again: that would hide its skills from every other agent.

Third-party skills (currently `hegel` and `hegel-review`) are vendored by `cargo xtask skills` from the pins in `[workspace.metadata.skills]` in the root `Cargo.toml`. Never edit them by hand: bump the `rev` and re-run. Read the diff before merging, because these are instructions agents follow. See [xtask/CLAUDE.md](xtask/CLAUDE.md#vendored-agent-skills).

## Render

Read the [render-deploys skill](.agents/skills/render-deploys/SKILL.md) before any Render work. To deploy an app, follow the [generate-render-deploy skill](.agents/skills/generate-render-deploy/SKILL.md). Use the Render CLI only and verify the workspace first. Always create Blueprints with `--branch main`. Ask the user before `create`, then show the plan and ask again before `approve` because services may incur charges. Only the user may delete Blueprints or services. Never delete them or suggest delegating deletion to an agent.

## Claude API

`packages/claude-api` defaults to `claude-opus-5` with server-side fallbacks enabled (see its CLAUDE.md). Rust has no official Anthropic SDK, so it calls the REST API directly.
