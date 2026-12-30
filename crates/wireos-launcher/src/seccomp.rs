//! The seccomp filters that bubblewrap installs on an app, just before
//! its program starts (design decision 40).
//!
//! A filter is a classic BPF program that the kernel runs on every system
//! call the app makes, and that answers allow, fail with an error number,
//! or kill. bubblewrap reads it, already compiled, from a descriptor that
//! `--seccomp` names, sets `PR_SET_NO_NEW_PRIVS`, and installs it with
//! `prctl(PR_SET_SECCOMP)` as the last step before `execve`. Every
//! process the app starts inherits it, and none can remove it.
//!
//! There is one [`Profile`] so far, [`Profile::Port`], for the ports of
//! Linux software, whose shell runs any program. It is a denylist,
//! modeled on Docker's default profile: what an ordinary program uses is
//! allowed, and what reaches parts of the kernel that only an
//! administrator needs, or that have been the way into the kernel for
//! exploits, fails. See `docs/security.md` for each and why.
//!
//! The program is written by hand, as the kernel's
//! `Documentation/userspace-api/seccomp_filter.rst` and `samples/seccomp`
//! do: it is short, and each instruction can be read here.

use std::io;
use std::path::{Path, PathBuf};

/// The filters there are, one for each kind of app that has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// The ports of Linux software: a shell and whatever it starts.
    Port,
}

/// How a system call that a profile denies fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Denied {
    /// With `EPERM`, as a call does that the caller may not make.
    Permission,
    /// With `ENOSYS`, as a call does that the kernel does not have, so
    /// that the C library falls back to an older one.
    Missing,
}

impl Denied {
    fn action(self) -> u32 {
        let errno = match self {
            Denied::Permission => libc::EPERM,
            Denied::Missing => libc::ENOSYS,
        };
        // An error number is small and positive, so it fits the 16 bits
        // of SECCOMP_RET_DATA.
        libc::SECCOMP_RET_ERRNO | (errno as u32 & libc::SECCOMP_RET_DATA)
    }
}

/// The system calls that [`Profile::Port`] denies outright, and how each
/// fails. `docs/security.md` says why each is here.
const PORT_DENIED: &[(libc::c_long, Denied)] = &[
    // Loading and replacing the kernel and its modules.
    (libc::SYS_kexec_load, Denied::Permission),
    (libc::SYS_kexec_file_load, Denied::Permission),
    (libc::SYS_init_module, Denied::Permission),
    (libc::SYS_finit_module, Denied::Permission),
    (libc::SYS_delete_module, Denied::Permission),
    // Programs that run in the kernel, and its counters.
    (libc::SYS_bpf, Denied::Permission),
    (libc::SYS_perf_event_open, Denied::Permission),
    // A page fault that user space answers: what makes races in the
    // kernel easy to win.
    (libc::SYS_userfaultfd, Denied::Permission),
    // The kernel's keyrings, which are not in a namespace.
    (libc::SYS_add_key, Denied::Permission),
    (libc::SYS_request_key, Denied::Permission),
    (libc::SYS_keyctl, Denied::Permission),
    // Mounting, by the old interface and the new.
    (libc::SYS_mount, Denied::Permission),
    (libc::SYS_umount2, Denied::Permission),
    (libc::SYS_pivot_root, Denied::Permission),
    (libc::SYS_open_tree, Denied::Permission),
    (libc::SYS_move_mount, Denied::Permission),
    (libc::SYS_fsopen, Denied::Permission),
    (libc::SYS_fsconfig, Denied::Permission),
    (libc::SYS_fsmount, Denied::Permission),
    (libc::SYS_fspick, Denied::Permission),
    (libc::SYS_mount_setattr, Denied::Permission),
    // Namespaces. `clone` is checked by its flags, below; `clone3` takes
    // them in memory, which a filter cannot read, so it fails as if the
    // kernel had none, and the C library falls back to `clone`.
    (libc::SYS_unshare, Denied::Permission),
    (libc::SYS_setns, Denied::Permission),
    (libc::SYS_clone3, Denied::Missing),
    // An interface of its own to most of the kernel, which bypasses
    // what the other calls are checked by.
    (libc::SYS_io_uring_setup, Denied::Permission),
    (libc::SYS_io_uring_enter, Denied::Permission),
    (libc::SYS_io_uring_register, Denied::Permission),
    // Files by handle, which escaped Docker's containers in 2014.
    (libc::SYS_open_by_handle_at, Denied::Permission),
    (libc::SYS_name_to_handle_at, Denied::Permission),
    // The machine's clock, swap, accounting, quotas, and power.
    (libc::SYS_settimeofday, Denied::Permission),
    (libc::SYS_clock_settime, Denied::Permission),
    (libc::SYS_clock_adjtime, Denied::Permission),
    (libc::SYS_adjtimex, Denied::Permission),
    (libc::SYS_swapon, Denied::Permission),
    (libc::SYS_swapoff, Denied::Permission),
    (libc::SYS_acct, Denied::Permission),
    (libc::SYS_quotactl, Denied::Permission),
    (libc::SYS_quotactl_fd, Denied::Permission),
    (libc::SYS_reboot, Denied::Permission),
    // The kernel's log, and watching every file of a mount.
    (libc::SYS_syslog, Denied::Permission),
    (libc::SYS_fanotify_init, Denied::Permission),
    // Where memory is placed among NUMA nodes.
    (libc::SYS_mbind, Denied::Permission),
    (libc::SYS_set_mempolicy, Denied::Permission),
    (libc::SYS_set_mempolicy_home_node, Denied::Permission),
    (libc::SYS_migrate_pages, Denied::Permission),
    (libc::SYS_move_pages, Denied::Permission),
    // Old interfaces that nothing current uses.
    (libc::SYS_lookup_dcookie, Denied::Permission),
    (libc::SYS_vhangup, Denied::Permission),
    #[cfg(target_arch = "x86_64")]
    (libc::SYS_uselib, Denied::Permission),
    #[cfg(target_arch = "x86_64")]
    (libc::SYS_ustat, Denied::Permission),
    #[cfg(target_arch = "x86_64")]
    (libc::SYS_sysfs, Denied::Permission),
    #[cfg(target_arch = "x86_64")]
    (libc::SYS__sysctl, Denied::Permission),
    #[cfg(target_arch = "x86_64")]
    (libc::SYS_nfsservctl, Denied::Permission),
    // Input and output ports of the hardware.
    #[cfg(target_arch = "x86_64")]
    (libc::SYS_iopl, Denied::Permission),
    #[cfg(target_arch = "x86_64")]
    (libc::SYS_ioperm, Denied::Permission),
];

/// The flags of `clone` that make a namespace, which [`Profile::Port`]
/// denies, as `unshare` is. `CLONE_NEWTIME` is not among them: `clone`
/// does not take it, and its bit is part of the signal sent at exit.
const NAMESPACE_FLAGS: u32 = (libc::CLONE_NEWNS
    | libc::CLONE_NEWCGROUP
    | libc::CLONE_NEWUTS
    | libc::CLONE_NEWIPC
    | libc::CLONE_NEWUSER
    | libc::CLONE_NEWPID
    | libc::CLONE_NEWNET) as u32;

/// The values of `personality` that [`Profile::Port`] allows, as
/// Docker's default profile does: asking for the current one
/// (0xffffffff), Linux's own (`PER_LINUX`, 0), and that with 32-bit
/// addresses (`PER_LINUX32`, 8) and with `UNAME26` (0x20000), which
/// `setarch` uses. The others turn off what makes exploits hard, such as
/// address space randomization (`ADDR_NO_RANDOMIZE`), or make data
/// executable (`READ_IMPLIES_EXEC`).
const PERSONALITIES: [u32; 5] = [0, 0x0008, 0x20000, 0x20008, 0xffff_ffff];

/// The architecture of system calls this program is built for, as the
/// kernel's `include/uapi/linux/audit.h` numbers it: the ELF machine
/// (`EM_X86_64`, 62, or `EM_AARCH64`, 183) with the bits of a 64-bit
/// (0x80000000) little-endian (0x40000000) one.
#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH: u32 = 0xc000_003e;
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH: u32 = 0xc000_00b7;

/// The bit of a system call's number on x86_64 that selects the x32
/// interface, `__X32_SYSCALL_BIT` of the kernel's
/// `arch/x86/include/uapi/asm/unistd.h`. Its calls have the same
/// architecture as x86_64's, and other numbers.
#[cfg(target_arch = "x86_64")]
pub(crate) const X32_SYSCALL_BIT: u32 = 0x4000_0000;

/// Where the kernel's `struct seccomp_data` holds the number of the call,
/// its architecture, and its first argument: `nr` and `arch` are 32-bit,
/// then `instruction_pointer` is 64-bit, then the six 64-bit `args`. The
/// first argument's low 32 bits are at its start, on the little-endian
/// architectures this is built for.
const NR_OFFSET: u32 = 0;
const ARCH_OFFSET: u32 = 4;
const ARG0_LOW_OFFSET: u32 = 16;

/// One instruction of classic BPF, laid out as the kernel's
/// `struct sock_filter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Instruction {
    code: u16,
    jt: u8,
    jf: u8,
    k: u32,
}

/// Loads the 32-bit word at `offset` of the call's data.
fn load(offset: u32) -> Instruction {
    let code = (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16;
    Instruction {
        code,
        jt: 0,
        jf: 0,
        k: offset,
    }
}

/// Ends with `action`.
fn ret(action: u32) -> Instruction {
    let code = (libc::BPF_RET | libc::BPF_K) as u16;
    Instruction {
        code,
        jt: 0,
        jf: 0,
        k: action,
    }
}

/// Jumps `jt` instructions ahead if the word loaded is `k` (or, with
/// `BPF_JSET`, has a bit of `k`; with `BPF_JGE`, is at least `k`), and
/// `jf` ahead if not.
fn jump(op: u32, k: u32, jt: u8, jf: u8) -> Instruction {
    let code = (libc::BPF_JMP | op | libc::BPF_K) as u16;
    Instruction { code, jt, jf, k }
}

/// The number of a system call as the filter sees it.
fn nr(call: libc::c_long) -> u32 {
    u32::try_from(call).expect("a system call's number fits 32 bits")
}

impl Profile {
    /// The filter's program, instruction by instruction.
    fn instructions(self) -> Vec<Instruction> {
        let Profile::Port = self;
        let kill = ret(libc::SECCOMP_RET_KILL_PROCESS);
        let allow = ret(libc::SECCOMP_RET_ALLOW);
        let denied = Denied::Permission.action();
        let mut program = vec![
            // A call of another architecture, such as i386's through
            // `int 0x80` on x86_64 or 32-bit Arm's on aarch64, has other
            // numbers, which the rules below would read wrong. A program
            // that makes one is killed.
            load(ARCH_OFFSET),
            jump(libc::BPF_JEQ, AUDIT_ARCH, 1, 0),
            kill,
            load(NR_OFFSET),
        ];
        #[cfg(target_arch = "x86_64")]
        program.extend([jump(libc::BPF_JGE, X32_SYSCALL_BIT, 0, 1), kill]);
        for &(call, how) in PORT_DENIED {
            program.push(jump(libc::BPF_JEQ, nr(call), 0, 1));
            program.push(ret(how.action()));
        }
        // `clone` with a flag that makes a namespace fails. The jump
        // past it leaves the call's number loaded for the next rule.
        program.extend([
            jump(libc::BPF_JEQ, nr(libc::SYS_clone), 0, 4),
            load(ARG0_LOW_OFFSET),
            jump(libc::BPF_JSET, NAMESPACE_FLAGS, 0, 1),
            ret(denied),
            allow,
        ]);
        // `personality` with a value it may take; any other fails.
        let values = u8::try_from(PERSONALITIES.len()).expect("a handful of values");
        program.push(jump(
            libc::BPF_JEQ,
            nr(libc::SYS_personality),
            0,
            values + 3,
        ));
        program.push(load(ARG0_LOW_OFFSET));
        for (i, &value) in (0u8..).zip(PERSONALITIES.iter()) {
            // To the allow after the denial, past the other values.
            program.push(jump(libc::BPF_JEQ, value, values - i, 0));
        }
        program.extend([ret(denied), allow]);
        // Every other call is allowed.
        program.push(allow);
        program
    }

    /// The filter as bubblewrap reads it: the instructions one after the
    /// other, each as `struct sock_filter` is laid out in memory.
    pub fn program(self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for instruction in self.instructions() {
            bytes.extend(instruction.code.to_ne_bytes());
            bytes.extend([instruction.jt, instruction.jf]);
            bytes.extend(instruction.k.to_ne_bytes());
        }
        bytes
    }

    /// The name of the file of the filter.
    fn file_name(self) -> &'static str {
        match self {
            Profile::Port => "seccomp-port.bpf",
        }
    }

    /// Writes the filter into `dir`, which only this user can enter, and
    /// returns the file's path. A file already there is replaced
    /// whole, never seen half written.
    pub fn write(self, dir: &Path) -> io::Result<PathBuf> {
        let path = dir.join(self.file_name());
        let partial = dir.join(format!("{}.{}", self.file_name(), std::process::id()));
        std::fs::write(&partial, self.program())?;
        std::fs::rename(&partial, &path)?;
        Ok(path)
    }
}

/// The file of `profile`'s filter for a test, written once in each test
/// process, in the directory for temporary files.
#[cfg(test)]
pub(crate) fn test_file(profile: Profile) -> PathBuf {
    use std::sync::OnceLock;
    static WRITTEN: OnceLock<PathBuf> = OnceLock::new();
    let Profile::Port = profile;
    WRITTEN
        .get_or_init(|| profile.write(&std::env::temp_dir()).unwrap())
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the program on a call, as the kernel would, and returns its
    /// action: enough of classic BPF for the instructions above.
    fn run(program: &[Instruction], arch: u32, call: u32, arg0: u32) -> u32 {
        let word = |offset| match offset {
            NR_OFFSET => call,
            ARCH_OFFSET => arch,
            ARG0_LOW_OFFSET => arg0,
            _ => panic!("no word at {offset}"),
        };
        let (mut pc, mut a) = (0usize, 0u32);
        loop {
            let i = program[pc];
            let code = u32::from(i.code);
            pc += 1;
            // The class is the low 3 bits, the operation the high 4 of a
            // byte, as the kernel's `include/uapi/linux/bpf_common.h` has it.
            match code & 0x07 {
                libc::BPF_LD => a = word(i.k),
                libc::BPF_RET => return i.k,
                libc::BPF_JMP => {
                    let taken = match code & 0xf0 {
                        libc::BPF_JEQ => a == i.k,
                        libc::BPF_JGE => a >= i.k,
                        libc::BPF_JSET => a & i.k != 0,
                        op => panic!("no jump {op}"),
                    };
                    pc += usize::from(if taken { i.jt } else { i.jf });
                }
                class => panic!("no class {class}"),
            }
        }
    }

    fn port(call: libc::c_long, arg0: u32) -> u32 {
        run(&Profile::Port.instructions(), AUDIT_ARCH, nr(call), arg0)
    }

    const ALLOW: u32 = libc::SECCOMP_RET_ALLOW;

    #[test]
    fn what_a_program_uses_is_allowed() {
        for call in [
            libc::SYS_read,
            libc::SYS_write,
            libc::SYS_execve,
            libc::SYS_mmap,
            libc::SYS_ptrace,
            libc::SYS_seccomp,
            libc::SYS_landlock_create_ruleset,
        ] {
            assert_eq!(port(call, 0), ALLOW, "{call}");
        }
        // A thread, and a process as `fork` makes it.
        let thread = (libc::CLONE_VM | libc::CLONE_THREAD | libc::CLONE_SIGHAND) as u32;
        assert_eq!(port(libc::SYS_clone, thread), ALLOW);
        assert_eq!(port(libc::SYS_clone, libc::SIGCHLD as u32), ALLOW);
        assert_eq!(port(libc::SYS_personality, 0xffff_ffff), ALLOW);
    }

    #[test]
    fn what_is_denied_fails_with_its_error_number() {
        let eperm = Denied::Permission.action();
        for &(call, how) in PORT_DENIED {
            assert_eq!(port(call, 0), how.action(), "{call}");
        }
        assert_eq!(port(libc::SYS_mount, 0), eperm);
        assert_eq!(port(libc::SYS_clone3, 0), Denied::Missing.action());
        for flag in [libc::CLONE_NEWUSER, libc::CLONE_NEWNS, libc::CLONE_NEWNET] {
            let flags = flag as u32 | libc::SIGCHLD as u32;
            assert_eq!(port(libc::SYS_clone, flags), eperm, "{flag:#x}");
        }
        // No address space randomization.
        assert_eq!(port(libc::SYS_personality, 0x0040000), eperm);
    }

    #[test]
    fn a_call_of_another_architecture_kills() {
        let program = Profile::Port.instructions();
        // i386 and 32-bit Arm, as `audit.h` numbers them: `EM_386`, 3,
        // and `EM_ARM`, 40, little-endian (0x40000000) and not 64-bit.
        let i386 = 0x4000_0003;
        let arm = 0x4000_0028;
        for arch in [i386, arm] {
            // i386's `getpid`.
            let action = run(&program, arch, 20, 0);
            assert_eq!(action, libc::SECCOMP_RET_KILL_PROCESS);
        }
        #[cfg(target_arch = "x86_64")]
        assert_eq!(
            run(&program, AUDIT_ARCH, X32_SYSCALL_BIT | 39, 0),
            libc::SECCOMP_RET_KILL_PROCESS
        );
    }

    #[test]
    fn the_program_is_laid_out_as_the_kernel_reads_it() {
        let program = Profile::Port.program();
        assert_eq!(program.len(), 8 * Profile::Port.instructions().len());
        // The kernel takes at most BPF_MAXINSNS, 4096, instructions.
        assert!(program.len() / 8 < 4096);
        let first = &program[..8];
        assert_eq!(u16::from_ne_bytes([first[0], first[1]]), 0x20);
        assert_eq!(u32::from_ne_bytes(first[4..].try_into().unwrap()), 4);
    }
}
