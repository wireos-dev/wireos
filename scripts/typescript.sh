# Sourced by this repository's scripts, with its root as the current
# directory, for what is written in TypeScript here.
#
# A package uses no packages but ViewWire's library, which it reaches
# through a link, node_modules/viewwire, to the ts directory of the
# ViewWire in VIEWWIRE_DIR, or else of the checkout in world/viewwire,
# and, if it is an app, the package in ts, through node_modules/wireos.
# Whatever calls the functions here has sourced scripts/tools.sh, which
# brings Bun.

# The packages in TypeScript: each a directory with a package.json.
typescript_packages="ts apps/launcher apps/orchestrator apps/system-ui apps/settings agent"

# Makes ViewWire's library ready and links every package to it. With
# --testing, what the packages' tests need of it is built too.
link_viewwire() {
    viewwire_ts=${VIEWWIRE_DIR:-$PWD/world/viewwire}/ts
    if [ ! -d "$viewwire_ts" ]; then
        echo "there is no ViewWire in $viewwire_ts: run scripts/make-world.sh, which clones it" >&2
        exit 1
    fi
    viewwire_ts=$(cd "$viewwire_ts" && pwd)
    "$viewwire_ts/scripts/prepare.sh" "$@"
    for package in $typescript_packages; do
        mkdir -p "$package/node_modules"
        ln -sfn "$viewwire_ts" "$package/node_modules/viewwire"
        if [ "$package" != ts ]; then
            ln -sfn "$PWD/ts" "$package/node_modules/wireos"
        fi
    done
}

# Runs every check of every package: formatting, lints, types, tests,
# and known vulnerabilities in the packages the checks themselves use.
check_typescript() {
    link_viewwire --testing
    for package in $typescript_packages; do
        echo "==> $package"
        (
            cd "$package"
            # Exactly what bun.lock names, without running any package's
            # install script: only what checks the code, nothing it runs
            # with.
            bun install --frozen-lockfile --ignore-scripts --silent
            bun fmt --check src test
            bun lint src test
            bun run tsc
            bun test
            bun audit
        )
    done
}
