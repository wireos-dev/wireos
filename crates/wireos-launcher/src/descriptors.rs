//! Which descriptors a program that is started here gets: its standard
//! input, output, and error, and nothing else.
//!
//! Rust opens every descriptor so that it closes when a program is
//! started. That does not cover a descriptor this process was itself
//! started with, by a shell, a service manager, or a build tool that
//! leaves one open: it would pass to every app. So every descriptor from
//! 3 up is marked, in the new process and just before the program
//! starts, to close as it does.
//!
//! That needs `close_range` with `CLOSE_RANGE_CLOEXEC`, which Linux has
//! from 5.11. [`check_kernel`] asks for it once, as a program that
//! starts others begins, so that an older kernel is one message and not
//! a failure for each program.

use std::fmt;
use std::process::Command;

/// The first descriptor that is not standard input, output, or error.
#[cfg(target_os = "linux")]
const FIRST_OTHER: libc::c_uint = 3;

/// Has `command` start its program with the descriptors 0, 1, and 2 and
/// no other, whatever this process holds or was started with. Starting
/// fails where the kernel cannot do it, before Linux 5.11, which
/// [`check_kernel`] tells beforehand.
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

/// What a kernel that cannot start a program with its standard
/// descriptors alone lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// There is no `close_range` system call: before Linux 5.9.
    CloseRange,
    /// `close_range` does not know `CLOSE_RANGE_CLOEXEC`: Linux 5.9 and
    /// 5.10.
    CloseOnExec,
    /// `close_range` failed with another error number, as where a
    /// filter of system calls forbids it.
    Refused(i32),
}

impl Missing {
    /// What the error number of a `close_range` that failed tells.
    fn from_errno(errno: i32) -> Missing {
        match errno {
            libc::ENOSYS => Missing::CloseRange,
            libc::EINVAL => Missing::CloseOnExec,
            other => Missing::Refused(other),
        }
    }
}

/// Why no program can be started here; what [`check_kernel`] found. It
/// is displayed as the message for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelTooOld {
    pub missing: Missing,
    /// The kernel's release, such as `5.10.0-8-amd64`, where it can be
    /// read.
    pub release: Option<String>,
}

impl fmt::Display for KernelTooOld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("this kernel cannot start a program with only its own descriptors: ")?;
        match self.missing {
            Missing::CloseRange => f.write_str("it has no close_range system call")?,
            Missing::CloseOnExec => {
                f.write_str("its close_range does not know CLOSE_RANGE_CLOEXEC")?;
            }
            Missing::Refused(errno) => {
                let error = std::io::Error::from_raw_os_error(errno);
                write!(f, "close_range with CLOSE_RANGE_CLOEXEC failed: {error}")?;
            }
        }
        f.write_str(". Linux 5.11 or newer is needed")?;
        match &self.release {
            Some(release) => write!(f, "; this is Linux {release}."),
            None => f.write_str("."),
        }
    }
}

impl std::error::Error for KernelTooOld {}

/// Sees that the kernel can do what [`only_standard_descriptors`] needs,
/// and changes nothing. A program that starts others calls it first, and
/// exits with the error where there is one.
#[cfg(target_os = "linux")]
pub fn check_kernel() -> Result<(), KernelTooOld> {
    // No descriptor has this number: a descriptor is a non-negative
    // `int`. So the range holds nothing to mark.
    const NO_DESCRIPTOR: libc::c_uint = libc::c_uint::MAX;

    // SAFETY: `close_range` takes three integers and no pointer. With
    // `CLOSE_RANGE_CLOEXEC` it closes nothing, and the one number in its
    // range is above every descriptor, so it marks nothing either. The
    // kernel checks the flags before the range: where it does not know
    // this one, it fails with `EINVAL` and has done nothing.
    let done = unsafe {
        libc::syscall(
            libc::SYS_close_range,
            NO_DESCRIPTOR,
            NO_DESCRIPTOR,
            libc::CLOSE_RANGE_CLOEXEC,
        )
    };
    if done == 0 {
        return Ok(());
    }
    let errno = std::io::Error::last_os_error().raw_os_error();
    Err(KernelTooOld {
        missing: Missing::from_errno(errno.unwrap_or(0)),
        release: kernel_release(),
    })
}

/// The kernel's release, as `uname -r` prints it.
#[cfg(target_os = "linux")]
fn kernel_release() -> Option<String> {
    let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").ok()?;
    let release = release.trim();
    (!release.is_empty()).then(|| release.to_owned())
}

/// Where nothing is marked, there is nothing to ask the kernel for.
#[cfg(not(target_os = "linux"))]
pub fn check_kernel() -> Result<(), KernelTooOld> {
    Ok(())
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

    /// Sends `bytes` over `socket` with the write end of a new pipe
    /// attached, as `SCM_RIGHTS`, as an app could try to hand the
    /// service a descriptor, and closes this process's copy of it.
    /// Returns the pipe's read end, for [`write_end_is_held`].
    pub fn send_with_descriptor(
        socket: &std::os::unix::net::UnixStream,
        bytes: &[u8],
    ) -> std::io::PipeReader {
        use std::os::fd::AsRawFd;

        let (reader, writer) = std::io::pipe().unwrap();
        let fd = writer.as_raw_fd();
        let mut space = [0u64; 8];
        let mut iov = libc::iovec {
            iov_base: bytes.as_ptr().cast_mut().cast(),
            iov_len: bytes.len(),
        };
        // SAFETY: the header points at `iov` and `space`, which outlive
        // the call; `space` holds a control message for one descriptor,
        // which the CMSG macros fill within the length they computed.
        let sent = unsafe {
            let mut header: libc::msghdr = std::mem::zeroed();
            header.msg_iov = &mut iov;
            header.msg_iovlen = 1;
            header.msg_control = space.as_mut_ptr().cast();
            header.msg_controllen = libc::CMSG_SPACE(size_of::<i32>() as u32) as usize;
            let control = libc::CMSG_FIRSTHDR(&header);
            (*control).cmsg_level = libc::SOL_SOCKET;
            (*control).cmsg_type = libc::SCM_RIGHTS;
            (*control).cmsg_len = libc::CMSG_LEN(size_of::<i32>() as u32) as usize;
            libc::CMSG_DATA(control).cast::<i32>().write_unaligned(fd);
            libc::sendmsg(socket.as_raw_fd(), &header, 0)
        };
        assert_eq!(
            sent,
            bytes.len() as isize,
            "{}",
            std::io::Error::last_os_error()
        );
        drop(writer);
        reader
    }

    /// Whether any process still holds the write end of the pipe that
    /// `reader` reads: a read that would wait says one does, the end of
    /// the pipe that none does.
    pub fn write_end_is_held(reader: &std::io::PipeReader) -> bool {
        use std::io::Read;
        use std::os::fd::AsRawFd;

        // SAFETY: `fcntl` takes integers only, on a descriptor `reader`
        // owns.
        unsafe { libc::fcntl(reader.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
        match (&*reader).read(&mut [0; 1]) {
            Ok(0) => false,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => true,
            other => panic!("the pipe said {other:?}"),
        }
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
    fn this_kernel_can_do_it_and_asking_changes_nothing() {
        let name = "descriptors::tests::this_kernel_can_do_it_and_asking_changes_nothing";
        if !with_inherited_descriptors(name) {
            return;
        }
        assert_eq!(check_kernel(), Ok(()));
        // No descriptor was marked: a child still has them all.
        let inherited = open_in_child(&mut Command::new("sh"));
        let inherited: Vec<&str> = inherited.split_whitespace().collect();
        for descriptor in ["3", "4", "9", "200"] {
            assert!(inherited.contains(&descriptor), "{inherited:?}");
        }
        assert_eq!(kernel_release(), Some(uname_release()));
    }

    /// What `uname -r` prints.
    fn uname_release() -> String {
        let output = Command::new("uname").arg("-r").output().unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn message(errno: i32, release: Option<&str>) -> String {
        let error = KernelTooOld {
            missing: Missing::from_errno(errno),
            release: release.map(str::to_owned),
        };
        error.to_string()
    }

    #[test]
    fn a_kernel_without_close_range_is_named() {
        assert_eq!(
            message(libc::ENOSYS, Some("5.4.0-42-generic")),
            "this kernel cannot start a program with only its own descriptors: \
             it has no close_range system call. \
             Linux 5.11 or newer is needed; this is Linux 5.4.0-42-generic."
        );
    }

    #[test]
    fn a_kernel_without_the_flag_is_named() {
        assert_eq!(
            message(libc::EINVAL, Some("5.10.0-8-amd64")),
            "this kernel cannot start a program with only its own descriptors: \
             its close_range does not know CLOSE_RANGE_CLOEXEC. \
             Linux 5.11 or newer is needed; this is Linux 5.10.0-8-amd64."
        );
    }

    #[test]
    fn another_error_is_shown_as_it_is_and_the_release_may_be_unknown() {
        assert_eq!(
            message(libc::EPERM, None),
            "this kernel cannot start a program with only its own descriptors: \
             close_range with CLOSE_RANGE_CLOEXEC failed: \
             Operation not permitted (os error 1). \
             Linux 5.11 or newer is needed."
        );
    }

    #[test]
    fn a_program_that_does_not_exist_is_still_an_error() {
        let mut command = Command::new("/nonexistent/program");
        let error = only_standard_descriptors(&mut command).spawn().unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}
