#!/usr/bin/env bash
# Runs a command with a Postgres server in a container of its own, which `psql`
# and the tests then reach. It needs Docker and `psql`.
set -euo pipefail

name="wtctl-test-postgres-$$"

clean_up() {
  docker rm --force --volumes "$name" >/dev/null 2>&1 || true
}
trap clean_up EXIT

# Nothing of the shell may lead to another server.
unset PGHOSTADDR PGSERVICE PGSERVICEFILE PGPASSFILE PGOPTIONS PGCLUSTER PGDATABASE

export PGHOST=127.0.0.1 PGUSER=postgres PGPASSWORD=wtctl-test

docker run --detach --name "$name" \
  --env POSTGRES_PASSWORD="$PGPASSWORD" \
  --publish 127.0.0.1::5432 \
  postgres:17 \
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

"$@"
