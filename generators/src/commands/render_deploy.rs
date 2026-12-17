//! `generators render-deploy <app-name> [--static [--api <app>]] [--web <app>]`
//!
//! Adds Render deployment config for an app in `apps/`: either a static-site
//! entry in `render.yaml` (`--static`), or a Dockerfile plus a Docker web
//! service entry (default). `--api` / `--web` wire a static site and its
//! sibling api service to each other through `fromService` references, so a
//! fresh Blueprint works on its first sync.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, bail};
use clap::Args;

/// Path of the blueprint file, relative to the repo root.
pub const RENDER_YAML_PATH: &str = "render.yaml";

/// Bun version static-site builds use. Keep in step with `packageManager` in
/// `apps/web/package.json` (which CI's setup-bun reads).
pub const BUN_VERSION: &str = "1.4.5";

#[derive(Debug, Args)]
pub struct RenderDeployArgs {
    /// Name of the app directory under apps/ (e.g. my-service)
    pub app_name: String,

    /// Deploy as a Render static site (no server, no Dockerfile; the app must be
    /// a bun project whose `bun run build` writes apps/<app-name>/dist)
    #[arg(long = "static")]
    pub is_static: bool,

    /// (static sites only) Sibling api app this site calls. Sets the build-time
    /// `VITE_API_BASE_URL` env var to that service's public URL.
    #[arg(long = "api", value_name = "APP", requires = "is_static")]
    pub api_app: Option<String>,

    /// (web services only) Sibling static-site app that calls this service.
    /// Sets the `ALLOWED_ORIGIN` env var (CORS) to that site's public URL.
    #[arg(long = "web", value_name = "APP", conflicts_with = "is_static")]
    pub web_app: Option<String>,
}

/// Result of [`append_to_render_yaml`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendOutcome {
    /// The entry was appended.
    Written,
    /// An entry with the same service name already existed; nothing changed.
    AlreadyPresent,
}

/// What kind of entry to write, and which sibling (if any) it is wired to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind<'a> {
    /// Static site; `api` is the sibling api app it calls.
    Static { api: Option<&'a str> },
    /// Docker web service; `web` is the sibling static site that calls it.
    Docker { web: Option<&'a str> },
}

/// Run the command in the current directory (expected to be the repo root).
pub fn run(args: &RenderDeployArgs) -> anyhow::Result<()> {
    let target = Path::new("apps").join(&args.app_name);
    if !target.is_dir() {
        bail!("{} does not exist", target.display());
    }
    for sibling in [&args.api_app, &args.web_app].into_iter().flatten() {
        let dir = Path::new("apps").join(sibling);
        if !dir.is_dir() {
            bail!("sibling app {} does not exist", dir.display());
        }
    }
    println!("Adding Render deploy files to: {}", target.display());
    if args.is_static && args.api_app.is_none() && Path::new("apps/api").is_dir() {
        println!(
            "⚠ apps/api exists but --api was not given, so this site won't be wired to it.\n  \
             Web + api: rerun with --api api (and generate the api with --web {}).\n  \
             Static site only: run `cargo run -p generators -- remove-api` first.",
            args.app_name
        );
    }

    if !args.is_static {
        let dockerfile = target.join("Dockerfile");
        if dockerfile.exists() {
            println!(
                "⚠ {} already exists, leaving it unchanged",
                dockerfile.display()
            );
        } else {
            std::fs::write(&dockerfile, dockerfile_content(&args.app_name))
                .with_context(|| format!("failed to write {}", dockerfile.display()))?;
            println!("✓ Created Dockerfile");
        }
    }

    let cwd = std::env::current_dir().context("failed to read current directory")?;
    let repo_name = repo_name(&cwd)?;
    let service_name = service_name_for(&repo_name, &args.app_name);
    let kind = if args.is_static {
        EntryKind::Static {
            api: args.api_app.as_deref(),
        }
    } else {
        EntryKind::Docker {
            web: args.web_app.as_deref(),
        }
    };

    match append_to_render_yaml(
        &args.app_name,
        &repo_name,
        Path::new(RENDER_YAML_PATH),
        kind,
    )? {
        AppendOutcome::Written => println!("✓ Updated render.yaml (service: {service_name})"),
        AppendOutcome::AlreadyPresent => {
            println!("⚠ render.yaml already contains a service named '{service_name}', skipping");
        }
    }

    println!("\n✓ Render deploy files generated successfully!");
    print!("{NEXT_STEPS}");
    Ok(())
}

/// Printed after generating. The generator is run by a coding agent (via the
/// `generate-render-deploy` skill), and the agent carries these steps out itself.
pub const NEXT_STEPS: &str = "
Next steps for the coding agent (do these yourself; do not hand them to the user):
1. Generate every app's entry first (e.g. the api and the web app), then validate:
   render blueprints validate render.yaml --output json
2. Commit and push. Render reads the pushed branch, not the working tree.
3. If no Blueprint exists for this repo yet, create one. It tracks the branch
   you are on (use --branch to pick another):
   render ea blueprints create --output json --confirm
   then approve its first sync with the exs-... id it printed:
   render ea blueprints approve <exs-id> --output json --confirm
   If a Blueprint already exists, pushing is enough: auto-sync applies it.
4. Watch the deploys until they are live (render services --output json,
   render deploys list <srv-id> --output json), then curl the live URLs and
   report them to the user.
";

/// Repository name for service naming: the last path segment of the `origin`
/// remote URL, or the basename of `dir` when there is no usable remote (the
/// directory name is wrong in worktrees and renamed clones).
pub fn repo_name(dir: &Path) -> anyhow::Result<String> {
    let remote = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .current_dir(dir)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok());
    if let Some(name) = remote.as_deref().and_then(repo_name_from_url) {
        return Ok(name);
    }
    dir.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .context("current directory has no usable name and there is no origin remote")
}

/// Parse the repository name out of a Git remote URL, e.g.
/// `git@github.com:acme/my-app.git` or `https://github.com/acme/my-app` →
/// `my-app`.
pub fn repo_name_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim().trim_end_matches('/');
    let trimmed = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    let name = trimmed.rsplit(['/', ':']).next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// Multi-stage Dockerfile that builds one workspace package and ships only
/// its release binary.
pub fn dockerfile_content(app_name: &str) -> String {
    format!(
        r#"# Stage 1: Build with the official Rust image (ships a C toolchain for any
# crates with build scripts). Nothing else needs installing: the workspace
# pins the toolchain via rust-toolchain.toml and reqwest uses rustls, so no
# OpenSSL headers are required.
FROM rust:1-bookworm AS builder

WORKDIR /app

# Build context is the repo root (see root .dockerignore), so the whole
# workspace — including the path-dependency crates under packages/ — is here.
COPY . .

# --locked: fail instead of silently resolving new versions if Cargo.lock is
# out of date. Only the `{app_name}` package (and its dependency graph) is built.
RUN cargo build --release --package {app_name} --locked

# Stage 2: Slim Debian runtime — same glibc family as the builder so the
# dynamically linked binary runs unchanged. ca-certificates is needed for any
# outbound HTTPS calls (rustls reads the system root store).
FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Only the release binary is copied: no source, no target/, no toolchain.
COPY --from=builder /app/target/release/{app_name} /usr/local/bin/{app_name}

# Listen on 80 inside the container; Render terminates TLS in front of it.
ENV PORT=80

EXPOSE 80

CMD ["{app_name}"]
"#
    )
}

/// Render appends its own random suffix to the `.onrender.com` subdomain, so a
/// bare app name like `api` produces an unrecognisable domain (`api-mvqh`).
/// Prefixing the repo name keeps domains identifiable across template clones.
pub fn service_name_for(repo_name: &str, app_name: &str) -> String {
    format!("{repo_name}-{app_name}")
}

/// Static site entry. Static sites have no fixed compute cost (a Docker web
/// service is $7+/mo) and serve from Render's CDN. Frontend apps are bun
/// projects (React + Vite by default). Render adds Bun to a native environment
/// when `BUN_VERSION` is set, but does not document it for static sites, so
/// the build falls back to running the pinned bun through `npx` (Node is
/// always present).
///
/// With `api_service`, the site's build-time `VITE_API_BASE_URL` is that
/// service's public URL, and the build fails early if Render did not resolve it.
pub fn static_site_entry(app_name: &str, service_name: &str, api_service: Option<&str>) -> String {
    let (api_guard, api_env) = match api_service {
        Some(api) => (
            format!(
                r#"
      test -n "$VITE_API_BASE_URL" || {{ echo "VITE_API_BASE_URL is empty: the fromService reference to {api} did not resolve" >&2; exit 1; }}
      &&"#
            ),
            format!(
                r#"      # The api's public onrender.com URL, baked into the bundle at build time.
      # The app calls it directly (cross-origin); the api allows this site's
      # origin through CORS (its ALLOWED_ORIGIN).
      - key: VITE_API_BASE_URL
        fromService:
          type: web
          name: "{api}"
          envVarKey: RENDER_EXTERNAL_URL
"#
            ),
        ),
        None => (String::new(), String::new()),
    };
    format!(
        r#"
  - type: web
    name: "{service_name}"
    runtime: static
    autoDeploy: true
    # BUN_VERSION asks Render for Bun; if this environment lacks it anyway, the
    # same version runs via npx (Node is always present).
    buildCommand: >-{api_guard}
      cd apps/{app_name}
      && if command -v bun >/dev/null; then BUN=bun; else BUN="npx --yes bun@$BUN_VERSION"; fi
      && $BUN install --frozen-lockfile
      && $BUN run build
    staticPublishPath: apps/{app_name}/dist
    envVars:
      - key: BUN_VERSION
        value: "{BUN_VERSION}"
{api_env}    routes:
      # SPA fallback: existing files are served directly; everything else
      # rewrites to index.html. Remove for non-SPA (multi-page) sites.
      - type: rewrite
        source: /*
        destination: /index.html
"#
    )
}

/// Docker web service entry; build and run come from the app's Dockerfile.
/// With `web_service`, `ALLOWED_ORIGIN` is that static site's public URL, so
/// the api's CORS layer accepts the site's requests.
pub fn docker_service_entry(
    app_name: &str,
    service_name: &str,
    web_service: Option<&str>,
) -> String {
    let cors = match web_service {
        Some(web) => format!(
            r#"      # CORS: the static site's public URL, the only browser origin allowed.
      - key: ALLOWED_ORIGIN
        fromService:
          type: web
          name: "{web}"
          envVarKey: RENDER_EXTERNAL_URL
"#
        ),
        None => String::new(),
    };
    format!(
        r#"
  - type: web
    name: "{service_name}"
    env: docker
    autoDeploy: true
    dockerfilePath: apps/{app_name}/Dockerfile
    healthCheckPath: /health
    envVars:
      # Image-constant env vars (also baked into the Dockerfile; safe to repeat):
      - key: PORT
        value: 80
{cors}      # Secrets: declare with `sync: false`; their values are supplied when the
      # Blueprint sync is approved (never committed). Example:
      # - key: SOME_API_KEY
      #   sync: false
"#
    )
}

/// Append a service entry for `app_name` to the blueprint at `render_yaml_path`,
/// creating the file (with a `services:` header) if it does not exist. Skips
/// when an entry with the same service name is already present.
pub fn append_to_render_yaml(
    app_name: &str,
    repo_name: &str,
    render_yaml_path: &Path,
    kind: EntryKind<'_>,
) -> anyhow::Result<AppendOutcome> {
    let service_name = service_name_for(repo_name, app_name);
    let entry = match kind {
        EntryKind::Static { api } => {
            let api_service = api.map(|api| service_name_for(repo_name, api));
            static_site_entry(app_name, &service_name, api_service.as_deref())
        }
        EntryKind::Docker { web } => {
            let web_service = web.map(|web| service_name_for(repo_name, web));
            docker_service_entry(app_name, &service_name, web_service.as_deref())
        }
    };

    let existing = match std::fs::read_to_string(render_yaml_path) {
        Ok(contents) => contents,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => "services:\n".to_owned(),
        Err(err) => {
            return Err(err)
                .with_context(|| format!("failed to read {}", render_yaml_path.display()));
        }
    };

    // Match only a service's own `name:` (4-space indent, as generated), not
    // the deeper-indented `name:` inside another service's fromService. Names
    // are written quoted (so YAML never reads one like `1e-5` as a number);
    // earlier versions wrote them bare, so accept both.
    let quoted = format!("    name: \"{service_name}\"");
    let bare = format!("    name: {service_name}");
    if existing
        .lines()
        .any(|line| line.trim_end() == quoted || line.trim_end() == bare)
    {
        return Ok(AppendOutcome::AlreadyPresent);
    }

    let updated = format!("{}\n{entry}", existing.trim_end());
    std::fs::write(render_yaml_path, updated)
        .with_context(|| format!("failed to write {}", render_yaml_path.display()))?;
    Ok(AppendOutcome::Written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hegel::TestCase;
    use hegel::generators as gs;

    #[test]
    fn service_name_prefixes_repo_name() {
        assert_eq!(service_name_for("my-repo", "api"), "my-repo-api");
    }

    #[test]
    fn repo_name_parses_ssh_https_and_git_suffix() {
        for url in [
            "git@github.com:acme/my-app.git",
            "git@github.com:acme/my-app",
            "https://github.com/acme/my-app.git",
            "https://github.com/acme/my-app",
            "https://github.com/acme/my-app/",
            "ssh://git@github.com/acme/my-app.git\n",
        ] {
            assert_eq!(repo_name_from_url(url).as_deref(), Some("my-app"), "{url}");
        }
        assert_eq!(repo_name_from_url(""), None);
    }

    #[test]
    fn dockerfile_builds_and_runs_the_named_package() {
        let content = dockerfile_content("svc");
        assert!(content.contains("cargo build --release --package svc --locked"));
        assert!(content.contains("/app/target/release/svc /usr/local/bin/svc"));
        assert!(content.contains(r#"CMD ["svc"]"#));
        assert!(content.contains("ENV PORT=80"));
    }

    #[test]
    fn static_entry_has_static_runtime_publish_path_and_spa_fallback() {
        let entry = static_site_entry("web", "repo-web", None);
        assert!(entry.contains(r#"name: "repo-web""#));
        assert!(entry.contains("runtime: static"));
        assert!(entry.contains("staticPublishPath: apps/web/dist\n"));
        assert!(entry.contains("cd apps/web\n"));
        assert!(entry.contains("$BUN install --frozen-lockfile"));
        assert!(entry.contains("$BUN run build"));
        assert!(entry.contains("key: BUN_VERSION"));
        assert!(entry.contains(&format!("value: \"{BUN_VERSION}\"")));
        assert!(entry.contains("destination: /index.html"));
        assert!(!entry.contains("/api/*"));
        assert!(!entry.contains("VITE_API_BASE_URL"));
    }

    #[test]
    fn static_entry_with_api_wires_and_guards_api_base_url() {
        let entry = static_site_entry("web", "repo-web", Some("repo-api"));
        assert!(entry.contains("key: VITE_API_BASE_URL"));
        assert!(entry.contains(r#"name: "repo-api""#));
        assert!(entry.contains("envVarKey: RENDER_EXTERNAL_URL"));
        let guard = entry.find(r#"test -n "$VITE_API_BASE_URL""#).unwrap();
        let build = entry.find("$BUN run build").unwrap();
        assert!(guard < build, "the guard must run before the build");
        // BUN_VERSION stays in the same envVars list as the api URL.
        assert_eq!(entry.matches("envVars:").count(), 1);
    }

    #[test]
    fn docker_entry_points_at_dockerfile_and_health_check() {
        let entry = docker_service_entry("api", "repo-api", None);
        assert!(entry.contains(r#"name: "repo-api""#));
        assert!(entry.contains("env: docker"));
        assert!(entry.contains("dockerfilePath: apps/api/Dockerfile"));
        assert!(entry.contains("healthCheckPath: /health"));
        assert!(entry.contains("value: 80"));
        assert!(!entry.contains("ALLOWED_ORIGIN"));
    }

    #[test]
    fn docker_entry_with_web_wires_allowed_origin() {
        let entry = docker_service_entry("api", "repo-api", Some("repo-web"));
        assert!(entry.contains("key: ALLOWED_ORIGIN"));
        assert!(entry.contains(r#"name: "repo-web""#));
        assert!(entry.contains("envVarKey: RENDER_EXTERNAL_URL"));
    }

    #[test]
    fn append_creates_file_then_skips_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let yaml = dir.path().join("render.yaml");

        let docker = EntryKind::Docker { web: Some("web") };
        let outcome = append_to_render_yaml("api", "repo", &yaml, docker).unwrap();
        assert_eq!(outcome, AppendOutcome::Written);
        let first = std::fs::read_to_string(&yaml).unwrap();
        assert!(first.starts_with("services:\n"));
        assert_eq!(first.matches(r#"name: "repo-api""#).count(), 1);
        assert!(
            first.contains(r#"name: "repo-web""#),
            "fromService names the web service"
        );

        // The web service's name appears in the api's fromService reference;
        // that must not count as an existing entry for `web`.
        let outcome = append_to_render_yaml("api", "repo", &yaml, docker).unwrap();
        assert_eq!(outcome, AppendOutcome::AlreadyPresent);
        assert_eq!(std::fs::read_to_string(&yaml).unwrap(), first);

        let web = EntryKind::Static { api: Some("api") };
        let outcome = append_to_render_yaml("web", "repo", &yaml, web).unwrap();
        assert_eq!(outcome, AppendOutcome::Written);
        let second = std::fs::read_to_string(&yaml).unwrap();
        assert!(second.starts_with(first.trim_end()));
        assert!(second.contains("runtime: static"));
        assert!(second.contains("key: VITE_API_BASE_URL"));
    }

    #[test]
    fn number_like_service_names_stay_strings() {
        // Unquoted, YAML reads `0e-0` as the float 0.0 (found by
        // prop_static_entry_is_one_valid_service with repo "0e", app "0").
        for entry in [
            static_site_entry("0", "0e-0", Some("1e-5")),
            docker_service_entry("0", "0e-0", Some("1e-5")),
        ] {
            let services = parse_services(&format!("services:\n{entry}"));
            assert_eq!(services[0]["name"].as_str(), Some("0e-0"), "{entry}");
            let sibling = services[0]["envVars"]
                .as_sequence()
                .unwrap()
                .iter()
                .find_map(|var| var["fromService"]["name"].as_str());
            assert_eq!(sibling, Some("1e-5"), "{entry}");
        }
    }

    #[test]
    fn append_recognises_unquoted_names_from_earlier_versions() {
        let dir = tempfile::tempdir().unwrap();
        let yaml = dir.path().join("render.yaml");
        let earlier = "services:\n\n  - type: web\n    name: repo-api\n    env: docker\n";
        std::fs::write(&yaml, earlier).unwrap();
        let docker = EntryKind::Docker { web: None };
        let outcome = append_to_render_yaml("api", "repo", &yaml, docker).unwrap();
        assert_eq!(outcome, AppendOutcome::AlreadyPresent);
        assert_eq!(std::fs::read_to_string(&yaml).unwrap(), earlier);
    }

    /// A Render service name: lowercase letters, digits and inner hyphens.
    fn render_name() -> gs::RegexGenerator {
        gs::from_regex("[a-z0-9]([a-z0-9-]{0,20}[a-z0-9])?").fullmatch(true)
    }

    /// A GitHub owner or repository name segment.
    fn repo_segment(tc: &TestCase) -> String {
        let name = tc.draw(gs::from_regex("[A-Za-z0-9._-]{1,30}").fullmatch(true));
        // GitHub rejects "." as a name, and a name ending in ".git" cannot be
        // told apart from the ".git" suffix the URL forms add.
        // Case-sensitive on purpose: `repo_name_from_url` strips only ".git".
        #[allow(clippy::case_sensitive_file_extension_comparisons)]
        let ends_with_git = name.ends_with(".git");
        tc.assume(!ends_with_git && name != ".");
        name
    }

    /// Names from a two-letter alphabet, so that one is often a prefix of
    /// another (`r-a`, `r-ab`).
    fn tiny_name() -> gs::RegexGenerator {
        gs::from_regex("[ab]{1,3}").fullmatch(true)
    }

    fn parse_services(yaml: &str) -> Vec<serde_yaml::Value> {
        let doc: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        doc["services"].as_sequence().unwrap().clone()
    }

    /// The single `envVars` item with key `key`, asserting there is exactly one.
    fn env_var<'a>(service: &'a serde_yaml::Value, key: &str) -> &'a serde_yaml::Value {
        let matching: Vec<_> = service["envVars"]
            .as_sequence()
            .unwrap()
            .iter()
            .filter(|var| var["key"].as_str() == Some(key))
            .collect();
        assert_eq!(matching.len(), 1, "{key} in {service:?}");
        matching[0]
    }

    #[hegel::test]
    fn prop_repo_name_round_trips_through_every_url_shape(tc: TestCase) {
        let owner = repo_segment(&tc);
        let name = repo_segment(&tc);
        for base in [
            format!("git@github.com:{owner}/{name}"),
            format!("https://github.com/{owner}/{name}"),
        ] {
            for suffix in ["", ".git"] {
                for slash in ["", "/"] {
                    let url = format!("{base}{suffix}{slash}");
                    assert_eq!(repo_name_from_url(&url), Some(name.clone()), "{url}");
                }
            }
        }
    }

    #[hegel::test]
    fn prop_repo_name_never_panics_and_is_clean(tc: TestCase) {
        let url = tc.draw(gs::text());
        if let Some(name) = repo_name_from_url(&url) {
            assert_ne!(name, "");
            assert!(!name.contains('/') && !name.contains(':'), "{name:?}");
        }
    }

    #[hegel::test]
    fn prop_static_entry_is_one_valid_service(tc: TestCase) {
        let repo = tc.draw(render_name());
        let app = tc.draw(render_name());
        let api = tc.draw(gs::optional(render_name()));
        let service = service_name_for(&repo, &app);
        let api_service = api.as_deref().map(|api| service_name_for(&repo, api));
        let entry = static_site_entry(&app, &service, api_service.as_deref());
        let services = parse_services(&format!("services:\n{entry}"));
        assert_eq!(services.len(), 1);
        assert_eq!(services[0]["name"].as_str(), Some(service.as_str()));
        if let Some(api_service) = api_service {
            let var = env_var(&services[0], "VITE_API_BASE_URL");
            assert_eq!(
                var["fromService"]["name"].as_str(),
                Some(api_service.as_str())
            );
        }
    }

    #[hegel::test]
    fn prop_docker_entry_is_one_valid_service(tc: TestCase) {
        let repo = tc.draw(render_name());
        let app = tc.draw(render_name());
        let web = tc.draw(gs::optional(render_name()));
        let service = service_name_for(&repo, &app);
        let web_service = web.as_deref().map(|web| service_name_for(&repo, web));
        let entry = docker_service_entry(&app, &service, web_service.as_deref());
        let services = parse_services(&format!("services:\n{entry}"));
        assert_eq!(services.len(), 1);
        assert_eq!(services[0]["name"].as_str(), Some(service.as_str()));
        if let Some(web_service) = web_service {
            let var = env_var(&services[0], "ALLOWED_ORIGIN");
            assert_eq!(
                var["fromService"]["name"].as_str(),
                Some(web_service.as_str())
            );
        }
    }

    fn kind(is_static: bool) -> EntryKind<'static> {
        if is_static {
            EntryKind::Static { api: None }
        } else {
            EntryKind::Docker { web: None }
        }
    }

    // Touches the filesystem, so it runs fewer cases (at night too).
    #[hegel::test(test_cases = 50)]
    fn prop_append_twice_is_a_no_op(tc: TestCase) {
        let dir = tempfile::tempdir().unwrap();
        let yaml = dir.path().join("render.yaml");
        let repo = tc.draw(tiny_name());
        let app = tc.draw(tiny_name());
        let kind = kind(tc.draw(gs::booleans()));
        let first = append_to_render_yaml(&app, &repo, &yaml, kind).unwrap();
        assert_eq!(first, AppendOutcome::Written);
        let before = std::fs::read(&yaml).unwrap();
        let second = append_to_render_yaml(&app, &repo, &yaml, kind).unwrap();
        assert_eq!(second, AppendOutcome::AlreadyPresent);
        assert_eq!(std::fs::read(&yaml).unwrap(), before);
    }

    // Touches the filesystem, so it runs fewer cases (at night too).
    #[hegel::test(test_cases = 50)]
    fn prop_append_distinct_apps_keeps_every_service(tc: TestCase) {
        let dir = tempfile::tempdir().unwrap();
        let yaml = dir.path().join("render.yaml");
        let repo = tc.draw(tiny_name());
        let apps = tc.draw(gs::vecs(tiny_name()).min_size(1).max_size(5).unique(true));
        let mut previous = String::new();
        for app in &apps {
            let kind = kind(tc.draw(gs::booleans()));
            let outcome = append_to_render_yaml(app, &repo, &yaml, kind).unwrap();
            assert_eq!(outcome, AppendOutcome::Written, "{app}");
            let current = std::fs::read_to_string(&yaml).unwrap();
            assert!(current.starts_with(previous.trim_end()), "{current}");
            previous = current;
        }
        let names: Vec<String> = parse_services(&previous)
            .iter()
            .map(|service| service["name"].as_str().unwrap().to_owned())
            .collect();
        let expected: Vec<String> = apps
            .iter()
            .map(|app| service_name_for(&repo, app))
            .collect();
        assert_eq!(names, expected);
    }
}
