#!/usr/bin/env bash
# roundtrip.sh — usage: ./roundtrip.sh path/to/decoder listing_*.asm
dec=$1; shift
for src in "$@"; do
  bin=$(mktemp); out=$(mktemp); re=$(mktemp)
  nasm "$src" -o "$bin" && "$dec" "$bin" > "$out" && nasm "$out" -o "$re" 2>/dev/null \
    && cmp -s "$bin" "$re" && echo "PASS $src" || echo "FAIL $src"
  rm -f "$bin" "$out" "$re"
done
