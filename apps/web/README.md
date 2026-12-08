# web

Minimal React single-page app: React 19 + TypeScript + Vite, React Router, and
Tailwind CSS v4. Deployed in production as a Render static site from `dist/`
(`bun run build`), with an `/api/*` rewrite proxying to `apps/api` (see the
`render-deploys` skill); in dev, the Vite proxy forwards `/api` and `/health`
to axum on :8080.

## Commands

From the repo root:

- `cargo dev` — start axum (:8080) and the Vite dev server with HMR (:5173) together
- `cargo dev-web` — Vite dev server alone
- `cargo start` — build everything, then run api (:8080) + this app via `cargo preview` (:4173)
- `cargo test-all` / `cargo typecheck` / `cargo lint-check` — Rust and web gates together

From `apps/web`:

- `bun run dev` — Vite dev server
- `bun run test` — Vitest (not `bun test`, which is Bun's own test runner)
- `bun run typecheck` — `tsc -b`
- `bun run lint` — oxlint + Prettier check (`bun run lint:fix` to fix)
- `bun run build` — production bundle in `dist/`

No env setup is needed for `cargo dev` or `cargo start`: the api defaults to
:8080, the port the Vite proxy targets (`cargo preview` proxies the same
paths, mirroring the static site's prod `/api/*` rewrite). If you run the api
on a different `PORT`, start the web app with `API_ORIGIN=http://localhost:<PORT>`.

## Structure

- `src/main.tsx` — entrypoint: mounts the router
- `src/App.tsx` — layout shell (nav + `<Outlet>`)
- `src/routes.tsx` — route table: **add new pages here**
- `src/pages/` — one component per route (tests colocated)
- `src/api/` — typed fetch helpers for `apps/api`
- `src/index.css` — Tailwind v4 entry

## Extending

- New page: add `src/pages/Foo.tsx` (+ `Foo.test.tsx`), add
  `{ path: 'foo', element: <Foo /> }` to the children in `src/routes.tsx`,
  and link it from `App.tsx`.
- New API call: add a typed function in `src/api/` that fetches a relative
  path (`/api/...`) — rewritten to the api service in prod, proxied in dev.
  If you add API routes outside `/api`, add them to the `proxy` in
  `vite.config.ts`, to `xtask/src/preview.rs`, and to the rewrites in
  `render.yaml`.
- Packages: `bun add <pkg>` (`-d` for dev tooling); commit `bun.lock`.
