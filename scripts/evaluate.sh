#!/bin/sh
# Prueba de aceptación del detector de QRS contra MIT-BIH (ANSI/AAMI EC57).
# Falla si algún registro baja de los mínimos. Los mínimos son una barrera
# contra regresiones: solo se suben, nunca se bajan sin una ADR.
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${ORV_OHN:-$ROOT/onboard/target/release/orv-ohn}"
DATA="${ORV_DATA:-$ROOT/data}/mitdb"
MIN_SE="${MIN_SE:-0.98}"
MIN_PPV="${MIN_PPV:-0.88}"
fail=0
for r in $(grep -v '^#' "$ROOT/scripts/records.txt"); do
  out="$("$BIN" replay "$DATA/$r" --eval --status 999999 --min-se "$MIN_SE" --min-ppv "$MIN_PPV")" || fail=1
  se=$(printf '%s\n' "$out" | sed -n 's/.*(Se): \(.*\)/\1/p')
  ppv=$(printf '%s\n' "$out" | sed -n 's/.*(+P): \(.*\)/\1/p')
  printf '%-4s  Se %-9s  +P %s\n' "$r" "$se" "$ppv"
done
if [ "$fail" -ne 0 ]; then
  echo "✗ evaluación por debajo de los mínimos (Se ≥ $MIN_SE, +P ≥ $MIN_PPV)"
  exit 1
fi
echo "✓ todos los registros cumplen Se ≥ $MIN_SE y +P ≥ $MIN_PPV"
