//! `generators remove-api`
//!
//! Turns the template into a static-site-only project (free on Render): deletes
//! the `apps/api` server, removes it from the Cargo workspace, and removes the
//! web app's api demo (`ApiHello` and `src/api/hello.ts`). `cargo dev`,
//! `cargo start` and the Vite config notice the missing api by themselves.

use std::path::Path;

use anyhow::Context;
use clap::Args;

/// The api app's directory, relative to the repo root.
pub const API_DIR: &str = "apps/api";

/// Web-app files that exist only to call the api, relative to the repo root.
pub const WEB_API_FILES: [&str; 4] = [
    "apps/web/src/components/ApiHello.tsx",
    "apps/web/src/components/ApiHello.test.tsx",
    "apps/web/src/api/hello.ts",
    "apps/web/src/api/hello.test.ts",
];

/// Directories to remove once the files above are gone, if they are empty.
const MAYBE_EMPTY_DIRS: [&str; 2] = ["apps/web/src/components", "apps/web/src/api"];

/// The page that renders the api demo, relative to the repo root.
pub const HOME_PAGE: &str = "apps/web/src/pages/Home.tsx";

#[derive(Debug, Args)]
pub struct RemoveApiArgs {}

/// Run the command in the current directory (expected to be the repo root).
pub fn run(_args: &RemoveApiArgs) -> anyhow::Result<()> {
    let changes = remove_api(Path::new("."))?;
    if changes.is_empty() {
        println!("Nothing to do: there is no {API_DIR} and no api demo in apps/web.");
        return Ok(());
    }
    for change in &changes {
        println!("✓ {change}");
    }
    print!("{NEXT_STEPS}");
    Ok(())
}

/// Printed after removing the api. Like `render-deploy`'s next steps, these
/// are for the coding agent, which carries them out itself.
pub const NEXT_STEPS: &str = "
Next steps for the coding agent (do these yourself):
1. `cargo build --workspace` to update Cargo.lock, then `cargo test-all`,
   `cargo typecheck` and `cargo lint-check`.
2. Update docs that describe the api for this project (README.md, CLAUDE.md):
   it is now a static site only.
3. Deploy the static site: `cargo run -p generators -- render-deploy web --static`,
   then follow the next steps that command prints.
";

/// Remove the api from the repo at `root`. Returns a description of each change
/// made; empty when there was nothing to remove (it is safe to run twice).
pub fn remove_api(root: &Path) -> anyhow::Result<Vec<String>> {
    let mut changes = Vec::new();

    let api_dir = root.join(API_DIR);
    if api_dir.is_dir() {
        std::fs::remove_dir_all(&api_dir)
            .with_context(|| format!("failed to delete {}", api_dir.display()))?;
        changes.push(format!("Deleted {API_DIR}"));
    }

    let manifest = root.join("Cargo.toml");
    if manifest.is_file() {
        let contents = std::fs::read_to_string(&manifest)
            .with_context(|| format!("failed to read {}", manifest.display()))?;
        let member = format!("\"{API_DIR}\"");
        let kept: Vec<&str> = contents
            .lines()
            .filter(|line| line.trim().trim_end_matches(',') != member)
            .collect();
        if kept.len() != contents.lines().count() {
            let mut updated = kept.join("\n");
            updated.push('\n');
            std::fs::write(&manifest, updated)
                .with_context(|| format!("failed to write {}", manifest.display()))?;
            changes.push(format!("Removed {API_DIR} from the workspace members"));
        }
    }

    for file in WEB_API_FILES {
        let path = root.join(file);
        if path.is_file() {
            std::fs::remove_file(&path)
                .with_context(|| format!("failed to delete {}", path.display()))?;
            changes.push(format!("Deleted {file}"));
        }
    }
    for dir in MAYBE_EMPTY_DIRS {
        let path = root.join(dir);
        // `remove_dir` only succeeds on an empty directory; keep it otherwise.
        if path.is_dir() && std::fs::remove_dir(&path).is_ok() {
            changes.push(format!("Deleted the empty {dir}"));
        }
    }

    let home = root.join(HOME_PAGE);
    if home.is_file() {
        let contents = std::fs::read_to_string(&home)
            .with_context(|| format!("failed to read {}", home.display()))?;
        let updated = without_api_demo(&contents);
        if updated != contents {
            std::fs::write(&home, updated)
                .with_context(|| format!("failed to write {}", home.display()))?;
            changes.push(format!("Removed the api demo from {HOME_PAGE}"));
        }
    }

    Ok(changes)
}

/// `contents` of the Home page without the `ApiHello` import and element (and
/// the blank line after the import, if it leaves one at the top).
pub fn without_api_demo(contents: &str) -> String {
    let mut lines: Vec<&str> = contents
        .lines()
        .filter(|line| {
            let line = line.trim();
            !(line.starts_with("import { ApiHello }") || line == "<ApiHello />")
        })
        .collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    let mut updated = lines.join("\n");
    if contents.ends_with('\n') {
        updated.push('\n');
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;
    use hegel::TestCase;
    use hegel::generators as gs;

    const HOME: &str = "import { ApiHello } from '../components/ApiHello'

export function Home() {
  return (
    <section>
      <h1>Home</h1>
      <ApiHello />
    </section>
  )
}
";

    #[test]
    fn home_loses_the_import_and_the_element_only() {
        let updated = without_api_demo(HOME);
        assert!(!updated.contains("ApiHello"), "{updated}");
        assert!(updated.starts_with("export function Home()"), "{updated}");
        assert!(updated.contains("<h1>Home</h1>"));
        assert!(updated.ends_with("}\n"));
    }

    #[test]
    fn home_without_the_demo_is_unchanged() {
        let plain = "export function Home() {\n  return <h1>Home</h1>\n}\n";
        assert_eq!(without_api_demo(plain), plain);
    }

    #[test]
    fn removes_everything_then_is_a_no_op() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("apps/api/src")).unwrap();
        std::fs::write(root.join("apps/api/Cargo.toml"), "[package]\n").unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\n  \"apps/api\",\n  \"apps/cli\",\n]\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("apps/web/src/components")).unwrap();
        std::fs::create_dir_all(root.join("apps/web/src/api")).unwrap();
        std::fs::create_dir_all(root.join("apps/web/src/pages")).unwrap();
        for file in WEB_API_FILES {
            std::fs::write(root.join(file), "x").unwrap();
        }
        std::fs::write(root.join(HOME_PAGE), HOME).unwrap();

        let changes = remove_api(root).unwrap();
        assert_ne!(changes, Vec::<String>::new());
        assert!(!root.join("apps/api").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("Cargo.toml")).unwrap(),
            "[workspace]\nmembers = [\n  \"apps/cli\",\n]\n"
        );
        for file in WEB_API_FILES {
            assert!(!root.join(file).exists(), "{file}");
        }
        assert!(!root.join("apps/web/src/components").exists());
        assert!(!root.join("apps/web/src/api").exists());
        let home = std::fs::read_to_string(root.join(HOME_PAGE)).unwrap();
        assert!(!home.contains("ApiHello"));

        assert_eq!(remove_api(root).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn keeps_directories_that_hold_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("apps/web/src/components")).unwrap();
        std::fs::write(root.join(WEB_API_FILES[0]), "x").unwrap();
        std::fs::write(root.join("apps/web/src/components/Other.tsx"), "x").unwrap();

        remove_api(root).unwrap();
        assert!(root.join("apps/web/src/components/Other.tsx").exists());
    }

    #[hegel::test]
    fn prop_without_api_demo_is_idempotent_on_any_text(tc: TestCase) {
        let text = tc.draw(gs::text());
        let once = without_api_demo(&text);
        assert_eq!(without_api_demo(&once), once);
    }

    #[hegel::test]
    fn prop_without_api_demo_removes_every_demo_line(tc: TestCase) {
        let lines = tc.draw(gs::vecs(gs::sampled_from(&[
            "import { ApiHello } from '../components/ApiHello'",
            "      <ApiHello />",
            "",
            "  <h1>Home</h1>",
        ])));
        let mut contents = lines.join("\n");
        if tc.draw(gs::booleans()) {
            contents.push('\n');
        }
        let updated = without_api_demo(&contents);
        for line in updated.lines() {
            let line = line.trim();
            assert!(
                !line.starts_with("import { ApiHello }") && line != "<ApiHello />",
                "{updated:?}"
            );
        }
        assert_eq!(without_api_demo(&updated), updated);
        // Only one direction: removing an unterminated last line can leave the
        // newline that separated it from a kept blank line as the file's end
        // (see `removing_the_unterminated_last_line_keeps_its_separator`).
        if contents.ends_with('\n') {
            assert!(updated.ends_with('\n'), "{updated:?}");
        }
    }

    #[test]
    fn removing_the_unterminated_last_line_keeps_its_separator() {
        let contents = "  <h1>Home</h1>\n\nimport { ApiHello } from '../components/ApiHello'";
        assert_eq!(without_api_demo(contents), "  <h1>Home</h1>\n");
    }
}
