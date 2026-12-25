# Sourced by the scripts that build or check apps written in TypeScript,
# with the root of this repository as the current directory.
#
# Puts Bun on PATH, at the version tools.lock names: downloaded once into
# out/tools, and refused unless the archive has the hash the lock gives.
# Packages that Bun installs are kept in out/tools/cache, not in the home
# directory.

# Prints the SHA-256 of file $1. Linux has sha256sum, macOS shasum.
sha256_of() {
    if command -v sha256sum >/dev/null; then
        sha256sum "$1" | cut -d' ' -f1
    else
        shasum -a 256 "$1" | cut -d' ' -f1
    fi
}

# Prints the name of Bun's archive for this machine.
bun_archive() {
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) echo bun-linux-x64.zip ;;
        Linux-aarch64 | Linux-arm64) echo bun-linux-aarch64.zip ;;
        Darwin-arm64) echo bun-darwin-aarch64.zip ;;
        Darwin-x86_64) echo bun-darwin-x64.zip ;;
        *)
            echo "there is no Bun for $(uname -s) on $(uname -m)" >&2
            return 1
            ;;
    esac
}

# Downloads Bun into out/tools/bun-VERSION unless it is there, and prints
# that directory.
install_bun() {
    lock=$PWD/tools.lock
    version=$(sed -n 's/^bun \([0-9.]*\)$/\1/p' "$lock")
    archive=$(bun_archive)
    wanted=$(sed -n "s/^$archive \([0-9a-f]*\)\$/\1/p" "$lock")
    if [ -z "$version" ] || [ -z "$wanted" ]; then
        echo "tools.lock names no Bun for $archive" >&2
        return 1
    fi
    dir=$PWD/out/tools/bun-$version
    if [ ! -x "$dir/bun" ]; then
        echo "==> downloading Bun $version" >&2
        mkdir -p "$dir.tmp"
        curl -fsSL -o "$dir.tmp/$archive" \
            "https://github.com/oven-sh/bun/releases/download/bun-v$version/$archive"
        found=$(sha256_of "$dir.tmp/$archive")
        if [ "$found" != "$wanted" ]; then
            echo "$archive has the hash $found, not $wanted as tools.lock says" >&2
            rm -r "$dir.tmp"
            return 1
        fi
        # The archive holds one directory with the one program in it.
        python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' \
            "$dir.tmp/$archive" "$dir.tmp"
        mkdir -p "$dir"
        mv "$dir.tmp"/bun-*/bun "$dir/bun"
        chmod +x "$dir/bun"
        rm -r "$dir.tmp"
    fi
    echo "$dir"
}

bun_dir=$(install_bun) || exit 1
PATH=$bun_dir:$PATH
BUN_INSTALL_CACHE_DIR=$PWD/out/tools/cache/bun
export PATH BUN_INSTALL_CACHE_DIR
