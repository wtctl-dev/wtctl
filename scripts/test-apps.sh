#!/usr/bin/env bash
# Runs the tests with real apps against a Postgres server in a container of their
# own. It needs Docker, `psql` and the toolchain of each app. Arguments go to the
# tests, such as the name of an app.
set -euo pipefail

cd "$(dirname "$0")/.."

# A test that is interrupted leaves its folder behind, with the dependencies of
# its app. The path is short, because that of a socket has a limit.
TMPDIR="$(mktemp -d /tmp/wtctl-apps.XXXXXX)"
export TMPDIR

# It also leaves the containers of its app. Compose gives each the folder of its
# project as a label. The path of that starts with /private on macOS.
remove_containers() {
  docker container ls --all --format \
    '{{.Label "com.docker.compose.project"}} {{.Label "com.docker.compose.project.working_dir"}}' |
    while read -r project folder; do
      case "$folder" in
        *"$TMPDIR"/*)
          docker compose --project-name "$project" down --volumes </dev/null >/dev/null 2>&1 || true
          ;;
      esac
    done
}

clean_up() {
  local status=$?
  # Whoever is impatient must not stop this half way.
  trap '' HUP INT TERM
  # Compose does not ignore Ctrl-C, even when it is told to. With `-m`, a job in
  # the background is out of its reach.
  set -m
  remove_containers &
  wait $! || true
  # What was interrupted, such as npm, goes on writing for a moment.
  if [ "$status" -ne 0 ]; then sleep 2; fi
  rm -rf "$TMPDIR"
}
trap clean_up EXIT
# Without it, the status would be 0 there.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

scripts/with-postgres.sh \
  cargo test --locked --features test-apps --test apps -- "$@"
