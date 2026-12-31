//! The seccomp filter of the ports (design decision 40), tried from inside
//! the Terminal's sandbox, as the launcher service starts it: the filter
//! is installed and its descriptor closed; each call it denies fails,
//! where it would otherwise succeed or fail another way; a call of
//! another architecture kills the program; and a shell and its programs
//! still work. And Python, Bun, and `git` of the machine still run
//! under the same filter.
//!
//! Each test skips itself, with a note, where the Terminal's image is not
//! built: build it with `scripts/make-ports.sh linux-ports/ghostty`.

use std::path::Path;
use std::process::Stdio;

use crate::image::Image;
use crate::sandbox::Sandbox;
use crate::seccomp::{Profile, test_file};

/// Runs `script` with the image's `sh` in the Terminal's sandbox, its
/// filter installed, and returns what it printed and whether it
/// succeeded, or `None`, with a note, where the image is not built.
fn run(script: &str) -> Option<(String, bool)> {
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/images");
    let port = crate::registry::terminal_port();
    if !images.join(port).join("manifest.toml").exists() {
        eprintln!("skipped: the image of {port} is not built");
        return None;
    }
    let mut image = Image::find(&images, port).unwrap();
    image.manifest.program = "/bin/sh".to_owned();
    let output = Sandbox::Bubblewrap
        .image_command(&image, &[], &test_file(Profile::Port))
        .unwrap()
        .args(["-c", script])
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .expect("bubblewrap is not installed; see docs/building-and-running.md");
    let printed = String::from_utf8(output.stdout).unwrap();
    Some((printed.trim().to_owned(), output.status.success()))
}

/// Runs the system call `nr` with `args` with the image's Perl, in the
/// sandbox, and returns the error number it failed with, or 0.
fn errno_of(nr: libc::c_long, args: &str) -> Option<i32> {
    let script =
        format!("LC_ALL=C perl -e '$r = syscall({nr}, {args}); print $r < 0 ? $! + 0 : 0'");
    let (said, _) = run(&script)?;
    Some(said.parse().unwrap_or_else(|_| panic!("{nr}: {said}")))
}

/// How many seccomp filters this process has, which a process it starts
/// inherits: none, unless the tests run in a container or a service
/// that has its own.
fn filters_here() -> u32 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    status
        .lines()
        .find_map(|line| line.strip_prefix("Seccomp_filters:"))
        .map_or(0, |count| count.trim().parse().unwrap())
}

#[test]
fn the_seccomp_filter_is_installed_and_its_descriptor_closed() {
    let Some((status, _)) = run("grep -E '^Seccomp(_filters)?:' /proc/self/status") else {
        return;
    };
    // Mode 2 is a filter, and bubblewrap added one.
    let expected = format!("Seccomp:\t2\nSeccomp_filters:\t{}", filters_here() + 1);
    assert_eq!(status, expected);
    assert!(!run("test -e /proc/$$/fd/9").unwrap().1);
}

#[test]
fn what_the_seccomp_filter_denies_fails_with_eperm() {
    // Each with arguments that, without the filter, give another answer
    // here: it succeeds, or fails another way, such as with EFAULT for a
    // null pointer, before the kernel would look at what the caller may
    // do.
    let calls = [
        (libc::SYS_mount, "0, 0, 0, 0, 0"),
        (libc::SYS_unshare, "0"),
        (libc::SYS_setns, "-1, 0"),
        (
            libc::SYS_clone,
            &format!("{}, 0, 0, 0, 0", libc::CLONE_NEWUSER | libc::SIGCHLD),
        ),
        // KEYCTL_GET_KEYRING_ID of KEY_SPEC_SESSION_KEYRING.
        (libc::SYS_keyctl, "0, -3, 0"),
        // UFFD_USER_MODE_ONLY, which a user may ask for.
        (libc::SYS_userfaultfd, "1"),
        (libc::SYS_io_uring_setup, "1, 0"),
        (libc::SYS_perf_event_open, "0, 0, -1, -1, 0"),
        (libc::SYS_bpf, "9999, 0, 0"),
        // ADDR_NO_RANDOMIZE.
        (libc::SYS_personality, "0x0040000"),
    ];
    for (nr, args) in calls {
        let Some(errno) = errno_of(nr, args) else {
            return;
        };
        assert_eq!(errno, libc::EPERM, "system call {nr}");
    }
    // As if the kernel had none, so that the C library uses `clone`.
    assert_eq!(errno_of(libc::SYS_clone3, "0, 0"), Some(libc::ENOSYS));
}

/// What a shell says of a program that SIGSYS killed: 128 and the
/// signal's number, as POSIX's `sh` has it.
const KILLED_BY_SIGSYS: i32 = 128 + libc::SIGSYS;

/// A program of 16 bytes of x86_64 code in the smallest ELF file: i386's
/// `getpid`, 20, through `int 0x80`, then x86_64's `exit(0)`.
#[cfg(target_arch = "x86_64")]
fn i386_call_program() -> Vec<u8> {
    // Where Linux loads it, the usual base of an x86_64 program.
    const BASE: u64 = 0x40_0000;
    // The ELF header, 64 bytes, and one program header, 56.
    const HEADERS: u64 = 64 + 56;
    let code: [u8; 16] = [
        0xb8, 20, 0, 0, 0, // mov eax, 20
        0xcd, 0x80, // int 0x80
        0xb8, 60, 0, 0, 0, // mov eax, 60
        0x31, 0xff, // xor edi, edi
        0x0f, 0x05, // syscall
    ];
    let size = HEADERS + code.len() as u64;
    let mut elf = Vec::new();
    // The ELF header: 64-bit, little-endian, version 1, an executable (2)
    // for x86_64 (62), its entry, its one program header at 64, of 56
    // bytes.
    elf.extend([0x7f, b'E', b'L', b'F', 2, 1, 1, 0]);
    elf.extend([0; 8]);
    elf.extend(2u16.to_le_bytes());
    elf.extend(62u16.to_le_bytes());
    elf.extend(1u32.to_le_bytes());
    elf.extend((BASE + HEADERS).to_le_bytes());
    elf.extend(64u64.to_le_bytes());
    elf.extend(0u64.to_le_bytes());
    elf.extend(0u32.to_le_bytes());
    for half in [64u16, 56, 1, 64, 0, 0] {
        elf.extend(half.to_le_bytes());
    }
    // The program header: the whole file loaded (1), readable and
    // executable (5), at the base, aligned to a page.
    elf.extend(1u32.to_le_bytes());
    elf.extend(5u32.to_le_bytes());
    for word in [0, BASE, BASE, size, size, 0x1000] {
        elf.extend(word.to_le_bytes());
    }
    elf.extend(code);
    elf
}

#[test]
#[cfg(target_arch = "x86_64")]
fn a_system_call_of_another_architecture_kills_the_program() {
    // x32's `getpid`, which this kernel may not even have.
    let getpid = crate::seccomp::X32_SYSCALL_BIT | libc::SYS_getpid as u32;
    let x32 = format!("perl -e 'syscall({getpid}, 0)'; echo $?");
    let Some((status, _)) = run(&x32) else {
        return;
    };
    assert_eq!(status, KILLED_BY_SIGSYS.to_string());
    let hex: String = i386_call_program()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let script = format!(
        "perl -e 'print pack(\"H*\", \"{hex}\")' >/home/app/i386 && chmod +x /home/app/i386 && \
         {{ /home/app/i386; echo $?; }}"
    );
    assert_eq!(run(&script).unwrap().0, KILLED_BY_SIGSYS.to_string());
}

#[test]
fn under_the_seccomp_filter_a_shell_and_its_programs_still_work() {
    // Pipes, processes in the background, and programs that fork and
    // exec, wait, and time out.
    let script = "echo abc | tr a-c x-z; (sleep 0.1 &) ; wait; \
        timeout 5 sh -c 'echo $((6 * 7))'; ps -o comm= | sort -u | tr '\\n' ' '";
    let Some((said, worked)) = run(script) else {
        return;
    };
    assert!(worked, "{said}");
    assert!(said.starts_with("xyz\n42\n"), "{said}");
    assert!(said.contains("ps"), "{said}");
    // Asking for the personality, as `uname -m` and `setarch` do.
    assert!(run("setarch $(uname -m) true && uname -m").unwrap().1);
    // The other way to fail: no address space randomization.
    assert!(!run("setarch -R true 2>/dev/null").unwrap().1);
}

/// What the runtimes that agents are written in, and the tools they
/// start, do under the same filter: Python, Bun, and `git`, of the
/// machine, since the Terminal's image has none of them. It is what an
/// agent that needs a shell would meet in an image of its own
/// (open question 14). Each test skips
/// itself, with a note, where the machine does not have the program.
mod machine_programs {
    use std::path::{Path, PathBuf};
    use std::process::Stdio;

    use crate::sandbox::{FILTER_FD, SYSTEM_PATHS, isolated, with_filter};
    use crate::seccomp::{Profile, test_file};

    /// Where Bun is, as `scripts/tools.sh` downloads it.
    fn bun() -> Option<PathBuf> {
        let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/tools");
        let found = std::fs::read_dir(tools).ok()?.flatten().find_map(|entry| {
            let bun = entry.path().join("bun");
            bun.is_file().then_some(bun)
        });
        found?.canonicalize().ok()
    }

    /// Runs `script` with `sh` in an app's sandbox with the machine's
    /// programs, the filter, Bun at `/bun`, and a `/tmp` to write, and
    /// returns what it printed and whether it succeeded, or `None`, with
    /// a note, where `program` is not on the machine.
    fn run(program: &str, script: &str) -> Option<(String, bool)> {
        let bun = bun();
        let found = match program {
            "bun" => bun.is_some(),
            _ => Path::new("/usr/bin").join(program).is_file(),
        };
        if !found {
            eprintln!("skipped: {program} is not here");
            return None;
        }
        let mut bwrap = isolated();
        bwrap.args(["--seccomp", FILTER_FD]);
        for path in SYSTEM_PATHS {
            bwrap.args(["--ro-bind-try", path, path]);
        }
        if let Some(bun) = &bun {
            bwrap.arg("--ro-bind").arg(bun).arg("/bun");
        }
        bwrap
            .args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"])
            .args(["--setenv", "HOME", "/tmp", "--chdir", "/tmp"])
            .args(["--", "/bin/sh", "-c", script]);
        let output = with_filter(&bwrap, &test_file(Profile::Port))
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .expect("bubblewrap is not installed; see docs/building-and-running.md");
        let printed = String::from_utf8(output.stdout).unwrap();
        Some((printed.trim().to_owned(), output.status.success()))
    }

    /// Processes are forked, not started by Python 3.14's default, a
    /// fork server: its resource tracker exits at once in this sandbox,
    /// with the filter or without, as seen on CI's Ubuntu 26.04, and
    /// the pool then fails with a broken pipe.
    #[test]
    fn python_runs_threads_and_processes() {
        let script = "python3 -c '
import concurrent.futures as f, multiprocessing as m, subprocess as s
with f.ThreadPoolExecutor(4) as pool:
    print(sum(pool.map(lambda n: n * n, range(10))))
with f.ProcessPoolExecutor(2, mp_context=m.get_context(\"fork\")) as pool:
    print(sum(pool.map(abs, range(-3, 0))))
print(s.run([\"echo\", \"spawned\"], capture_output=True, text=True).stdout.strip())
'";
        let Some(said) = run("python3", script) else {
            return;
        };
        assert_eq!(said, ("285\n6\nspawned".to_owned(), true));
    }

    #[test]
    fn bun_runs_with_its_jit_workers_and_child_processes() {
        let script = r#"cat >/tmp/a.ts <<'END'
const worker = new Worker(URL.createObjectURL(new Blob(
  ["self.onmessage = (e) => postMessage(e.data * 2)"])));
worker.postMessage(21);
const doubled = await new Promise((done) => worker.onmessage = (e) => done(e.data));
worker.terminate();
const child = Bun.spawnSync(["sh", "-c", "echo spawned"]);
await Bun.write("/tmp/b", "written");
console.log(doubled, child.stdout.toString().trim(), await Bun.file("/tmp/b").text());
END
/bun /tmp/a.ts"#;
        let Some(said) = run("bun", script) else {
            return;
        };
        assert_eq!(said, ("42 spawned written".to_owned(), true));
    }

    #[test]
    fn git_makes_a_repository_and_commits() {
        let script = "git init -q r && cd r && echo a >a && git add a && \
            git -c user.name=a -c user.email=a@example.com commit -qm a && \
            git log --format=%s";
        let Some(said) = run("git", script) else {
            return;
        };
        assert_eq!(said, ("a".to_owned(), true));
    }
}
