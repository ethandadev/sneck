#!/usr/bin/env bash
# Looks for keys, tokens and passwords with gitleaks: in every commit up to HEAD,
# and in files that are not committed yet. Ignored files are not scanned.
# Usage: scripts/check-secrets.sh [folder of another repository]
#
# The default rules skip some file names, whatever the file contains. Text that
# we write ourselves can end up in two of those, .svg and .gitleaks.toml, so both
# are scanned under another name. Fonts, pictures and lock files stay skipped.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
gitleaks=$local_dir/bin/gitleaks
if [ ! -x "$gitleaks" ]; then
  echo "gitleaks is missing. Run scripts/install-check-tools.sh" >&2
  exit 1
fi
cd "${1:-$root}"
options=(--config "$root/.gitleaks.toml" --no-banner --redact --verbose)

if git rev-parse --verify --quiet HEAD >/dev/null; then
  # Git shows nothing for a merge commit by default, so a key that came in with
  # one and was deleted later would be missed.
  "$gitleaks" git "${options[@]}" --log-opts="--diff-merges=first-parent HEAD" .
  # --full-history keeps side branches that added a file and deleted it again.
  # Git 2.43 also keeps them whenever it shows merges, but does not promise it.
  if ! git log --patch --full-history --diff-merges=first-parent HEAD \
    -- ':(icase)*.svg' '*gitleaks.toml' | "$gitleaks" stdin "${options[@]}"; then
    echo "It is in the history of an .svg file or of .gitleaks.toml." >&2
    exit 1
  fi
fi

copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT
git ls-files -z --cached --others --exclude-standard |
  tar --create --null --files-from=- --ignore-failed-read --warning=no-failed-read |
  tar --extract --directory "$copy"
cd "$copy"
find . -type f -iname '*.svg' -exec mv --backup=numbered {} {}.txt \;
find . -type f -name '*gitleaks.toml' -execdir mv --backup=numbered {} gitleaks-rules.txt \;
"$gitleaks" dir "${options[@]}" .
