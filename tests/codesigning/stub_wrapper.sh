#!/bin/bash
# Stub codesign wrapper: records one invocation per line and stages the
# output the adapter copies back, without signing anything.
set -euo pipefail

printf '%s\n' "$*" >> "$RECORD_FILE"

input=""
output=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --input) input="$2"; shift 2 ;;
    --output) output="$2"; shift 2 ;;
    *) shift ;;
  esac
done

if [[ -d "$input" ]]; then
  cp -a "$input" "$output"
else
  cp -p "$input" "$output"
fi
