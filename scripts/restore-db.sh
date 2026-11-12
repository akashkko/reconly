#!/usr/bin/env bash
set -euo pipefail

: "${RESTORE_DATABASE_URL:?RESTORE_DATABASE_URL is required for the restore target}"
: "${1:?Usage: restore-db.sh <dump-file>}"

if [ "${DATABASE_URL:-}" = "$RESTORE_DATABASE_URL" ]; then
  echo "Refusing to restore into the live DATABASE_URL. Use RESTORE_DATABASE_URL." >&2
  exit 1
fi

pg_restore \
  --clean \
  --if-exists \
  --no-owner \
  --no-privileges \
  --dbname="$RESTORE_DATABASE_URL" \
  "$1"

echo "Restore completed into the isolated target database."
