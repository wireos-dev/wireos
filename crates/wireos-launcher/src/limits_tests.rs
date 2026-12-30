//! The limits as the kernel applies them. Each test runs once more in a
//! transient scope of the user's systemd manager, with its cgroup
//! delegated, as `wireos-server` is run; where there is no user manager
//! they are skipped, and say so.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::limits::testing::in_delegated_scope;
use crate::limits::*;
use crate::process::ProcessLink;
use crate::sandbox::Sandbox;
use viewwire_sdk::Link;

/// The cgroup delegated to this test, with this process in its leaf
/// `test`, or `None` where this is not the process that is to do the
/// test `name`.
fn delegated(name: &str) -> Option<Cgroups> {
    in_delegated_scope(&format!("limits_tests::{name}")).then(|| Cgroups::take("test").unwrap())
}

/// `sh` running `script` in the sandbox of an app.
fn sandboxed(script: &str) -> Command {
    let mut command = Sandbox::Bubblewrap.command(Path::new("/bin/sh")).unwrap();
    command.args(["-c", script]);
    command
}

/// Waits until `done` says so.
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether process `pid` runs: a zombie, which waits for its new
/// parent to collect it, has ended.
fn runs(pid: &str) -> bool {
    let stat = std::fs::read_to_string(Path::new("/proc").join(pid).join("stat"));
    // The state follows the command's name, in parentheses.
    stat.is_ok_and(|stat| {
        !stat
            .rsplit_once(") ")
            .is_some_and(|(_, rest)| rest.starts_with('Z'))
    })
}

#[test]
fn an_app_has_its_limits_and_starts_in_its_cgroup_with_its_rlimits() {
    let Some(cgroups) =
        delegated("an_app_has_its_limits_and_starts_in_its_cgroup_with_its_rlimits")
    else {
        return;
    };
    let cgroup = cgroups.create_app("app-1").unwrap();
    let read = |name: &str| cgroup.read(name).unwrap().trim().to_owned();
    assert_eq!(read("memory.max"), APP_MEMORY_BYTES.to_string());
    assert_eq!(read("memory.swap.max"), APP_SWAP_BYTES.to_string());
    assert_eq!(read("memory.oom.group"), "1");
    assert_eq!(read("pids.max"), APP_TASKS.to_string());
    assert_eq!(
        read("cpu.max"),
        format!("{} {}", APP_CPU_MAX.0, APP_CPU_MAX.1)
    );

    let mut command = Command::new("sh");
    command.args([
        "-c",
        "cat /proc/self/cgroup; ulimit -c; ulimit -n; ulimit -Hn",
    ]);
    cgroup.place(&mut command);
    let output = app_rlimits(&mut command).output().unwrap();
    let said = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].starts_with("0::/") && lines[0].ends_with("/app-1"),
        "{said}"
    );
    let open_files = APP_OPEN_FILES.to_string();
    assert_eq!(lines[1..], ["0", &*open_files, &*open_files]);
}

#[test]
fn a_fork_bomb_is_stopped_at_the_limit_of_tasks_and_the_rest_runs_on() {
    let Some(cgroups) =
        delegated("a_fork_bomb_is_stopped_at_the_limit_of_tasks_and_the_rest_runs_on")
    else {
        return;
    };
    let cgroup = cgroups.create_app("app-1").unwrap();
    // Bounded: ten times the limit, each child sleeping, which dash stops
    // at the first fork that fails.
    let tries = 10 * APP_TASKS;
    let script = format!(
        "i=0; while [ $i -lt {tries} ]; do sleep 60 >/dev/null 2>&1 & i=$((i+1)); done; echo all"
    );
    let mut command = sandboxed(&script);
    cgroup.place(&mut command);
    let output = command.stdin(Stdio::null()).output().unwrap();
    let (said, complained) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(!said.contains("all"), "every fork succeeded");
    assert!(complained.contains("Cannot fork"), "{complained}");
    let usage = cgroup.usage();
    assert!(usage.out_of_tasks, "{usage}");
    assert!(usage.tasks_peak <= Some(u64::from(APP_TASKS)), "{usage}");
    // This process, outside the app's cgroup, still starts others.
    assert!(Command::new("true").status().unwrap().success());
    let dir = cgroup.dir().to_owned();
    drop(cgroup);
    assert!(!dir.exists());
}

/// Twice the limit of memory, kept by `tail`, which holds a line until
/// it ends, and `/dev/zero` has none.
fn too_much_memory() -> String {
    format!("head -c {} /dev/zero | tail", 2 * APP_MEMORY_BYTES)
}

#[test]
fn an_app_that_uses_too_much_memory_is_killed_whole() {
    let Some(cgroups) = delegated("an_app_that_uses_too_much_memory_is_killed_whole") else {
        return;
    };
    let cgroup = cgroups.create_app("app-1").unwrap();
    // A sibling that uses no memory is killed with the one that does.
    let mut command = sandboxed(&format!("sleep 60 & {}; echo survived", too_much_memory()));
    cgroup.place(&mut command);
    let output = command.stdin(Stdio::null()).output().unwrap();
    assert!(!String::from_utf8_lossy(&output.stdout).contains("survived"));
    let usage = cgroup.usage();
    assert!(usage.out_of_memory, "{usage}");
    assert!(usage.memory_peak <= Some(APP_MEMORY_BYTES), "{usage}");
    wait_until("the whole app is gone", || {
        cgroup.read("cgroup.procs").unwrap().is_empty()
    });
}

#[test]
fn a_link_closes_when_its_app_is_killed_for_its_memory() {
    let Some(cgroups) = delegated("a_link_closes_when_its_app_is_killed_for_its_memory") else {
        return;
    };
    let cgroup = cgroups.create_app("app-1").unwrap();
    let dir = cgroup.dir().to_owned();
    let mut link = ProcessLink::spawn_in(&mut sandboxed(&too_much_memory()), Some(cgroup)).unwrap();
    wait_until("the link closes", || {
        link.receive().is_none() && link.is_closed()
    });
    assert!(!dir.exists());
}

/// The processes in the cgroup `dir`.
fn processes(dir: &Path) -> Vec<String> {
    let procs = std::fs::read_to_string(dir.join("cgroup.procs")).unwrap_or_default();
    procs.lines().map(str::to_owned).collect()
}

#[test]
fn closing_an_app_kills_what_it_left_in_the_background() {
    let Some(cgroups) = delegated("closing_an_app_kills_what_it_left_in_the_background") else {
        return;
    };
    // Without the sandbox, whose PID namespace would end them anyway: a
    // process in a session of its own, whose parent has exited, is what
    // only the cgroup still holds.
    let script = "sh -c 'setsid sleep 300 </dev/null >/dev/null 2>&1 &'; exec sleep 300";
    for sandbox in [Sandbox::None, Sandbox::Bubblewrap] {
        let cgroup = cgroups.create_app("app-1").unwrap();
        let dir: PathBuf = cgroup.dir().to_owned();
        let mut command = sandbox.command(Path::new("/bin/sh")).unwrap();
        command.args(["-c", script]);
        let link = ProcessLink::spawn_in(&mut command, Some(cgroup)).unwrap();
        // `sh` became `sleep`, and the other `sleep` was started.
        let sleeping = |pid: &String| {
            let name = std::fs::read_to_string(Path::new("/proc").join(pid).join("comm"));
            name.is_ok_and(|name| name.trim() == "sleep")
        };
        wait_until("both are started", || {
            processes(&dir).iter().filter(|pid| sleeping(pid)).count() == 2
        });
        let started = processes(&dir);
        drop(link);
        assert!(!dir.exists(), "{sandbox:?}");
        wait_until("none of them runs", || !started.iter().any(|pid| runs(pid)));
    }
}

/// The home directory of an app in an image is a tmpfs, whose pages are
/// charged to the cgroup of the process that writes them: the app's.
#[test]
fn the_home_directory_of_an_image_counts_against_the_apps_memory() {
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/images");
    let port = crate::registry::terminal_port();
    if !images.join(port).join("manifest.toml").exists() {
        eprintln!("skipped: the image of {port} is not built");
        return;
    }
    let Some(cgroups) = delegated("the_home_directory_of_an_image_counts_against_the_apps_memory")
    else {
        return;
    };
    let mut image = crate::image::Image::find(&images, port).unwrap();
    image.manifest.program = "/bin/sh".to_owned();
    let cgroup = cgroups.create_app("app-1").unwrap();
    let written = crate::sandbox::IMAGE_HOME_BYTES - 1024 * 1024;
    let filter = crate::seccomp::test_file(crate::seccomp::Profile::Port);
    let mut command = Sandbox::Bubblewrap
        .image_command(&image, &[], &filter)
        .unwrap();
    command.args([
        "-c",
        &format!("head -c {written} /dev/zero >/home/app/x && echo written && exec sleep 60"),
    ]);
    cgroup.place(&mut command);
    let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
    let mut said = String::new();
    std::io::Read::read_to_string(
        &mut std::io::Read::take(child.stdout.take().unwrap(), 8),
        &mut said,
    )
    .unwrap();
    assert_eq!(said, "written\n");
    let current: u64 = cgroup
        .read("memory.current")
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(current >= written, "{current} bytes for {written} written");
    child.kill().unwrap();
    child.wait().unwrap();
}
