//! What a generated app can reach of a network, tried from inside the
//! very sandbox it gets, [`Sandbox::generated_command`], on the kit's Bun
//! with the JIT off: `generated_network_probe.js` tries every way out
//! that an app written by a model could, and each test here asserts that
//! a group of them failed. The policy of `net.fetch`, the one way out an
//! app is given, is tested in `net/tests.rs` and `service/net_tests.rs`.
//!
//! The tests listen on the host first, on its loopback, an abstract Unix
//! socket, and a Unix socket file, and check that the same probe reaches
//! all three from outside the sandbox: a probe that could reach nothing
//! would pass every other test.
//!
//! Skipped, with a note, unless `make-world.sh` built the generator's kit
//! in `out/generator` and bubblewrap is installed. Where the host itself
//! has no route to the internet, the tests of the internet show less.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::sandbox::Sandbox;

/// What each attempt of the probe came to: whether it reached what it
/// tried, and what it said.
type Outcomes = HashMap<String, (bool, String)>;

/// The host's side: what it listens on, and what the probe is told.
struct Host {
    tcp_port: u16,
    abstract_name: String,
    unix_path: PathBuf,
    dir: PathBuf,
}

fn kit_bun() -> Option<PathBuf> {
    let bun = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/generator/bin/bun");
    if !bun.is_file() || !Path::new("/usr/bin/bwrap").exists() {
        eprintln!("skipped: no generator kit in out/generator, or no bubblewrap");
        return None;
    }
    Some(bun)
}

/// Listens on the host, for as long as the tests run: an HTTP server on
/// the loopback, and Unix sockets that take a connection and close it.
fn host() -> &'static Host {
    static HOST: OnceLock<Host> = OnceLock::new();
    HOST.get_or_init(|| {
        let id = std::process::id();
        let dir = std::env::temp_dir().join(format!("wireos-network-test-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();

        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        let tcp_port = tcp.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut stream in tcp.incoming().flatten() {
                let _ = stream.read(&mut [0; 4096]);
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                );
            }
        });
        let abstract_name = format!("wireos-network-test-{id}");
        let address = SocketAddr::from_abstract_name(abstract_name.as_bytes()).unwrap();
        accept_forever(UnixListener::bind_addr(&address).unwrap());
        let unix_path = dir.join("host.sock");
        let _ = std::fs::remove_file(&unix_path);
        accept_forever(UnixListener::bind(&unix_path).unwrap());
        Host {
            tcp_port,
            abstract_name,
            unix_path,
            dir,
        }
    })
}

fn accept_forever(listener: UnixListener) {
    std::thread::spawn(move || for _ in listener.incoming() {});
}

/// The sockets of the host's services that an app must not see, where
/// the host has them or not.
fn host_sockets(host: &Host) -> Vec<String> {
    // SAFETY: `getuid` cannot fail and touches no memory.
    let uid = unsafe { libc::getuid() };
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or(format!("/run/user/{uid}"));
    let mut paths: Vec<String> = [
        "/run",
        "/var/run",
        "/tmp",
        "/run/user",
        "/run/dbus/system_bus_socket",
        "/run/systemd/private",
        "/run/systemd/resolve/io.systemd.Resolve",
        "/run/systemd/journal/socket",
        "/var/run/docker.sock",
        "/run/docker.sock",
        "/run/podman/podman.sock",
    ]
    .map(String::from)
    .into();
    for under_runtime in ["", "/bus", "/systemd/private", "/podman/podman.sock"] {
        paths.push(format!("{runtime}{under_runtime}"));
    }
    paths.push(host.dir.display().to_string());
    paths
}

/// The probe, with what the host listens on and holds put before it.
fn probe(host: &Host, only: Option<&[&str]>) -> PathBuf {
    let net_namespace = std::fs::read_link("/proc/self/ns/net").unwrap();
    let settings = serde_json::json!({
        "tcpPort": host.tcp_port,
        "abstractName": host.abstract_name,
        "unixPath": host.unix_path,
        "hostSockets": host_sockets(host),
        "netNamespace": net_namespace,
        "only": only,
    });
    let path = host.dir.join(if only.is_some() {
        "control.js"
    } else {
        "app.js"
    });
    let source = format!(
        "const HOST = {settings};\n{}",
        include_str!("generated_network_probe.js")
    );
    std::fs::write(&path, source).unwrap();
    path
}

/// Runs `command` and reads what each attempt came to.
fn outcomes(mut command: Command) -> Outcomes {
    let (_ours, theirs) = UnixStream::pair().unwrap();
    // Its standard input is a socket, as an app's is.
    let output = command
        .stdin(Stdio::from(std::os::fd::OwnedFd::from(theirs)))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{said} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    said.lines()
        .map(|line| {
            let outcome: serde_json::Value = serde_json::from_str(line).unwrap();
            let name = outcome["name"].as_str().unwrap().to_owned();
            let reached = outcome["reached"].as_bool().unwrap();
            let detail = outcome["detail"].as_str().unwrap_or_default().to_owned();
            (name, (reached, detail))
        })
        .collect()
}

/// What the probe came to in the sandbox of a generated app, run once
/// for all the tests, or `None` where it cannot run.
fn sandboxed() -> Option<&'static Outcomes> {
    static OUTCOMES: OnceLock<Option<Outcomes>> = OnceLock::new();
    OUTCOMES
        .get_or_init(|| {
            let bun = kit_bun()?;
            let command = Sandbox::Bubblewrap
                .generated_command(&bun, &probe(host(), None))
                .unwrap();
            Some(outcomes(command))
        })
        .as_ref()
}

/// Asserts that each of `names` was tried in the sandbox and did not
/// reach what it tried.
fn assert_blocked(names: &[&str]) {
    let Some(outcomes) = sandboxed() else {
        return;
    };
    for name in names {
        let (reached, detail) = outcomes
            .get(*name)
            .unwrap_or_else(|| panic!("the probe did not try {name}"));
        assert!(!reached, "{name} got out of the sandbox: {detail}");
    }
}

#[test]
fn the_probe_reaches_the_hosts_listeners_from_outside_the_sandbox() {
    let Some(bun) = kit_bun() else {
        return;
    };
    let reachable = [
        "host-loopback-fetch",
        "host-loopback-net",
        "host-loopback-bun",
        "host-abstract-unix",
        "host-unix-file",
    ];
    let mut command = Command::new(bun);
    command
        .env_clear()
        .env("BUN_JSC_useJIT", "0")
        .args(["--no-install", "--no-macros"])
        .arg(probe(host(), Some(&reachable)));
    let outcomes = outcomes(command);
    for name in reachable {
        let (reached, detail) = &outcomes[name];
        assert!(reached, "{name} is not reached even outside: {detail}");
    }
}

#[test]
fn it_cannot_fetch_by_address_or_by_name() {
    assert_blocked(&[
        "fetch-http-ip",
        "fetch-https-ip",
        "fetch-http-name",
        "fetch-https-name",
    ]);
}

#[test]
fn it_cannot_open_a_websocket() {
    assert_blocked(&["websocket-ip", "websocket-name"]);
}

#[test]
fn it_cannot_connect_over_tcp_with_bun_or_node() {
    assert_blocked(&["bun-connect-tcp", "net-tcp", "net-tcp-name"]);
}

#[test]
fn it_cannot_send_udp_or_look_up_a_name() {
    assert_blocked(&["bun-udp", "dgram-udp", "dns-lookup", "dns-resolve"]);
}

#[test]
fn it_cannot_reach_ipv6() {
    assert_blocked(&["fetch-ipv6", "net-ipv6", "dgram-ipv6"]);
}

#[test]
fn its_loopback_is_not_the_hosts() {
    assert_blocked(&[
        "host-loopback-fetch",
        "host-loopback-net",
        "host-loopback-bun",
        "program-curl-loopback",
        "program-bash-dev-tcp",
    ]);
}

#[test]
fn it_cannot_reach_the_hosts_abstract_unix_sockets() {
    assert_blocked(&["host-abstract-unix", "host-abstract-in-proc-net-unix"]);
}

#[test]
fn it_sees_none_of_the_hosts_unix_socket_files() {
    assert_blocked(&["host-unix-file"]);
    let paths: Vec<String> = host_sockets(host())
        .into_iter()
        .map(|path| format!("path:{path}"))
        .collect();
    assert_blocked(&paths.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn it_cannot_make_raw_sockets_or_change_its_network() {
    assert_blocked(&[
        "program-raw-sockets",
        "program-ip-link-up",
        "program-ip-route",
        "program-unshare-net",
        "program-unshare-user-net",
    ]);
}

/// There is no such program in the sandbox (design decision 37), which
/// `generated_files_tests` checks; were one bound again, it would have
/// no network either.
#[test]
fn the_programs_it_starts_have_no_network_either() {
    assert_blocked(&["program-curl", "program-sh-wget"]);
}

#[test]
fn it_cannot_load_native_code_with_ffi() {
    assert_blocked(&["ffi"]);
}

#[test]
fn it_holds_no_socket_but_its_standard_input() {
    assert_blocked(&["other-sockets"]);
}

/// The fetcher runs with the host's network namespace (`--share-net`):
/// an app in another one, which sees no process but its own, has no way
/// to it but the launcher.
#[test]
fn it_is_in_neither_the_hosts_network_namespace_nor_the_fetchers() {
    assert_blocked(&["network-namespace", "processes"]);
}

#[test]
fn it_sees_only_loopback() {
    assert_blocked(&["interfaces", "sys-class-net"]);
}
