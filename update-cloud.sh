#!/bin/bash
# After a release of FreeInk Cloud: moves the desktop app and the web version to it, each with a
# pull request that merges itself when CI passed. `update-cloud.yml` runs it every day for one of
# them: ./update-cloud.sh [repository...]. Needs git, cargo and a signed in `gh`.
set -euo pipefail
cloud=freeink-app/freeink-cloud
tag=$(gh release view --repo $cloud --json tagName -q .tagName)
new=$(gh api "repos/$cloud/commits/$tag" -q .sha)
[[ $tag =~ ^v[0-9.]+$ && $new =~ ^[0-9a-f]{40}$ ]]
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

[ $# -gt 0 ] || set -- freeink freeink-web
for repo; do
  branch=cloud-${tag#v}
  git clone -q --depth 1 "https://github.com/freeink-app/$repo" "$work/$repo"
  cd "$work/$repo"
  old=$(git grep -hE '^freeink-sync = ' -- '*Cargo.toml' | sed -n 's/.*rev = "\([0-9a-f]*\)".*/\1/p')
  if [ "$old" = "$new" ]; then echo "$repo: has $tag already"; continue; fi
  if [ -n "$(git ls-remote origin "refs/heads/$branch")" ]; then echo "$repo: $branch is there already"; continue; fi
  # The documents link to the same commit and name its version beside it.
  git grep -lz "$old" -- ':!*Cargo.lock' | xargs -0 perl -pi -e "s/Cloud [0-9.]*[0-9]/Cloud ${tag#v}/g if /$old/; s/$old/$new/g"
  lock=$(git ls-files '*Cargo.lock')
  (cd "$(dirname "$lock")" && cargo update -q --workspace)
  git switch -q -c "$branch"
  git commit -qam "build: FreeInk Cloud ${tag#v}"
  git push -q origin "$branch"
  gh pr create --repo "freeink-app/$repo" --head "$branch" --title "FreeInk Cloud ${tag#v}" \
    --body "Made by \`update-cloud.sh\` of freeink. https://github.com/$cloud/releases/tag/$tag"
  if [ -n "${CI_WORKFLOW:-}" ]; then gh workflow run "$CI_WORKFLOW" --repo "freeink-app/$repo" --ref "$branch"; fi
  gh pr merge "$branch" --repo "freeink-app/$repo" --auto --merge || echo "$repo: merge it by hand when CI passed"
done
