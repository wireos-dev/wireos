//! The seccomp filter of the ports (design decision 40), tried from inside
//! the Terminal's sandbox, as the launcher service starts it: the filter
//! is installed and its descriptor closed; each call it denies fails,
//! where it would otherwise succeed or fail another way; a call of
//! another architecture kills the program; and a shell and its programs
//! still work.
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
