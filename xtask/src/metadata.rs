//! The Cargo workspace as `cargo metadata` describes it, for the architecture and dependency checks.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use serde::Deserialize;

/// A workspace member.
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Package {
    pub(crate) name: String,
    pub(crate) manifest_path: PathBuf,
    pub(crate) dependencies: Vec<Dependency>,
    pub(crate) targets: Vec<Target>,
}

/// A dependency written in a member's `Cargo.toml`.
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Dependency {
    pub(crate) name: String,
    /// Set when the dependency is a folder in this repository.
    pub(crate) path: Option<PathBuf>,
    /// `None` for a normal dependency, else `dev` or `build`.
    #[serde(default)]
    pub(crate) kind: Option<String>,
    /// The features the manifest switches on in the dependency.
    #[serde(default)]
    pub(crate) features: Vec<String>,
}

/// A library, binary or other target of a package.
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Target {
    /// The name Cargo gives the target, which the test runner names its test program by (`bb_store`
    /// for the library of `bb-store`, `bugaboo` for a `[[bin]]`, `preview` for `tests/preview.rs`).
    pub(crate) name: String,
    pub(crate) kind: Vec<String>,
    pub(crate) src_path: PathBuf,
}

impl Package {
    /// The crate roots that ship code: libraries, binaries and procedural macros.
    pub(crate) fn roots(&self) -> impl Iterator<Item = &Path> {
        self.targets
            .iter()
            .filter(|target| {
                target
                    .kind
                    .iter()
                    .any(|kind| matches!(kind.as_str(), "lib" | "bin" | "proc-macro"))
            })
            .map(|target| target.src_path.as_path())
    }
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    /// The build folder cargo uses: from `CARGO_TARGET_DIR` or `build.target-dir` (ADR-0024), else
    /// `target`. Absent in the short examples of the tests.
    #[serde(default)]
    target_directory: PathBuf,
}

/// Runs `cargo metadata <options> --format-version 1` in `root` and returns what it printed.
pub(crate) fn cargo_metadata(root: &Path, options: &[&str]) -> anyhow::Result<String> {
    let out = crate::tools::command("cargo")
        .arg("metadata")
        .args(options)
        .args(["--format-version", "1"])
        .current_dir(root)
        .output()
        .context("could not run cargo; is Rust installed?")?;
    if !out.status.success() {
        bail!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Runs `cargo metadata --no-deps` in `root` and reads what it says.
fn run(root: &Path) -> anyhow::Result<Metadata> {
    read(&cargo_metadata(root, &["--no-deps"])?)
}

/// Runs `cargo metadata --no-deps` in `root` and returns the workspace members.
pub(crate) fn load(root: &Path) -> anyhow::Result<Vec<Package>> {
    Ok(run(root)?.packages)
}

/// The build folder of the workspace in `root`, as cargo says it (an absolute path).
pub(crate) fn target_directory(root: &Path) -> anyhow::Result<PathBuf> {
    let folder = run(root)?.target_directory;
    if folder.as_os_str().is_empty() {
        bail!("cargo metadata did not name the build folder");
    }
    Ok(folder)
}

/// One package of the full `cargo metadata` output.
#[derive(Deserialize)]
struct Resolved {
    id: String,
    name: String,
    version: String,
    /// `None` for packages that are folders in this repository.
    source: Option<String>,
}

#[derive(Deserialize)]
struct Link {
    pkg: String,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Link>,
}

#[derive(Deserialize)]
struct Graph {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct FullMetadata {
    packages: Vec<Resolved>,
    workspace_members: Vec<String>,
    resolve: Graph,
}

/// Name -> the versions that workspace members really depend on directly (the locked packages).
pub(crate) type DirectVersions =
    std::collections::BTreeMap<String, std::collections::BTreeSet<String>>;

/// Runs `cargo metadata` with the resolved graph and returns the locked version of every
/// external package a workspace member lists as a dependency.
pub(crate) fn load_direct_versions(root: &Path) -> anyhow::Result<DirectVersions> {
    direct_versions(&cargo_metadata(root, &["--locked"])?)
}

/// Where a package of the full `cargo metadata` output came from and where its sources are.
#[derive(Deserialize)]
struct Located {
    /// `None` for packages that are folders in this repository.
    source: Option<String>,
    manifest_path: PathBuf,
}

#[derive(Deserialize)]
struct Placed {
    packages: Vec<Located>,
    workspace_root: PathBuf,
    target_directory: PathBuf,
}

/// The folders a build of the workspace reads its sources from and writes into, as cargo names
/// them to the compiler.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BuildFolders {
    pub(crate) workspace: PathBuf,
    pub(crate) target: PathBuf,
    /// The home of cargo, which holds the sources of the dependencies from a registry; `None`
    /// when no dependency comes from one.
    pub(crate) cargo_home: Option<PathBuf>,
}

/// Runs `cargo metadata` in `root` and returns the folders a build reads from and writes into.
pub(crate) fn build_folders(root: &Path) -> anyhow::Result<BuildFolders> {
    build_folders_from(&cargo_metadata(root, &["--locked"])?)
}

fn build_folders_from(json: &str) -> anyhow::Result<BuildFolders> {
    let placed: Placed = serde_json::from_str(json).context("unreadable cargo metadata")?;
    let cargo_home = placed
        .packages
        .iter()
        .filter(|package| {
            package.source.as_deref().is_some_and(|source| {
                source.starts_with("registry+") || source.starts_with("sparse+")
            })
        })
        .find_map(|package| registry_home(&package.manifest_path));
    Ok(BuildFolders {
        workspace: placed.workspace_root,
        target: placed.target_directory,
        cargo_home,
    })
}

/// The home of cargo from the manifest of a package of a registry, which cargo unpacks into
/// `<home>/registry/src/<registry>/<package>/Cargo.toml`.
fn registry_home(manifest: &Path) -> Option<PathBuf> {
    let registry = manifest.ancestors().nth(4)?;
    if registry.file_name()? != "registry" {
        return None;
    }
    registry.parent().map(Path::to_path_buf)
}

pub(crate) fn direct_versions(json: &str) -> anyhow::Result<DirectVersions> {
    let metadata: FullMetadata = serde_json::from_str(json).context("unreadable cargo metadata")?;
    let mut versions = DirectVersions::new();
    for node in metadata
        .resolve
        .nodes
        .iter()
        .filter(|node| metadata.workspace_members.contains(&node.id))
    {
        for link in &node.deps {
            let package = metadata
                .packages
                .iter()
                .find(|package| package.id == link.pkg && package.source.is_some());
            if let Some(package) = package {
                versions
                    .entry(package.name.clone())
                    .or_default()
                    .insert(package.version.clone());
            }
        }
    }
    Ok(versions)
}

fn read(json: &str) -> anyhow::Result<Metadata> {
    serde_json::from_str(json).context("unreadable cargo metadata")
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::{Dependency, Package, Target};
    use std::path::PathBuf;

    /// A package named `name` that depends (normally) on the workspace crates in `deps`.
    pub(crate) fn package(name: &str, deps: &[&str]) -> Package {
        Package {
            name: name.to_owned(),
            manifest_path: PathBuf::from(format!("crates/{name}/Cargo.toml")),
            dependencies: deps
                .iter()
                .map(|dep| Dependency {
                    name: (*dep).to_owned(),
                    path: Some(PathBuf::from(format!("crates/{dep}"))),
                    kind: None,
                    features: Vec::new(),
                })
                .collect(),
            targets: vec![Target {
                name: name.replace('-', "_"),
                kind: vec!["lib".to_owned()],
                src_path: PathBuf::from(format!("crates/{name}/src/lib.rs")),
            }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_of_cargo_is_where_the_registry_unpacks_the_dependencies() {
        let json = serde_json::json!({
            "packages": [
                {"source": null, "manifest_path": "/work/bugaboo/crates/a/Cargo.toml"},
                {"source": "git+https://example.com/b", "manifest_path": "/cargo-home/git/checkouts/b-1/abc/Cargo.toml"},
                {"source": "registry+https://github.com/rust-lang/crates.io-index", "manifest_path": "/cargo-home/registry/src/index.crates.io-1/c-1.0.0/Cargo.toml"},
            ],
            "workspace_root": "/work/bugaboo",
            "target_directory": "/work/bugaboo/target",
        });
        assert_eq!(
            build_folders_from(&json.to_string()).unwrap(),
            BuildFolders {
                workspace: PathBuf::from("/work/bugaboo"),
                target: PathBuf::from("/work/bugaboo/target"),
                cargo_home: Some(PathBuf::from("/cargo-home")),
            }
        );
        let alone = serde_json::json!({
            "packages": [{"source": null, "manifest_path": "/work/bugaboo/crates/a/Cargo.toml"}],
            "workspace_root": "/work/bugaboo",
            "target_directory": "/work/bugaboo/target",
        });
        assert_eq!(
            build_folders_from(&alone.to_string()).unwrap().cargo_home,
            None
        );
    }

    #[test]
    fn direct_versions_ignore_transitive_duplicates() {
        let json = r#"{
            "packages": [
              {"id":"app 0.0.0 (path+file:///a)","name":"app","version":"0.0.0","source":null},
              {"id":"x 1.0.0 (registry+r)","name":"x","version":"1.0.0","source":"registry+r"},
              {"id":"x 2.0.0 (registry+r)","name":"x","version":"2.0.0","source":"registry+r"}
            ],
            "workspace_members": ["app 0.0.0 (path+file:///a)"],
            "resolve": {"nodes": [
              {"id":"app 0.0.0 (path+file:///a)","deps":[{"pkg":"x 2.0.0 (registry+r)"}]},
              {"id":"x 2.0.0 (registry+r)","deps":[{"pkg":"x 1.0.0 (registry+r)"}]}
            ]}
        }"#;
        let versions = direct_versions(json).unwrap();
        assert_eq!(versions["x"].iter().collect::<Vec<_>>(), ["2.0.0"]);
        assert!(!versions.contains_key("app"));
    }

    #[test]
    fn this_workspace_is_readable() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let packages = load(root).unwrap();
        assert!(packages.iter().any(|package| package.name == "xtask"));
        assert!(packages.iter().any(|package| package.name == "bb-core"));
    }
}
