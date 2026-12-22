#!/usr/bin/env bash
# Runs the tests that need a Postgres server against a container of their own.
# It needs Docker and `psql`. Arguments go to the tests, such as the name of one.
set -euo pipefail

cd "$(dirname "$0")/.."

name="wtctl-test-postgres-$$"
folder="$(mktemp -d)"

clean_up() {
  docker rm --force --volumes "$name" >/dev/null 2>&1 || true
  rm -rf "$folder"
}
trap clean_up EXIT

# The server runs as another user, and has to make its socket in here. Nobody
# else gets into the folder around it.
mkdir -m 777 "$folder/socket"

# Nothing of the shell may lead to another server.
unset PGHOSTADDR PGSERVICE PGSERVICEFILE PGPASSFILE PGOPTIONS PGCLUSTER PGDATABASE

export PGHOST=127.0.0.1 PGUSER=postgres PGPASSWORD=wtctl-test
export WTCTL_TEST_POSTGRES_SOCKET="$folder/socket"

docker run --detach --name "$name" \
  --env POSTGRES_PASSWORD="$PGPASSWORD" \
  --publish 127.0.0.1::5432 \
  --volume "$folder/socket:/sockets" \
  postgres:17 \
  -c unix_socket_directories=/var/run/postgresql,/sockets \
  -c fsync=off >/dev/null

PGPORT="$(docker port "$name" 5432/tcp | sed 's/.*://')"
export PGPORT

# While the image sets itself up, its server does not listen on the network.
for attempt in $(seq 60); do
  if psql -X -w -d postgres -c 'SELECT 1' >/dev/null 2>&1; then
    break
  fi
  if [ "$attempt" = 60 ]; then
    echo "the Postgres container did not start:" >&2
    docker logs "$name" >&2
    exit 1
  fi
  sleep 1
done

cargo test --locked --features test-postgres --test postgres -- "$@"
