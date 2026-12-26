//! Which descriptors a program that is started here gets: its standard
//! input, output, and error, and nothing else.
//!
//! Rust opens every descriptor so that it closes when a program is
//! started. That does not cover a descriptor this process was itself
//! started with, by a shell, a service manager, or a build tool that
//! leaves one open: it would pass to every app. So every descriptor from
//! 3 up is marked, in the new process and just before the program
//! starts, to close as it does.

use std::process::Command;

/// The first descriptor that is not standard input, output, or error.
#[cfg(target_os = "linux")]
const FIRST_OTHER: libc::c_uint = 3;

/// Has `command` start its program with the descriptors 0, 1, and 2 and
/// no other, whatever this process holds or was started with. Starting
/// fails where the kernel cannot do it, before Linux 5.11.
#[cfg(target_os = "linux")]
pub fn only_standard_descriptors(command: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt;

    let mark = || {
        // SAFETY: `close_range` takes three integers and no pointer. With
        // `CLOSE_RANGE_CLOEXEC` it closes nothing now: it marks the
        // descriptors of this process alone, so nothing that Rust still
        // uses before the program starts is taken away.
        let done = unsafe {
            libc::syscall(
                libc::SYS_close_range,
                FIRST_OTHER,
                libc::c_uint::MAX,
                libc::CLOSE_RANGE_CLOEXEC,
            )
        };
        if done == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    };
    // SAFETY: the closure runs in the new process, between `fork` and
    // `exec`, where only what is safe in a signal handler may be called.
    // It makes one system call and reads `errno`: it allocates nothing,
    // takes no lock, and touches no memory another thread held. The
    // standard library has no safe way to do this, and a shell cannot
    // close a descriptor above 9.
    unsafe { command.pre_exec(mark) }
}

/// Where there is no `close_range`, nothing is done: there is no sandbox
/// there either, and such a system is for development only.
#[cfg(not(target_os = "linux"))]
pub fn only_standard_descriptors(command: &mut Command) -> &mut Command {
    command
}

/// For tests of what a child inherits.
#[cfg(all(test, target_os = "linux"))]
pub(crate) mod testing {
    use std::process::Command;

    /// Set in the process that has the descriptors.
    const VARIABLE: &str = "WIREOS_TEST_INHERITED";
    /// A descriptor far above those a shell can name.
    pub const HIGH: i32 = 200;

    /// A script for `sh` that gathers in `open` the descriptors it has,
    /// each after a space. Finding the names opens the directory, which
    /// is closed again by the time each is looked for.
    pub const LIST: &str = r#"open=; for fd in /proc/self/fd/*; do
        [ -e "$fd" ] && open="$open ${fd##*/}"; done"#;

    /// Runs the test `name` of this program once more, in a process that
    /// was started with descriptors 3, 4, and 9 open, as a shell leaves
    /// them, and that opens [`HIGH`] the same way. Returns whether this
    /// is that process, which is to do the test; in the first process
    /// the test is over, and has passed if the second passed.
    pub fn with_inherited_descriptors(name: &str) -> bool {
        if std::env::var_os(VARIABLE).is_none() {
            let status = Command::new("sh")
                .args(["-c", r#"exec "$@" 3</dev/null 4</dev/null 9</dev/null"#])
                .arg("sh")
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture", "--test-threads", "1"])
                .env(VARIABLE, "1")
                .status()
                .unwrap();
            assert!(status.success(), "{name} failed with descriptors open");
            return false;
        }
        // SAFETY: `fcntl` with `F_DUPFD` takes integers only, and gives
        // descriptor 3 one more number, which nothing else here uses.
        let high = unsafe { libc::fcntl(3, libc::F_DUPFD, HIGH) };
        assert_eq!(high, HIGH, "descriptor {HIGH} was taken");
        true
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::testing::{LIST, with_inherited_descriptors};
    use super::*;

    /// The descriptors a child of `command` has.
    fn open_in_child(command: &mut Command) -> String {
        let script = format!("{LIST}; echo $open");
        let output = command.args(["-c", &script]).output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn a_child_gets_no_descriptor_this_process_was_started_with() {
        let name = "descriptors::tests::a_child_gets_no_descriptor_this_process_was_started_with";
        if !with_inherited_descriptors(name) {
            return;
        }
        // Without it, a child has them all.
        let inherited = open_in_child(&mut Command::new("sh"));
        let inherited: Vec<&str> = inherited.split_whitespace().collect();
        for descriptor in ["3", "4", "9", "200"] {
            assert!(inherited.contains(&descriptor), "{inherited:?}");
        }
        let mut command = Command::new("sh");
        let closed = open_in_child(only_standard_descriptors(&mut command));
        assert_eq!(closed.trim(), "0 1 2");
    }

    #[test]
    fn a_program_that_does_not_exist_is_still_an_error() {
        let mut command = Command::new("/nonexistent/program");
        let error = only_standard_descriptors(&mut command).spawn().unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}
