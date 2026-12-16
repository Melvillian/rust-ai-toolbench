#!/usr/bin/env bash
# Copy the Hegel agent skills (`skills/hegel`, `skills/hegel-review`) from
# hegeldev/hegel-skill into .claude/skills/, pinned to the newest commit on
# `main` that is at least 7 days old (the same cooldown Dependabot uses).
#
# Usage: scripts/sync-hegel-skill.sh   (no arguments)
# Env:   HEGEL_SKILL_REPO (default hegeldev/hegel-skill); GH_TOKEN or a `gh` login.
# Exit:  0 on success or when already up to date; non-zero on any error, with
#        the local copies untouched. With GITHUB_OUTPUT set, appends
#        changed=true|false, old=<sha>, new=<sha>.
#
# The vendored files are exact upstream copies: never edit them by hand.
set -euo pipefail

repo="${HEGEL_SKILL_REPO:-hegeldev/hegel-skill}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
skills="$root/.claude/skills"
upstream_file="$skills/hegel/UPSTREAM"

report() { # changed old new
  if [ -n "${GITHUB_OUTPUT:-}" ]; then
    {
      echo "changed=$1"
      echo "old=$2"
      echo "new=$3"
    } >>"$GITHUB_OUTPUT"
  fi
}

cutoff="$(date -u -d '7 days ago' +%FT%TZ 2>/dev/null || date -u -v-7d +%FT%TZ)"
new="$(gh api "repos/$repo/commits?sha=main&until=$cutoff&per_page=1" --jq '.[0].sha // empty')"

old=""
if [ -f "$upstream_file" ]; then
  old="$(sed -n 's/^commit: //p' "$upstream_file")"
fi

if [ -z "$new" ]; then
  echo "hegel skill: no commit on $repo main is 7 days old yet; nothing to do"
  report false "$old" "$old"
  exit 0
fi
if [ "$old" = "$new" ]; then
  report false "$old" "$new"
  exit 0
fi

# The archive is untrusted input: extract it only into a fresh empty directory.
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/src"
gh api "repos/$repo/tarball/$new" >"$tmp/archive.tar.gz"
tar -xzf "$tmp/archive.tar.gz" -C "$tmp/src" --strip-components=1

# Validate before touching the repository.
src="$tmp/src"
for required in skills/hegel/SKILL.md skills/hegel-review/SKILL.md LICENSE; do
  if [ ! -f "$src/$required" ] || [ -L "$src/$required" ]; then
    echo "error: $repo@$new has no regular file $required; local copies left untouched" >&2
    exit 1
  fi
done
odd="$(find "$src/skills/hegel" "$src/skills/hegel-review" ! -type f ! -type d)"
if [ -n "$odd" ]; then
  echo "error: $repo@$new has symlinks or special files in the skills; local copies left untouched:" >&2
  echo "$odd" >&2
  exit 1
fi

mkdir -p "$skills"
rm -rf "$skills/hegel" "$skills/hegel-review"
cp -R "$src/skills/hegel" "$skills/hegel"
cp -R "$src/skills/hegel-review" "$skills/hegel-review"
cp "$src/LICENSE" "$skills/hegel/LICENSE"
cat >"$upstream_file" <<EOF
repository: $repo
commit: $new
Synced by scripts/sync-hegel-skill.sh. Do not edit these files by hand.
EOF

report true "$old" "$new"
echo "hegel skill: ${old:-none} -> $new"
