#!/bin/bash
# Verifies the portable Apple tools ran successfully in the execution
# environment. Uses bash builtins only: the action runtime may be minimal.
set -euo pipefail

for file in "$@"; do
  if [[ "$file" == *.txt ]]; then
    content=$(<"$file")
    if [[ "$content" != *"portable Apple tools OK"* ]]; then
      echo "unexpected output in $file: $content" >&2
      exit 1
    fi
  fi
done

echo "portable Apple tools OK"
