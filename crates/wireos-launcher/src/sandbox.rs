//! The sandbox an app's process is started in.
//!
//! An app is not trusted, so its process gets namespaces of its own, made
//! by [bubblewrap](https://github.com/containers/bubblewrap): it sees a
//! read-only file system that holds its own program and the system's
//! libraries and nothing else, no process but itself and its children, and
//! no network. Its standard input is still the socket to the launcher, so
//! the app itself does not change.
//!
//! An app a model wrote sees, of the machine's libraries, only those its
//! runtime loads; see [`Sandbox::generated_command`].
//!
//! An app that comes as a container image sees the image's root file
//! system in place of the system's libraries, and a home directory in
//! memory that it can write; see [`Sandbox::image_command`].
//!
//! This keeps an app from the files and the memory of other processes. It
//! does not limit the memory or the processor time an app uses; see
//! `docs/security.md`.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::image::Image;
use crate::runtime_files;

/// The variable that chooses the sandbox: `bwrap` or `none`.
pub const SANDBOX_VARIABLE: &str = "WIREOS_SANDBOX";

/// The directory inside the sandbox that holds the app's program.
const APP_DIR: &str = "/app";

/// The host name inside the sandbox. A UTS namespace starts as a copy,
/// so without a name of its own an app reads the machine's.
const HOSTNAME: &str = "wireos";

/// The parts of the system an app may read, where they exist: programs and
/// libraries, and the cache the dynamic linker finds libraries with.
pub(crate) const SYSTEM_PATHS: [&str; 6] = [
    "/usr",
    "/lib",
    "/lib64",
    "/bin",
    "/sbin",
    "/etc/ld.so.cache",
];

/// What the agent reads besides the system's libraries, where they
/// exist: what names and finds hosts, and the certificates of the
/// authorities that TLS trusts. Nothing else of `/etc`.
const NETWORK_PATHS: [&str; 9] = [
    "/etc/resolv.conf",
    "/etc/hosts",
    "/etc/host.conf",
    "/etc/nsswitch.conf",
    "/etc/gai.conf",
    "/etc/services",
    "/etc/ssl",
    "/etc/ca-certificates",
    "/etc/pki",
];

/// How many bytes the home directory of an app in an image can hold. The
/// directory is in memory, which no cgroup counts, so this is what each
/// such app that is open can take from the machine that way.
pub const IMAGE_HOME_BYTES: u64 = 32 * 1024 * 1024;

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
            Sandbox::Bubblewrap => bubblewrap_with(program, false),
        }
    }

    /// The command that starts the agent, `program`, in this sandbox:
    /// as an app's, but with the machine's network, which no app has,
    /// and what finds hosts and checks certificates (design decision
    /// 34).
    pub fn agent_command(self, program: &Path) -> io::Result<Command> {
        match self {
            Sandbox::None => Ok(Command::new(program)),
            Sandbox::Bubblewrap => bubblewrap_with(program, true),
        }
    }

    /// The command that starts the fetcher, `program`, in this sandbox,
    /// with a network, as the agent is, and `images`, the directory the
    /// session's pictures go to, writable at `/images`; with no sandbox,
    /// as it is, with an environment of its own.
    pub fn fetcher_command(
        self,
        program: &Path,
        images: Option<&Path>,
        prefix: &str,
    ) -> io::Result<Command> {
        let mut command = match self {
            Sandbox::None => {
                let mut command = Command::new(program);
                command.env_clear();
                if let Some(images) = images {
                    command.arg("--images").arg(images);
                }
                command
            }
            Sandbox::Bubblewrap => {
                let mut command =
                    bubblewrap_with_binds(program, true, images.map(|dir| (dir, IMAGES_DIR)))?;
                if images.is_some() {
                    command.args(["--images", IMAGES_DIR]);
                }
                command
            }
        };
        if images.is_some() {
            command.args(["--prefix", prefix]);
        }
        Ok(command)
    }

    /// The command that starts the program of `image` in this sandbox,
    /// with the image's root file system as `/`, and each of `files`,
    /// a file of the machine and a path inside the image's home
    /// directory, bound read-only to that path: a port's settings file,
    /// which its adapter wrote.
    ///
    /// bubblewrap installs `filter`, the file of the seccomp filter of
    /// [`Profile::Port`] that [`Profile::write`] wrote, just before the
    /// program starts (design decision 40).
    ///
    /// [`Profile::Port`]: crate::seccomp::Profile::Port
    /// [`Profile::write`]: crate::seccomp::Profile::write
    ///
    /// Without a sandbox there is no such command: the program is linked
    /// against the image's libraries, not the machine's, and the root of
    /// a process cannot be changed without the namespaces that bubblewrap
    /// makes.
    pub fn image_command(
        self,
        image: &Image,
        files: &[(PathBuf, String)],
        filter: &Path,
    ) -> io::Result<Command> {
        match self {
            Sandbox::None => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "an app in a container image cannot be started without a \
                     sandbox: it needs bubblewrap, and {SANDBOX_VARIABLE}=bwrap"
                ),
            )),
            Sandbox::Bubblewrap => Ok(with_filter(&bubblewrap_image(image, files)?, filter)),
        }
    }

    /// The command that runs `bundle`, the JavaScript of an app a model
    /// generated, on `runtime`, the generator's Bun, in this sandbox:
    /// with the two files and nothing else of the generator, with
    /// JavaScriptCore's JIT off (design decision 35), and with nothing
    /// of the machine's `/usr` but the interpreter and the libraries
    /// that `runtime` loads, which [`runtime_files::needed`] resolves
    /// on this machine (design decision 37).
    pub fn generated_command(self, runtime: &Path, bundle: &Path) -> io::Result<Command> {
        if self == Sandbox::None {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "an app a model wrote runs in bubblewrap only: \
                     {SANDBOX_VARIABLE}=none starts no sandbox"
                ),
            ));
        }
        let runtime = runtime.canonicalize()?;
        let files = runtime_files::needed(&runtime)?;
        generated_with(&runtime, bundle, &files)
    }

    /// The command that runs `step` of a generated app's build, in a
    /// sandbox with no network: `kit`, the generator's tools and the
    /// libraries an app may use, read-only at `/kit`; `src`, the app's
    /// sources, read-only at `/kit/src`; and `out`, the one directory it
    /// may write, at `/kit/out`. Without a sandbox there is no such
    /// command: code a model wrote is built in one or not at all.
    pub fn build_command(
        self,
        kit: &Path,
        src: &Path,
        out: &Path,
        step: BuildStep,
    ) -> io::Result<Command> {
        if self == Sandbox::None {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "an app a model wrote is built in bubblewrap only: \
                     {SANDBOX_VARIABLE}=none starts no sandbox"
                ),
            ));
        }
        let mut command = isolated();
        for path in SYSTEM_PATHS {
            command.args(["--ro-bind-try", path, path]);
        }
        command
            .args(["--proc", "/proc", "--dev", "/dev"])
            .arg("--ro-bind")
            .arg(kit.canonicalize()?)
            .arg("/kit")
            .arg("--ro-bind")
            .arg(src.canonicalize()?)
            .arg("/kit/src")
            .arg("--bind")
            .arg(out.canonicalize()?)
            .arg("/kit/out")
            // What the tools may write besides: in memory, and small.
            .args(["--size", &BUILD_TMP_BYTES.to_string(), "--tmpfs", "/tmp"])
            .args(["--setenv", "HOME", "/tmp", "--setenv", "TMPDIR", "/tmp"])
            .args(["--remount-ro", "/dev"])
            .args(["--chdir", "/kit", "--"]);
        match step {
            BuildStep::TypeCheck => command.args([
                "/kit/bin/tsc",
                "-p",
                "/kit/tsconfig.json",
                "--pretty",
                "false",
            ]),
            BuildStep::Bundle => command.args(NO_JIT_RUNTIME_ARGS).args([
                "build",
                "/kit/src/main.ts",
                "--target=bun",
                "--outfile=/kit/out/app.js",
            ]),
        };
        Ok(command)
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

/// The steps of a generated app's build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildStep {
    /// The TypeScript compiler checks the sources, against the
    /// libraries' declarations, and writes nothing.
    TypeCheck,
    /// Bun bundles the sources and the libraries into one file,
    /// `out/app.js`, with no macros, which would run code as it builds.
    Bundle,
}

/// [`Sandbox::generated_command`] with `files`, the files of the machine
/// that `runtime` needs, which are bound read-only where they are, and
/// nothing else of the machine.
fn generated_with(runtime: &Path, bundle: &Path, files: &[PathBuf]) -> io::Result<Command> {
    let mut command = isolated();
    command.args(NO_JIT);
    for file in files {
        command.arg("--ro-bind").arg(file).arg(file);
    }
    command
        // What the loader finds the libraries by, as it did when it
        // listed them: data, not code.
        .args(["--ro-bind-try", LOADER_CACHE, LOADER_CACHE])
        .args(["--proc", "/proc", "--dev", "/dev"])
        .arg("--ro-bind")
        .arg(runtime)
        .arg(GENERATED_RUNTIME)
        .arg("--ro-bind")
        .arg(bundle.canonicalize()?)
        .arg(GENERATED_BUNDLE)
        .args(["--remount-ro", "/dev", "--remount-ro", "/"])
        .args(["--chdir", "/", "--", GENERATED_RUNTIME])
        .args(RUNTIME_FLAGS)
        .arg(GENERATED_BUNDLE);
    Ok(command)
}

/// The dynamic loader's cache of where libraries are.
const LOADER_CACHE: &str = "/etc/ld.so.cache";

/// Where a generated app's runtime and its bundle are in its sandbox.
const GENERATED_RUNTIME: &str = "/app/bun";
const GENERATED_BUNDLE: &str = "/app/app.js";

/// JavaScriptCore's option that turns its JIT off, as Bun reads it from
/// the environment, for `--setenv`: the JavaScript of a generated app
/// is interpreted, and no memory is both writable and executable in its
/// process (design decision 35).
pub const NO_JIT: [&str; 3] = ["--setenv", "BUN_JSC_useJIT", "0"];

/// Bun's flags for a generated app: nothing is installed from the
/// network, which it has not, and no macro runs.
const RUNTIME_FLAGS: [&str; 2] = ["--no-install", "--no-macros"];

/// What the build's Bun is run with, before `build`.
const NO_JIT_RUNTIME_ARGS: [&str; 3] = ["/kit/bin/bun", "--no-install", "--no-macros"];

/// How many bytes the build may write to its `/tmp`, which is in memory.
pub const BUILD_TMP_BYTES: u64 = 16 * 1024 * 1024;

/// bubblewrap for `program`, with the machine's network if `network`.
fn bubblewrap_with(program: &Path, network: bool) -> io::Result<Command> {
    bubblewrap_with_binds(program, network, None)
}

/// Where the fetcher writes the session's pictures, in its sandbox.
const IMAGES_DIR: &str = "/images";

/// [`bubblewrap_with`], and the directory `writable.0` bound writable at
/// `writable.1`.
fn bubblewrap_with_binds(
    program: &Path,
    network: bool,
    writable: Option<(&Path, &str)>,
) -> io::Result<Command> {
    // Inside, the program keeps the name it was asked for by.
    let name = program.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "the program has no file name")
    })?;
    // Made absolute, since the sandbox has another root, and resolved, so
    // that a symbolic link cannot lead bubblewrap elsewhere later.
    let program = program.canonicalize()?;
    let inside = Path::new(APP_DIR).join(name);

    let mut command = isolated();
    if network {
        command.arg("--share-net");
    }
    for path in SYSTEM_PATHS {
        command.args(["--ro-bind-try", path, path]);
    }
    if network {
        for path in NETWORK_PATHS {
            command.args(["--ro-bind-try", path, path]);
        }
    }
    command
        .args(["--proc", "/proc", "--dev", "/dev"])
        .arg("--ro-bind")
        .arg(&program)
        .arg(&inside);
    if let Some((outside, inside)) = writable {
        command
            .arg("--bind")
            .arg(outside.canonicalize()?)
            .arg(inside);
    }
    command
        // What bubblewrap made is in memory: writable, it would let the
        // app fill the machine's memory with files.
        .args(["--remount-ro", "/dev", "--remount-ro", "/"])
        .args(["--chdir", "/", "--"])
        .arg(&inside);
    Ok(command)
}

/// bubblewrap with what every app's sandbox has, whatever its file
/// system.
pub(crate) fn isolated() -> Command {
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
    command
}

/// The descriptor bubblewrap reads a seccomp filter from: the highest a
/// shell's redirection can name, since a POSIX shell takes one digit
/// there, and above the 0 to 3 an app is started with.
pub(crate) const FILTER_FD: &str = "9";

/// `bwrap`, a command of bubblewrap with `--seccomp` [`FILTER_FD`], with
/// `filter` open as that descriptor. The standard library can give a
/// child the descriptors 0, 1, and 2 only, and marks every other to
/// close as the program starts, so a shell opens the file and becomes
/// bubblewrap, with `exec`: no process is added, and bubblewrap closes
/// the descriptor once it has read the filter. The path and the command
/// are passed as arguments, not as part of the script.
pub(crate) fn with_filter(bwrap: &Command, filter: &Path) -> Command {
    let mut shell = Command::new("/bin/sh");
    shell
        .args(["-c", &format!(r#"exec "$@" {FILTER_FD}<"$0""#)])
        .arg(filter)
        .arg(bwrap.get_program())
        .args(bwrap.get_args());
    shell
}

/// The arguments are the contract of `docs/images.md` in the
/// `linux-ports` repository, whose `tests/run-image.sh` starts an image
/// the same way: change the three together.
fn bubblewrap_image(image: &Image, files: &[(PathBuf, String)]) -> io::Result<Command> {
    let manifest = &image.manifest;
    let home = format!("{}/", manifest.home);
    if let Some((_, inside)) = files.iter().find(|(_, inside)| {
        // A path of the image's form, so that it cannot be taken for an
        // option or name anything outside the home directory.
        !(inside.starts_with(&home) && crate::settings::declaration::path_ok(inside))
    }) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{inside} is not a file in the home directory of the image, {}",
                manifest.home
            ),
        ));
    }
    let mut command = isolated();
    command
        // The seccomp filter, from the descriptor `with_filter` opens.
        .args(["--seccomp", FILTER_FD])
        // The user of the image's own /etc/passwd, on every machine,
        // whoever runs the launcher service.
        .args(["--uid", &manifest.uid.to_string()])
        .args(["--gid", &manifest.gid.to_string()])
        // The image is all of the file system: no file of the machine
        // is in the sandbox. A read-only bind mount, so nothing of it
        // can be written.
        .arg("--ro-bind")
        .arg(&image.rootfs)
        .arg("/")
        .args(["--proc", "/proc", "--dev", "/dev"])
        .args(["--remount-ro", "/dev"])
        // All that the app can write: empty at each start, gone at the
        // end, and limited, since it is in memory.
        .args(["--size", &IMAGE_HOME_BYTES.to_string()])
        .args(["--tmpfs", &manifest.home]);
    // On the home directory, which is writable, but each read-only
    // itself: the app cannot change what it is given.
    for (outside, inside) in files {
        command.arg("--ro-bind").arg(outside).arg(inside);
    }
    command
        // The program is looked up in the sandbox, after the root has
        // changed: a symbolic link of the image leads into the image.
        .args(["--chdir", "/", "--"])
        .arg(&manifest.program);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Manifest;

    fn image() -> Image {
        Image {
            rootfs: "/images/st/rootfs".into(),
            manifest: Manifest {
                program: "/usr/bin/st".to_owned(),
                uid: 1000,
                gid: 1001,
                home: "/home/app".to_owned(),
            },
        }
    }

    #[test]
    fn an_image_is_started_with_its_root_its_user_and_a_home_in_memory() {
        let filter = Path::new("/run/wireos/seccomp-port.bpf");
        let command = Sandbox::Bubblewrap
            .image_command(&image(), &[], filter)
            .unwrap();
        // A shell opens the filter as descriptor 9 and becomes bwrap.
        assert_eq!(command.get_program(), "/bin/sh");
        let arguments: Vec<&str> = command
            .get_args()
            .map(|argument| argument.to_str().unwrap())
            .collect();
        assert_eq!(
            arguments[..4],
            [
                "-c",
                r#"exec "$@" 9<"$0""#,
                "/run/wireos/seccomp-port.bpf",
                "bwrap"
            ]
        );
        let arguments = &arguments[4..];
        // As tests/run-image.sh of linux-ports has them, and the filter.
        let expected = "--unshare-all --unshare-user --hostname wireos \
            --disable-userns --cap-drop ALL --die-with-parent --new-session \
            --clearenv --seccomp 9 --uid 1000 --gid 1001 --ro-bind /images/st/rootfs / \
            --proc /proc --dev /dev --remount-ro /dev \
            --size 33554432 --tmpfs /home/app --chdir / -- /usr/bin/st";
        assert_eq!(arguments.join(" "), expected);
        // Nothing of the machine is bound.
        assert!(!arguments.contains(&"/usr") && !arguments.contains(&"--ro-bind-try"));
    }

    #[test]
    fn a_settings_file_is_bound_read_only_into_the_home_directory_and_nowhere_else() {
        let file = (
            PathBuf::from("/run/wireos/1-config"),
            "/home/app/.config/ghostty/config".to_owned(),
        );
        let command = Sandbox::Bubblewrap
            .image_command(&image(), std::slice::from_ref(&file), Path::new("/f"))
            .unwrap();
        let arguments: Vec<&str> = command
            .get_args()
            .map(|argument| argument.to_str().unwrap())
            .collect();
        let joined = arguments.join(" ");
        assert!(
            joined.contains("--tmpfs /home/app --ro-bind /run/wireos/1-config /home/app/.config/ghostty/config --chdir"),
            "{joined}"
        );
        for inside in [
            "/etc/passwd",
            "/home/app",
            "/home/apple/config",
            "/home/app/../../etc/passwd",
            "/home/app/a b",
            "--bind",
        ] {
            let file = (file.0.clone(), inside.to_owned());
            let error = Sandbox::Bubblewrap
                .image_command(&image(), &[file], Path::new("/f"))
                .unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{inside}");
        }
    }

    #[test]
    fn an_image_cannot_be_started_without_a_sandbox() {
        let error = Sandbox::None
            .image_command(&image(), &[], Path::new("/f"))
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        let said = error.to_string();
        assert!(
            said.contains("cannot be started without a sandbox"),
            "{said}"
        );
    }

    fn arguments(command: &Command) -> String {
        let arguments: Vec<&str> = command
            .get_args()
            .map(|argument| argument.to_str().unwrap())
            .collect();
        arguments.join(" ")
    }

    #[test]
    fn the_agent_has_the_network_and_what_finds_hosts_and_an_app_has_neither() {
        let program = Path::new("/bin/sh");
        let agent = arguments(&Sandbox::Bubblewrap.agent_command(program).unwrap());
        let app = arguments(&Sandbox::Bubblewrap.command(program).unwrap());
        assert!(agent.starts_with("--unshare-all --unshare-user"), "{agent}");
        assert!(agent.contains(" --share-net "), "{agent}");
        assert!(agent.contains("--ro-bind-try /etc/resolv.conf /etc/resolv.conf"));
        assert!(agent.contains("--ro-bind-try /etc/ssl /etc/ssl"));
        assert!(!agent.contains("/etc/passwd") && !agent.contains(" /home "));
        assert!(!app.contains("--share-net") && !app.contains("/etc/resolv.conf"));
    }

    /// A kit and a work directory, as files, since the commands bind
    /// what the paths resolve to.
    fn kit() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("wireos-sandbox-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        for dir in ["kit/bin", "work/src", "work/out", "work/apps"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("kit/bin/bun"), "").unwrap();
        std::fs::write(root.join("work/apps/1-3.js"), "").unwrap();
        (root.join("kit"), root.join("work"))
    }

    #[test]
    fn a_generated_app_runs_without_a_jit_with_its_bundle_and_bun_alone() {
        let (kit, work) = kit();
        let (bun, bundle) = (kit.join("bin/bun"), work.join("apps/1-3.js"));
        let libc = PathBuf::from("/lib/x86_64-linux-gnu/libc.so.6");
        let command = generated_with(&bun, &bundle, std::slice::from_ref(&libc)).unwrap();
        let joined = arguments(&command);
        // The machine's files are the runtime's libraries alone, one by
        // one: no /usr, /bin, or other directory of programs.
        assert!(
            joined.contains(
                "--ro-bind /lib/x86_64-linux-gnu/libc.so.6 /lib/x86_64-linux-gnu/libc.so.6"
            ),
            "{joined}"
        );
        for directory in SYSTEM_PATHS.iter().filter(|path| **path != LOADER_CACHE) {
            assert!(
                !joined.contains(&format!(" {directory} ")),
                "{directory}: {joined}"
            );
        }
        assert_eq!(joined.matches("--ro-bind-try").count(), 1, "{joined}");
        assert!(joined.contains("--setenv BUN_JSC_useJIT 0"), "{joined}");
        assert!(
            joined.contains(&format!("--ro-bind {} /app/bun", bun.display())),
            "{joined}"
        );
        assert!(
            joined.contains(&format!("--ro-bind {} /app/app.js", bundle.display())),
            "{joined}"
        );
        assert!(
            joined.ends_with("-- /app/bun --no-install --no-macros /app/app.js"),
            "{joined}"
        );
        assert!(!joined.contains("--share-net") && !joined.contains("node_modules"));
        // Never without a sandbox.
        let error = Sandbox::None.generated_command(&bun, &bundle).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    }

    /// With the JIT off, JavaScriptCore maps no memory that is writable
    /// and executable, which it does as soon as it compiles a hot loop
    /// with it on. Skipped, with a note, unless make-world.sh built the
    /// generator's kit, whose Bun it runs.
    #[test]
    fn a_generated_app_has_no_writable_and_executable_memory() {
        let bun = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/generator/bin/bun");
        if !bun.is_file() || !Path::new("/usr/bin/bwrap").exists() {
            eprintln!("skipped: no generator kit in out/generator, or no bubblewrap");
            return;
        }
        let (_, work) = kit();
        let bundle = work.join("apps/jit.js");
        std::fs::write(
            &bundle,
            "let s = 0; for (let i = 0; i < 3e7; i++) s += i % 7;\n\
             const maps = require('fs').readFileSync('/proc/self/maps', 'utf8');\n\
             console.log(maps.split('\\n').filter(l => /rwxp/.test(l)).length);\n",
        )
        .unwrap();
        let output = Sandbox::Bubblewrap
            .generated_command(&bun, &bundle)
            .unwrap()
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "{said} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(said.trim(), "0", "writable and executable mappings");
    }

    #[test]
    fn a_build_has_no_network_and_sees_the_kit_read_only_and_writes_only_out() {
        let (kit, work) = kit();
        let (src, out) = (work.join("src"), work.join("out"));
        for step in [BuildStep::TypeCheck, BuildStep::Bundle] {
            let command = Sandbox::Bubblewrap
                .build_command(&kit, &src, &out, step)
                .unwrap();
            let joined = arguments(&command);
            assert!(!joined.contains("--share-net"), "{joined}");
            assert!(
                joined.contains(&format!("--ro-bind {} /kit", kit.display())),
                "{joined}"
            );
            assert!(
                joined.contains(&format!("--ro-bind {} /kit/src", src.display())),
                "{joined}"
            );
            assert!(
                joined.contains(&format!("--bind {} /kit/out", out.display())),
                "{joined}"
            );
            assert_eq!(joined.matches("--bind ").count(), 1, "{joined}");
            assert!(!joined.contains("/etc/resolv.conf"), "{joined}");
            assert!(Sandbox::None.build_command(&kit, &src, &out, step).is_err());
        }
    }

    #[test]
    fn the_fetcher_has_the_network_and_writes_only_the_sessions_pictures() {
        let dir = std::env::temp_dir();
        let command = Sandbox::Bubblewrap
            .fetcher_command(Path::new("/bin/sh"), Some(&dir), "/session/abc")
            .unwrap();
        let joined = arguments(&command);
        assert!(joined.contains(" --share-net "), "{joined}");
        let bound = format!("--bind {} /images", dir.canonicalize().unwrap().display());
        assert!(joined.contains(&bound), "{joined}");
        assert!(
            joined.ends_with("--images /images --prefix /session/abc"),
            "{joined}"
        );
        assert_eq!(joined.matches("--bind ").count(), 1, "{joined}");
    }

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

/// What a program of an image can reach from inside the sandbox, with
/// the image of the Terminal's port, `linux-ports/ghostty`, whose base
/// has a shell. These run only where the image was built, by
/// `scripts/make-world.sh` or `scripts/make-ports.sh`: without it in
/// `out/images` they are skipped.
#[cfg(all(test, target_os = "linux"))]
mod inside_image {
    use std::process::Stdio;

    use super::*;

    /// Runs `script` with the image's `sh` in the sandbox of the image
    /// and returns what it printed and whether it succeeded, or `None`,
    /// with a note, where the image is not built.
    fn run(script: &str) -> Option<(String, bool)> {
        let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/images");
        let port = crate::registry::terminal_port();
        if !images.join(port).join("manifest.toml").exists() {
            eprintln!("skipped: the image of {port} is not built");
            return None;
        }
        let mut image = Image::find(&images, port).unwrap();
        // The program of the port, which the script may look for.
        let program = std::mem::replace(&mut image.manifest.program, "/bin/sh".to_owned());
        let script = script.replace("$PROGRAM", &program);
        let script = script.as_str();
        let filter = crate::seccomp::test_file(crate::seccomp::Profile::Port);
        let mut command = Sandbox::Bubblewrap
            .image_command(&image, &[], &filter)
            .unwrap();
        let output = command
            .args(["-c", script])
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .expect("bubblewrap is not installed; see docs/building-and-running.md");
        let printed = String::from_utf8(output.stdout).unwrap();
        Some((printed.trim().to_owned(), output.status.success()))
    }

    #[test]
    fn it_is_the_user_of_the_image_on_a_host_of_the_sandbox() {
        let Some((said, _)) = run("id -u; id -g; id -un; uname -n; echo ~app") else {
            return;
        };
        assert_eq!(said, "1000\n1000\napp\nwireos\n/home/app");
    }

    #[test]
    fn it_sees_the_image_and_none_of_the_machines_files() {
        let home = std::env::var("HOME").unwrap();
        let here = std::env::current_dir().unwrap();
        for hidden in [&*home, here.to_str().unwrap(), "/app", "/run/user"] {
            let Some((_, found)) = run(&format!("test -e '{hidden}'")) else {
                return;
            };
            assert!(!found, "{hidden} is in the sandbox");
        }
        // The file system is the image's: the program of the port is
        // there, and the users are the image's.
        let (users, _) = run("test -x $PROGRAM && cut -d: -f1 /etc/passwd").unwrap();
        assert!(users.lines().any(|user| user == "app"), "{users}");
        let user = std::env::var("USER").unwrap_or_default();
        assert!(user == "app" || !users.lines().any(|other| other == user));
    }

    #[test]
    fn it_can_write_its_home_directory_and_nothing_else() {
        for place in ["/x", "/usr/x", "/tmp/x", "/dev/x", "/dev/shm/x", "/etc/x"] {
            let Some((_, written)) = run(&format!("echo data 2>/dev/null >{place}")) else {
                return;
            };
            assert!(!written, "{place} was written");
        }
        let (read, written) = run("echo data >/home/app/x && cat /home/app/x").unwrap();
        assert!(written && read == "data");
        // It is empty at each start.
        assert_eq!(run("ls -A /home/app").unwrap().0, "");
    }

    #[test]
    fn its_home_directory_holds_no_more_than_its_limit() {
        let under = IMAGE_HOME_BYTES - 1024 * 1024;
        let fill = |bytes: u64| format!("head -c {bytes} /dev/zero 2>/dev/null >/home/app/x");
        let Some((_, fits)) = run(&fill(under)) else {
            return;
        };
        assert!(fits);
        assert!(!run(&fill(IMAGE_HOME_BYTES + 1024 * 1024)).unwrap().1);
    }

    #[test]
    fn it_has_no_network_no_environment_and_no_other_process() {
        let Some((interfaces, _)) = run("wc -l </proc/net/dev") else {
            return;
        };
        // The header's two lines and the loopback interface.
        assert_eq!(interfaces, "3");
        assert_eq!(run("env").unwrap().0, "PWD=/");
        let (processes, _) = run("ls /proc | grep -c '^[0-9]'").unwrap();
        assert!(processes.parse::<u32>().unwrap() <= 4, "{processes}");
        let launcher = std::process::id();
        assert!(!run(&format!("kill -0 {launcher} 2>/dev/null")).unwrap().1);
        assert!(!run("unshare --user true 2>/dev/null").unwrap().1);
    }

    /// How long an attempt to connect may take before it counts as
    /// failed: a connection to a listener on the same machine takes well
    /// under a millisecond, and one with no route fails at once. Picked
    /// so that an attempt that hangs cannot hang the test.
    const CONNECT_SECONDS: u32 = 2;

    /// A `bash` script that tries to connect over TCP to the host's
    /// loopback at `port` and to the metadata server of a cloud machine,
    /// and looks for the abstract Unix socket `name`, and prints a line
    /// for each it reached. `bash`'s `/dev/tcp`, since the image has no
    /// `curl`; an abstract socket is looked for in `/proc/net/unix`, which
    /// lists those of the network namespace, since `bash` cannot connect
    /// to one. A tool missing says so, so that it cannot pass for a
    /// connection refused.
    fn reach_script(port: u16, name: &str) -> String {
        let s = CONNECT_SECONDS;
        format!(
            "command -v bash timeout grep >/dev/null || echo missing-tools; \
             timeout {s} bash -c 'exec 3<>/dev/tcp/127.0.0.1/{port}' 2>/dev/null && echo loopback; \
             timeout {s} bash -c 'exec 3<>/dev/tcp/169.254.169.254/80' 2>/dev/null && echo metadata; \
             grep -q '@{name}' /proc/net/unix && echo abstract; \
             echo tried"
        )
    }

    #[test]
    fn it_reaches_neither_the_hosts_loopback_nor_its_abstract_sockets_nor_the_metadata_server() {
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::{SocketAddr, UnixListener};

        // Listeners on the host, kept open for the test.
        let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = tcp.local_addr().unwrap().port();
        let name = format!("wireos-image-network-test-{}", std::process::id());
        let address = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let _abstract = UnixListener::bind_addr(&address).unwrap();
        let script = reach_script(port, &name);

        // The control: outside the sandbox, the same script reaches both,
        // so a script that could reach nothing does not pass.
        let outside = std::process::Command::new("bash")
            .args(["-c", &script])
            .output()
            .unwrap();
        let outside = String::from_utf8(outside.stdout).unwrap();
        assert!(
            outside.contains("loopback") && outside.contains("abstract"),
            "{outside}"
        );

        let Some((inside, _)) = run(&script) else {
            return;
        };
        assert_eq!(inside, "tried", "the Terminal's sandbox reached these");
        drop(tcp);
    }
}
