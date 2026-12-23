# Shared by the other scripts. Source it, do not run it.
# shellcheck shell=bash

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# One ignored folder for everything the scripts keep on this machine. All
# worktrees of a clone use the one in the main worktree, so tools are installed
# once and the compile slots are shared.
git_common=$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)
# shellcheck disable=SC2034
local_dir=$(dirname "$git_common")/.local
