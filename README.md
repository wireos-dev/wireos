# WireOS

WireOS runs apps in the cloud, each in a process of its own, and shows
them on any device through [ViewWire](https://github.com/wireos-dev/viewwire).

Demo: <https://demo.wireos.dev>

WireOS is at an early stage. See the [documentation](docs/overview.md) for
what it is meant to become.

## Building and running

The system is four repositories. This one holds the server and the
launcher, and its scripts fetch the other three, ViewWire and the apps,
into `world/` and build everything into `out/`.

### Linux

On Debian or Ubuntu, install git, a C compiler, and Rust with its
WebAssembly target:

```sh
sudo apt install git curl build-essential
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown
```

ViewWire's web display also needs the `wasm-bindgen` CLI, in exactly the
version it was written for. If this one is no longer it, the build stops
and prints the command with the right version:

```sh
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

Then build and run:

```sh
git clone https://github.com/wireos-dev/wireos
cd wireos
./scripts/make-world.sh
out/bin/wireos-server --listen 127.0.0.1:8080 --web-dir out/web
```

and open <http://localhost:8080/>.

### macOS

Install the Xcode command line tools, which bring git and a C compiler,
in place of the `apt` packages:

```sh
xcode-select --install
```

The other commands are the same as on Linux: install Rust, its
WebAssembly target, and the `wasm-bindgen` CLI, then build and run.
Install Rust with rustup, as there, and not with `brew install rust`:
Homebrew's Rust comes without rustup, so it cannot add the WebAssembly
target, and the web display does not build.

### Commands

| Command | What it does |
|---|---|
| `./scripts/make-world.sh` | Builds the system that `world.lock` names into `out/`. Stops if a checkout under `world/` differs from the lock |
| `./scripts/make-world.sh --local` | Builds the checkouts under `world/` as they are, with your changes |
| `./scripts/make-world.sh --force` | Puts the checkouts back at what the lock names, after asking, and builds |
| `./scripts/check-world.sh` | Runs the checks of all four repositories. Needs `cargo install --locked cargo-deny` |
| `./scripts/bump-world.sh` | Moves `world.lock` to the newest commits on GitHub, checks, and commits |
| `./scripts/make-clean.sh` | Removes `out/`, everything that was generated, unless a server is running from it |
| `./scripts/make-distclean.sh` | Removes `world/` too, unless work there would be lost |

To change ViewWire or an app, work in its checkout under `world/`, try
the change with `make-world.sh --local`, and push from there.
[Building and running WireOS](docs/building-and-running.md) has the
details, and how to serve the system over HTTPS.

## License

[MIT](LICENSE)
