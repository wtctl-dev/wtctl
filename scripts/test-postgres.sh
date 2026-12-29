#!/usr/bin/env bash
# Runs the tests that need a Postgres server against a container of their own.
# It needs Docker and `psql`. Arguments go to the tests, such as the name of one.
set -euo pipefail

cd "$(dirname "$0")/.."
exec scripts/with-postgres.sh \
  cargo test --locked --features test-postgres --test postgres -- "$@"
