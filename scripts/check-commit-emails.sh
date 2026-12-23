#!/usr/bin/env bash
# Fails if a commit up to HEAD contains an email address that is not a no-reply
# address: as author, as committer, or in the names and the message.
# Usage: scripts/check-commit-emails.sh [folder of another repository]
#
# It names the commit but not the address, because CI logs are public.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "${1:-$root}"

if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
  echo "This clone has only part of the history, so older commits cannot be checked." >&2
  echo "Run: git fetch --unshallow" >&2
  exit 1
fi
if ! git rev-parse --verify --quiet HEAD >/dev/null; then
  echo "There are no commits yet."
  exit 0
fi

no_reply='[^@[:space:]]+@users\.noreply\.github\.com|noreply@anthropic\.com'
author_allowed="^($no_reply)$"
# GitHub is the committer of commits and merges made on github.com. It never
# stands for a person, so nobody may use its address as author.
other_allowed="^($no_reply|noreply@github\.com)$"
# The one exception: the first commit, made on github.com before the owner's
# address was hidden there. It was public before this check existed, and only
# rewriting the history would change it.
first_commit=daf3b321381e672aff766c1142ff4ce76e28679d
address='[[:alnum:]._%+-]+@[[:alnum:]-]+(\.[[:alnum:]-]+)*\.[[:alpha:]]{2,}'

has_private_address() {
  local text=$1 found
  while [[ $text =~ $address ]]; do
    found=${BASH_REMATCH[0]}
    # Icon files for sharper screens are named like icon@2x.png.
    if ! [[ $found =~ $other_allowed || $found =~ @[23]x\.png$ ]]; then
      return 0
    fi
    text=${text#*"$found"}
  done
  return 1
}

checked=0
failed=0
report() {
  echo "${commit:0:12}: $1" >&2
  failed=1
}
while IFS= read -r -d '' commit && IFS= read -r -d '' author &&
  IFS= read -r -d '' committer && IFS= read -r -d '' text; do
  checked=$((checked + 1))
  [[ $commit == "$first_commit" || $author =~ $author_allowed ]] || report "the author address is not a no-reply address"
  [[ $committer =~ $other_allowed ]] || report "the committer address is not a no-reply address"
  if has_private_address "$text"; then
    report "a name or the message contains an address that is not a no-reply address"
  fi
done < <(git --no-replace-objects log -z --no-show-signature \
  --format='%H%x00%ae%x00%ce%x00%an%n%cn%n%B' HEAD)

if [ "$checked" -ne "$(git --no-replace-objects rev-list --count HEAD)" ]; then
  echo "Only $checked commits could be read." >&2
  exit 1
fi
if [ "$failed" -eq 0 ]; then
  echo "All $checked commits are fine: no-reply addresses, or the one known exception."
fi
exit "$failed"
