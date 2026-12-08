# apps/

Thin executable wrappers. Each app's entrypoint parses CLI args, sets up a server, or mounts a UI, then delegates to a package in `packages/`. Apps must not contain business logic.

Two kinds of app live here:

- **Rust apps** (`api`, `cli`) — cargo workspace members.
- **Frontend apps** (`web`) — bun projects using **React** (React 19 + TypeScript + Vite, React Router, Tailwind v4, Vitest). React is the default frontend library: new UIs are built in React, never in a Rust/WASM framework (Dioxus, Leptos, Yew) or another JS framework unless the user explicitly asks.

## Required shape for every Rust app

Every crate under `apps/` MUST:

1. Be listed in the root `Cargo.toml` `[workspace] members` — cargo refuses to build a workspace with a missing member, so unlike `bun --filter` nothing can be silently skipped. `cargo build --workspace`, `cargo typecheck`, `cargo test --workspace`, and `cargo lint-check` therefore cover every app automatically.
2. Use `[lints] workspace = true` so clippy pedantic + `-D warnings` apply uniformly.
3. Inherit `version`, `edition`, `license`, `rust-version`, `repository` from `[workspace.package]` and take dependencies via `dep.workspace = true`.
4. Have a `CLAUDE.md` describing its purpose, commands, and dependencies.

Binary crates that need testable logic should split it into a library target (see `generators/`, `xtask/`) or a module with unit tests (see `apps/api/src/app.rs`).

## Required shape for a frontend app

`apps/web` is the template — extend it rather than adding a second frontend when possible. A new frontend app MUST:

1. NOT be added to the cargo workspace; it is a bun project with a committed `bun.lock` and `packageManager` pinned like `apps/web/package.json`.
2. Provide the `package.json` scripts `dev`, `build` (output in `dist/`), `typecheck`, `test`, `lint`, and `lint:fix`, copied from `apps/web/package.json`.
3. Be wired into `xtask` (see `xtask/src/web.rs` and `main.rs`) so the root cargo gates cover it, and into CI.
4. Fetch the API by relative path (`/api/...`) and proxy it in dev (`server.proxy` in `vite.config.ts`).
5. Have a `CLAUDE.md` describing its purpose, commands, and structure.

## Verification before considering a new app done

From the repo root, all of these must pass:

```bash
# Rust app
cargo build --workspace && cargo typecheck && cargo test -p <app-name> && cargo clippy -p <app-name> --all-targets -- -D warnings

# Frontend app (from apps/<app-name>)
bun install --frozen-lockfile && bun run typecheck && bun run test && bun run lint && bun run build
```

## Auto-Update Instructions

After changes to files in this directory, run `/update-claude-md`.
