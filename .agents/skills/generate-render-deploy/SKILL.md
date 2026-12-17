---
name: generate-render-deploy
description: Deploy an app in apps/ to Render end to end — a static site only (free), or a static site + api. Picks the shape, generates render.yaml with the generators CLI, creates the Blueprint with the Render CLI, and watches the deploy until it is live. Use when the user asks to deploy, ship, or host an app from this repo on Render.
---

# Deploy an app to Render

Deploy the app `apps/<app>` to Render, where `<app>` is the app directory the
user named (for example `web` or `api`). If they didn't name one, ask. You (the
coding agent) do every step, including creating the Blueprint; the user only
gives the go-ahead before `render ea blueprints create` and before `approve`
(step 5).

## Steps

1. First, verify that `apps/<app>` exists: a Rust app must be a workspace member in the root `Cargo.toml`; a frontend app must be a bun project (`package.json` + `bun.lock`, with a `build` script writing `dist/`). If neither, stop and tell the user.

2. **Pick the shape.** Read the `render-deploys` skill ("The template's two
   shapes" and "Decision: static site vs web service") and run its heuristic
   against this app and its siblings:
   - **Static site only (free)** — the default whenever nothing needs a server
     at request time. In this template that means the web app doesn't need
     `apps/api`.
   - **Static site + api** — when the web app calls `apps/api` (or another
     app needs a server: API routes, request-time secrets, etc.).

   Tell the user which shape you chose and why. If it isn't clear whether the
   project needs the api, ask before running `remove-api`: it deletes code.

3. Run the generator from the repo root (cargo builds it on demand).

   **Static site only:**

   ```
   cargo run -p generators -- remove-api        # only if apps/api still exists
   cargo run -p generators -- render-deploy <app> --static
   ```

   After `remove-api`, do the next steps it prints (update `Cargo.lock`, run
   the gates, update docs that describe the api).

   **Static site + api** (this template's `apps/web` + `apps/api`): generate
   both entries, each naming its sibling, even if only one was asked for:

   ```
   cargo run -p generators -- render-deploy api --web web
   cargo run -p generators -- render-deploy web --static --api api
   ```

   `--api` makes the site's build-time `VITE_API_BASE_URL` the api's public
   URL; `--web` makes the api's CORS `ALLOWED_ORIGIN` the site's public URL.
   Both are `fromService` references Render fills in on the first sync.

   **A single Docker web service** (an app that is its own server):

   ```
   cargo run -p generators -- render-deploy <app>
   ```

4. Verify the generated files:

   Static site:
   - The root `render.yaml` has an entry with `runtime: static`,
     `staticPublishPath: apps/<app>/dist`, a `buildCommand` that runs
     `bun install --frozen-lockfile && bun run build` in `apps/<app>` (via
     `npx bun@$BUN_VERSION` if Render's environment has no bun), a
     `BUN_VERSION` env var, and an SPA-fallback rewrite. No Dockerfile.
   - With `--api`: a `VITE_API_BASE_URL` env var from `fromService` and a
     `test -n "$VITE_API_BASE_URL"` guard at the start of the `buildCommand`.
   - Without `--api`: no warning about `apps/api` (if there is one, you
     skipped `remove-api` or `--api`).

   Web service:
   - `apps/<app>/Dockerfile` (rust:1-bookworm builder, debian:bookworm-slim
     runtime running the release binary). An existing Dockerfile is left
     unchanged.
   - The root `render.yaml` has a service entry with `healthCheckPath: /health`
     (and, with `--web`, an `ALLOWED_ORIGIN` env var from `fromService`).

   Service names are `<repo>-<app>`, with `<repo>` taken from the `origin`
   remote. If they show a folder name instead (e.g. a worktree name), the repo
   has no `origin` remote: stop and tell the user.

   Note: the generator does NOT write a per-app `.dockerignore` — the build
   context is the repo root, so the root `.dockerignore` governs.

5. Deploy it. Follow "Creating the Blueprint (CLI)" in the `render-deploys`
   skill:
   - `render blueprints validate render.yaml --output json`
   - Commit, and get `render.yaml` onto `main` (the Blueprint tracks `main`).
   - If the repo has no Blueprint yet: tell the user you're about to create
     one and wait for their go-ahead, then run `render ea blueprints create
     --branch main --output json --confirm`. Show the user the planned actions
     (the services it will create, and that web services are billable), and
     wait for their go-ahead before `render ea blueprints approve <exs-id>
     --output json --confirm`. If the repo already has a Blueprint, the push
     to `main` is enough: auto-sync applies it.
   - Watch the deploys until they are live (read the build logs if one fails,
     fix, push again), then curl the live URLs.

6. Tell the user what was generated, and give them the live URLs.
