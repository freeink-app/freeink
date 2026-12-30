#!/bin/bash
# Lends this Mac to one job of the release workflow, when GitHub has none. How to use it:
# "When GitHub has no Mac" in docs/GITHUB-RELEASES.md.
set -euo pipefail
repo=freeink-app/freeink
account=freeink-build

id "$account" > /dev/null || { echo "First add the user $account in the System Settings."; exit 1; }
# Whatever runs in the job sees no files of the person who lends the computer.
ls -led ~ | grep -q "user:$account deny" || chmod +a "user:$account deny list,search" ~

read -r version digest < <(gh api repos/actions/runner/releases/latest --jq \
  '(.tag_name | ltrimstr("v")) as $v | .assets[] | select(.name == "actions-runner-osx-arm64-\($v).tar.gz") | "\($v) \(.digest | ltrimstr("sha256:"))"')
token=$(gh api -X POST "repos/$repo/actions/runners/registration-token" --jq .token)

cd /
# Nothing of this terminal goes along. Every job has a new folder, which macOS empties at a restart.
caffeinate -i sudo -u "$account" env -i USER="$account" LANG=en_US.UTF-8 PATH=/usr/bin:/bin:/usr/sbin:/sbin \
  bash -c '
    set -euo pipefail
    export HOME=$(mktemp -d /private/tmp/freeink-job.XXXXXX)
    mkdir "$HOME/runner"
    cd "$HOME/runner"
    curl -fsSLo runner.tar.gz "https://github.com/actions/runner/releases/download/v$1/actions-runner-osx-arm64-$1.tar.gz"
    echo "$2  runner.tar.gz" | shasum -a 256 -c -
    tar xzf runner.tar.gz
    read -r token
    ./config.sh --unattended --ephemeral --no-default-labels --labels huys-mac --name huys-mac --replace \
      --url "https://github.com/$3" --token "$token"
    ./run.sh
  ' _ "$version" "$digest" "$repo" <<< "$token"
