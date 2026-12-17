# Project Generators

This directory contains project generators for quickly scaffolding common project patterns.

## Usage

`generators` is a workspace member, so it builds on demand with `cargo run`:

```bash
cargo run -p generators -- <generator-name> [options]
```

The expected way to use the `render-deploy` generator is through a coding agent, with the `generate-render-deploy` skill (`.agents/skills/generate-render-deploy`). Ask it to deploy an app to Render; in Claude Code you can also run:

```claude
/generate-render-deploy <app-name>
```

## Available Generators

### render-deploy

Adds Render deployment files (Dockerfile) and updates `render.yaml` for an app in `apps/`.

```bash
cargo run -p generators -- render-deploy <app-name>               # Docker web service
cargo run -p generators -- render-deploy <app-name> --static      # static site
cargo run -p generators -- render-deploy api --web web            # api, allowing the web app via CORS
cargo run -p generators -- render-deploy web --static --api api   # static site that calls the api
```

This creates:

- A Dockerfile for the app under `apps/<app-name>` (web service only; an existing Dockerfile is left unchanged)
- A service entry in the root `render.yaml`, named `<repository-name>-<app-name>`, where the repository name comes from the `origin` remote URL (falling back to the directory name when there is no remote)
- With `--api` / `--web`: `fromService` references that give the static site the api's URL (`VITE_API_BASE_URL`) and the api the site's origin (`ALLOWED_ORIGIN`), so the pair works on the Blueprint's first sync

After generating, the coding agent validates `render.yaml`, gets it onto `main`, and creates the Blueprint with the Render CLI (`render ea blueprints create --branch main`, then `approve`), asking you before each of those two commands; see the `render-deploys` skill. Once the Blueprint exists, every push to `main` syncs automatically.

### remove-api

Makes the project a static site only (free on Render):

```bash
cargo run -p generators -- remove-api
```

Deletes `apps/api`, removes it from the workspace members, and removes the web app's api demo (`src/components/ApiHello*`, `src/api/hello*`, and `<ApiHello />` in `src/pages/Home.tsx`). Safe to run twice. Then deploy with `render-deploy web --static`.

## Adding New Generators

1. Create a new module in `src/commands/` with a clap `Args` struct and a `run` function
2. Register it in `src/commands/mod.rs`
3. Add a variant to the `Command` enum in `src/main.rs`
