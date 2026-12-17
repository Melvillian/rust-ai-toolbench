---
name: render-deploys
description: Render deploy concepts — the template's two shapes (a static site only, free; or a static site + api), deciding static site vs web service, the static-site (React/Vite via bun) and Docker (Rust) blueprint patterns, wiring a static site to its api, creating and syncing the Blueprint with the Render CLI, toolchain requirements, and workspace build order. Use when adding or editing render.yaml, deploying a new app to Render, creating a Blueprint, removing the api for a static-only project, running the render-deploy generator, debugging a Render build, or reproducing a Render build locally.
---

# Render deploy concepts

## Before running Render commands

Use the Render CLI with `RENDER_API_KEY`. Pass `--output json --confirm` to every command.
First run `render workspace current --output json --confirm`. If the workspace ID
differs from `tea-cspvkb8gph6c73ft0hd0`, run
`render workspace set tea-cspvkb8gph6c73ft0hd0 --output json --confirm` before proceeding.

## The template's two shapes

Both are first class: pick one per project, then deploy it end to end with the
CLI (see "Creating the Blueprint (CLI)").

1. **Static site only — free.** One Render static site, no server. For any
   app that needs no server at request time (see the decision below). Make the
   repo static-only first, then generate one entry:

   ```
   cargo run -p generators -- remove-api
   cargo run -p generators -- render-deploy web --static
   ```

   `remove-api` deletes `apps/api`, removes it from the workspace, and removes
   the web app's api demo (`src/components/ApiHello.tsx`, `src/api/hello.ts`).
   `cargo dev`, `cargo start` and the Vite config notice the missing api by
   themselves. CI runs every gate on this shape too (the `static-only` job).
2. **Static site + api (hybrid).** The static site plus the `apps/api` Docker
   web service ($7+/mo on starter; `plan: free` exists but sleeps when idle).
   Generate both entries, each naming its sibling:

   ```
   cargo run -p generators -- render-deploy api --web web
   cargo run -p generators -- render-deploy web --static --api api
   ```

## Decision: static site vs web service

**Default every frontend app to a static site** (`runtime: static`). It has no
fixed compute cost (a Docker web service costs $7+/mo on starter) and serves
from Render's CDN. Only use a **web service** for apps that genuinely need a
server at request time.

An app requires a web service if ANY of these hold — check the frontend and
every sibling app, not the framework:

1. **SSR / server-rendered framework.** A React app rendered on the server
   (Next.js, React Router framework mode with SSR, etc.). The template's
   client-only Vite SPA is fine.
2. **Secrets needed at request time.** Static builds may use build-time env
   vars (`VITE_*`), but their values are baked into the public JS bundle —
   anything secret disqualifies pure-static.
3. **Server-only behavior.** Websockets, background jobs, request-time auth,
   file uploads, redirects computed per-request.
4. **It IS the server.** An app like `apps/api` that implements `/api/*`
   routes is a web service by definition.

**A frontend that calls a same-repo API is still a static site** — that's the
**hybrid pattern** (shape 2): `apps/web` deploys as a static site that calls
the `apps/api` web service directly (see "Wiring the static site to its api").
You pay only for the API. Static XOR web service is a false choice.

**Do not judge by the mere existence of a server app.** A server whose only
routes are static-file serving, an SPA fallback, and health/info endpoints
exists solely to host the SPA — delete it and go pure-static. Enumerate the
routes; ignore the framework. Conversely, if a derived repo's frontend doesn't
call `/api/*`, run `remove-api` and deploy shape 1.

## Generating the config

Both entry types go through the generator (see the `generate-render-deploy` skill):

- **Static site** (`--static`): appends a `runtime: static` entry to
  `render.yaml` (no Dockerfile) with an SPA fallback rewrite. `--api <app>`
  adds the `VITE_API_BASE_URL` wiring below. Without `--api`, it warns if
  `apps/api` still exists (pass `--api`, or run `remove-api`).
- **Web service** (default): writes `apps/<app>/Dockerfile` (unless one
  already exists, which is left unchanged) and appends an `env: docker` entry.
  `--web <app>` adds the `ALLOWED_ORIGIN` wiring below.
- Services are named `<repo>-<app>`, where `<repo>` comes from the `origin`
  remote URL (the folder name is only a fallback, and is wrong in worktrees).

Static-site notes:

- Frontend apps are bun projects (React + Vite by default). The build runs
  in Render's **native environment**. Render adds Bun to it only when
  `BUN_VERSION` is set or a `bun.lock` sits at the service root (ours is in
  `apps/<app>`), and does not document Bun for static sites, so the
  generated entry sets `BUN_VERSION` and its `buildCommand` uses `bun` when
  present, else the same version via `npx --yes bun@$BUN_VERSION` (Node is
  always present). It then runs `bun install --frozen-lockfile && bun run
  build`; Vite writes the bundle to `apps/<app>/dist`, the
  `staticPublishPath`. No Rust toolchain is installed for static sites.
- Keep `BUN_VERSION` (generator const) in step with `packageManager` in
  `apps/web/package.json`.
- Local parity: `cargo build-all` runs the same `bun install
  --frozen-lockfile` + `bun run build`; `cargo preview` serves
  `apps/web/dist` with the same SPA fallback, and proxies `/api` to the api
  (a local build has no `VITE_API_BASE_URL`, so it calls the api same-origin).
- Static sites cannot use `startCommand`/`dockerCommand`; static-only fields
  are `staticPublishPath`, `routes`, and `headers`. Routes match in order, so
  any rewrite you add must precede the `/*` SPA fallback.
- Render prefixes subdomain slugs that start with a digit (e.g. `2026-...` →
  `two026-...`); use a custom domain if the slug matters.

## Wiring the static site to its api

(Shape 2 only.) The two services live on different `onrender.com` subdomains,
which Render assigns when it creates them: they can't be set in `render.yaml`,
and Render adds a random suffix and may shorten the name. So nothing can
hard-code the api's URL. Instead, `render.yaml` references it, and Render
fills it in on every Blueprint sync, before the static site's first build:

```yaml
# static site: the api's public URL, baked into the bundle at build time
envVars:
  - key: VITE_API_BASE_URL
    fromService: { type: web, name: <repo>-api, envVarKey: RENDER_EXTERNAL_URL }
# api: the static site's public URL, the only browser origin CORS allows
envVars:
  - key: ALLOWED_ORIGIN
    fromService: { type: web, name: <repo>-web, envVarKey: RENDER_EXTERNAL_URL }
```

- `apps/web` calls `apiUrl('/api/...')` (`src/api/hello.ts`), which prefixes
  `import.meta.env.VITE_API_BASE_URL` (Vite only exposes `VITE_` vars). Unset
  (local dev) → same-origin `/api/...` through the Vite / preview proxy.
- `apps/api` allows the origins in `ALLOWED_ORIGIN` (comma-separated, no
  wildcard) with a `tower-http` `CorsLayer`. Unset → no CORS (same-origin only).
- The generated build command starts with a guard that fails the build if
  `VITE_API_BASE_URL` is empty, so an unresolved reference fails loudly instead
  of shipping a bundle that calls the wrong origin.
- Build order between the two services doesn't matter: the URL exists from the
  moment the service is created, and the web build only bakes in the string.
- Trade-offs: requests are cross-origin (some send a preflight), and
  `onrender.com` subdomains are separate sites, so cookie auth across the two
  won't work (use bearer tokens, or custom domains on one parent domain). The
  URL is baked in at build time; a Blueprint sync updates the reference and
  rebuilds.

What does **not** work (don't try these):

- A static-site `routes` rewrite to the api: its `destination` must be a
  literal URL, Blueprints don't interpolate values into it, and the api's URL
  isn't known before the first sync, so it always needs a second push.
- `fromService` with `property: host` / `port` / `hostport`: those are
  private-network hostnames a browser can't reach.
- Predicting the api's `onrender.com` subdomain from its service name.

With a custom domain on each service (`domains:` in `render.yaml`), the URLs
are known in advance; that's the right setup for a production app with its own
domain.

## Creating the Blueprint (CLI)

The coding agent creates and syncs the Blueprint itself with the Render CLI
(v2.40+), for either shape. There is no dashboard step; the user's part is to
give the go-ahead before `create` and before `approve`. The Blueprint commands are early access, so they live under
`render ea blueprints` (`create`, `plan`, `approve`, `update`);
`render blueprints` only has `validate`.

1. `render blueprints validate render.yaml --output json --confirm` — fix any errors.
2. Commit and get `render.yaml` onto `main`: Render reads the pushed branch,
   not the working tree, and the Blueprint tracks `main`.
3. Tell the user you're about to create the Blueprint and wait for their
   go-ahead. Then `render ea blueprints create --branch main --output json
   --confirm` — always pass `--branch main`: without it the CLI uses the
   **current branch**, and a Blueprint on a feature branch would deploy every
   push to that branch (`render ea blueprints update <exs-id> --branch main`
   fixes one created on the wrong branch). It uses the `origin` remote, and it
   plans the first sync but does not apply it. Check the planned actions in
   the output. The
   Blueprint is named after the repo (`--name` to choose); names must be
   unique in the workspace, and a clash only shows up at `approve` (409
   "Blueprint name … is already in use"). If the repo already has a Blueprint
   (e.g. for another branch), pass `--name`, or fix it afterwards with
   `render ea blueprints update <exs-id> --name <new-name>` and approve again.
4. Show the user the planned actions (the services it will create; web
   services are billable) and wait for their go-ahead. Then
   `render ea blueprints approve <exs-id> --output json --confirm` — starts the
   sync. It fails if the services would exceed the workspace's service limit
   (`render blueprints validate` reports this too): tell the user, who decides
   what to remove. If the plan needs values for `sync: false` env vars, the CLI writes
   them as empty strings to `~/.render/state/manual-env-vars/<exs-id>.json`;
   ask the user for each secret, fill them in, then approve.
5. `render services --output json --confirm` shows the new services and their URLs;
   `render deploys list <srv-id> --output json --confirm` shows build status, and
   `render logs --resources <srv-id> --type build --output json --confirm` the build log.
   When everything is live, curl it (the site's `/`, and the api's `/health`
   for shape 2) and report the URLs to the user.

After the first approval, auto-sync applies every push to the Blueprint's
branch. To check a change before pushing it live, `render ea blueprints plan
<exs-id> --output json --confirm` plans a sync without applying it.

Deleting a Blueprint or a service is never part of this flow: only the user
does that.

## Web service (Docker) concepts

- **Docker vs native runtime:** web services use `env: docker`, so build and
  run come from the **Dockerfile** (`RUN`/`CMD`) — NOT `render.yaml`
  `buildCommand`/`startCommand` (those are native-runtime only). The
  Dockerfile is the single source of truth, giving local == Render parity.
  Reproduce a Render build locally with `cargo docker-build-api` (directory
  context `.`, so the root `.dockerignore` applies). It builds
  `--platform linux/amd64` because Render only builds and runs amd64; on
  Apple silicon that is emulated (Rosetta on Docker Desktop; on Colima start
  the VM with `--vm-type vz --vz-rosetta`, otherwise QEMU makes `rustc`
  very slow). It calls `docker buildx build`, so a missing buildx plugin is
  an error rather than a silent fallback to the legacy builder. The build uses your
  working tree as-is — commit and push first if you want it to mirror exactly
  what Render builds from your branch.
- **The Dockerfile builds one workspace package** with
  `cargo build --release --package <app> --locked`, which needs the committed
  `Cargo.lock`. The runtime image is `debian:bookworm-slim` + `ca-certificates`
  (outbound TLS uses rustls, so no libssl). The binary listens on `PORT`
  (80 in the image).

## Shared concepts

- **Build order:** Cargo orders workspace members by dependency automatically;
  `cargo build --workspace` and `cargo xtask build` need no manual step when a
  package or app is added.
- **Blueprint sync:** after the Blueprint's first approved sync, pushing
  `render.yaml` changes to its branch creates/updates services automatically.
  A repo with no Blueprint yet gets one from the CLI (see "Creating the
  Blueprint (CLI)").
- **Migrating a service between types:** changing `type`/`runtime`/`name` in
  the blueprint creates a NEW service; it never converts the old one.
  Sequence: add the new service entry, sync, verify, move custom domains.
  Removing the old entry from `render.yaml` does not destroy the running
  service: it keeps running until the user deletes it. Tell the user which
  service is no longer used; don't delete it yourself.
