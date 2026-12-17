---
name: setup
description: Check prerequisites, build the repo, and verify everything works. Use when first cloning the repo or when setup seems broken.
---

# Repository Setup

Run through each section below in order. For each check, run the command, inspect the output, and report the result to the user. If a check fails, attempt the fix before moving on. If the fix also fails, stop and tell the user what went wrong.

## 1. Check Rust

Run `cargo --version` and `rustc --version`. `rust-toolchain.toml` pins the stable channel + clippy + rustfmt; rustup installs them on first use.

- **If missing:** Tell the user to install rustup from https://rustup.rs. Do NOT install it automatically — just inform the user and stop.

## 2. Check Bun

The React web app (`apps/web`) needs **Bun**; its version is pinned by `packageManager` in `apps/web/package.json`. Run `bun --version`. Node.js is optional (bun stands in for `node` when it is absent).

- **If missing:** Tell the user to install Bun from https://bun.com (`curl -fsSL https://bun.com/install | bash` or `brew install oven-sh/bun/bun`). Do NOT install it automatically — inform the user and stop.
- Run `bun install --frozen-lockfile` in `apps/web` to install the web dependencies from the committed `bun.lock` (the cargo commands also do this automatically).

## 3. Check Docker (optional)

Run `docker --version`. Only needed for `cargo docker-build-api` / deploy parity; warn if missing, don't block.

## 4. Update the project name

Find all instances of `rust-ai-toolbench` in the repository (root `Cargo.toml` `repository`, `xtask/src/main.rs` Docker image name, `CLAUDE.md`, README), and replace them with the name of the repository. Choose the name of the project's root directory, even if it differs from the repository name according to git.

## 5. Rewrite the README for this project

The README.md still describes the template this repo was created from ("This is a template for a Cargo-workspace monorepo..."). Rewrite it to describe **this** project.

1. **Check whether this is still needed:** If the README's title and intro already describe this project (not the template), report "already done" and skip to the next step.
2. **Determine the project name:** Use the project's root directory name (same convention as step 4).
3. **Determine the project's purpose:** Ask the user for a one-to-two sentence explanation of what this project is for. You should almost always ask — only skip asking when the root directory name makes the purpose unambiguous.
4. **Rewrite README.md:** Replace the title and intro with the project name and purpose; remove template-specific language; keep the Setup, Commands, and Environment variables sections — they describe this repo's mechanics and remain accurate. Keep the Features section only if it still reflects what the project uses.

## 6. Choose the project's shape

The template supports two shapes, both first class (see "The template's two shapes" in the `render-deploys` skill):

- **Static site only** — free on Render; `apps/web` with no server.
- **Static site + api** — `apps/web` plus the `apps/api` axum server (a paid Docker web service on Render).

1. **Check whether this is still needed:** If `apps/api` no longer exists, the project is already static-only: report "already static-only" and skip to the next step.
2. **Ask the user** which shape this project needs, using what they said about its purpose in step 5. Recommend **static site only** unless the project needs a server at request time (its own API routes, secrets used per request, websockets, background jobs).
3. **Static site only:** run `cargo run -p generators -- remove-api` and follow the next steps it prints (except deploying, which is a separate task). Mention in the README that the project is a static site.
4. **Static site + api:** change nothing.

## 7. Build all packages and apps

Run `cargo build-all` from the repo root. This runs `cargo build --workspace` (every member in dependency order) and then `bun run build` (Vite) for `apps/web`, writing the static site to `apps/web/dist`.

- **If it fails:** Show the error output. Common causes: missing Bun (step 2), `bun.lock` out of date with `package.json` (run `bun install` in `apps/web`), compile or type errors in source code. Help the user diagnose.

## 8. Run type checking

Run `cargo typecheck` (`cargo check --workspace --all-targets` + `tsc -b` for the web app).

- **If it fails:** Show which crate(s) failed and the errors. This usually indicates a code issue, not a setup issue — inform the user.

## 9. Run tests

Run `cargo test-all` (`cargo test --workspace` + Vitest for the web app). No network, API keys, or browser are needed.

- **If it fails:** Show the failing tests. Distinguish between test failures (code issue) and a broken toolchain (setup issue).

## 10. Run linter

Run `cargo lint-check`.

- **If it fails due to lint errors:** That's fine — the linter works. Tell the user there are lint issues they can fix with `cargo lint`.
- **If it fails because clippy/rustfmt are missing:** Run `rustup component add clippy rustfmt`.
- It also runs oxlint and `prettier --check` in `apps/web`; `cargo lint` fixes those too.

## 11. Check environment variables

Check for environment variables that packages in this repo may need at runtime. Do NOT create any files — just warn about what's missing.

**Required env vars to check:**

- None (for now)

**Optional env vars:**

- `RENDER_API_KEY` — Only needed if deploying to Render. Note if missing, but don't treat it as blocking.
- `OPENAI_API_KEY` — Used by `openai-summarizer` (`cli summarize`). Warn if unset.
- `ANTHROPIC_API_KEY` — Used by `claude-api`. Warn if unset.

No `.env` is needed to run the API server locally — it defaults to port 8080, which is what the Vite dev proxy targets. `apps/api/.env.example` exists only as a template for overriding `PORT`; mention it only if the user wants a non-default port (and note the web app must then be started with `API_ORIGIN=http://localhost:<PORT>`, read by `apps/web/vite.config.ts`).

## 12. Summary

Print a summary table of all checks:

| Step                   | Status       |
| ---------------------- | ------------ |
| Rust toolchain         | pass/fail    |
| Bun                    | pass/fail    |
| Docker                 | pass/warn    |
| Update template name   | pass/fail    |
| README rewritten       | pass/skipped |
| Project shape          | static/api   |
| Build                  | pass/fail    |
| Type check             | pass/fail    |
| Tests                  | pass/fail    |
| Linter                 | pass/fail    |
| Environment variables  | pass/warn/ok |

If everything passed, tell the user they're good to go and remind them of the key commands:

- `cargo dev` — Start the web dev server (and the api, if the project has one)
- `cargo start` — Build everything, then run the prod builds: web preview (:4173), plus the api (:8080) if the project has one
- `cargo dev-cli -- hello` — Run the CLI
- `cargo docker-build-api` / `cargo docker-start-api` — build and run the API in Docker (api projects only)
- Ask the agent to deploy `web` to Render (the `generate-render-deploy` skill; `/generate-render-deploy web` in Claude Code). The agent creates the Blueprint with the Render CLI.
- `cargo test-all` — Run all tests (Rust + web)
- `cargo lint` — Lint and fix

---

## Maintaining This Skill

Update this skill when the repo's setup requirements change:

- **New runtime dependency added** (e.g., a package starts requiring Redis or Postgres): add a check section before the summary.
- **New environment variable required**: add it to section 11 with the package that uses it and whether it's required.
- **Rust or Bun version requirement changes**: update sections 1–2 (and `rust-toolchain.toml`, `packageManager` in `apps/web/package.json` — which CI's setup-bun reads — and `BUN_VERSION` in `generators/src/commands/render_deploy.rs`).
- **New workspace crate added**: no build-script change needed — `cargo build --workspace` covers all members. If the new crate has unique prerequisites (native libraries, external services), add a check here.
- **New cargo alias / xtask command added**: only update this skill if it represents a setup-critical step; otherwise add it to the "key commands" reminder if users should know about it.

When in doubt, ask: "Would a fresh clone fail or behave unexpectedly without this change in /setup?" If yes, update the skill.
