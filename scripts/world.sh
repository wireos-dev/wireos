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
