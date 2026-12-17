//! Runs the `generators` binary end-to-end in a temporary repo layout.

use std::path::Path;
use std::process::{Command, Output};

fn generate(repo: &Path, args: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_generators"))
        .current_dir(repo)
        .arg("render-deploy")
        .args(args)
        .output()
        .expect("run generators");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(repo)
        .args(args)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?}");
}

fn dir_name(repo: &Path) -> String {
    repo.file_name().unwrap().to_str().unwrap().to_owned()
}

#[test]
fn render_deploy_writes_dockerfile_and_render_yaml() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/foo")).unwrap();

    let out = generate(repo.path(), &["foo"]);

    // No git remote: the service name falls back to the directory name.
    let repo_name = dir_name(repo.path());
    let dockerfile = std::fs::read_to_string(repo.path().join("apps/foo/Dockerfile")).unwrap();
    assert!(dockerfile.contains("--package foo"));

    let yaml = std::fs::read_to_string(repo.path().join("render.yaml")).unwrap();
    assert!(yaml.contains(&format!("name: \"{repo_name}-foo\"")));
    assert!(yaml.contains("dockerfilePath: apps/foo/Dockerfile"));

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("✓ Created Dockerfile"));
    assert!(stdout.contains("✓ Updated render.yaml"));
    assert!(stdout.contains("render ea blueprints create"));
    assert!(!stdout.contains("dashboard.render.com"));
}

#[test]
fn render_deploy_names_services_after_the_origin_remote() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/foo")).unwrap();
    git(repo.path(), &["init", "-q"]);
    git(
        repo.path(),
        &[
            "remote",
            "add",
            "origin",
            "git@github.com:acme/real-repo.git",
        ],
    );

    generate(repo.path(), &["foo"]);

    let yaml = std::fs::read_to_string(repo.path().join("render.yaml")).unwrap();
    assert!(yaml.contains(r#"name: "real-repo-foo""#), "{yaml}");
    assert!(!yaml.contains(&dir_name(repo.path())), "{yaml}");
}

#[test]
fn render_deploy_leaves_an_existing_dockerfile_alone() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/foo")).unwrap();
    let dockerfile = repo.path().join("apps/foo/Dockerfile");
    std::fs::write(&dockerfile, "FROM scratch\n").unwrap();

    let out = generate(repo.path(), &["foo"]);

    assert_eq!(
        std::fs::read_to_string(&dockerfile).unwrap(),
        "FROM scratch\n"
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("leaving it unchanged"));
}

#[test]
fn render_deploy_static_skips_dockerfile() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/web")).unwrap();

    generate(repo.path(), &["web", "--static"]);

    assert!(!repo.path().join("apps/web/Dockerfile").exists());
    let yaml = std::fs::read_to_string(repo.path().join("render.yaml")).unwrap();
    assert!(yaml.contains("runtime: static"));
    assert!(yaml.contains("staticPublishPath: apps/web/dist\n"));
    assert!(!yaml.contains("VITE_API_BASE_URL"));
}

#[test]
fn render_deploy_wires_web_and_api_to_each_other() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/api")).unwrap();
    std::fs::create_dir_all(repo.path().join("apps/web")).unwrap();
    git(repo.path(), &["init", "-q"]);
    git(
        repo.path(),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/shop.git",
        ],
    );

    generate(repo.path(), &["api", "--web", "web"]);
    generate(repo.path(), &["web", "--static", "--api", "api"]);

    let yaml = std::fs::read_to_string(repo.path().join("render.yaml")).unwrap();
    let own = |name: &str| {
        yaml.lines()
            .filter(|l| *l == format!("    name: \"{name}\""))
            .count()
    };
    assert_eq!(own("shop-api"), 1, "{yaml}");
    assert_eq!(own("shop-web"), 1, "{yaml}");
    assert!(yaml.contains("key: ALLOWED_ORIGIN"), "{yaml}");
    assert!(yaml.contains("key: VITE_API_BASE_URL"), "{yaml}");
}

#[test]
fn render_deploy_rejects_a_missing_sibling() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/web")).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_generators"))
        .current_dir(repo.path())
        .args(["render-deploy", "web", "--static", "--api", "nope"])
        .output()
        .expect("run generators");
    assert!(!out.status.success());
    assert!(!repo.path().join("render.yaml").exists());
}

#[test]
fn render_deploy_static_warns_when_an_unwired_api_exists() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/api")).unwrap();
    std::fs::create_dir_all(repo.path().join("apps/web")).unwrap();

    let out = generate(repo.path(), &["web", "--static"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("--api was not given"), "{stdout}");
    assert!(stdout.contains("remove-api"), "{stdout}");

    let wired = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(wired.path().join("apps/api")).unwrap();
    std::fs::create_dir_all(wired.path().join("apps/web")).unwrap();
    let out = generate(wired.path(), &["web", "--static", "--api", "api"]);
    assert!(!String::from_utf8_lossy(&out.stdout).contains("--api was not given"));
}

#[test]
fn remove_api_then_static_deploy_is_a_plain_static_site() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join("apps/api/src")).unwrap();
    std::fs::create_dir_all(repo.path().join("apps/web/src/pages")).unwrap();
    std::fs::write(
        repo.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\n  \"apps/api\",\n  \"generators\",\n]\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_generators"))
        .current_dir(repo.path())
        .arg("remove-api")
        .output()
        .expect("run generators");
    assert!(out.status.success());
    assert!(!repo.path().join("apps/api").exists());
    let manifest = std::fs::read_to_string(repo.path().join("Cargo.toml")).unwrap();
    assert!(!manifest.contains("apps/api"), "{manifest}");

    let out = generate(repo.path(), &["web", "--static"]);
    assert!(!String::from_utf8_lossy(&out.stdout).contains("--api was not given"));
    let yaml = std::fs::read_to_string(repo.path().join("render.yaml")).unwrap();
    assert!(yaml.contains("runtime: static"));
    assert!(!yaml.contains("env: docker"));
}
