#!/bin/sh
# Descarga registros de la MIT-BIH Arrhythmia Database (PhysioNet, licencia ODC-By 1.0).
# Uso: scripts/fetch-mitdb.sh [registro ...]
# Por defecto descarga el conjunto de evaluación de scripts/records.txt.
set -eu
BASE="https://physionet.org/files/mitdb/1.0.0"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="${ORV_DATA:-$ROOT/data}/mitdb"
if [ "$#" -eq 0 ]; then
  set -- $(grep -v '^#' "$ROOT/scripts/records.txt")
fi
mkdir -p "$DEST"
for r in "$@"; do
  for ext in hea dat atr; do
    f="$DEST/$r.$ext"
    [ -s "$f" ] && continue
    echo "descargando $r.$ext"
    curl -fsSL --retry 3 -o "$f.part" "$BASE/$r.$ext"
    mv "$f.part" "$f"
  done
done
echo "datos en $DEST"
