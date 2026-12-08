//! The React web app (`apps/web`) is a bun project, not a cargo workspace
//! member, so xtask drives it through `bun run <script>`. This module holds
//! the testable pieces: where it lives and the command lines to run there.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

/// The web app's directory, relative to the repo root.
pub const WEB_DIR: &str = "apps/web";

/// Install hint printed when `bun` is not available.
pub const INSTALL_HINT: &str = "install Bun from https://bun.com (e.g. `curl -fsSL https://bun.com/install | bash` \
     or `brew install oven-sh/bun/bun`)";

/// Absolute path of the web app for a given repo root.
pub fn dir(root: &Path) -> PathBuf {
    root.join(WEB_DIR)
}

/// Arguments for `bun`: install from the committed `bun.lock` (a no-op taking
/// milliseconds when `node_modules` is current; fails instead of rewriting
/// the lockfile if `package.json` changed without `bun install`).
pub const INSTALL_ARGS: [&str; 2] = ["install", "--frozen-lockfile"];

/// Arguments for `bun` to run a `package.json` script. Always goes through
/// `bun run <script>`: plain `bun test` would start Bun's own test runner
/// instead of the `test` script (Vitest). Extra args are passed straight through.
pub fn script_args<'a>(script: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["run", script];
    args.extend_from_slice(extra);
    args
}

/// Fail early, with an install hint, when `bun` is not on `PATH`.
pub fn require() -> anyhow::Result<()> {
    let ok = std::process::Command::new("bun")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    if !ok {
        bail!("could not run `bun`; {INSTALL_HINT}");
    }
    Ok(())
}

/// Convenience: `require()` with a friendlier error context.
pub fn require_bun() -> anyhow::Result<()> {
    require().context("Bun is required for the web app (apps/web)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_always_go_through_bun_run() {
        assert_eq!(script_args("test", &[]), ["run", "test"]);
        assert_eq!(
            script_args("dev", &["--host", "--port", "3000"]),
            ["run", "dev", "--host", "--port", "3000"]
        );
    }

    #[test]
    fn install_is_frozen() {
        assert_eq!(INSTALL_ARGS, ["install", "--frozen-lockfile"]);
    }

    #[test]
    fn dir_joins_the_web_app_path() {
        assert_eq!(dir(Path::new("/repo")), PathBuf::from("/repo/apps/web"));
    }
}
