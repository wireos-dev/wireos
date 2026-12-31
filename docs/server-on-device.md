# Running WireOS on the user's device

WireOS runs on a server in the cloud, and the user's device is only a
display. This document is about the other arrangement: the server and a
native display in one app that the user installs, so that WireOS runs
on a laptop with no server of one's own. It records what each platform
allows, and the tentative decision of where that arrangement is
offered. Nothing of it is built; the TODO item is under "Processes" in
[TODO.md](../TODO.md).

## What the server needs from the platform

The launcher service starts every app as a process of its own and
confines it ([Processes and sandboxes](multiprocess-sandbox.md),
[Security](security.md)). What it uses is Linux's:

- **`fork` and `exec`**, for a process per app, and for the agent, the
  fetcher, and the build of an AI-generated app.
- **Namespaces**, through Bubblewrap: each app sees a read-only root of
  its own, no other process, and no network.
- **cgroups v2**, for each app's limits of memory, tasks, and CPU time,
  and to kill an app and everything it started at once.
- **seccomp** and `no_new_privs`, which Bubblewrap sets, the
  Terminal's seccomp filter, and the one planned for the other apps.
- **A Linux userland** for the ports: the Terminal is Ghostty in a
  container image of Linux executables, which run on nothing else.

The last point decides most of it. Even a launcher rewritten for
another platform's sandbox would still need Linux for the ports, so
everywhere but Linux the server runs in a Linux VM.

## Each platform

| Platform | Processes | Sandbox of an app's own | Limits | Linux | So |
|---|---|---|---|---|---|
| Linux | Yes | Namespaces, seccomp | cgroups | Native | The server runs as it does today |
| macOS | Yes | Seatbelt and the App Sandbox, which confine files and the network but give no private view of the file system | None comparable to cgroups | A VM, with Virtualization.framework | The bundle runs the server in a small Linux VM |
| Windows | Yes | AppContainer, which confines files and the network | Job objects limit memory and CPU | A VM, with WSL 2 or the Host Compute Service | The bundle runs the server in a small Linux VM |
| Android | `fork` and `exec`, but only of executables packed with the app since Android 10 | No: seccomp refuses `unshare` and user namespaces; an `isolatedProcess` service runs with a UID of its own and no permissions, as Chrome's renderers do | No cgroups for an app | Android's virtualization framework is for system apps only | A display only |
| iOS and iPadOS | No `fork`, no `exec` of another program | Only the one the system puts every app in | None | No VM for an app from the App Store | A display only |

### macOS

macOS has sandboxes, but not the kind the launcher service uses.
Seatbelt, which Chrome confines its renderers with, and the App Sandbox
say which files and services a process may use; neither gives a
process a root of its own, and `sandbox-exec`, Seatbelt's command, is
deprecated, its rules undocumented. Nothing limits a process's memory
and CPU time as a cgroup does. The way that works is the one Docker
Desktop and OrbStack take: the app starts a small Linux VM with
Virtualization.framework, and the server runs in it unchanged. Apple's
Containerization framework, which runs each Linux container in a
lightweight VM of its own, may make this simpler; it is to be tried
first. The display is native, and connects to the server in the VM.

### Windows

Windows has no namespaces or cgroups either. AppContainer confines a
process's files and network, and job objects limit its memory and CPU
time, so a native launcher could be written, but the ports would still
need Linux. WSL 2 runs Linux in a lightweight Hyper-V VM, and the Host
Compute Service starts such VMs directly, without WSL's distributions:
the bundle would run the server there, as on macOS.

### Android

An app may start processes, but only of executables packed in its APK,
in its directory of native libraries; since Android 10 it may not run
a file it wrote. It is itself confined by seccomp, which refuses the
calls that make namespaces, so Bubblewrap cannot run, and it has no
cgroup of its own to divide. An `isolatedProcess` service is the one
sandbox an app can make: a process with a UID of its own, no
permissions, no network, and no files. Each app could run in one, but
with no limits on memory and CPU time, and the ports, built against
glibc, would need to be rebuilt for Android's Bionic or run under
`proot`. Android's virtualization framework, which runs a Linux VM on
some devices, is open to system apps only.

### iOS and iPadOS

An app may not start another program, so there is no process to
confine, and there is no VM for an app from the App Store. iOS and
iPadOS can only be displays, of a server in the cloud or on the user's
Mac or PC.

## Tentative decision

The app that holds the server is offered on **macOS and Windows** only,
each running the server in a small Linux VM, with a native display.
Android, iOS, and iPadOS are displays of a server elsewhere. A native
launcher for macOS or Windows, without a VM, is not planned: it would
confine apps less than Bubblewrap and cgroups do, and still need Linux
for the ports.

Not decided yet: the name of this arrangement; whether the VM is
Containerization, Virtualization.framework, WSL 2, or the Host Compute
Service; how the bundle is updated; and whether such an app reaches a
model with the user's own key. It is planned for 1.0 or 1.1.
