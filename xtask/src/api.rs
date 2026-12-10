//! The api server (`apps/api`) is optional: a static-site-only project removes
//! it with `cargo run -p generators -- remove-api`. Tasks that would start it
//! check [`present`] first.

use std::path::Path;

use anyhow::bail;

/// The api app's directory, relative to the repo root.
pub const API_DIR: &str = "apps/api";

/// Whether the repo at `root` still has the api app.
pub fn present(root: &Path) -> bool {
    root.join(API_DIR).join("Cargo.toml").is_file()
}

/// Fail with an explanation when a task needs the api and it was removed.
pub fn require(root: &Path, task: &str) -> anyhow::Result<()> {
    if !present(root) {
        bail!(
            "`{task}` needs {API_DIR}, which this project doesn't have (it is a static site \
             only). Use `cargo dev` / `cargo start` for the web app."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn present_only_with_the_api_manifest() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!present(dir.path()));
        assert!(require(dir.path(), "dev-api").is_err());

        std::fs::create_dir_all(dir.path().join(API_DIR)).unwrap();
        std::fs::write(dir.path().join(API_DIR).join("Cargo.toml"), "").unwrap();
        assert!(present(dir.path()));
        assert!(require(dir.path(), "dev-api").is_ok());
    }
}
