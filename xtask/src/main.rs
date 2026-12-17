//! `cargo xtask <command>` — the Rust analogue of the TS repo's root
//! `package.json` scripts. Pure cargo tasks are aliases in
//! `.cargo/config.toml`; anything that spawns several processes lives here.

use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::{Parser, Subcommand};
use xtask::process::{Spec, run, run_all, run_concurrently};
use xtask::web;
use xtask::{api, preview};

const API_IMAGE: &str = "rust-ai-toolbench-api";
/// The only platform Render builds and runs (it has no Arm hosts).
const RENDER_PLATFORM: &str = "linux/amd64";

#[derive(Debug, Parser)]
#[command(name = "cargo xtask", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Debug, Subcommand)]
enum Task {
    /// Build every workspace member, then build the React web app into apps/web/dist (`vite build`)
    Build,
    /// Run the api (auto-reloading if cargo-watch is installed) and the Vite dev server
    /// together; only the Vite dev server when the project has no api (static site only)
    Dev,
    /// Run only the api server (:8080)
    DevApi,
    /// Run only the Vite dev server (:5173, proxies /api to :8080)
    DevWeb {
        /// Extra arguments forwarded to `vite`
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run the CLI app
    DevCli {
        /// Arguments forwarded to the cli binary
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Build everything, then run the full stack: api (:8080) + web preview (:4173);
    /// only the web preview when the project has no api
    Start,
    /// Serve the production web build with an /api proxy (the `vite preview` stand-in)
    Preview {
        #[arg(long, default_value_t = preview::DEFAULT_PORT)]
        port: u16,
        /// Directory containing the `vite build` output (the static site root)
        #[arg(long, default_value = "apps/web/dist")]
        dir: PathBuf,
        /// Origin to proxy /api and /health to
        #[arg(long, default_value = preview::DEFAULT_API)]
        api: String,
    },
    /// Build the api Docker image
    DockerBuildApi,
    /// Run the api Docker image on port 8080
    DockerStartApi,
    /// `cargo check` every workspace member + `tsc` for the web app
    Typecheck,
    /// `cargo test --workspace` + the web app's Vitest suite
    Test,
    /// clippy (-D warnings) + rustfmt --check + oxlint/prettier --check, without modifying files
    LintCheck,
    /// clippy --fix + rustfmt + oxlint --fix/prettier --write
    Lint,
    /// Vendor the agent skills pinned in [workspace.metadata.skills] into .claude/skills
    Skills,
}

fn workspace_root() -> anyhow::Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("xtask has no parent directory")?
        .canonicalize()
        .context("failed to canonicalise workspace root")
}

fn cargo(args: &[&str]) -> Spec {
    Spec::new("cargo", args.iter().copied())
}

/// `bun <args>` in `apps/web`.
fn bun(root: &Path, args: &[&str]) -> Spec {
    Spec::new("bun", args.iter().copied()).cwd(web::dir(root))
}

/// `bun install --frozen-lockfile` (a millisecond no-op when up to date), then
/// `bun run <script>` in `apps/web`.
fn bun_script(root: &Path, script: &str, extra: &[&str]) -> anyhow::Result<Vec<Spec>> {
    web::require_bun()?;
    Ok(vec![
        bun(root, &web::INSTALL_ARGS),
        bun(root, &web::script_args(script, extra)),
    ])
}

fn cargo_watch_available() -> bool {
    std::process::Command::new("cargo")
        .args(["watch", "--version"])
        .output()
        .is_ok_and(|out| out.status.success())
}

fn dev_api_spec() -> Spec {
    if cargo_watch_available() {
        cargo(&["watch", "-x", "run -p api"])
    } else {
        eprintln!("hint: `cargo install cargo-watch` to auto-reload the api on save");
        cargo(&["run", "-p", "api"])
    }
}

/// Install web deps (run to completion), then return the
/// long-lived `bun run dev` spec so it can run alongside the api.
async fn dev_web_spec(root: &Path, extra: &[String]) -> anyhow::Result<Spec> {
    let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
    let mut specs = bun_script(root, "dev", &extra)?;
    let dev = specs
        .pop()
        .context("bun_script always yields the script spec")?;
    run_all(&specs).await?;
    Ok(dev)
}

fn build_specs(root: &Path) -> anyhow::Result<Vec<Spec>> {
    let mut specs = vec![cargo(&["build", "--workspace"])];
    specs.extend(bun_script(root, "build", &[])?);
    Ok(specs)
}

/// clippy (-D warnings) + rustfmt --check + the web app's oxlint/prettier --check.
fn lint_check_specs(root: &Path) -> anyhow::Result<Vec<Spec>> {
    let mut specs = vec![
        cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ]),
        cargo(&["fmt", "--all", "--", "--check"]),
    ];
    specs.extend(bun_script(root, "lint", &[])?);
    Ok(specs)
}

/// clippy --fix + rustfmt + the web app's oxlint --fix/prettier --write.
fn lint_specs(root: &Path) -> anyhow::Result<Vec<Spec>> {
    let mut specs = vec![
        cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--fix",
            "--allow-dirty",
            "--allow-staged",
            "--",
            "-D",
            "warnings",
        ]),
        cargo(&["fmt", "--all"]),
    ];
    specs.extend(bun_script(root, "lint:fix", &[])?);
    Ok(specs)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let root = workspace_root()?;
    std::env::set_current_dir(&root)?;

    match cli.command {
        Task::Build => run_all(&build_specs(&root)?).await,
        Task::Dev => {
            let web = dev_web_spec(&root, &[]).await?;
            if api::present(&root) {
                run_concurrently(&[dev_api_spec(), web]).await
            } else {
                run(&web).await
            }
        }
        Task::DevApi => {
            api::require(&root, "dev-api")?;
            run(&dev_api_spec()).await
        }
        Task::DevWeb { args } => run(&dev_web_spec(&root, &args).await?).await,
        Task::DevCli { args } => {
            let mut all = vec!["run", "-p", "cli", "--"];
            all.extend(args.iter().map(String::as_str));
            run(&cargo(&all)).await
        }
        Task::Start => {
            run_all(&build_specs(&root)?).await?;
            let preview = Spec::new(std::env::current_exe()?.to_string_lossy(), ["preview"]);
            if api::present(&root) {
                let api = cargo(&["run", "--release", "-p", "api"]).env("PORT", "8080");
                run_concurrently(&[api, preview]).await
            } else {
                run(&preview).await
            }
        }
        Task::Preview { port, dir, api } => preview::serve(root.join(dir), port, &api).await,
        Task::DockerBuildApi => {
            api::require(&root, "docker-build-api")?;
            run(&Spec::new(
                "docker",
                // `buildx build` (not `build`): fails loudly if the buildx
                // plugin is missing instead of silently falling back to the
                // legacy non-BuildKit builder. Render only runs linux/amd64,
                // so build that platform even on Apple silicon.
                [
                    "buildx",
                    "build",
                    "--platform",
                    RENDER_PLATFORM,
                    "--load",
                    "-t",
                    API_IMAGE,
                    "-f",
                    "apps/api/Dockerfile",
                    ".",
                ],
            ))
            .await
        }
        Task::DockerStartApi => {
            api::require(&root, "docker-start-api")?;
            run(&Spec::new(
                "docker",
                [
                    "run",
                    "--rm",
                    "--init",
                    "--platform",
                    RENDER_PLATFORM,
                    "-p",
                    "8080:80",
                    API_IMAGE,
                ],
            ))
            .await
        }
        Task::Typecheck => {
            let mut specs = vec![cargo(&["check", "--workspace", "--all-targets"])];
            specs.extend(bun_script(&root, "typecheck", &[])?);
            run_all(&specs).await
        }
        Task::Test => {
            let mut specs = vec![cargo(&["test", "--workspace"])];
            specs.extend(bun_script(&root, "test", &[])?);
            run_all(&specs).await
        }
        Task::LintCheck => run_all(&lint_check_specs(&root)?).await,
        Task::Lint => run_all(&lint_specs(&root)?).await,
        Task::Skills => xtask::skills::vendor(&root),
    }
}
