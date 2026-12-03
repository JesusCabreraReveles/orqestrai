#!/usr/bin/env bash
# Recalcula los checksums de sqlx (`_sqlx_migrations`) para migraciones ya aplicadas cuyo
# archivo cambió (por ejemplo, al quitar datos de ejemplo). Sin esto el hub no arranca:
# sqlx detecta "migration N was previously applied but has been modified".
#
# Uso:
#   scripts/fix_migration_checksums.sh <ruta/a/orqestrai.db>            # muestra qué cambiaría
#   scripts/fix_migration_checksums.sh <ruta/a/orqestrai.db> --apply    # aplica (exige backup)
#
# Antes de --apply:
#   1. Detén el hub y los procesos `orqestrai mcp` que usen esa BD.
#   2. Haz un backup: sqlite3 orqestrai.db ".backup orqestrai-backup.db"
#
# Solo actualiza el checksum. No vuelve a ejecutar el SQL de ninguna migración.
set -euo pipefail

DB="${1:-}"
MODE="${2:-}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"
MIGRATIONS="$HERE/migrations"

if [[ -z "$DB" || ! -f "$DB" ]]; then
  echo "Uso: $0 <ruta/a/orqestrai.db> [--apply]" >&2
  exit 1
fi
command -v sqlite3 >/dev/null || { echo "Falta sqlite3" >&2; exit 1; }
command -v shasum >/dev/null || { echo "Falta shasum" >&2; exit 1; }

rows=$(sqlite3 "$DB" "SELECT version, lower(hex(checksum)) FROM _sqlx_migrations ORDER BY version") || {
  echo "❌ No se pudo leer _sqlx_migrations de $DB" >&2; exit 1; }
[[ -n "$rows" ]] || { echo "❌ $DB no tiene migraciones aplicadas" >&2; exit 1; }

changed=()
while IFS='|' read -r version stored; do
  file=$(ls "$MIGRATIONS"/"${version}"_*.sql 2>/dev/null | head -1 || true)
  if [[ -z "$file" ]]; then
    echo "⚠️  $version aplicada en la BD pero sin archivo en migrations/ (se deja igual)"
    continue
  fi
  current=$(shasum -a 384 "$file" | cut -d' ' -f1)
  if [[ "$current" != "$stored" ]]; then
    echo "≠  $version  $(basename "$file")"
    changed+=("$version:$current")
  fi
done <<< "$rows"

if [[ ${#changed[@]} -eq 0 ]]; then
  echo "✅ Todos los checksums coinciden. Nada que hacer."
  exit 0
fi

if [[ "$MODE" != "--apply" ]]; then
  echo
  echo "${#changed[@]} migración(es) con checksum distinto. Vuelve a ejecutar con --apply para actualizarlas."
  exit 0
fi

holders=$(lsof -t "$DB" "$DB-wal" 2>/dev/null | sort -u || true)
if [[ -n "$holders" ]]; then
  echo "❌ Hay procesos con $DB abierta. Detén el hub y los MCP antes de continuar:" >&2
  ps -o pid=,command= -p $(echo "$holders" | tr '\n' ',' | sed 's/,$//') >&2
  exit 1
fi

read -r -p "¿Hiciste backup de $DB? Escribe 'si' para continuar: " ok
[[ "$ok" == "si" ]] || { echo "Cancelado."; exit 1; }

sql="BEGIN;"
for entry in "${changed[@]}"; do
  sql+="UPDATE _sqlx_migrations SET checksum = X'${entry#*:}' WHERE version = ${entry%%:*};"
done
sql+="COMMIT;"
sqlite3 "$DB" "$sql"
echo "✅ ${#changed[@]} checksum(s) actualizados."
