#!/usr/bin/env bash
# Runs the tests with real apps against a Postgres server in a container of their
# own. It needs Docker, `psql` and the toolchain of each app. Arguments go to the
# tests, such as the name of an app.
set -euo pipefail

cd "$(dirname "$0")/.."
exec scripts/with-postgres.sh \
  cargo test --locked --features test-apps --test apps -- "$@"
