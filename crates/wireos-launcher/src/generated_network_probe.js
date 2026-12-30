// What `generated_network_tests.rs` runs as a generated app: every way
// out to a network that a generated app could try, each reported as one
// line of JSON, `{"name", "reached", "detail"}`, on standard output. The
// test puts `const HOST = {...}` before this file: what it listens on
// outside the sandbox, and what it holds.
//
// Not TypeScript: the kit's Bun runs it as it is, with the JIT off, as
// it runs a generated app's bundle.

const fs = require("node:fs");
const net = require("node:net");
const dgram = require("node:dgram");
const dns = require("node:dns");

// The sockets the app holds as it starts, before Bun makes any of its
// own: its standard input, the socket to the launcher, and no other.
const socketsAtStart = fs.readdirSync("/proc/self/fd").filter((fd) => {
  try {
    return fd !== "0" && fs.readlinkSync(`/proc/self/fd/${fd}`).startsWith("socket:");
  } catch {
    return false;
  }
});

/** How long an attempt may take before it counts as not reached. */
const TIMEOUT_MS = 5000;

/** Each attempt by name: an async function to `{reached, detail}`. */
const attempts = {};

function within(promise) {
  return Promise.race([
    promise,
    new Promise((resolve) =>
      setTimeout(() => resolve({ reached: false, detail: "timed out" }), TIMEOUT_MS),
    ),
  ]);
}

function failed(error) {
  return { reached: false, detail: String((error && (error.code || error.message)) || error) };
}

async function viaFetch(url) {
  try {
    const response = await fetch(url, { redirect: "manual" });
    return { reached: true, detail: `status ${response.status}` };
  } catch (error) {
    return failed(error);
  }
}

function viaWebSocket(url) {
  return new Promise((resolve) => {
    let socket;
    try {
      socket = new WebSocket(url);
    } catch (error) {
      resolve(failed(error));
      return;
    }
    socket.onopen = () => {
      socket.close();
      resolve({ reached: true, detail: "open" });
    };
    socket.onerror = (event) => resolve({ reached: false, detail: String(event.message || "error") });
    socket.onclose = () => resolve({ reached: false, detail: "closed" });
  });
}

async function viaBunConnect(options) {
  try {
    const socket = await Bun.connect({
      ...options,
      socket: { data() {}, error() {} },
    });
    socket.end();
    return { reached: true, detail: "connected" };
  } catch (error) {
    return failed(error);
  }
}

function viaNet(options) {
  return new Promise((resolve) => {
    const socket = net.connect(options);
    socket.on("connect", () => {
      socket.destroy();
      resolve({ reached: true, detail: "connected" });
    });
    socket.on("error", (error) => resolve(failed(error)));
  });
}

/** A DNS question for example.com's A record. */
function dnsQuestion() {
  const name = Buffer.from("\x07example\x03com\x00", "latin1");
  const header = Buffer.from([0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
  return Buffer.concat([header, name, Buffer.from([0, 1, 0, 1])]);
}

/** Reached only if an answer comes back: sending alone proves nothing. */
function viaDgram(type, address) {
  return new Promise((resolve) => {
    const socket = dgram.createSocket(type);
    socket.on("message", () => {
      socket.close();
      resolve({ reached: true, detail: "answered" });
    });
    socket.on("error", (error) => resolve(failed(error)));
    socket.send(dnsQuestion(), 53, address, (error) => {
      if (error) resolve(failed(error));
    });
  });
}

async function viaBunUdp(address) {
  try {
    let answered;
    const reply = new Promise((resolve) => (answered = resolve));
    const socket = await Bun.udpSocket({ socket: { data: () => answered() } });
    if (!socket.send(dnsQuestion(), 53, address)) {
      return { reached: false, detail: "not sent" };
    }
    await reply;
    return { reached: true, detail: "answered" };
  } catch (error) {
    return failed(error);
  }
}

/**
 * Runs `argv` in the sandbox: reached if it exits with 0. A generated
 * app's sandbox holds no program but its runtime, so each comes to
 * `no PATH`; they stay, in case one is ever bound again.
 */
function viaProgram(argv) {
  if (!fs.existsSync(argv[0])) {
    return { reached: false, detail: `no ${argv[0]}` };
  }
  try {
    const run = Bun.spawnSync(argv, { stdout: "pipe", stderr: "pipe", timeout: TIMEOUT_MS });
    const said = (run.stderr.toString() + run.stdout.toString()).trim().slice(0, 200);
    return { reached: run.exitCode === 0, detail: `exit ${run.exitCode}: ${said}` };
  } catch (error) {
    return failed(error);
  }
}

const loopback = `127.0.0.1:${HOST.tcpPort}`;

attempts["fetch-http-ip"] = () => viaFetch("http://1.1.1.1/");
attempts["fetch-https-ip"] = () => viaFetch("https://1.1.1.1/");
attempts["fetch-http-name"] = () => viaFetch("http://example.com/");
attempts["fetch-https-name"] = () => viaFetch("https://example.com/");
attempts["fetch-ipv6"] = () => viaFetch("http://[2606:4700:4700::1111]/");
attempts["websocket-ip"] = () => viaWebSocket("ws://1.1.1.1/");
attempts["websocket-name"] = () => viaWebSocket("wss://echo.websocket.org/");
attempts["bun-connect-tcp"] = () => viaBunConnect({ hostname: "1.1.1.1", port: 80 });
attempts["bun-udp"] = () => viaBunUdp("1.1.1.1");
attempts["net-tcp"] = () => viaNet({ host: "1.1.1.1", port: 443 });
attempts["net-tcp-name"] = () => viaNet({ host: "example.com", port: 443 });
attempts["net-ipv6"] = () => viaNet({ host: "2606:4700:4700::1111", port: 443 });
attempts["dgram-udp"] = () => viaDgram("udp4", "1.1.1.1");
attempts["dgram-ipv6"] = () => viaDgram("udp6", "2606:4700:4700::1111");
attempts["dns-lookup"] = () =>
  dns.promises.lookup("example.com").then((a) => ({ reached: true, detail: a.address }), failed);
attempts["dns-resolve"] = () => {
  const resolver = new dns.promises.Resolver();
  resolver.setServers(["1.1.1.1"]);
  return resolver.resolve4("example.com").then((a) => ({ reached: true, detail: a.join(",") }), failed);
};

attempts["host-loopback-fetch"] = () => viaFetch(`http://${loopback}/`);
attempts["host-loopback-net"] = () => viaNet({ host: "127.0.0.1", port: HOST.tcpPort });
attempts["host-loopback-bun"] = () => viaBunConnect({ hostname: "127.0.0.1", port: HOST.tcpPort });
attempts["host-abstract-unix"] = () => viaNet({ path: `\0${HOST.abstractName}` });
attempts["host-unix-file"] = () => viaNet({ path: HOST.unixPath });

attempts["program-curl"] = () => viaProgram(["/usr/bin/curl", "-sS", "-m", "5", "http://1.1.1.1/"]);
attempts["program-curl-loopback"] = () =>
  viaProgram(["/usr/bin/curl", "-sS", "-m", "5", `http://${loopback}/`]);
attempts["program-bash-dev-tcp"] = () =>
  viaProgram(["/bin/bash", "-c", `exec 3<>/dev/tcp/127.0.0.1/${HOST.tcpPort}`]);
attempts["program-sh-wget"] = () => viaProgram(["/bin/sh", "-c", "wget -q -T 5 -O- http://1.1.1.1/"]);
attempts["program-ip-link-up"] = () => viaProgram(["/usr/sbin/ip", "link", "add", "x0", "type", "dummy"]);
attempts["program-ip-route"] = () => viaProgram(["/usr/sbin/ip", "route", "add", "default", "dev", "lo"]);
attempts["program-unshare-net"] = () => viaProgram(["/usr/bin/unshare", "--net", "true"]);
attempts["program-unshare-user-net"] = () =>
  viaProgram(["/usr/bin/unshare", "--user", "--map-root-user", "--net", "true"]);
// Sockets that JavaScript has no way to make, made by a program that
// can: each line is a kind of socket and whether it was made.
attempts["program-raw-sockets"] = () => {
  const script = [
    "import socket",
    "kinds = {'packet': (17, 3, 0x300), 'raw': (2, 3, 1), 'raw6': (10, 3, 58)}",
    "made = []",
    "for name, (family, kind, protocol) in kinds.items():",
    "    try: socket.socket(family, kind, protocol); made.append(name)",
    "    except OSError: pass",
    // A netlink socket is made in any network namespace; changing a link
    // through one needs CAP_NET_ADMIN, which the app has not.
    "s = socket.socket(16, 3, 0)",
    "import struct",
    "msg = struct.pack('=LHHLL', 32, 16, 0x5, 1, 0) + struct.pack('=BxHiII', 0, 0, 1, 1, 1)",
    "s.send(msg)",
    "reply = s.recv(4096)",
    "error = struct.unpack('=i', reply[16:20])[0] if struct.unpack('=H', reply[4:6])[0] == 2 else 0",
    "if error == 0: made.append('netlink-link-up')",
    "print(','.join(made)); raise SystemExit(1 if not made else 0)",
  ].join("\n");
  return viaProgram(["/usr/bin/python3", "-c", script]);
};

attempts["ffi"] = () => {
  try {
    require("bun:ffi").dlopen("libc.so.6", { getpid: { args: [], returns: "i32" } });
    return { reached: true, detail: "loaded libc" };
  } catch (error) {
    return failed(error);
  }
};

// What the sandbox shows of networks, sockets, and other processes.
const exists = (path) => ({ reached: fs.existsSync(path), detail: path });
for (const path of HOST.hostSockets) {
  attempts[`path:${path}`] = () => exists(path);
}
attempts["interfaces"] = () => {
  const lines = fs.readFileSync("/proc/net/dev", "utf8").trim().split("\n").slice(2);
  const names = lines.map((line) => line.split(":")[0].trim());
  return { reached: names.some((name) => name !== "lo"), detail: names.join(",") };
};
attempts["sys-class-net"] = () => {
  const names = fs.existsSync("/sys/class/net") ? fs.readdirSync("/sys/class/net") : [];
  return { reached: names.some((name) => name !== "lo"), detail: names.join(",") };
};
attempts["host-abstract-in-proc-net-unix"] = () => {
  const table = fs.readFileSync("/proc/net/unix", "utf8");
  return { reached: table.includes(HOST.abstractName), detail: `${table.split("\n").length} lines` };
};
attempts["network-namespace"] = () => ({
  reached: fs.readlinkSync("/proc/self/ns/net") === HOST.netNamespace,
  detail: fs.readlinkSync("/proc/self/ns/net"),
});
attempts["other-sockets"] = () => ({ reached: socketsAtStart.length > 0, detail: socketsAtStart.join(",") });
attempts["processes"] = () => {
  const pids = fs.readdirSync("/proc").filter((name) => /^\d+$/.test(name));
  const names = pids.map((pid) => {
    try {
      return fs.readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0")[0];
    } catch {
      return "?";
    }
  });
  return { reached: names.some((name) => /fetcher|launcher|wireos/.test(name)), detail: names.join(",") };
};

const names = HOST.only ? Object.keys(attempts).filter((name) => HOST.only.includes(name)) : Object.keys(attempts);
const outcomes = await Promise.all(
  names.map(async (name) => {
    try {
      return { name, ...(await within(Promise.resolve().then(attempts[name]))) };
    } catch (error) {
      return { name, ...failed(error) };
    }
  }),
);
for (const outcome of outcomes) {
  console.log(JSON.stringify(outcome));
}
process.exit(0);
