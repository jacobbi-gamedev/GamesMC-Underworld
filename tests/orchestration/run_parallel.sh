#!/bin/sh
# Runs each test class in its own process at the same time; fails if any of them fails.
cd "$(dirname "$0")" || exit 1
PY=${PYTHON:-python}
logs=$(mktemp -d)
pids=
for c in Claims Leases Backlog Reviews Assets; do
  "$PY" -m unittest "test_uf.$c" >"$logs/$c" 2>&1 &
  pids="$pids $!"
done
status=0
for p in $pids; do wait "$p" || status=1; done
cat "$logs"/*
exit $status
