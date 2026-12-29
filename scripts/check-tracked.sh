#!/bin/sh
# Refuses files in git's index that must never be committed: anything
# under a directory that tools generate, such as node_modules, and any
# file over 512 KiB, which belongs in the media repository or nowhere.
# scripts/check.sh runs it, so a file that `git add` took by mistake
# fails the checks before it is committed. Run it in the repository's
# top directory, or give that directory as its argument.
set -eu

cd "${1:-.}"
limit=524288

generated=$(git ls-files |
    grep -E '(^|/)(node_modules|target|out|web/pkg|__pycache__)/' || true)
large=$(git ls-files --format='%(objectsize) %(path)' |
    awk -v limit="$limit" '$1 > limit { print }')

if [ -n "$generated" ] || [ -n "$large" ]; then
    if [ -n "$generated" ]; then
        echo "Generated files are in git's index; remove them with" \
            "git rm -r --cached, and list their directory in .gitignore:" >&2
        echo "$generated" | sed 's/^/  /' | head -20 >&2
    fi
    if [ -n "$large" ]; then
        echo "Files over $limit bytes are in git's index (size, path):" >&2
        echo "$large" | sed 's/^/  /' >&2
    fi
    exit 1
fi
