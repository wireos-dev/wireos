//! The sandbox an app's process is started in.
//!
//! An app is not trusted, so its process gets namespaces of its own, made
//! by [bubblewrap](https://github.com/containers/bubblewrap): it sees a
//! read-only file system that holds its own program and the system's
//! libraries and nothing else, no process but itself and its children, and
//! no network. Its standard input is still the socket to the launcher, so
//! the app itself does not change.
//!
//! This keeps an app from the files and the memory of other processes. It
//! does not limit the memory or the processor time an app uses; see
//! `docs/security.md`.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::Command;

/// The variable that chooses the sandbox: `bwrap` or `none`.
pub const SANDBOX_VARIABLE: &str = "WIREOS_SANDBOX";

/// The directory inside the sandbox that holds the app's program.
const APP_DIR: &str = "/app";

/// The host name inside the sandbox. A UTS namespace starts as a copy,
/// so without a name of its own an app reads the machine's.
const HOSTNAME: &str = "wireos";

/// The parts of the system an app may read, where they exist: programs and
/// libraries, and the cache the dynamic linker finds libraries with.
const SYSTEM_PATHS: [&str; 6] = [
    "/usr",
    "/lib",
    "/lib64",
    "/bin",
    "/sbin",
    "/etc/ld.so.cache",
];

/// How an app's process is kept from the rest of the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sandbox {
    /// In namespaces of its own, made by bubblewrap.
    Bubblewrap,
    /// Not at all: the app can do whatever the launcher can. For
    /// development, and for systems without bubblewrap.
    None,
}

impl Sandbox {
    /// The sandbox [`SANDBOX_VARIABLE`] names. Without the variable it is
    /// bubblewrap on Linux, and none elsewhere, where there is no
    /// bubblewrap.
    pub fn from_env() -> io::Result<Sandbox> {
        Sandbox::named(std::env::var_os(SANDBOX_VARIABLE).as_deref())
    }

    fn named(name: Option<&OsStr>) -> io::Result<Sandbox> {
        match name.map(OsStr::to_str) {
            None if cfg!(target_os = "linux") => Ok(Sandbox::Bubblewrap),
            None => Ok(Sandbox::None),
            Some(Some("bwrap")) => Ok(Sandbox::Bubblewrap),
            Some(Some("none")) => Ok(Sandbox::None),
            Some(_) => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{SANDBOX_VARIABLE} must be bwrap or none"),
            )),
        }
    }

    /// The command that starts `program` in this sandbox.
    pub fn command(self, program: &Path) -> io::Result<Command> {
        match self {
            Sandbox::None => Ok(Command::new(program)),
            Sandbox::Bubblewrap => bubblewrap(program),
        }
    }

    /// Says what to do about `error`, which starting [`Sandbox::command`]
    /// gave. The program itself was found when the command was made, so
    /// with bubblewrap, what was not found is bubblewrap.
    pub fn explain(self, error: io::Error) -> io::Error {
        if self == Sandbox::Bubblewrap && error.kind() == io::ErrorKind::NotFound {
            return io::Error::new(
                io::ErrorKind::NotFound,
                format!(
                    "bwrap was not found: install bubblewrap, or set \
                     {SANDBOX_VARIABLE}=none to start apps without a sandbox"
                ),
            );
        }
        error
    }
}

fn bubblewrap(program: &Path) -> io::Result<Command> {
    // Inside, the program keeps the name it was asked for by.
    let name = program.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "the program has no file name")
    })?;
    // Made absolute, since the sandbox has another root, and resolved, so
    // that a symbolic link cannot lead bubblewrap elsewhere later.
    let program = program.canonicalize()?;
    let inside = Path::new(APP_DIR).join(name);

    let mut command = Command::new("bwrap");
    command
        // Namespaces of its own for users, processes, the network, IPC,
        // host names, and cgroups. The network has no interface but an
        // unconfigured loopback.
        .args(["--unshare-all", "--unshare-user"])
        .args(["--hostname", HOSTNAME])
        // No namespaces inside this one, where the app would hold
        // capabilities, and so reach more of the kernel.
        .arg("--disable-userns")
        .args(["--cap-drop", "ALL"])
        // The app ends when the launcher does, however that ends.
        .arg("--die-with-parent")
        // No terminal to push input into.
        .arg("--new-session")
        // Nothing of the launcher's environment, which may hold secrets.
        .arg("--clearenv");
    for path in SYSTEM_PATHS {
        command.args(["--ro-bind-try", path, path]);
    }
    command
        .args(["--proc", "/proc", "--dev", "/dev"])
        .arg("--ro-bind")
        .arg(&program)
        .arg(&inside)
        // What bubblewrap made is in memory: writable, it would let the
        // app fill the machine's memory with files.
        .args(["--remount-ro", "/dev", "--remount-ro", "/"])
        .args(["--chdir", "/", "--"])
        .arg(&inside);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_names_the_sandbox() {
        let named = |name: &str| Sandbox::named(Some(OsStr::new(name)));
        assert_eq!(named("bwrap").unwrap(), Sandbox::Bubblewrap);
        assert_eq!(named("none").unwrap(), Sandbox::None);
        assert!(named("").is_err());
        assert!(named("docker").is_err());
        let default = Sandbox::named(None).unwrap();
        if cfg!(target_os = "linux") {
            assert_eq!(default, Sandbox::Bubblewrap);
        } else {
            assert_eq!(default, Sandbox::None);
        }
    }

    #[test]
    fn without_a_sandbox_the_program_is_started_as_it_is() {
        let command = Sandbox::None.command(Path::new("bin/app")).unwrap();
        assert_eq!(command.get_program(), "bin/app");
        assert_eq!(command.get_args().count(), 0);
    }

    #[test]
    fn a_missing_bubblewrap_is_explained() {
        let missing = || io::Error::from(io::ErrorKind::NotFound);
        let explained = Sandbox::Bubblewrap.explain(missing()).to_string();
        assert!(explained.contains("install bubblewrap"), "{explained}");
        let other = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            Sandbox::Bubblewrap.explain(other).kind(),
            io::ErrorKind::PermissionDenied
        );
        let plain = Sandbox::None.explain(missing()).to_string();
        assert!(!plain.contains("bubblewrap"), "{plain}");
    }

    #[test]
    fn a_program_that_does_not_exist_is_an_error() {
        let missing = Path::new("/nonexistent/app");
        assert!(Sandbox::Bubblewrap.command(missing).is_err());
        assert!(Sandbox::Bubblewrap.command(Path::new("/")).is_err());
    }
}

/// What a program can reach from inside the sandbox. These need
/// bubblewrap, and a kernel that lets this user make user namespaces.
#[cfg(all(test, target_os = "linux"))]
mod inside {
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    use std::process::Stdio;

    use super::*;

    /// Runs `script` with `sh` in the sandbox and returns what it printed
    /// and whether it succeeded.
    fn run(script: &str) -> (String, bool) {
        let mut command = Sandbox::Bubblewrap.command(Path::new("/bin/sh")).unwrap();
        let output = command
            .args(["-c", script])
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .expect("bubblewrap is not installed; see docs/building-and-running.md");
        let printed = String::from_utf8(output.stdout).unwrap();
        (printed.trim().to_owned(), output.status.success())
    }

    #[test]
    fn the_program_runs_from_the_app_directory() {
        assert_eq!(run("echo $0"), ("/app/sh".to_owned(), true));
    }

    #[test]
    fn it_sees_none_of_the_machines_files() {
        let home = std::env::var("HOME").unwrap();
        let here = std::env::current_dir().unwrap();
        for hidden in [
            &*home,
            here.to_str().unwrap(),
            "/etc/passwd",
            "/tmp",
            "/run",
        ] {
            let (_, found) = run(&format!("test -e '{hidden}'"));
            assert!(!found, "{hidden} is in the sandbox");
        }
        assert_eq!(run("ls /app").0, "sh");
    }

    #[test]
    fn it_cannot_write_anywhere() {
        for place in ["/x", "/app/x", "/dev/x", "/dev/shm/x", "/usr/x"] {
            let (_, written) = run(&format!("echo data 2>/dev/null >{place}"));
            assert!(!written, "{place} was written");
        }
        // Devices still work.
        assert!(run("echo data >/dev/null").1);
    }

    #[test]
    fn it_sees_no_other_process() {
        // Itself, bubblewrap as process 1, and `ls`.
        let (processes, _) = run("ls /proc | grep -c '^[0-9]'");
        assert!(processes.parse::<u32>().unwrap() <= 4, "{processes}");
        let launcher = std::process::id();
        assert!(!run(&format!("kill -0 {launcher} 2>/dev/null")).1);
    }

    #[test]
    fn it_has_no_network_and_no_environment() {
        // The header's two lines and the loopback interface.
        assert_eq!(run("wc -l </proc/net/dev").0, "3");
        assert_eq!(run("env").0, "PWD=/");
    }

    #[test]
    fn it_does_not_see_the_machines_host_name() {
        assert_eq!(run("cat /proc/sys/kernel/hostname").0, HOSTNAME);
        assert_eq!(run("uname -n").0, HOSTNAME);
    }

    #[test]
    fn it_cannot_make_namespaces_of_its_own() {
        assert!(!run("unshare --user true 2>/dev/null").1);
    }

    #[test]
    fn its_standard_input_is_still_the_socket() {
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        let mut command = Sandbox::Bubblewrap.command(Path::new("/bin/sh")).unwrap();
        let mut child = command
            .args(["-c", "echo hello >&0"])
            .stdin(Stdio::from(std::os::fd::OwnedFd::from(theirs)))
            .spawn()
            .unwrap();
        // Releases the child's end, which `command` holds too.
        drop(command);
        let mut said = String::new();
        ours.read_to_string(&mut said).unwrap();
        assert_eq!(said, "hello\n");
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn killing_bubblewrap_ends_the_program() {
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        let mut command = Sandbox::Bubblewrap.command(Path::new("/bin/sh")).unwrap();
        let mut child = command
            .args(["-c", "echo started >&0; sleep 60"])
            .stdin(Stdio::from(std::os::fd::OwnedFd::from(theirs)))
            .spawn()
            .unwrap();
        drop(command);
        let mut said = [0; 8];
        ours.read_exact(&mut said).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        // The socket closes only when no process holds its other end, so
        // reading to the end shows that `sh` and `sleep` are gone.
        let mut rest = Vec::new();
        ours.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty());
    }
}
