#!/usr/bin/env bash
# Bashのハイライト確認
set -euo pipefail

name="${1:-world}"
for i in 1 2 3; do
  echo "Hello, ${name} #$i"
done

if [[ -n "${DEBUG:-}" ]]; then
  printf '%s\n' "debug mode"
fi
