# Functions for the scripts that work with the repositories under world/.
# Sourced, with the root of this repository as the current directory.

root=$PWD
viewwire_repository=https://github.com/wireos-dev/viewwire

# Prints the repository and the revision of each line of world.lock.
locked() {
    grep -v '^#' "$root/world.lock" | grep .
}

# Prints the directory repository $1 is checked out in. A repository of
# ports, whose name ends in -ports, is beside ViewWire, under its own
# name: world/linux-ports. The name is how a port is named from outside
# its repository, linux-ports/st, and where what is generated for it is:
# out/linux-ports/st, the work on it, and out/images/linux-ports/st, its
# image.
checkout_of() {
    case "$1" in
        "$viewwire_repository") echo "$root/world/viewwire" ;;
        *-ports | *-ports.git) echo "$root/world/$(basename "$1" .git)" ;;
        *) echo "$root/world/apps/$(basename "$1" .git)" ;;
    esac
}

# Prints the name of every repository of ports that world.lock names.
ports_repositories() {
    locked | while read -r repository revision; do
        case "$repository" in
            *-ports | *-ports.git) basename "$repository" .git ;;
        esac
    done
}

# Prints the work directory of the repository of ports named $1: where
# its ports fetch their upstream sources and are built, which its
# scripts are given as PORTS_WORK_DIR. It is under out/ like everything
# generated, and holds git repositories that are worked in; see
# unsaved_ports.
ports_work_dir() {
    echo "$root/out/$1"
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

# Prints the work in the sources of the ports, under out/linux-ports,
# that is neither saved in world/linux-ports nor upstream, one line each:
# removing out/ would lose it. A port's patches are made by committing in
# its fetched source and saving the commits with scripts/port.sh save of
# its repository, which is also what knows what is not saved.
unsaved_ports() {
    for name in $(ports_repositories); do
        work=$(ports_work_dir "$name")
        [ -d "$work" ] || continue
        if [ ! -x "$root/world/$name/scripts/port.sh" ]; then
            echo "$name: world/$name is missing, so nothing can tell whether out/$name holds work that is not saved"
            continue
        fi
        PORTS_WORK_DIR="$work" "$root/world/$name/scripts/port.sh" unsaved 2>&1 |
            sed "s|^|$name/|" || true
    done
}

# Prints the process ID and the program of every process that runs a
# program under out/, such as a server started from out/bin with its
# launchers and apps. Removing out/ would leave those running without the
# files they serve and the programs they start.
running_from_out() {
    out=$(pwd -P)/out
    if [ -d /proc/self ]; then
        # Linux: what each process runs, whatever name it was started by.
        # Processes of other users cannot be read and are passed over.
        for exe in /proc/[0-9]*/exe; do
            program=$(readlink "$exe" 2>/dev/null) || continue
            case "$program" in
                "$out"/*)
                    pid=${exe#/proc/}
                    echo "${pid%/exe} ${program% (deleted)}"
                    ;;
            esac
        done
    else
        # Elsewhere: the name each process was started by, which may be
        # relative to a directory this cannot see, so a server of another
        # checkout that was started as out/bin/... is listed too.
        ps -axo pid=,comm= | while read -r pid program; do
            case "$program" in
                "$out"/* | out/bin/* | ./out/bin/*) echo "$pid $program" ;;
            esac
        done
    fi
}
