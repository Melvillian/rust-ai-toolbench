# Handoff: vendoring agent skills via `cargo xtask skills`

## Goal

Vendor third-party coding-agent skills into this repo from a declarative list, with one line per skill that can be bumped to pull in a new version. This replaces the manual Hegel vendoring (`scripts/sync-hegel-skill.sh` and its monthly workflow), which was a trial run of the idea. Hegel is the first skill to move over.

## Decision

A skill is just a directory in a git repo, so no package manager is needed. Pins live in the root `Cargo.toml` under `[workspace.metadata.skills]`. Cargo ignores `workspace.metadata`, but `cargo metadata` returns it as JSON. A `skills` task in the xtask reads the pins, fetches each one, checks it, and installs it into `.agents/skills/<name>`. Vendored files are committed.

The task lives in the existing xtask because that is the smallest option, not for compatibility (backwards compatibility is not a constraint here). The task costs one enum variant and one match arm. It reuses the clap CLI and dependencies the xtask already has (`anyhow`, `serde`, `serde_json`, `tempfile`). A standalone binary would need its own argument parsing and manifest, and would be no more reliable.

Rejected alternatives:

- **Microsoft APM**: adds a Python CLI, a second manifest, and a lockfile for what is a directory copy.
- **`gh skill`**: no manifest file, and still in preview.
- **Smaller tools (`agpm`, `skillfile`, `skills-lock`)**: no update-bot support found.
- **Git submodules, bumped by Dependabot's `gitsubmodule` ecosystem**: Dependabot does not read `workspace.metadata`, so submodules are the only way it could bump these pins. They add clone and worktree friction, and the vendored copy would still need regenerating after each bump.

## Status

Implemented on 2026-12-17, and the manual Hegel sync was retired. Verified in this repo (cargo 1.99.1, git 2.54):

- `cargo xtask skills` vendored `hegel` and `hegel-review` at `88dc42e`. The skill files came out byte-identical to the manually vendored copies. The only differences were the intended ones: `hegel/UPSTREAM` is gone (the pin in `Cargo.toml` replaces it), and `hegel-review` gained the `LICENSE` it was missing.
- A second run changed nothing further.
- After all skills moved to `.agents/skills` with `.claude/skills` as a symlink, `claude -p` and `codex exec` run in this repo both listed `hegel`, `hegel-review`, `render-deploys`, and `setup`.
- A missing path, a path that is a file, a directory without `SKILL.md`, a `..` path, and a SHA that does not exist upstream each failed before anything in `.agents/skills` changed.
- Unit tests cover manifest validation, and local-repo tests cover symlink rejection. `cargo clippy -p xtask --all-targets -- -D warnings`, `cargo fmt --all -- --check`, and `cargo test -p xtask` all pass.

## Where skills live

All repo skills, vendored and first-party, live in `.agents/skills/<name>/`. Codex reads only `.agents/skills`: it scans from the working directory up to the repo root, follows symlinked skill folders, and never reads `.claude/skills` ([Codex skills docs](https://learn.chatgpt.com/docs/build-skills)). Copilot, Gemini CLI, and OpenCode are reported to use the same location. Claude Code reads only `.claude/skills` ([Claude Code skills docs](https://code.claude.com/docs/en/skills)). So `.claude/skills` is a single symlink to `../.agents/skills`, and any skill added to `.agents/skills` reaches every agent with nothing to keep in sync.

Claude Code's docs say a symlinked `.claude/skills/<name>` works, but are silent on a symlinked `.claude/skills` directory. It was tested on 2026-12-17: `claude -p` and `codex exec` each listed a skill that existed only in `.agents/skills`. If a future Claude Code version stops following the directory link, fall back to one symlink per skill (`.claude/skills/<name>` -> `../../.agents/skills/<name>`), which is documented. That fallback has a cost: every new skill needs its own link.

Git stores the link as a symlink. Windows checkouts need `core.symlinks=true` (and Developer Mode) to get a real link.

`.claude/commands/` is Claude-only, and Codex has no project-level equivalent. The repo's one command, `generate-render-deploy`, was converted into a skill in `.agents/skills` for that reason. Put new agent workflows in skills, not commands.

## Design

The task has two phases.

1. **Check and stage (nothing in `.agents/skills` changes).** It validates every manifest entry. Then, for each entry, it does a depth-1 fetch of `rev` into a fresh scratch directory under `target/`, checks the upstream tree, checks out only `path`, and moves the result into a staging directory. Any failure stops the run here.
2. **Install.** For each entry, it removes `.agents/skills/<name>` and renames the staged directory into its place.

Security checks. These cover the three high-severity review findings:

| Risk | Check |
|---|---|
| A manifest key or `path` escaping `.agents/skills` (for example `"../../packages"`, an absolute path, `""`, `"."`) and the recursive delete hitting it | Names must be lowercase letters, digits and `-`, starting with a letter or digit. `path` and `license` must be relative, with no empty, `.`, `..` or `.git` parts. All of this is checked for every entry before any fetch. |
| A `git` or `rev` value that git parses as an option (`--upload-pack=…`) or a non-HTTPS transport | `git` must be exactly `https://github.com/<owner>/<repo>`. `rev` must be a full 40-character lowercase SHA. Tags and branches are refused. `fetch` gets `--` before the URL. After the fetch, `FETCH_HEAD` must equal `rev`. |
| Upstream symlinks pulling local files into the repo (`fs::copy` follows links) | Before checkout, `git ls-tree -r FETCH_HEAD:<path>` must list only mode `100644`/`100755` files. Symlinks (`120000`) and submodules (`160000`) are refused. The `FETCH_HEAD:<path>` lookup fails if `path` is reached through a symlinked directory. There is no file copy: the checked-out directory is renamed into place. The license is read with `git cat-file blob`, so a symlinked `LICENSE` can only become a file containing its target's name. |
| Pathspec magic in `path` | Every git call runs with `GIT_LITERAL_PATHSPECS=1`. |
| A credential prompt hanging the run | `GIT_TERMINAL_PROMPT=0`. |

What it does not cover, on purpose (simplicity first):

- **Install is not atomic across skills.** Phase 2 only fails on local filesystem errors. If it does, `git restore .agents/skills` puts back the committed copies.
- **Concurrent runs.** Each run gets its own scratch directory, but two runs installing at once can collide. Don't run it twice at once.
- **No pruning.** Removing a manifest entry leaves its directory. Delete it by hand.
- **One fetch per entry.** `hegel` and `hegel-review` come from the same commit but are fetched separately.

## Files changed

The `xtask` crate (clap CLI, edition 2024, workspace lints), the `cargo xtask` alias, and the `target/` gitignore were already in place, so `.cargo/config.toml`, the workspace members, and the resolver did not need changes.

### 1. Root `Cargo.toml`: add the pins

Put this after `[workspace.dependencies]`:

```toml
# Agent skills vendored into .agents/skills by `cargo xtask skills`.
[workspace.metadata.skills]
hegel = { git = "https://github.com/hegeldev/hegel-skill", rev = "88dc42e0751539d8c68208a8210f70f34f3e275d", path = "skills/hegel", license = "LICENSE" }
hegel-review = { git = "https://github.com/hegeldev/hegel-skill", rev = "88dc42e0751539d8c68208a8210f70f34f3e275d", path = "skills/hegel-review", license = "LICENSE" }
```

Each entry needs `git`, `rev`, and `path`. `license` is optional: a file in the upstream repo that is copied into the skill as `LICENSE`. Hegel's MIT license is at the repo root, outside both skill directories, so both entries name it. Unknown fields are an error. The key is the output directory name.

### 2. `xtask/Cargo.toml`: move two dev-dependencies to `[dependencies]`

No new crates. `serde` and `serde_json` are workspace dependencies already, and `tempfile` and `serde_json` move up from `[dev-dependencies]`:

```toml
[dependencies]
anyhow.workspace = true
axum.workspace = true
clap.workspace = true
reqwest.workspace = true
serde.workspace = true
serde_json.workspace = true
tempfile.workspace = true
tokio.workspace = true
tower-http.workspace = true

[dev-dependencies]
hegeltest.workspace = true
```

The manifest is read through `cargo metadata` instead of a TOML crate. That keeps Cargo as the only TOML parser and avoids adding a second `toml` version line.

### 3. `xtask/src/lib.rs`: export the module

```rust
pub mod skills;
```

### 4. `xtask/src/main.rs`: add the task

Add a variant to `enum Task`:

```rust
    /// Vendor the agent skills pinned in [workspace.metadata.skills] into .agents/skills
    Skills,
```

Add the dispatch arm in `main`:

```rust
        Task::Skills => xtask::skills::vendor(&root),
```

### 5. New `xtask/src/skills.rs`

```rust
//! `cargo xtask skills`: vendor the agent skills pinned in the root
//! `Cargo.toml` into `.agents/skills/<name>`. One entry per skill:
//!
//! ```toml
//! [workspace.metadata.skills]
//! hegel = { git = "https://github.com/hegeldev/hegel-skill", rev = "<40-char sha>", path = "skills/hegel", license = "LICENSE" }
//! ```
//!
//! Every entry is fetched and checked before anything in `.agents/skills`
//! changes. Skills not listed in the manifest are left alone.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, ensure};
use serde::Deserialize;

/// Where vendored skills land, relative to the workspace root.
pub const OUT_DIR: &str = ".agents/skills";

/// One `[workspace.metadata.skills]` entry.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    /// `https://github.com/<owner>/<repo>`.
    pub git: String,
    /// The full 40-character commit SHA to vendor.
    pub rev: String,
    /// The skill's directory inside the upstream repo.
    pub path: String,
    /// A file in the upstream repo to copy into the skill as `LICENSE`.
    pub license: Option<String>,
}

/// The part of `cargo metadata` output this task reads.
#[derive(Deserialize)]
struct CargoMetadata {
    metadata: WorkspaceMetadata,
}

#[derive(Deserialize)]
struct WorkspaceMetadata {
    skills: BTreeMap<String, Skill>,
}

/// Vendor every skill in the workspace at `root`.
pub fn vendor(root: &Path) -> anyhow::Result<()> {
    // Let cargo parse Cargo.toml: `[workspace.metadata]` comes back as JSON.
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .stderr(Stdio::inherit())
        .output()
        .context("running cargo metadata")?;
    ensure!(out.status.success(), "`cargo metadata` failed");
    let parsed: CargoMetadata = serde_json::from_slice(&out.stdout)
        .context("reading [workspace.metadata.skills] in Cargo.toml")?;
    let skills = parsed.metadata.skills;
    for (name, skill) in &skills {
        validate(name, skill).with_context(|| format!("skill `{name}` in Cargo.toml"))?;
    }

    // A fresh scratch directory per run, inside the repo so the final renames
    // stay on one filesystem. `target/` is gitignored; it is removed on drop.
    let target = root.join("target");
    fs::create_dir_all(&target)?;
    let scratch = tempfile::Builder::new()
        .prefix("skills-")
        .tempdir_in(&target)?;

    // Fetch and check everything first: a bad entry fails the run before any
    // vendored skill is touched.
    for (name, skill) in &skills {
        stage(scratch.path(), name, skill).with_context(|| format!("vendoring skill `{name}`"))?;
    }

    let out = root.join(OUT_DIR);
    fs::create_dir_all(&out)?;
    for (name, skill) in &skills {
        let dest = out.join(name);
        match fs::remove_dir_all(&dest) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("removing {}", dest.display()));
            }
            _ => {}
        }
        fs::rename(scratch.path().join("staged").join(name), &dest)
            .with_context(|| format!("installing {}", dest.display()))?;
        println!("vendored {name} @ {}", skill.rev);
    }
    Ok(())
}

/// Reject any entry that could escape `.agents/skills`, pass options to git,
/// or point somewhere other than an exact GitHub commit.
pub fn validate(name: &str, skill: &Skill) -> anyhow::Result<()> {
    ensure!(
        is_name(name),
        "the name must be lowercase letters, digits and `-`"
    );
    ensure!(
        is_github_url(&skill.git),
        "`git` must be https://github.com/<owner>/<repo>"
    );
    ensure!(
        skill.rev.len() == 40
            && skill
                .rev
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "`rev` must be a full 40-character lowercase commit SHA"
    );
    ensure!(
        is_repo_path(&skill.path),
        "`path` must be a relative path with no `.`, `..` or `.git` parts"
    );
    if let Some(license) = &skill.license {
        ensure!(
            is_repo_path(license),
            "`license` must be a relative path with no `.`, `..` or `.git` parts"
        );
    }
    Ok(())
}

fn is_name(s: &str) -> bool {
    s.bytes()
        .next()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_github_url(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://github.com/") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
}

fn is_repo_path(s: &str) -> bool {
    s.split('/')
        .all(|part| !part.is_empty() && part != "." && part != ".." && part != ".git")
}

/// Fetch one skill and move it to `scratch/staged/<name>`.
fn stage(scratch: &Path, name: &str, skill: &Skill) -> anyhow::Result<()> {
    let repo = scratch.join("repos").join(name);
    fs::create_dir_all(&repo)?;
    git(&repo, &["init", "-q"])?;
    // `--` stops git from reading the url or rev as options.
    git(
        &repo,
        &["fetch", "-q", "--depth", "1", "--", &skill.git, &skill.rev],
    )?;
    let fetched = git(&repo, &["rev-parse", "FETCH_HEAD"])?;
    ensure!(
        String::from_utf8_lossy(&fetched).trim() == skill.rev,
        "fetched commit is not {}",
        skill.rev
    );

    check_tree(&repo, &skill.path)?;
    git(&repo, &["checkout", "-q", "FETCH_HEAD", "--", &skill.path])?;
    let staged = scratch.join("staged").join(name);
    fs::create_dir_all(scratch.join("staged"))?;
    fs::rename(repo.join(&skill.path), &staged)?;

    if let Some(license) = &skill.license {
        // Read the blob from git rather than the working tree, so a symlink
        // upstream can only ever become a file holding its target's name.
        let text = git(
            &repo,
            &["cat-file", "blob", &format!("FETCH_HEAD:{license}")],
        )?;
        fs::write(staged.join("LICENSE"), text)?;
    }
    Ok(())
}

/// Before checkout: `path` must be a directory holding a `SKILL.md`, and every
/// file under it a regular file. Symlinks could otherwise copy files from
/// outside the checkout into the repo, so they are refused, as are submodules.
fn check_tree(repo: &Path, path: &str) -> anyhow::Result<()> {
    // `FETCH_HEAD:<path>` fails unless `path` is a directory reached without
    // going through a symlink.
    let listing = git(repo, &["ls-tree", "-r", &format!("FETCH_HEAD:{path}")])
        .with_context(|| format!("`{path}` is not a directory in the upstream repo"))?;
    let mut has_skill_md = false;
    for line in String::from_utf8_lossy(&listing).lines() {
        let (meta, file) = line
            .split_once('\t')
            .context("unexpected `git ls-tree` output")?;
        let mode = meta.split(' ').next().unwrap_or_default();
        ensure!(
            matches!(mode, "100644" | "100755"),
            "`{path}/{file}` is not a regular file (git mode {mode}); symlinks and submodules are refused"
        );
        has_skill_md |= file == "SKILL.md";
    }
    ensure!(has_skill_md, "`{path}` has no SKILL.md");
    Ok(())
}

/// Run git in `dir` without prompts or pathspec magic, returning its stdout.
fn git(dir: &Path, args: &[&str]) -> anyhow::Result<Vec<u8>> {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .args(args)
        .stderr(Stdio::inherit())
        .output()
        .context("running git (is it on PATH?)")?;
    ensure!(out.status.success(), "`git {}` failed", args.join(" "));
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "88dc42e0751539d8c68208a8210f70f34f3e275d";

    fn skill(git: &str, rev: &str, path: &str) -> Skill {
        Skill {
            git: git.into(),
            rev: rev.into(),
            path: path.into(),
            license: None,
        }
    }

    #[test]
    fn accepts_a_well_formed_entry() {
        let ok = skill(
            "https://github.com/hegeldev/hegel-skill",
            SHA,
            "skills/hegel",
        );
        assert!(validate("hegel-review", &ok).is_ok());
    }

    #[test]
    fn rejects_names_that_leave_the_skills_directory() {
        let ok = skill("https://github.com/o/r", SHA, "s");
        for name in ["", ".", "..", "../x", "/tmp", "a/b", "-x", "Hegel"] {
            assert!(validate(name, &ok).is_err(), "accepted name {name:?}");
        }
    }

    #[test]
    fn rejects_urls_other_than_github_https() {
        for url in [
            "--upload-pack=touch /tmp/x",
            "http://github.com/o/r",
            "https://github.com/o",
            "https://github.com/o/r/x",
            "https://github.com/../r",
            "https://evil.com/o/r",
            "ssh://git@github.com/o/r",
        ] {
            assert!(
                validate("x", &skill(url, SHA, "s")).is_err(),
                "accepted {url:?}"
            );
        }
    }

    #[test]
    fn rejects_revs_that_are_not_full_shas() {
        for rev in [
            "main",
            "v1.0.0",
            "--depth=999",
            &SHA[..12],
            &SHA.to_uppercase(),
        ] {
            let s = skill("https://github.com/o/r", rev, "s");
            assert!(validate("x", &s).is_err(), "accepted {rev:?}");
        }
    }

    #[test]
    fn rejects_paths_that_escape_or_reach_git() {
        for path in [
            "", ".", "..", "a/../b", "/abs", "a//b", "a/", ".git", "a/.git",
        ] {
            let s = skill("https://github.com/o/r", SHA, path);
            assert!(validate("x", &s).is_err(), "accepted {path:?}");
        }
    }

    /// A repo whose `FETCH_HEAD` has `skill/SKILL.md` plus `skill/<extra>`.
    fn repo_with(extra: impl Fn(&Path)) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        git(p, &["init", "-q"]).unwrap();
        fs::create_dir(p.join("skill")).unwrap();
        fs::write(p.join("skill/SKILL.md"), "x").unwrap();
        extra(p);
        git(p, &["add", "-A"]).unwrap();
        git(
            p,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "t",
            ],
        )
        .unwrap();
        git(p, &["fetch", "-q", ".", "HEAD"]).unwrap();
        dir
    }

    #[test]
    fn accepts_regular_files() {
        let repo = repo_with(|p| fs::write(p.join("skill/run.sh"), "x").unwrap());
        check_tree(repo.path(), "skill").unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_symlink_in_the_skill() {
        let repo =
            repo_with(|p| std::os::unix::fs::symlink("/etc/passwd", p.join("skill/leak")).unwrap());
        let err = check_tree(repo.path(), "skill").unwrap_err().to_string();
        assert!(err.contains("120000"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_skill_reached_through_a_symlinked_directory() {
        let repo = repo_with(|p| std::os::unix::fs::symlink("skill", p.join("alias")).unwrap());
        assert!(check_tree(repo.path(), "alias").is_err());
    }
}
```

### 6. Retire the manual Hegel sync (done)

- Delete `scripts/sync-hegel-skill.sh` and `.github/workflows/sync-hegel-skill.yml`.
- Run `cargo xtask skills`. Expect exactly two changes in `.agents/skills`: `hegel/UPSTREAM` deleted, and `hegel-review/LICENSE` added.
- Docs: in `.github/workflows/CLAUDE.md`, replace the `sync-hegel-skill.yml` entry. Add `cargo xtask skills` to the alias table in `xtask/CLAUDE.md`, and move `serde_json`/`tempfile` out of its dev-dependencies line. Add a line to the root `CLAUDE.md` saying that vendored skills come from `[workspace.metadata.skills]` and must not be edited by hand.

## Usage

- **Vendor or re-vendor:** `cargo xtask skills`, then commit `.agents/skills`.
- **Update a skill:** change its `rev` (every entry from that repo, so they stay in step), run `cargo xtask skills`, read the diff, and commit. The pin bump and the skill diff land in the same commit.
- **Add a skill:** add a line to `[workspace.metadata.skills]` and run the command.
- **Remove a skill:** delete its line and delete `.agents/skills/<name>` by hand.
- Skills in `.agents/skills` that are not in the manifest (`setup`, `render-deploys`) are left alone. Don't give a manifest entry the same name as a local skill: it would replace it.

## Known limits

- **No update notifications yet.** Nothing reports that upstream moved until the bump workflow below exists.
- **Integrity.** A full SHA pins exact git objects, so a run is reproducible and the content can't change under a pin. It is a SHA-1 identifier, not an independent signature of upstream authorship, so review the diff on every bump.
- **Requires `git` on PATH and network access to github.com.**
- **Only GitHub HTTPS sources.** Widen `is_github_url` if another host is ever needed.
- File modes: the executable bit comes from git (`100755`). Nothing else is preserved.

## Open follow-ups (not built yet)

1. **Automated bump PRs (GitHub Actions).** Dependabot cannot do this (see Rejected alternatives). Add a monthly workflow with `workflow_dispatch`. For each distinct `git` URL in the manifest, it picks the newest default-branch commit that is at least 7 days old (matching the cooldown in `.github/dependabot.yml`). It rewrites every `rev` for that repo, runs `cargo xtask skills`, and opens a PR with the upstream compare link. Dependabot's `github-actions` ecosystem keeps that workflow's action pins current. PRs opened with the workflow token don't trigger `ci.yml`, so close and reopen them to run the checks.
2. **CI drift check.** In a clean checkout: `cargo xtask skills && git add --force -- .agents/skills && git diff --cached --exit-code HEAD -- .agents/skills`. Staging with `--force` catches new and gitignored files, which plain `git diff` misses. This adds a github.com fetch to PR CI.
3. **Review policy.** A skill bump changes instructions that agents follow, and possibly bundled scripts. Read the diff before merging, and never automerge.
