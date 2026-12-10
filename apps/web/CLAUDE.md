# web

## Overview

React 19 + TypeScript single-page app built with Vite, routed with React Router
(`react-router`, data-router API), styled with Tailwind CSS v4 (`@tailwindcss/vite`).
**React is this repo's default frontend library** — build new frontend work here (or in a
new bun app beside it) with React; do not reintroduce a Rust/WASM UI framework.

`bun run build` writes the static bundle to `dist/`, deployed as a Render static site
(SPA-fallback rewrite). With `apps/api`, it calls the api service directly at the
build-time `VITE_API_BASE_URL` (set from the api's public URL in `render.yaml`; see the
`render-deploys` skill). In dev, Vite proxies `/api` and `/health` to axum on :8080
(`server.proxy` in `vite.config.ts`, only when `apps/api` exists; override the target
with `API_ORIGIN`). A static-site-only project runs `generators remove-api`, which
deletes `src/components/ApiHello*` and `src/api/hello*` and takes `<ApiHello />` out of
`src/pages/Home.tsx` — keep those names and that one-line usage so it keeps working.

This is a bun project (`packageManager: bun@…` in `package.json`, committed `bun.lock`),
not a cargo workspace member: the root cargo gates (`cargo build-all`, `cargo typecheck`,
`cargo test-all`, `cargo lint-check`, `cargo lint`) run the matching `bun run <script>` here
via `xtask`, after `bun install --frozen-lockfile`. Vite, Vitest and tsc run on Node when it
is installed and on bun's Node-compatible runtime otherwise; both work.

## Commands

From the repo root:

- `cargo dev` - api (:8080) + Vite dev server (:5173) with HMR
- `cargo dev-web [-- <vite args>]` - Vite dev server alone
- `cargo build-all` - `cargo build --workspace` + `bun run build`
- `cargo start` - build everything, then api (:8080) + `cargo preview` (:4173, serves `dist/`)

From `apps/web` (requires Bun; run `bun install` once):

- `bun run dev` / `bun run build` / `bun run preview` - Vite
- `bun run typecheck` - `tsc -b`
- `bun run test` - Vitest + Testing Library in jsdom (no browser, no network); `bun run test:watch`. **Never `bun test`**: that starts Bun's built-in test runner, which does not use the Vitest config
- `bun run lint` - `oxlint --deny-warnings` + `prettier --check .`; `bun run lint:fix` fixes both

## Structure

- `index.html` - Vite entry HTML (title, favicon, `#root`)
- `src/main.tsx` - entrypoint: `createBrowserRouter(routes)` + `<RouterProvider>`, imports `index.css`
- `src/App.tsx` - layout shell (nav + `<Outlet>`)
- `src/routes.tsx` - route table: **add new pages here**
- `src/pages/` - one component per route, each with a colocated `*.test.tsx`
- `src/api/` - typed `fetch` wrappers for `apps/api` endpoints
- `src/test/` - Vitest setup (`jest-dom` matchers, cleanup) and `renderAt(path)` (whole app in a memory router)
- `src/index.css` - Tailwind v4 entry (`@import 'tailwindcss'`; sources are auto-detected)
- `vite.config.ts` - plugins (React, Tailwind), dev/preview ports + `/api` proxy, Vitest config
- `.oxlintrc.json`, `.prettierrc.json` - lint and format config

## Conventions

- Add pages in `src/pages/`, register them in `src/routes.tsx`, link them from `App.tsx`; `App.tsx` stays a pure layout shell.
- Fetch APIs through a function in `src/api/` that types the response and requests `apiUrl('/api/...')`: empty `VITE_API_BASE_URL` (local) means same-origin through the dev / preview proxy; on Render it is the api's public URL (cross-origin, allowed by the api's CORS). Mirror the Rust response struct in a TS `interface`.
- Function components + hooks, named exports. Style with Tailwind utility classes.
- Test with Testing Library queries by role/text; stub `fetch` with `vi.stubGlobal` (unstubbed automatically after each test). Use `renderAt('/path')` for routing-level tests.
- Commit `bun.lock`; add deps with `bun add <pkg>` (`-d` for build/test tooling). When bumping bun itself, update `packageManager` here and `BUN_VERSION` in `generators/src/commands/render_deploy.rs`.
- Client code is public: never put secrets in `VITE_*` env vars.

## Auto-Update Instructions

After changes to files in this directory, run `/update-claude-md`.
