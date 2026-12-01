#!/usr/bin/env bash
# The local demo's entrypoint (feature 010 T034; research R10).
#
# Waits for the database, then migrates it with the demo set, writes the demo school's template and serves
# the demo on 0.0.0.0. Every start is a fresh database (compose.yaml keeps no volume), so there is nothing
# to repair: if a step fails, the message says which, and `docker compose up` again starts over.
#
# Environment (compose.yaml sets all of it):
#   DATABASE_URL_OWNER  the owner login that migrates and seeds (a throwaway server, trust authentication)
#   DATABASE_URL_APP    the `manbitna_app` login the server runs as
#   DB_HOST, DB_PORT    where to wait for the database (default db:5432)
#   MANBITNA_PORT       the port to serve on (default 8787); compose publishes the same port on the host
set -euo pipefail

port="${MANBITNA_PORT:-8787}"
db_host="${DB_HOST:-db}"
db_port="${DB_PORT:-5432}"
: "${DATABASE_URL_OWNER:?DATABASE_URL_OWNER is not set}"
: "${DATABASE_URL_APP:?DATABASE_URL_APP is not set}"

say() { printf 'demo: %s\n' "$*"; }
die() { printf 'demo: %s\n' "$*" >&2; exit 1; }

# 1. The database. `pg_isready` is not in this image: a TCP connection is enough here, and the migration
#    step below retries until the server really answers.
say "waiting for the database at ${db_host}:${db_port}"
for _ in $(seq 1 60); do
  if (exec 3<>"/dev/tcp/${db_host}/${db_port}") 2>/dev/null; then ready=1; break; fi
  sleep 1
done
[ "${ready:-0}" = 1 ] || die "the database at ${db_host}:${db_port} did not answer within 60 seconds"

# 2. The migrations, with the demo set. A server that has just opened its port may still be starting.
for attempt in $(seq 1 30); do
  if migrate --dir /app/migrations --demo up; then migrated=1; break; fi
  say "the database is not ready yet (attempt ${attempt}); trying again"
  sleep 2
done
[ "${migrated:-0}" = 1 ] || die "the migrations did not apply: see the messages above"

# 3. The demo school's template (deterministic, fictional).
seed demo-template || die "the demo template could not be written: see the messages above"

# 4. Serve. The server prints its own address; this one is the one to open on the host.
say "the demo school is ready: open http://localhost:${port}  (stop with Ctrl+C)"
if ! devserver; then
  die "the server stopped. If the message above says the port is taken, run it on another one: MANBITNA_PORT=8788 docker compose up"
fi
