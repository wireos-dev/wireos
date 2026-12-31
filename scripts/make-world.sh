#!/bin/sh
# Builds the whole system from source into out/: the server, the launcher
# service, the fetcher, the home apps, the system UI, the Settings app,
# the agent, the generator's kit that AI-generated apps are built with
# and run on, every app in the launcher service's registry, and
# ViewWire's web display. An app is a program in out/bin, or, for a
# port of Linux software, a container image in out/images.
#
# The other repositories are checked out under world/, and are cloned
# there if they are missing. They are ordinary checkouts, to work in. Each
# is built with its own scripts/build.sh, which this script does not look
# into. All of the system is built with world/viewwire, whatever revision
# of ViewWire a repository asks for.
#
#   scripts/make-world.sh           build what world.lock names: every
#                                   checkout must be at the commit the
#                                   lock names, with no changes that are
#                                   not committed, or the script stops. A
#                                   checkout that is only behind is
#                                   fast-forwarded.
#   scripts/make-world.sh --local   build the checkouts as they are, with
#                                   their changes
#   scripts/make-world.sh --force   put every checkout at the commit the
#                                   lock names, dropping changes that are
#                                   not committed, after asking; then
#                                   build
#   scripts/make-world.sh --release 0.9.0
#                                   build the release v0.9.0: put this
#                                   checkout and every checkout under
#                                   world/ at its tag, with
#                                   scripts/checkout-release.sh, which
#                                   refuses changes that are not
#                                   committed, then build it with that
#                                   release's own make-world.sh. For a
#                                   checkout that only runs releases,
#                                   such as a demo's
#
# Of a repository of ports, world/linux-ports, the ports that the
# registry names are built, and no other: scripts/make-ports.sh builds
# any port. A port is built in container images, which needs podman and,
# the first time, the network, and its image is left as it is when it is
# up to date. With --without-ports, after any of the options above, no
# port is built: the images in out/images stay as they are, and an app of
# the registry whose image is not there, the Terminal, does not start.
#
# Then run it with:
#
#   scripts/start-world.sh
#
# which gives the server the delegated cgroup it puts each app's limits
# in; see docs/building-and-running.md.
#
# Building the web display needs the wasm32-unknown-unknown target and a
# matching wasm-bindgen CLI; see ViewWire's README.
set -eu

# When it started, to say how long it took.
started=$(date +%s)

cd "$(dirname "$0")/.."

usage() {
    echo "usage: $0 [--local | --force | --release VERSION] [--without-ports]" >&2
    exit 2
}

mode=locked
ports=true
release=
while [ $# -gt 0 ]; do
    case "$1" in
        --local) mode=local ;;
        --force) mode=forced ;;
        --release)
            [ $# -gt 1 ] || usage
            release=$2
            shift
            ;;
        --without-ports) ports=false ;;
        *) usage ;;
    esac
    shift
done
if [ -n "$release" ] && [ "$mode" != locked ]; then
    echo "--release builds the release as it was tagged, with neither --local nor --force" >&2
    exit 2
fi

# A release is built by its own make-world.sh, which may not know
# --release, after scripts/checkout-release.sh put every checkout at it,
# as make-world.sh without an option requires. That checkout changes this
# file under the shell, which reads a script as it runs it: the shell
# reads this whole if before it runs any of it, and it ends in exit, so
# nothing more is read from the file.
if [ -n "$release" ]; then
    scripts/checkout-release.sh "$release" || exit
    if $ports; then
        scripts/make-world.sh || exit
    else
        scripts/make-world.sh --without-ports || exit
    fi
    echo "This is the release v$release: this checkout and those under world/ are"
    echo "detached at its tag. To go back: git checkout main && scripts/make-world.sh"
    exit 0
fi

. scripts/world.sh
. scripts/tools.sh

# Prints what keeps the checkout of repository $1 from being built as
# revision $2, or nothing. Fast-forwards a checkout that is only behind.
problem_of() {
    dir=$(checkout_of "$1")
    name=$(basename "$dir")
    if ! git -C "$dir" cat-file -e "$2^{commit}" 2>/dev/null; then
        git -C "$dir" fetch --quiet origin
    fi
    if ! git -C "$dir" cat-file -e "$2^{commit}" 2>/dev/null; then
        echo "world.lock names commit $2 of $name, which $1 does not have" >&2
        exit 1
    fi
    head=$(git -C "$dir" rev-parse HEAD)
    short=$(git -C "$dir" rev-parse --short "$2")
    if is_dirty "$dir"; then
        count=$(git -C "$dir" status --porcelain --untracked-files=no | wc -l | tr -d ' ')
        echo "$name: $count file(s) with changes that are not committed"
    elif [ "$head" = "$2" ]; then
        :
    elif git -C "$dir" merge-base --is-ancestor "$head" "$2"; then
        if [ -n "$(git -C "$dir" branch --show-current)" ]; then
            git -C "$dir" merge --quiet --ff-only "$2" >&2
        else
            git -C "$dir" checkout --quiet --detach "$2" >&2
        fi
        echo "$name: fast-forwarded to $short" >&2
    else
        count=$(git -C "$dir" rev-list --count "$2..$head")
        echo "$name: at $(describe "$dir") with $count commit(s) that $short, which world.lock names, does not have"
    fi
}

# Prints the problems of all checkouts, one per line.
problems() {
    locked | while read -r repository revision; do
        problem_of "$repository" "$revision"
    done
}

# Puts the checkout of repository $1 at revision $2, dropping what is in
# the way. Commits stay on the branch they are on.
force() {
    dir=$(checkout_of "$1")
    git -C "$dir" reset --quiet --hard
    if [ -n "$(problem_of "$1" "$2")" ]; then
        git -C "$dir" checkout --quiet --detach "$2"
    fi
}

clone_missing
if [ "$mode" != local ]; then
    found=$(problems)
    if [ -n "$found" ] && [ "$mode" = locked ]; then
        echo "$found" >&2
        echo "The checkouts under world/ are not what world.lock names. Either:" >&2
        echo "  commit and push, then run scripts/bump-world.sh;" >&2
        echo "  or build them as they are, with --local;" >&2
        echo "  or drop what the lock does not have, with --force." >&2
        exit 1
    fi
    if [ -n "$found" ]; then
        echo "$found"
        echo "Changes that are not committed will be lost. Commits stay on their"
        echo "branch, which the checkout leaves; files git does not track stay."
        confirm "Put these checkouts at the commits world.lock names?" || exit 1
        locked | while read -r repository revision; do
            force "$repository" "$revision"
        done
    fi
fi

# What is built, to print now and to keep with the result.
built="$mode
wireos $(describe "$root")
$(locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    echo "$(basename "$dir") $(describe "$dir")"
done)"
echo "$built" | sed 1d
if ! $ports; then
    built="$built
without ports"
    echo "without ports: no port is built"
fi

# The version of the system, which the web display shows, and by which a
# page left open knows that the server now runs another build and reloads:
# this repository's release and the commits since it, such as v0.4.0 or
# v0.4.0-3-g1a2b3c4. ViewWire would name its own otherwise, which says
# nothing of the system. A build of checkouts as they are, or of changes
# that are not committed, carries the time in UTC, so that two differ.
build_id=$(git describe --tags --always 2> /dev/null || echo unknown)
if echo "$built" | grep -q '+dirty$'; then
    build_id="$build_id-dirty.$(date -u +%H%M%SZ)"
elif [ "$mode" = local ]; then
    build_id="$build_id-local.$(date -u +%H%M%SZ)"
fi
export VIEWWIRE_BUILD_ID="$build_id"
echo "version $build_id"

# Every repository builds with the same ViewWire, this one included; see
# scripts/viewwire.sh here and in the apps' repositories.
export VIEWWIRE_DIR="$root/world/viewwire"
. scripts/viewwire.sh
# And with the system's own TypeScript library, ts/ here, which an app
# talks to the system with.
export WIREOS_DIR="$root"

# Everything but the images is built into a directory of its own before
# any of it is put in out/bin, out/web, and out/settings, so that a
# build that fails leaves the last one whole. Each of the other
# repositories has a scripts/build.sh that adds what it provides:
# programs in bin, the declaration of an app's settings in
# settings/PROGRAM.json, and the web display in web.
stage="$root/out/stage"
rm -rf "$stage"
mkdir -p "$stage/bin" "$stage/settings"

echo "==> wireos"
cargo build -p wireos-server -p wireos-launcher -p wireos-fetcher
cp out/target/debug/wireos-server out/target/debug/wireos-launcher out/target/debug/wireos-fetcher "$stage/bin/"
# The home apps, the orchestrator and the launcher app, the system UI,
# and the Settings app are in this repository, and each is, as every app
# is, one executable that holds Bun and its code.
. scripts/typescript.sh
link_viewwire
for app in launcher orchestrator system-ui settings; do
    (cd "apps/$app" && bun build --compile --minify src/main.ts --outfile "$stage/bin/$app") > /dev/null
done
# The agent, which asks the model for the prompts under an app, is the
# system's too, and is built the same way, though it draws nothing.
(cd agent && bun build --compile --minify src/main.ts --outfile "$stage/bin/agent") > /dev/null
# The generator's kit, which the launcher service builds an app that a
# model wrote with, and runs it on (design decision 35).
agent/generate/kit.sh "$stage/generator"
# The images of ports are not staged: a repository of ports builds each
# into out/images/REPOSITORY/NAME itself, in a directory beside it that
# takes its place in one step, and leaves an image that is up to date
# as it is. So an image that has not changed is not built or copied
# again, an app that is open keeps the root file system it has mounted
# unless its own image changed, and the ports that scripts/make-ports.sh
# built stay. A build that fails later leaves the new images with the
# programs of the build before, which start them the same way.
#
# Prints the names of the ports of the repository named $1 that the
# registry names, as that repository knows them: st for linux-ports/st.
wanted_ports() {
    "$stage/bin/wireos-launcher" --list-apps | while read -r name repository kind port; do
        case "$port" in
            "$1"/*) printf '%s ' "${port#*/}" ;;
        esac
    done
}

locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    name=$(basename "$dir")
    case "$name" in
        *-ports) ;;
        *)
            echo "==> $name"
            "$dir/scripts/build.sh" "$stage"
            continue
            ;;
    esac
    wanted=$(wanted_ports "$name")
    if ! $ports; then
        echo "==> $name: not built, as --without-ports asks"
    elif [ -z "$wanted" ]; then
        echo "==> $name: the registry names none of its ports"
    else
        echo "==> $name: $wanted"
        # shellcheck disable=SC2086 # The names of ports have no space.
        if ! PORTS_WORK_DIR=$(ports_work_dir "$name") "$dir/scripts/build.sh" "$root/out" $wanted; then
            echo "The ports of $name were not built. They need podman, and the network" >&2
            echo "the first time; --without-ports builds the system without them." >&2
            exit 1
        fi
    fi
done

# Every app of the registry was built: a program in bin, or an image,
# which is known by its manifest, in out/images.
"$stage/bin/wireos-launcher" --list-apps | while read -r name repository kind port; do
    case "$kind" in
        program) built_file="$stage/bin/$name" ;;
        image) built_file="out/images/$port/manifest.toml" ;;
        *) echo "the launcher's registry names $name as a $kind" >&2; exit 1 ;;
    esac
    if [ -f "$built_file" ]; then
        :
    elif [ "$kind" = image ] && ! $ports; then
        echo "not built: the port $port, which the launcher's registry names; $name will not start"
    else
        echo "no repository built $built_file, which the launcher's registry names" >&2
        exit 1
    fi
done
if [ ! -f "$stage/web/index.html" ]; then
    echo "no repository built the web display" >&2
    exit 1
fi
# A program names the source files it was compiled from. None may come
# from the copy of ViewWire that Cargo fetches for itself.
for program in "$stage"/bin/*; do
    if grep -aq 'git/checkouts/viewwire-' "$program"; then
        echo "$(basename "$program") was not built with world/viewwire" >&2
        exit 1
    fi
done

# Replaces out/bin, out/web, and out/settings as wholes: nothing of an
# earlier build stays, and a server that is running keeps the programs it
# has open.
for part in bin web settings generator; do
    rm -rf "out/$part.old"
    if [ -e "out/$part" ]; then
        mv "out/$part" "out/$part.old"
    fi
    mv "$stage/$part" "out/$part"
    rm -rf "out/$part.old"
done
rmdir "$stage"
echo "$built" > out/built.txt
# The version of the system, which install-world.sh names what it
# installs by.
echo "$build_id" > out/version.txt

elapsed=$(($(date +%s) - started))
echo "Built in $((elapsed / 60))m $((elapsed % 60))s."
echo "The system is in $root/out. Run it with:"
echo "  scripts/start-world.sh"
