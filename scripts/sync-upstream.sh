#!/bin/sh
# Fetches the original project and fast-forwards main.
#
#   scripts/sync-upstream.sh           # fetch + fast-forward main (the usual sync)
#   scripts/sync-upstream.sh --merge   # then merge main into macos (old behaviour)
#
# Upstream now has its own macOS app, so a wholesale merge into our macOS port would add a second
# implementation. Prefer cherry-picking the useful commits; docs/upstream.md describes what
# ports and what does not. Run this on a clean tree.
set -eu
cd "$(dirname "$0")/.."

if [ -n "$(git status --porcelain)" ]; then
    echo "working tree is not clean" >&2
    exit 1
fi

current=$(git rev-parse --abbrev-ref HEAD)
git fetch upstream --prune
git switch main
git merge --ff-only upstream/main
git push origin main
git switch macos

if [ "${1:-}" != "--merge" ]; then
    echo "upstream/main is up to date."
    echo "Upstream also ships its own macOS app; cherry-pick the useful commits instead of merging:"
    echo "  git switch -c sync/upstream-\$(date +%F) macos"
    echo "  git cherry-pick -x <sha>"
    echo "See docs/upstream.md. To merge anyway: scripts/sync-upstream.sh --merge"
    exit 0
fi

if ! git merge --no-edit main; then
    echo
    echo "conflicts above. docs/upstream.md says what each kind means."
    echo "when done: git add -A && git commit && cargo build && cargo test -p rf-mac"
    exit 1
fi
echo "upstream merged into macos; run: cargo build && cargo test -p rf-mac"
