#!/usr/bin/env bash
set -euo pipefail

if ! docker compose ps --status running --services | grep -qx db; then
  echo "The Compose db service must be running for the restore drill." >&2
  exit 1
fi

dump_file="$(mktemp -t reconly-restore-XXXXXX.dump)"
restore_db="reconly_restore_drill"
trap 'rm -f "$dump_file"' EXIT

docker compose exec -T db pg_dump \
  -U reconly \
  -d reconly \
  --format=custom \
  --no-owner \
  --no-privileges > "$dump_file"

docker compose exec -T db dropdb -U reconly --if-exists "$restore_db"
docker compose exec -T db createdb -U reconly "$restore_db"
docker compose exec -T db pg_restore \
  -U reconly \
  -d "$restore_db" \
  --no-owner \
  --no-privileges < "$dump_file"

tables=(import_batches invoices payments reconciliations reconciliation_results)
for table in "${tables[@]}"; do
  source_count="$(docker compose exec -T db psql -U reconly -d reconly -tAc "SELECT count(*) FROM $table")"
  restored_count="$(docker compose exec -T db psql -U reconly -d "$restore_db" -tAc "SELECT count(*) FROM $table")"
  if [ "$source_count" != "$restored_count" ]; then
    echo "Restore mismatch for $table: source=$source_count restored=$restored_count" >&2
    exit 1
  fi
  echo "$table: $restored_count rows verified"
done

docker compose exec -T db dropdb -U reconly "$restore_db"
echo "PostgreSQL backup/restore drill passed."
