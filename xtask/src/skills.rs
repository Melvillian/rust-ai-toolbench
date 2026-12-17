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
