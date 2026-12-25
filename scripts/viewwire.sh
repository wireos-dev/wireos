# Sourced by this repository's scripts, with its root as the current
# directory.
#
# If VIEWWIRE_DIR names a checkout of ViewWire, every cargo command of the
# script takes ViewWire's crates from there, whatever Cargo.toml asks for.
# The wireos repository sets it to build and check the whole system with
# one ViewWire. Doing so changes Cargo.lock, which is put back when the
# script ends.
if [ -n "${VIEWWIRE_DIR:-}" ]; then
    viewwire_root=$PWD
    viewwire_tmp=$(mktemp -d)
    cp Cargo.lock "$viewwire_tmp/Cargo.lock"
    {
        echo '[patch."https://github.com/wireos-dev/viewwire"]'
        for crate in viewwire-sdk viewwire-display viewwire-protocol; do
            echo "$crate = { path = \"$VIEWWIRE_DIR/crates/$crate\" }"
        done
    } > "$viewwire_tmp/config.toml"
    restore_cargo_lock() {
        cp "$viewwire_tmp/Cargo.lock" "$viewwire_root/Cargo.lock"
        rm -r "$viewwire_tmp"
    }
    trap restore_cargo_lock EXIT
    trap 'exit 1' INT TERM
    cargo() {
        command cargo --config "$viewwire_tmp/config.toml" "$@"
    }
    # Cargo.lock names the ViewWire that was current when it was written.
    # Cargo keeps to it, and leaves the one in VIEWWIRE_DIR unused, if
    # that one has another version; so the lock is made to follow first.
    cargo update --quiet viewwire-sdk viewwire-display viewwire-protocol
fi
