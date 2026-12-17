//! The roots of the programs of a crate: the files Cargo builds by themselves.

/// Whether Cargo builds the file by itself: `src/lib.rs`, `src/main.rs` or `build.rs` of a crate, a
/// file of its `src/bin/`, `tests/`, `benches/` or `examples/`, or the `main.rs` of a folder there.
pub(super) fn is_root(path: &str) -> bool {
    let Some(rest) = below_the_crate(path) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    matches!(
        parts.as_slice(),
        ["src", "lib.rs" | "main.rs"]
            | ["build.rs"]
            | ["src", "bin", _]
            | ["tests" | "benches" | "examples", _]
            | ["src", "bin", _, "main.rs"]
            | ["tests" | "benches" | "examples", _, "main.rs"]
    )
}

/// The path below the folder of its crate: `crates/<crate>/…`, or a folder of its own at the top
/// of the repository (`xtask/…`).
fn below_the_crate(path: &str) -> Option<&str> {
    let depth = if path.starts_with("crates/") { 2 } else { 1 };
    let (end, _) = path.match_indices('/').nth(depth - 1)?;
    Some(&path[end + 1..])
}
