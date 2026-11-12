#!/usr/bin/env bash
set -euo pipefail

: "${DATABASE_URL:?DATABASE_URL is required}"
output="${1:-reconly-$(date -u +%Y%m%dT%H%M%SZ).dump}"

pg_dump \
  --format=custom \
  --no-owner \
  --no-privileges \
  --file="$output" \
  "$DATABASE_URL"

echo "Backup written to $output"
