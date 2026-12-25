# Functions for the scripts that work with the repositories under world/.
# Sourced, with the root of this repository as the current directory.

root=$PWD
viewwire_repository=https://github.com/wireos-dev/viewwire

# Prints the repository and the revision of each line of world.lock.
locked() {
    grep -v '^#' "$root/world.lock" | grep .
}

# Prints the directory repository $1 is checked out in.
checkout_of() {
    if [ "$1" = "$viewwire_repository" ]; then
        echo "$root/world/viewwire"
    else
        echo "$root/world/apps/$(basename "$1" .git)"
    fi
}

# Whether the checkout in directory $1 has changes to tracked files that
# are not committed. Files git does not track do not count.
is_dirty() {
    [ -n "$(git -C "$1" status --porcelain --untracked-files=no)" ]
}

# Prints the commit that directory $1 is at, marked if is_dirty.
describe() {
    if is_dirty "$1"; then
        echo "$(git -C "$1" rev-parse --short HEAD)+dirty"
    else
        git -C "$1" rev-parse --short HEAD
    fi
}

# Asks question $1 and succeeds if the answer is y. Fails without asking
# when nobody can answer.
confirm() {
    if [ ! -t 0 ]; then
        echo "This needs a terminal to confirm at." >&2
        return 1
    fi
    printf '%s [y/n] ' "$1"
    read -r answer
    [ "$answer" = y ]
}

# Checks out every repository of world.lock that is not there yet, at the
# revision the lock names.
clone_missing() {
    locked | while read -r repository revision; do
        dir=$(checkout_of "$repository")
        if [ -e "$dir/.git" ]; then
            continue
        fi
        echo "==> cloning $repository"
        mkdir -p "$(dirname "$dir")"
        git clone --quiet "$repository" "$dir"
        # Stays on the main branch if that is the commit wanted.
        if [ "$(git -C "$dir" rev-parse HEAD)" != "$revision" ]; then
            git -C "$dir" checkout --quiet --detach "$revision"
        fi
    done
}

# Until restore_viewwire, makes every Cargo workspace under world/apps
# take ViewWire's crates from world/viewwire, whatever revision the
# workspace asks for, and this workspace too when Cargo is given
# --config "$viewwire_config". That changes each Cargo.lock, so they are
# saved here and put back there.
viewwire_config="$root/world/apps/.cargo/config.toml"
use_world_viewwire() {
    restore_viewwire
    mkdir -p "$root/out/locks" "$root/world/apps/.cargo"
    for dir in "$root" "$root"/world/apps/*/; do
        cp "$dir/Cargo.lock" "$root/out/locks/$(basename "$dir").lock"
    done
    trap restore_viewwire EXIT
    trap 'exit 1' INT TERM
    {
        echo "[patch.\"$viewwire_repository\"]"
        for crate in viewwire-sdk viewwire-display viewwire-protocol; do
            echo "$crate = { path = \"$root/world/viewwire/crates/$crate\" }"
        done
    } > "$viewwire_config"
}

# Also undoes a use_world_viewwire that a killed script left behind.
restore_viewwire() {
    rm -f "$viewwire_config"
    rmdir "$root/world/apps/.cargo" 2>/dev/null || true
    if [ ! -d "$root/out/locks" ]; then
        return
    fi
    for dir in "$root" "$root"/world/apps/*/; do
        saved="$root/out/locks/$(basename "$dir").lock"
        if [ -f "$saved" ]; then
            cp "$saved" "$dir/Cargo.lock"
        fi
    done
    rm -r "$root/out/locks"
}
