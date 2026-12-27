//! Resource limits: how much memory, how many tasks, and how much CPU
//! time each app may take.
//!
//! Each app runs in a cgroup of its own, under a cgroup v2 subtree that
//! is delegated to the server: the server is started in it, for example
//! by `systemd-run --user --scope -p Delegate=yes`, and arranges it as
//!
//! ```text
//! DELEGATED/                 the server's cgroup when it starts
//! ├── server                 the server itself
//! └── launcher-N             one for each connection
//!     ├── service            the launcher service itself
//!     └── app-M              one for each app, with the limits
//! ```
//!
//! A process cannot be in a cgroup that has controllers enabled for its
//! children, so each of the server and the launcher service moves itself
//! into a leaf of the cgroup it was started in, [`Cgroups::take`], before
//! it makes cgroups beside that leaf. Making a cgroup, writing its limits,
//! and moving a child into it before exec are writes to the cgroup file
//! system, with no process and no IPC in between, so they add no
//! measurable time to starting an app. When the app is closed, everything
//! left in its cgroup is killed with `cgroup.kill`.
//!
//! Without a delegated cgroup the server and the launcher service refuse
//! to start, unless `WIREOS_LIMITS=none` says to run apps without limits.
//! See `docs/security.md` for the numbers and why they were chosen.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The variable that chooses the limits: `cgroup` or `none`.
pub const LIMITS_VARIABLE: &str = "WIREOS_LIMITS";

/// How much memory an app may use, its home directory in memory
/// included: `memory.max`. Measured as `memory.peak` while each app was
/// used, the TypeScript apps, which are Bun executables, peaked at
/// 14 to 42 MiB, and the Terminal running bash, htop, and vim at 6 MiB,
/// to which its home directory adds at most 32 MiB. Six times the
/// largest leaves room for an app that does more, and 16 apps open at
/// once still fit in 4 GiB. An
/// app that goes over is killed, whole, by the kernel's out-of-memory
/// killer, and the launcher service closes it as any app that exits.
pub const APP_MEMORY_BYTES: u64 = 256 * 1024 * 1024;

/// How much of an app may be swapped out: `memory.swap.max`. None, so
/// that [`APP_MEMORY_BYTES`] bounds all an app takes, and an app cannot
/// fill the machine's swap, which every user shares.
pub const APP_SWAP_BYTES: u64 = 0;

/// How many tasks, processes and threads, an app may have at once:
/// `pids.max`. This is what stops a fork bomb; `RLIMIT_NPROC` would not,
/// since it counts every process of the server's user. Measured as
/// `pids.peak`, the TypeScript apps had at most 10, bubblewrap's two
/// processes included, and the Terminal running bash, htop, and vim 6;
/// a shell's pipeline and the threads of a program in it need more, so
/// 128, which still stops a fork bomb long before the machine's limit.
pub const APP_TASKS: u32 = 128;

/// How much CPU time an app may use: `cpu.max`, as microseconds in each
/// period of microseconds. One core, so that one app cannot take every
/// core of the machine, and an app that keeps one busy still leaves the
/// others to everyone else.
pub const APP_CPU_MAX: (u64, u64) = (100_000, 100_000);

/// How many descriptors an app may have open: `RLIMIT_NOFILE`, soft and
/// hard. The apps have 4 to 6 open; 1024 is the soft limit most systems
/// give, where the server may have been given many more: 524,288 on the
/// machine this was measured on.
pub const APP_OPEN_FILES: u64 = 1024;

/// The controllers that the limits need.
const CONTROLLERS: [&str; 3] = ["cpu", "memory", "pids"];

/// Where the cgroup v2 file system is mounted.
const CGROUP_ROOT: &str = "/sys/fs/cgroup";

/// How long removing a cgroup waits for what was killed in it to be gone.
const REMOVE_TIMEOUT: Duration = Duration::from_secs(2);

/// Whether apps run with resource limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limits {
    /// In a cgroup of their own, with the limits above.
    Cgroup,
    /// Without any but the rlimits: for a machine that cannot give the
    /// server a delegated cgroup, said explicitly.
    None,
}

impl Limits {
    /// The limits [`LIMITS_VARIABLE`] names. Without the variable it is
    /// cgroups on Linux, and none elsewhere, where there are no cgroups.
    pub fn from_env() -> io::Result<Limits> {
        Limits::named(std::env::var_os(LIMITS_VARIABLE).as_deref())
    }

    fn named(name: Option<&std::ffi::OsStr>) -> io::Result<Limits> {
        match name.map(std::ffi::OsStr::to_str) {
            None if cfg!(target_os = "linux") => Ok(Limits::Cgroup),
            None => Ok(Limits::None),
            Some(Some("cgroup")) => Ok(Limits::Cgroup),
            Some(Some("none")) => Ok(Limits::None),
            Some(_) => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{LIMITS_VARIABLE} must be cgroup or none"),
            )),
        }
    }
}

/// The cgroup this process was started in, delegated to it, with this
/// process moved into a leaf beneath it: where it makes a cgroup for
/// each process it starts.
#[derive(Debug)]
pub struct Cgroups {
    dir: PathBuf,
}

impl Cgroups {
    /// Takes the cgroup this process is in: moves this process into its
    /// child `leaf` and enables the controllers of the limits for its
    /// children. Fails, saying what is missing and what to do, where the
    /// cgroup is not delegated to this process.
    pub fn take(leaf: &str) -> io::Result<Cgroups> {
        let own = fs::read_to_string("/proc/self/cgroup")
            .map_err(|error| refused(format!("/proc/self/cgroup cannot be read: {error}")))?;
        let Some(path) = own.lines().find_map(|line| line.strip_prefix("0::")) else {
            return Err(refused(
                "this process is in no cgroup v2: the machine has cgroup v1 only".to_owned(),
            ));
        };
        let dir = Path::new(CGROUP_ROOT).join(path.trim_start_matches('/'));
        Cgroups::take_at(dir, leaf)
    }

    /// [`Cgroups::take`] of the cgroup `dir`, which this process is in.
    fn take_at(dir: PathBuf, leaf: &str) -> io::Result<Cgroups> {
        let at =
            |what: &str, error: io::Error| refused(format!("{}: {what}: {error}", dir.display()));
        let available = fs::read_to_string(dir.join("cgroup.controllers"))
            .map_err(|error| at("its cgroup.controllers cannot be read", error))?;
        let missing: Vec<&str> = CONTROLLERS
            .into_iter()
            .filter(|controller| !available.split_whitespace().any(|one| one == *controller))
            .collect();
        if !missing.is_empty() {
            return Err(refused(format!(
                "the controllers {} are not available in {}",
                missing.join(" "),
                dir.display()
            )));
        }
        let own = dir.join(leaf);
        match fs::create_dir(&own) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                return Err(at(
                    "no cgroup can be made in it, so it is not delegated to this process",
                    error,
                ));
            }
            _ => {}
        }
        write(&own.join("cgroup.procs"), "0")
            .map_err(|error| at("this process cannot be moved into a child of it", error))?;
        let enable = CONTROLLERS
            .map(|controller| format!("+{controller}"))
            .join(" ");
        write(&dir.join("cgroup.subtree_control"), &enable).map_err(|error| {
            at(
                "the controllers cannot be enabled for its children, as when another \
                 process is in it",
                error,
            )
        })?;
        Ok(Cgroups { dir })
    }

    /// The directory of the delegated cgroup.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Makes the child `name`, with no limits of its own. It is removed,
    /// with everything in it killed, when it is dropped.
    pub fn create(&self, name: &str) -> io::Result<Cgroup> {
        let dir = self.dir.join(name);
        fs::create_dir(&dir)?;
        let procs = OpenOptions::new()
            .write(true)
            .open(dir.join("cgroup.procs"));
        let procs = match procs {
            Ok(procs) => procs,
            Err(error) => {
                let _ = fs::remove_dir(&dir);
                return Err(error);
            }
        };
        Ok(Cgroup { dir, procs })
    }

    /// Makes the child `name` with the limits of an app.
    pub fn create_app(&self, name: &str) -> io::Result<Cgroup> {
        let cgroup = self.create(name)?;
        cgroup.limit_app()?;
        Ok(cgroup)
    }
}

/// Why limits cannot be applied, and what to do about it.
fn refused(why: String) -> io::Error {
    io::Error::other(format!(
        "resource limits cannot be applied: {why}. Start wireos-server in a cgroup \
         delegated to it, with `systemd-run --user --scope -p Delegate=yes`; see \
         docs/building-and-running.md. Or set {LIMITS_VARIABLE}=none to run apps \
         without limits"
    ))
}

/// Writes `value` to the cgroup file `path`, in one write, as the kernel
/// wants it.
fn write(path: &Path, value: &str) -> io::Result<()> {
    OpenOptions::new()
        .write(true)
        .open(path)?
        .write_all(value.as_bytes())
}

/// A cgroup made for one process and what it starts. Dropping it kills
/// everything in it and removes it.
#[derive(Debug)]
pub struct Cgroup {
    dir: PathBuf,
    /// Its `cgroup.procs`, open for the child to write before exec.
    procs: File,
}

/// What a cgroup used, read when its process stopped.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    /// The most memory it used at once, in bytes.
    pub memory_peak: Option<u64>,
    /// The most tasks it had at once.
    pub tasks_peak: Option<u64>,
    /// Whether the out-of-memory killer killed in it.
    pub out_of_memory: bool,
    /// Whether a fork failed for [`APP_TASKS`].
    pub out_of_tasks: bool,
}

impl Cgroup {
    /// The cgroup's directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes the limits of an app.
    fn limit_app(&self) -> io::Result<()> {
        let (quota, period) = APP_CPU_MAX;
        for (file, value) in [
            ("memory.max", APP_MEMORY_BYTES.to_string()),
            ("memory.swap.max", APP_SWAP_BYTES.to_string()),
            // The app is one unit: what the out-of-memory killer
            // chooses in it, it kills all of, and the app is closed.
            ("memory.oom.group", "1".to_owned()),
            ("pids.max", APP_TASKS.to_string()),
            ("cpu.max", format!("{quota} {period}")),
        ] {
            write(&self.dir.join(file), &value).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("{file} of {}: {error}", self.dir.display()),
                )
            })?;
        }
        Ok(())
    }

    /// The contents of the cgroup's file `name`.
    pub fn read(&self, name: &str) -> io::Result<String> {
        fs::read_to_string(self.dir.join(name))
    }

    /// What the cgroup has used so far.
    pub fn usage(&self) -> Usage {
        let number = |name: &str| self.read(name).ok()?.trim().parse().ok();
        let event = |name: &str, key: &str| {
            let events = self.read(name).unwrap_or_default();
            events.lines().any(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some(key) && words.next().is_some_and(|count| count != "0")
            })
        };
        Usage {
            memory_peak: number("memory.peak"),
            tasks_peak: number("pids.peak"),
            out_of_memory: event("memory.events", "oom_kill"),
            out_of_tasks: event("pids.events", "max"),
        }
    }

    /// Kills everything in the cgroup and below it, at once.
    pub fn kill(&self) -> io::Result<()> {
        write(&self.dir.join("cgroup.kill"), "1")
    }

    /// Whether a process is in the cgroup or below it.
    fn populated(&self) -> bool {
        let events = self.read("cgroup.events").unwrap_or_default();
        events.lines().any(|line| line == "populated 1")
    }

    /// Kills what is in the cgroup, waits for it to be gone, and removes
    /// the cgroup and those below it.
    fn remove(&self) -> io::Result<()> {
        match self.kill() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            result => result?,
        }
        let deadline = Instant::now() + REMOVE_TIMEOUT;
        while self.populated() {
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "what was killed in it is still there",
                ));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        remove_tree(&self.dir)
    }
}

/// Removes the cgroup `dir` and those below it, the deepest first: a
/// cgroup with a child cannot be removed.
fn remove_tree(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            remove_tree(&entry.path())?;
        }
    }
    fs::remove_dir(dir)
}

impl Drop for Cgroup {
    fn drop(&mut self) {
        if let Err(error) = self.remove() {
            eprintln!("cgroup {} cannot be removed: {error}", self.dir.display());
        }
    }
}

impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut parts = Vec::new();
        if self.out_of_memory {
            parts.push("it ran out of memory".to_owned());
        }
        if self.out_of_tasks {
            parts.push("it reached its limit of tasks".to_owned());
        }
        if let Some(bytes) = self.memory_peak {
            parts.push(format!("peak memory {} KiB", bytes / 1024));
        }
        if let Some(tasks) = self.tasks_peak {
            parts.push(format!("peak tasks {tasks}"));
        }
        f.write_str(&parts.join(", "))
    }
}

impl Cgroup {
    /// Has `command` start its program in this cgroup: the child moves
    /// itself into it before exec, so everything it starts is in it from
    /// the start. Keep the cgroup until the command has started.
    pub fn place<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        use std::os::unix::process::CommandExt;

        let procs = self.procs.as_raw_fd();
        let placed = move || {
            // "0" moves the process that writes it, which is this one.
            // SAFETY: `procs` is open for as long as the cgroup, which
            // the caller keeps until the command has started, and the
            // buffer is one static byte.
            let written = unsafe { libc::write(procs, b"0".as_ptr().cast(), 1) };
            if written == 1 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        };
        // SAFETY: the closure runs in the new process, between `fork`
        // and `exec`, where only what is safe in a signal handler may be
        // called. It makes one system call and reads `errno`: it
        // allocates nothing, takes no lock, and touches no memory another
        // thread held. The standard library has no safe way to start a
        // child in a cgroup.
        unsafe { command.pre_exec(placed) }
    }
}

/// Has `command` start its program with the rlimits of an app: no core
/// file, and at most [`APP_OPEN_FILES`] descriptors, soft and hard.
pub fn app_rlimits(command: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt;

    let no_core = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    let open_files = libc::rlimit {
        rlim_cur: APP_OPEN_FILES as libc::rlim_t,
        rlim_max: APP_OPEN_FILES as libc::rlim_t,
    };
    let limited = move || {
        for (resource, limit) in [
            (libc::RLIMIT_CORE, &no_core),
            (libc::RLIMIT_NOFILE, &open_files),
        ] {
            // SAFETY: `limit` points to a `rlimit` that lives in the
            // closure, and `setrlimit` only reads it.
            if unsafe { libc::setrlimit(resource, limit) } != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    };
    // SAFETY: as in `Cgroup::place`: the closure makes two system calls,
    // `setrlimit`, and reads `errno`, and nothing else. Lowering a limit
    // needs no privilege.
    unsafe { command.pre_exec(limited) }
}

/// For tests that need a delegated cgroup.
#[cfg(all(test, target_os = "linux"))]
pub(crate) mod testing {
    use std::process::{Command, Stdio};

    /// Set in the process that runs in a delegated scope.
    const VARIABLE: &str = "WIREOS_TEST_DELEGATED";

    /// Runs the test `name` of this program once more, in a transient
    /// scope of the user's systemd manager with its cgroup delegated, as
    /// `wireos-server` is run. Returns whether this is that process,
    /// which is to do the test; in the first process the test is over,
    /// and has passed if the second passed, or is skipped, with a note,
    /// where there is no user manager to make a scope.
    pub fn in_delegated_scope(name: &str) -> bool {
        if std::env::var_os(VARIABLE).is_some() {
            return true;
        }
        let scope = || {
            let mut command = Command::new("systemd-run");
            command.args([
                "--user",
                "--scope",
                "--quiet",
                "--collect",
                "-p",
                "Delegate=yes",
            ]);
            command
        };
        let probed = scope()
            .arg("true")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !probed.is_ok_and(|status| status.success()) {
            eprintln!("skipped: systemd-run cannot make a delegated scope of the user's manager");
            return false;
        }
        let status = scope()
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture", "--test-threads", "1"])
            .env(VARIABLE, "1")
            .status()
            .unwrap();
        assert!(status.success(), "{name} failed in a delegated scope");
        false
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn the_variable_names_the_limits() {
        let named = |name: &str| Limits::named(Some(OsStr::new(name)));
        assert_eq!(named("cgroup").unwrap(), Limits::Cgroup);
        assert_eq!(named("none").unwrap(), Limits::None);
        assert!(named("").is_err());
        assert!(named("systemd").is_err());
        let default = Limits::named(None).unwrap();
        if cfg!(target_os = "linux") {
            assert_eq!(default, Limits::Cgroup);
        } else {
            assert_eq!(default, Limits::None);
        }
    }

    #[test]
    fn a_cgroup_that_is_not_delegated_is_refused_with_what_to_do() {
        // A directory that is not a cgroup has no controllers. The root
        // cgroup is the system's, and only root may write it.
        let mut refusals = vec![Cgroups::take_at(std::env::temp_dir(), "test")];
        // SAFETY: `geteuid` takes nothing and cannot fail.
        if unsafe { libc::geteuid() } != 0 {
            refusals.push(Cgroups::take_at(CGROUP_ROOT.into(), "test"));
        }
        for refused in refusals {
            let said = refused.unwrap_err().to_string();
            assert!(
                said.starts_with("resource limits cannot be applied: "),
                "{said}"
            );
            assert!(said.contains("Delegate=yes"), "{said}");
            assert!(said.ends_with("WIREOS_LIMITS=none to run apps without limits"));
        }
    }

    #[test]
    fn usage_is_said_in_words() {
        let usage = Usage {
            memory_peak: Some(3 * 1024 * 1024),
            tasks_peak: Some(4),
            out_of_memory: true,
            out_of_tasks: false,
        };
        assert_eq!(
            usage.to_string(),
            "it ran out of memory, peak memory 3072 KiB, peak tasks 4"
        );
        assert_eq!(Usage::default().to_string(), "");
    }
}
