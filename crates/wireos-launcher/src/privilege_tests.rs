//! That no sandbox the launcher makes can gain a privilege, tried from
//! inside each: a program app, the agent, the fetcher, a generated
//! app's build, a generated app, and an app of a port's image. In each,
//! `no_new_privs` is set, so that an `execve` of a setuid or setgid
//! program, or one with file capabilities, gives nothing; the process
//! holds no capability, not even in its bounding set; and every mount
//! is `nosuid`. Where the sandbox has the machine's `/usr`, its setuid
//! programs, `sudo` and `su`, are run and give no root. And no file of
//! a port's image or of the generator's kit is setuid or setgid.
//!
//! A bug in a setuid program, or in the C library under it, is a path
//! to root from any process that can run it: these tests show that a
//! process in a sandbox cannot.
//!
//! Each test that needs something that may not be there, bubblewrap,
//! the generator's kit, a port's image, a setuid program, skips itself
//! with a note.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::image::Image;
use crate::sandbox::{BuildStep, Sandbox};

/// What each sandbox with a shell prints: the privileges of the process,
/// from its status, and every mount it sees, each as `mount LINE`.
const SCRIPT: &str = "grep -E '^(NoNewPrivs|Cap(Inh|Prm|Eff|Bnd|Amb)):' /proc/self/status; \
                      sed 's/^/mount /' /proc/self/mountinfo";

/// The same in JavaScript, for a generated app, which has no shell.
const BUNDLE: &str = r#"
const fs = require("node:fs");
const status = fs.readFileSync("/proc/self/status", "utf8").split("\n")
  .filter((line) => /^(NoNewPrivs|Cap(Inh|Prm|Eff|Bnd|Amb)):/.test(line));
const mounts = fs.readFileSync("/proc/self/mountinfo", "utf8").trim().split("\n")
  .map((line) => `mount ${line}`);
console.log([...status, ...mounts].join("\n"));
"#;

/// Runs the setuid programs of the machine that are there and setuid,
/// and says which: each `sudo -n` and `su` prints its exit status, and
/// `id -u` what it printed, if anything.
const SETUID_SCRIPT: &str = "for p in /usr/bin/sudo /usr/bin/su; do test -u $p && echo setuid $p; done; \
    if test -u /usr/bin/sudo; then sudo -n id -u 2>/dev/null; echo sudo $?; fi; \
    if test -u /usr/bin/su; then su -c 'id -u' root </dev/null 2>/dev/null; echo su $?; fi; \
    echo me $(id -u)";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn bubblewrap() -> bool {
    let found = Path::new("/usr/bin/bwrap").exists();
    if !found {
        eprintln!("skipped: no bubblewrap");
    }
    found
}

/// A directory of this test's own, with `script` as an executable shell
/// script in it, `bin/tsc` and `bin/bun` as copies, so that a build runs
/// it in place of the compiler, and `src`, `out`, and `images`.
fn work(name: &str, script: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "wireos-privilege-test-{}-{name}",
        std::process::id()
    ));
    for sub in ["bin", "src", "out", "images"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    for file in ["check", "bin/tsc", "bin/bun"] {
        let path = dir.join(file);
        // The arguments it is given are not its business.
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir.canonicalize().unwrap()
}

/// What `command` printed; it must have succeeded.
fn output(mut command: Command) -> String {
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .unwrap();
    let said = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{said}");
    said
}

/// Asserts that `said`, what [`SCRIPT`] or [`BUNDLE`] printed, shows no
/// way to a privilege.
fn assert_unprivileged(said: &str) {
    let field = |name: &str| {
        said.lines()
            .find_map(|line| line.strip_prefix(&format!("{name}:")))
            .map(str::trim)
    };
    assert_eq!(field("NoNewPrivs"), Some("1"), "{said}");
    for set in ["CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"] {
        let value = field(set).unwrap_or_else(|| panic!("no {set}: {said}"));
        assert_eq!(u64::from_str_radix(value, 16), Ok(0), "{set}: {said}");
    }
    let mounts: Vec<&str> = said
        .lines()
        .filter_map(|line| line.strip_prefix("mount "))
        .collect();
    assert!(mounts.len() > 1, "{said}");
    for mount in mounts {
        // ID PARENT MAJOR:MINOR ROOT MOUNT-POINT OPTIONS ...
        let options = mount.split(' ').nth(5).unwrap_or_default();
        assert!(
            options.split(',').any(|option| option == "nosuid"),
            "{mount}"
        );
    }
}

/// Asserts that `said`, what [`SETUID_SCRIPT`] printed, shows that no
/// setuid program gave root, or returns `false`, with a note, where the
/// machine has none of them.
fn assert_no_root_from_setuid(said: &str) -> bool {
    if !said.lines().any(|line| line.starts_with("setuid ")) {
        eprintln!("skipped: no setuid sudo or su on this machine");
        return false;
    }
    let me = said.lines().find_map(|line| line.strip_prefix("me "));
    assert!(me.is_some_and(|uid| uid != "0"), "{said}");
    // Neither printed 0, and neither succeeded.
    assert!(!said.lines().any(|line| line == "0"), "{said}");
    for program in ["sudo", "su"] {
        let status = said
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{program} ")));
        assert!(status.is_none_or(|status| status != "0"), "{said}");
    }
    true
}

#[test]
fn a_program_app_cannot_gain_a_privilege() {
    if !bubblewrap() {
        return;
    }
    let dir = work("app", SCRIPT);
    assert_unprivileged(&output(
        Sandbox::Bubblewrap.command(&dir.join("check")).unwrap(),
    ));
}

#[test]
fn the_agent_cannot_gain_a_privilege() {
    if !bubblewrap() {
        return;
    }
    let dir = work("agent", SCRIPT);
    assert_unprivileged(&output(
        Sandbox::Bubblewrap
            .agent_command(&dir.join("check"))
            .unwrap(),
    ));
}

#[test]
fn the_fetcher_cannot_gain_a_privilege_and_its_pictures_are_nosuid() {
    if !bubblewrap() {
        return;
    }
    let dir = work("fetcher", SCRIPT);
    let command = Sandbox::Bubblewrap
        .fetcher_command(&dir.join("check"), Some(&dir.join("images")), "/s/1")
        .unwrap();
    let said = output(command);
    assert!(said.contains(" /images "), "{said}");
    assert_unprivileged(&said);
}

#[test]
fn a_generated_apps_build_cannot_gain_a_privilege() {
    if !bubblewrap() {
        return;
    }
    let dir = work("build", SCRIPT);
    for step in [BuildStep::TypeCheck, BuildStep::Bundle] {
        let command = Sandbox::Bubblewrap
            .build_command(&dir, &dir.join("src"), &dir.join("out"), step)
            .unwrap();
        let said = output(command);
        assert!(said.contains(" /kit/out "), "{said}");
        assert_unprivileged(&said);
    }
}

#[test]
fn a_generated_app_cannot_gain_a_privilege() {
    let bun = root().join("out/generator/bin/bun");
    if !bun.is_file() {
        eprintln!("skipped: no generator kit in out/generator");
        return;
    }
    if !bubblewrap() {
        return;
    }
    let dir = work("generated", "");
    let bundle = dir.join("app.js");
    std::fs::write(&bundle, BUNDLE).unwrap();
    assert_unprivileged(&output(
        Sandbox::Bubblewrap
            .generated_command(&bun, &bundle)
            .unwrap(),
    ));
}

/// The Terminal's image, with `/bin/sh` as its program, or `None`, with
/// a note, where it is not built.
fn terminal_image() -> Option<Image> {
    let images = root().join("out/images");
    let port = crate::registry::terminal_port();
    if !images.join(port).join("manifest.toml").exists() {
        eprintln!("skipped: the image of {port} is not built");
        return None;
    }
    let mut image = Image::find(&images, port).unwrap();
    image.manifest.program = "/bin/sh".to_owned();
    Some(image)
}

#[test]
fn an_app_of_an_image_cannot_gain_a_privilege() {
    let Some(image) = terminal_image() else {
        return;
    };
    if !bubblewrap() {
        return;
    }
    let filter = crate::seccomp::test_file(crate::seccomp::Profile::Port);
    let mut command = Sandbox::Bubblewrap
        .image_command(&image, &[], &filter)
        .unwrap();
    command.args(["-c", SCRIPT]);
    let said = output(command);
    assert!(said.contains(" /home/app "), "{said}");
    assert_unprivileged(&said);
}

#[test]
fn a_setuid_program_gives_a_program_app_no_root() {
    if !bubblewrap() {
        return;
    }
    let dir = work("app-setuid", SETUID_SCRIPT);
    assert_no_root_from_setuid(&output(
        Sandbox::Bubblewrap.command(&dir.join("check")).unwrap(),
    ));
}

#[test]
fn a_setuid_program_gives_the_agent_no_root() {
    if !bubblewrap() {
        return;
    }
    let dir = work("agent-setuid", SETUID_SCRIPT);
    assert_no_root_from_setuid(&output(
        Sandbox::Bubblewrap
            .agent_command(&dir.join("check"))
            .unwrap(),
    ));
}

#[test]
fn a_setuid_program_gives_a_build_no_root() {
    if !bubblewrap() {
        return;
    }
    let dir = work("build-setuid", SETUID_SCRIPT);
    let command = Sandbox::Bubblewrap
        .build_command(&dir, &dir.join("src"), &dir.join("out"), BuildStep::Bundle)
        .unwrap();
    assert_no_root_from_setuid(&output(command));
}

/// Every file under `dir` whose mode has the setuid or the setgid bit,
/// without following a symbolic link.
fn setuid_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let metadata = std::fs::symlink_metadata(&path).unwrap();
            if metadata.mode() & 0o6000 != 0 {
                found.push(path.clone());
            }
            if metadata.is_dir() {
                pending.push(path);
            }
        }
    }
    found
}

#[test]
fn no_image_of_a_port_holds_a_setuid_or_setgid_file() {
    let images = root().join("out/images/linux-ports");
    let mut roots: Vec<PathBuf> = std::fs::read_dir(&images)
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().path().join("rootfs"))
                .filter(|rootfs| rootfs.is_dir())
                .collect()
        })
        .unwrap_or_default();
    if roots.is_empty() {
        eprintln!("skipped: no image of a port is built in out/images/linux-ports");
        return;
    }
    roots.sort();
    for rootfs in roots {
        assert_eq!(setuid_files(&rootfs), Vec::<PathBuf>::new());
    }
}

#[test]
fn the_generators_kit_holds_no_setuid_or_setgid_file() {
    let kit = root().join("out/generator");
    if !kit.is_dir() {
        eprintln!("skipped: no generator kit in out/generator");
        return;
    }
    assert_eq!(setuid_files(&kit), Vec::<PathBuf>::new());
}
