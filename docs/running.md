# Running WireOS

## Building and running

`scripts/make-world.sh` builds the whole system from source into `world/`:
the server, the launcher, every app in the launcher's registry, and
ViewWire's web display, each at the revision `world.lock` names. It needs Rust with the `wasm32-unknown-unknown` target
and the `wasm-bindgen` CLI that ViewWire's web display asks for; see
[ViewWire's README](https://github.com/wireos-dev/viewwire#readme).

```sh
./scripts/make-world.sh
world/bin/wireos-server --listen 127.0.0.1:8080 --web-dir world/web
```

Then open `http://localhost:8080/`.

With `--local`, the script builds ViewWire and the apps from the checkouts
next to this repository (`../viewwire`, `../builtin-apps`, `../demo-apps`)
as they are, to try changes before they are pushed. The server, the
launcher, and the apps are then compiled with `../viewwire` as well,
whatever revision of ViewWire each of them pins.

The script can run while a server started from `world/` is running: it
replaces the programs, and connections made afterwards get the new
launcher and apps. Restart the server to get the new server itself.

## Revisions

`world.lock` names one commit of ViewWire and one of each repository of
apps. That is what `scripts/make-world.sh` builds, and it is the only
place where a revision of another repository is chosen:

- Every app is built with the lock's revision of ViewWire, whatever its
  own repository asks for. The apps' repositories follow ViewWire's main
  branch and pin nothing.
- The server and the launcher are built with it too. Their `Cargo.toml`
  repeats the revision, so that `cargo build` works here without the
  script; a test fails if the two differ.

After pushing a change to ViewWire or to an app, run `scripts/bump.sh`
here. It moves the lock to the newest commit of each repository's main
branch on GitHub, updates `Cargo.toml` and `Cargo.lock` for ViewWire,
runs `scripts/check.sh`, and commits. It pushes nothing. To move one
repository only, or to an older commit, edit `world.lock` by hand.

## Programs

| Program | Started by | Finds what it starts |
|---|---|---|
| `wireos-server` | You | `wireos-launcher` in its own directory, or `--launcher PATH` |
| `wireos-launcher` | The server, once for each connection | The apps in its own directory, or in `WIREOS_APPS_DIR` |
| An app, such as `calculator` | The launcher, when the user opens it | |

The server prints what the launchers and the apps write to their standard
error, such as why an app was stopped.

## Serving it over HTTPS

The server speaks plain HTTP and WebSocket. To serve it on the
internet, put a reverse proxy in front of it that terminates TLS. The
proxy listens on ports 80 and 443 and forwards everything, the WebSocket
at `/ws` included, to the server on a local port. Nothing in WireOS
changes: on a page served over HTTPS, the web display connects with `wss:`
to the same host, and downloads images from it.

This also gives the page a secure context, so it gets WebGPU (see
[ViewWire's troubleshooting](https://github.com/wireos-dev/viewwire/blob/main/docs/troubleshooting.md#not-webgpu-insecure-context)),
and it means the server needs no privileged port.

With [Caddy](https://caddyserver.com/), which obtains and renews the
certificate from Let's Encrypt by itself, on Debian or Ubuntu:

1. Point a DNS name, such as `demo.example.com`, at the server, and allow
   TCP ports 80 and 443 through its firewall. Port 80 is needed for the
   certificate authority's challenge and to redirect to HTTPS.
2. Install Caddy: `sudo apt install caddy`. It runs as a systemd service.
3. Replace `/etc/caddy/Caddyfile` with:

   ```
   demo.example.com {
       encode zstd gzip {
           # Caddy's default types, plus WebAssembly.
           match {
               header Content-Type text/*
               header Content-Type application/javascript*
               header Content-Type application/json*
               header Content-Type application/xml*
               header Content-Type image/svg+xml*
               header Content-Type application/wasm*
           }
       }
       reverse_proxy 127.0.0.1:8080
   }
   ```

   `encode` compresses responses, which makes the display's download
   about a quarter of its size. Caddy compresses only text by default,
   and not WebAssembly, the largest file, hence the list of types.
   `reverse_proxy` passes the `Host` header on unchanged, which the
   server needs: it refuses a WebSocket whose page's origin is not the
   host it was sent to.

4. Run the server on that local port only, so that it is reachable
   through the proxy alone:

   ```sh
   world/bin/wireos-server --listen 127.0.0.1:8080 --web-dir world/web
   ```

5. Reload Caddy: `sudo systemctl reload caddy`. Its log
   (`journalctl -u caddy`) says `certificate obtained successfully` once
   the certificate is in place, and `https://demo.example.com/` then
   opens the launcher.

Domains under some top-level domains, such as `.dev` and `.app`, are on
the browsers' HSTS preload list: browsers open them only over HTTPS, so
`http://` addresses do not work in a browser even before the certificate
is obtained.

Without a proxy, the server can listen on port 80 itself, but only as
root or with the capability to bind privileged ports, which on Linux is
granted with `sudo setcap cap_net_bind_service=+ep <binary>` and lost
whenever the binary is rebuilt.
