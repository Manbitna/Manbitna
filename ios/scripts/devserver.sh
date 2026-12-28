#!/bin/sh
# Starts the devserver the iPhone app's contract and UI tests talk to (feature 017, research R16).
#
#   ios/scripts/devserver.sh demo <port>       demo school (010): `--features demo`, MANBITNA_DEMO=1
#   ios/scripts/devserver.sh fixtures <port>   the two fixture schools, Sidr and Nour, with the 003
#                                              timetable and the 004 attendance (what
#                                              `cargo run -p seed -- fixtures --with-attendance` loads)
#   ios/scripts/devserver.sh stop <port>       stop the server started on that port
#
# Prints the API URL (http://localhost:<port>/api/v1) as the only line on stdout once `/` answers;
# everything else goes to stderr. The server runs in the background: log in
# target/ios-devserver-<port>.log, pid in target/ios-devserver-<port>.pid.
#
# Database: a throwaway PostgreSQL server (docs/SESSIONS.md, "A database for tests"). Set
# DATABASE_URL_OWNER to an owner login on it; the default is the SESSIONS.md one
# (postgres://postgres@localhost:54329/postgres). The devserver's own MANBITNA_FRESH_DATABASE=1
# drops and recreates `mb_dev_<port>`, migrates it (with the demo migration set in demo mode) and
# seeds it, so every start is a clean database and nothing real is ever touched. On macOS:
#   B=$(brew --prefix postgresql@17 2>/dev/null || brew --prefix postgresql@15)/bin
#   $B/initdb -D target/pg -A trust -U postgres && $B/pg_ctl -D target/pg -o "-p 54329 -h 127.0.0.1" -w start
#
# Env: CARGO_TARGET_DIR (default target), CARGO_BUILD_JOBS, MANBITNA_DEVSERVER_WAIT (seconds, 600),
# MANBITNA_DEVSERVER_PREBUILT=1 (run the binary CI restored from its cache instead of building).
set -eu
cd "$(dirname "$0")/../.."

mode=${1:-}
port=${2:-}
case "$mode" in
  demo | fixtures | stop) ;;
  *) echo "usage: ios/scripts/devserver.sh demo|fixtures|stop <port>" >&2; exit 2 ;;
esac
case "$port" in
  '' | *[!0-9]*) echo "usage: ios/scripts/devserver.sh $mode <port>" >&2; exit 2 ;;
esac

mkdir -p target
pidfile=target/ios-devserver-$port.pid
log=target/ios-devserver-$port.log

stop_running() {
  if [ -f "$pidfile" ]; then
    pid=$(cat "$pidfile")
    if kill -0 "$pid" 2>/dev/null; then
      kill "$pid" 2>/dev/null || true
      for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
    fi
    rm -f "$pidfile"
  fi
}

if [ "$mode" = stop ]; then stop_running; exit 0; fi
stop_running

export DATABASE_URL_OWNER=${DATABASE_URL_OWNER:-postgres://postgres@localhost:54329/postgres}
if command -v psql >/dev/null 2>&1 && ! psql "$DATABASE_URL_OWNER" -Atc 'select 1' >/dev/null 2>&1; then
  echo "devserver.sh: no PostgreSQL answers at $DATABASE_URL_OWNER (see the header of this script)" >&2
  exit 1
fi

# One binary per mode: building the other mode later must not replace a server that is running.
features=
[ "$mode" = demo ] && features="--features demo"
target_dir=${CARGO_TARGET_DIR:-target}
bin=$target_dir/ios-devserver-$mode
if [ "${MANBITNA_DEVSERVER_PREBUILT:-}" = 1 ] && [ -x "$bin" ]; then
  echo "devserver.sh: using the prebuilt devserver ($mode)" >&2
else
  echo "devserver.sh: building the devserver ($mode)..." >&2
  # shellcheck disable=SC2086
  cargo build -q -p devserver $features >&2
  rm -f "$bin" # a running server keeps its inode; overwriting it in place kills it
  cp "$target_dir/debug/devserver" "$bin"
fi

export MANBITNA_PORT=$port
export MANBITNA_FRESH_DATABASE=1
export MANBITNA_CODE_LIMIT=0
if [ "$mode" = demo ]; then
  export MANBITNA_DEMO=1
  export MANBITNA_DEMO_COPIES_PER_HOUR=1000 # every test run enters as a new visitor
else
  unset MANBITNA_DEMO
fi

: >"$log"
"$bin" >>"$log" 2>&1 &
pid=$!
echo "$pid" >"$pidfile"

echo "devserver.sh: waiting for http://localhost:$port/ (pid $pid, log $log)..." >&2
tries=$(( ${MANBITNA_DEVSERVER_WAIT:-600} * 2 ))
while ! curl -sf -o /dev/null "http://localhost:$port/"; do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "devserver.sh: the devserver exited; last lines of $log:" >&2
    tail -n 20 "$log" >&2
    rm -f "$pidfile"
    exit 1
  fi
  tries=$((tries - 1))
  if [ "$tries" -le 0 ]; then
    echo "devserver.sh: the devserver did not answer in time; last lines of $log:" >&2
    tail -n 20 "$log" >&2
    kill "$pid" 2>/dev/null || true
    rm -f "$pidfile"
    exit 1
  fi
  sleep 0.5
done
echo "http://localhost:$port/api/v1"
