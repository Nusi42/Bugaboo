//! The external tools (`tools/dev/tools.toml`): where they live and how checks run them.
//!
//! Tools are installed by `cargo xtask setup` into `.tools/bin` (ADR-0014, ADR-0024). Checks find
//! them only there (or in `node_modules/.bin` for npm tools) and never fall back to the PATH, so
//! every machine runs the pinned versions.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use serde::Deserialize;

use crate::checks::Finding;
use crate::repo::Repo;

/// The tool list, relative to the repository root.
pub(crate) const TOOLS_PATH: &str = "tools/dev/tools.toml";

/// Where setup puts tools, relative to the repository root.
pub(crate) const TOOLS_DIR: &str = ".tools";

#[derive(Deserialize)]
struct File {
    tool: Vec<Tool>,
}

/// One pinned tool.
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Tool {
    pub(crate) name: String,
    pub(crate) kind: String,
    #[serde(rename = "crate")]
    pub(crate) crate_name: Option<String>,
    pub(crate) version: String,
    #[serde(rename = "windows-x64")]
    pub(crate) windows_x64: Option<Download>,
    #[serde(rename = "linux-x64")]
    pub(crate) linux_x64: Option<Download>,
    /// `bundle` tools: the folders of the archive that are unpacked into `.tools/<name>/`.
    #[serde(default)]
    pub(crate) folders: Vec<String>,
    /// `bundle` tools: programs that must exist when the platform has no download.
    #[serde(default, rename = "system-programs")]
    pub(crate) system_programs: Vec<String>,
    /// `bundle` tools: a command that prints the folder of the programs (`pg_config --bindir`),
    /// asked when they are not on the PATH. The system names the folder; it is never written down.
    #[serde(default, rename = "system-folder-command")]
    pub(crate) system_folder_command: Vec<String>,
    /// `bundle` tools: how to install the system program, shown when it is missing.
    #[serde(rename = "system-hint")]
    pub(crate) system_hint: Option<String>,
}

/// A prebuilt archive and the checksum it must have.
#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Download {
    pub(crate) url: String,
    pub(crate) sha256: String,
}

impl Tool {
    /// The archive for the platform xtask runs on, if the list has one.
    pub(crate) fn download_if_any(&self) -> Option<&Download> {
        if cfg!(windows) {
            self.windows_x64.as_ref()
        } else {
            self.linux_x64.as_ref()
        }
    }

    /// The archive for the platform xtask runs on.
    pub(crate) fn download(&self) -> anyhow::Result<&Download> {
        let platform = if cfg!(windows) {
            "windows-x64"
        } else {
            "linux-x64"
        };
        self.download_if_any().with_context(|| {
            format!(
                "{} has no download for {platform} in {TOOLS_PATH}. Add one with its sha256.",
                self.name
            )
        })
    }
}

/// Reads the pinned tool list.
pub(crate) fn load(repo: &Repo) -> anyhow::Result<Vec<Tool>> {
    let path = repo.path(TOOLS_PATH);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("could not read {}", path.display()))?;
    parse(&text).with_context(|| format!("{TOOLS_PATH} is not valid"))
}

pub(crate) fn parse(text: &str) -> anyhow::Result<Vec<Tool>> {
    let file: File = toml::from_str(text)?;
    for tool in &file.tool {
        for download in [&tool.windows_x64, &tool.linux_x64].into_iter().flatten() {
            if !download.url.starts_with("https://") {
                anyhow::bail!(
                    "{}: the download URL {} must use https.",
                    tool.name,
                    download.url
                );
            }
        }
    }
    Ok(file.tool)
}

/// The repository that owns this xtask and its `.tools` folder.
///
/// Checks that run on a copy of the repository (the examples in the tests) still use these tools.
fn home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// The folder setup keeps the downloaded archives in.
pub(crate) fn cache_dir(root: &Path) -> PathBuf {
    root.join(TOOLS_DIR).join("cache")
}

/// The folder setup installs binaries into.
pub(crate) fn bin_dir(root: &Path) -> PathBuf {
    root.join(TOOLS_DIR).join("bin")
}

pub(crate) fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// Finds an installed tool, or says how to install it.
pub(crate) fn find(name: &str) -> Result<PathBuf, Finding> {
    let root = home();
    let npm_name = if cfg!(windows) {
        format!("{name}.cmd")
    } else {
        name.to_owned()
    };
    [
        bin_dir(&root).join(exe(name)),
        root.join("node_modules").join(".bin").join(npm_name),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
    .ok_or_else(|| {
        Finding::general(format!(
            "The tool `{name}` is not installed. Run the command again: `cargo xtask dev` \
             installs the tools that running needs, `cargo xtask setup` all of them."
        ))
    })
}

/// The `PATH` with the folder of the pinned tools in front, for a program that finds its helpers
/// on the `PATH`: `cargo nextest` is the program `cargo-nextest` that cargo looks for there. The
/// pinned version is found first, so every machine runs the same one.
pub(crate) fn path_with_tools(root: &Path) -> anyhow::Result<std::ffi::OsString> {
    let existing = std::env::var_os("PATH").unwrap_or_default();
    path_with_folder(&bin_dir(root), &existing)
}

fn path_with_folder(
    folder: &Path,
    existing: &std::ffi::OsStr,
) -> anyhow::Result<std::ffi::OsString> {
    let parts = std::iter::once(folder.to_path_buf()).chain(std::env::split_paths(existing));
    std::env::join_paths(parts).context("a folder of the PATH contains a separator")
}

/// Runs `work` for every item at the same time, and returns the results in the order of the items.
/// The first error (in that order) is the result when any run fails.
pub(crate) fn side_by_side<T: Sync, R: Send>(
    items: &[T],
    work: impl Fn(&T) -> anyhow::Result<R> + Sync,
) -> anyhow::Result<Vec<R>> {
    // Every run is waited for, whatever the others did.
    let results: Vec<anyhow::Result<R>> = std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .iter()
            .map(|item| {
                let work = &work;
                scope.spawn(move || work(item))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| anyhow::bail!("a run that went side by side panicked"))
            })
            .collect()
    });
    let failed = results.iter().filter(|result| result.is_err()).count();
    let mut values = Vec::new();
    let mut first: Option<anyhow::Error> = None;
    for result in results {
        match result {
            Ok(value) => values.push(value),
            Err(error) => {
                if first.is_none() {
                    first = Some(error);
                }
            }
        }
    }
    match first {
        None => Ok(values),
        Some(error) if failed > 1 => Err(error.context(format!(
            "{} more of the runs side by side failed too",
            failed - 1
        ))),
        Some(error) => Err(error),
    }
}

/// Runs `work` for every item, the items cut into as many groups as the computer has cores and the
/// groups side by side, and returns the results in the order of the items. For many small pieces
/// of work, such as reading every file of the code, where a thread for each would cost more than
/// the work. The first error (in that order) is the result when any run fails.
pub(crate) fn in_groups<'a, T: Sync, R: Send>(
    items: &'a [T],
    work: impl Fn(&'a T) -> anyhow::Result<R> + Sync,
) -> anyhow::Result<Vec<R>> {
    let size = items.len().div_ceil(crate::runner::workers()).max(1);
    let groups: Vec<&'a [T]> = items.chunks(size).collect();
    let done = side_by_side(&groups, |group| {
        group.iter().map(&work).collect::<anyhow::Result<Vec<R>>>()
    })?;
    Ok(done.into_iter().flatten().collect())
}

/// How long a program gets to stop after being asked to, before it is killed.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// Starts the program in its own process group (Unix), so it and what it starts can be
/// stopped together. On Windows `taskkill /T` stops the whole tree instead.
pub(crate) fn spawn_in_group(command: &mut Command, what: &str) -> anyhow::Result<Child> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    command
        .spawn()
        .with_context(|| format!("could not start the {what}"))
}

/// Stops the program and everything it started (`npm` starts `node`), and waits for it.
pub(crate) fn stop_tree(child: &mut Child) {
    if cfg!(windows) {
        let _ = command("taskkill")
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .output();
    } else {
        // A negative id addresses the whole process group.
        let _ = command("kill")
            .args(["-TERM", "--", &format!("-{}", child.id())])
            .output();
        let deadline = Instant::now() + STOP_GRACE;
        while Instant::now() < deadline && matches!(child.try_wait(), Ok(None)) {
            sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// What a finished tool run printed.
pub(crate) struct Output {
    pub(crate) success: bool,
    /// Standard output and standard error together, trimmed.
    pub(crate) text: String,
    /// Standard output alone, trimmed, for tools that print a report there and warnings elsewhere.
    pub(crate) stdout: String,
}

/// The variable that names the build folder of cargo.
pub(crate) const TARGET_DIR_VARIABLE: &str = "CARGO_TARGET_DIR";

/// The build folder of the run, made absolute when it is relative, for every program xtask starts
/// (through [`command`]). Cargo reads a relative `CARGO_TARGET_DIR` from the folder it runs in, and
/// the compile-fail tests run cargo from the folder of their crate (trybuild must: it reads its
/// cases from there), so a relative one would put a build inside each crate. Made absolute here,
/// from the folder xtask was started in, as cargo read it for xtask itself, it is the same folder
/// everywhere. None when the variable is not set or is absolute already.
pub(crate) fn absolute_target_dir() -> Option<(&'static str, PathBuf)> {
    let named = std::env::var_os(TARGET_DIR_VARIABLE)?;
    let here = std::env::current_dir().ok()?;
    target_dir_from(Path::new(&named), &here).map(|folder| (TARGET_DIR_VARIABLE, folder))
}

/// A program to start, with the build folder of the run as an absolute path: the only way xtask
/// starts a program, so every cargo it starts, however deep, builds in the same folder.
pub(crate) fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command.envs(absolute_target_dir());
    command
}

/// The build folder `named` from the folder `here`, when it is relative.
pub(crate) fn target_dir_from(named: &Path, here: &Path) -> Option<PathBuf> {
    (!named.is_absolute()).then(|| here.join(named))
}

/// Runs a program in `cwd` and collects its output.
pub(crate) fn run(program: &Path, args: &[&str], cwd: &Path) -> anyhow::Result<Output> {
    run_with_env(program, args, cwd, &[])
}

/// Like [`run`], with extra environment variables.
pub(crate) fn run_with_env(
    program: &Path,
    args: &[&str],
    cwd: &Path,
    env: &[(&str, &str)],
) -> anyhow::Result<Output> {
    let out = command(program)
        .args(args)
        .envs(env.iter().copied())
        .current_dir(cwd)
        .output()
        .with_context(|| format!("could not start {}", program.display()))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut text = stdout.clone();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(Output {
        success: out.status.success(),
        text: text.trim().to_owned(),
        stdout: stdout.trim().to_owned(),
    })
}

/// The config of cargo deny, relative to the repository root: the one source of the license allow
/// list (DEP-LICENSES) and of the accepted advisories (SEC-ADVISORIES).
pub(crate) const DENY_CONFIG: &str = "deny.toml";

/// Runs `cargo deny` with [`DENY_CONFIG`] over the whole workspace, so the way it is started
/// exists once. `options` go before `check`, `check` after it. A missing tool is a finding.
pub(crate) fn cargo_deny(
    root: &Path,
    options: &[&str],
    check: &[&str],
) -> anyhow::Result<Result<Output, Finding>> {
    // The master marks Cargo with a program that refuses to compile; reading the dependencies
    // (`cargo metadata` inside cargo-deny) compiles nothing, so the wrapper is switched off here.
    let program = match find("cargo-deny") {
        Ok(program) => program,
        Err(missing) => return Ok(Err(missing)),
    };
    let mut args = vec!["--workspace", "--config", DENY_CONFIG];
    args.extend_from_slice(options);
    args.push("check");
    args.extend_from_slice(check);
    Ok(Ok(run_with_env(
        &program,
        &args,
        root,
        &[("RUSTC_WRAPPER", "")],
    )?))
}

/// Runs an installed tool in `cwd`; a missing tool is a finding, never a silent skip.
pub(crate) fn run_installed(
    name: &str,
    args: &[&str],
    cwd: &Path,
) -> anyhow::Result<Result<Output, Finding>> {
    match find(name) {
        Ok(program) => Ok(Ok(run(&program, args, cwd)?)),
        Err(finding) => Ok(Err(finding)),
    }
}

/// Turns a failed tool run into findings: one finding with the tool's own words.
pub(crate) fn findings_from(run: Result<Output, Finding>, fix: &str) -> Vec<Finding> {
    match run {
        Err(missing) => vec![missing],
        Ok(output) if output.success => Vec::new(),
        Ok(output) => {
            let mut message = String::from(fix);
            message.push('\n');
            message.push_str(&shorten(&output.text, 60));
            vec![Finding::general(message)]
        }
    }
}

/// A tool that checks the files named on its command line: the one way the checks of Markdown,
/// TOML, spelling, links and workflows run theirs.
pub(crate) struct FileTool {
    /// The installed program.
    pub(crate) program: &'static str,
    /// Its arguments before the files.
    pub(crate) args: &'static [&'static str],
    /// The arguments that stand for the files when the whole repository is checked.
    pub(crate) whole: &'static [&'static str],
    /// What to do about a problem, in plain words.
    pub(crate) fix: String,
    /// Takes out of the output what is no finding (a tool that logs its progress on the same
    /// stream); `None` keeps it all.
    pub(crate) clean: Option<fn(&str) -> String>,
}

impl FileTool {
    /// Runs the tool on `files`, or on the whole repository for `None`. No file is no finding.
    pub(crate) fn check(
        &self,
        root: &Path,
        files: Option<&[String]>,
    ) -> anyhow::Result<Vec<Finding>> {
        let mut args: Vec<&str> = self.args.to_vec();
        match files {
            Some([]) => return Ok(Vec::new()),
            Some(files) => args.extend(files.iter().map(String::as_str)),
            None => args.extend(self.whole),
        }
        let output = run_installed(self.program, &args, root)?.map(|mut output| {
            if let Some(clean) = self.clean {
                output.text = clean(&output.text);
            }
            output
        });
        Ok(findings_from(output, &self.fix))
    }
}

/// Keeps at most `lines` lines of tool output so a failure stays readable.
fn shorten(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    for line in all.iter().take(lines) {
        let _ = writeln!(out, "        {line}");
    }
    if all.len() > lines {
        let _ = writeln!(out, "        … and {} more lines.", all.len() - lines);
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_tools_come_first_on_the_path() {
        let tools = std::env::temp_dir().join("tools-bin");
        let other = std::env::temp_dir().join("other-bin");
        let joined = path_with_folder(&tools, other.as_os_str()).unwrap();
        let parts: Vec<_> = std::env::split_paths(&joined).collect();
        assert_eq!(parts, [tools, other]);
    }

    #[test]
    fn a_relative_build_folder_is_handed_on_from_where_xtask_started() {
        let here = std::env::temp_dir().join("work");
        assert_eq!(
            target_dir_from(Path::new(".work/target"), &here),
            Some(here.join(".work/target"))
        );
        // An absolute one is the same folder from anywhere, so it is left as it is.
        assert_eq!(
            target_dir_from(&here.join("target"), Path::new("elsewhere")),
            None
        );
    }

    #[test]
    fn real_tool_list_parses_and_has_downloads_for_both_platforms() {
        let text = include_str!("../../tools/dev/tools.toml");
        let tools = parse(text).unwrap();
        assert!(tools.iter().any(|tool| tool.name == "taplo"));
        for tool in tools.iter().filter(|tool| tool.kind == "download") {
            assert!(
                tool.windows_x64.is_some(),
                "{} lacks windows-x64",
                tool.name
            );
            assert!(tool.linux_x64.is_some(), "{} lacks linux-x64", tool.name);
        }
    }

    #[test]
    fn bad_example_plain_http_download_is_refused() {
        let text = "[[tool]]\nname = \"t\"\nkind = \"download\"\nversion = \"1\"\n\
                    linux-x64 = { url = \"http://example.test/t.tar.gz\", sha256 = \"00\" }\n";
        assert!(parse(text).is_err());
    }

    #[test]
    fn missing_tool_names_the_fix() {
        let finding = find("no-such-tool-anywhere").err().unwrap();
        assert!(finding.message.contains("cargo xtask setup"));
    }

    #[test]
    fn shorten_cuts_long_output() {
        let long = (0..100)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(shorten(&long, 3).contains("97 more lines"));
    }

    #[test]
    fn side_by_side_keeps_the_order_of_the_items() {
        // The first item takes longest, so it ends last.
        let results = side_by_side(&[30_u64, 10, 0], |&wait| {
            sleep(Duration::from_millis(wait));
            Ok(wait)
        })
        .unwrap();
        assert_eq!(results, [30, 10, 0]);
    }

    #[test]
    fn in_groups_keeps_the_order_of_more_items_than_cores() {
        let items: Vec<usize> = (0..crate::runner::workers() * 3 + 1).collect();
        let results = in_groups(&items, |&number| Ok(number * 2)).unwrap();
        assert_eq!(
            results,
            items.iter().map(|number| number * 2).collect::<Vec<_>>()
        );
        assert!(
            in_groups(&[] as &[u8], |&number| Ok(number))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn bad_example_in_groups_fails_when_one_item_fails() {
        let items: Vec<usize> = (0..100).collect();
        let error = in_groups(&items, |&number| {
            anyhow::ensure!(number != 57, "number {number} failed");
            Ok(number)
        })
        .unwrap_err();
        assert!(format!("{error:#}").contains("number 57 failed"));
    }

    #[test]
    fn bad_example_side_by_side_fails_when_one_fails() {
        let error = side_by_side(&[1, 2, 3], |&number| {
            anyhow::ensure!(number != 2, "number {number} failed");
            Ok(number)
        })
        .unwrap_err();
        assert!(format!("{error:#}").contains("number 2 failed"));
    }

    #[test]
    fn bad_example_side_by_side_reports_a_panic_as_an_error() {
        let error =
            side_by_side(&[1], |_| -> anyhow::Result<u8> { panic!("on purpose") }).unwrap_err();
        assert!(format!("{error:#}").contains("panicked"));
    }

    #[test]
    fn bad_example_side_by_side_names_the_first_failure_and_counts_the_others() {
        let error = side_by_side(&[1, 2, 3], |&number| -> anyhow::Result<u8> {
            match number {
                1 => Ok(1),
                2 => anyhow::bail!("number 2 failed"),
                _ => panic!("on purpose"),
            }
        })
        .unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("number 2 failed"), "{text}");
        assert!(
            text.contains("1 more of the runs side by side failed too"),
            "{text}"
        );
    }
}
