#!/usr/bin/env bash
# roundtrip.sh — assemble each listing, decode it, reassemble the decoder's output, compare bytes.
#
# usage: ./roundtrip.sh path/to/decoder listing.asm [listing.asm ...]
#
# env:
#   ROUNDTRIP_KEEP=dir   on failure, keep the intermediate files under dir/<listing-name>/
#   NASM=path            nasm binary to use (default: nasm on PATH)
#
# Prints one PASS/FAIL line per listing. Exit status is 0 only if every listing passed.
# Written for the bash 3.2 that ships with macOS.

set -u

if [ $# -lt 2 ]; then
  echo "usage: $0 path/to/decoder listing.asm [listing.asm ...]" >&2
  exit 2
fi

dec=$1; shift
nasm=${NASM:-nasm}
keep=${ROUNDTRIP_KEEP:-}
status=0

for src in "$@"; do
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/roundtrip.XXXXXX")
  bin=$tmp/original.bin
  out=$tmp/decoded.asm
  re=$tmp/reassembled.bin
  reason=""

  if [ ! -f "$src" ]; then
    reason="file not found"
  elif ! "$nasm" -f bin "$src" -o "$bin" 2>"$tmp/nasm-original.err"; then
    reason="original listing does not assemble (see nasm-original.err)"
  elif "$dec" "$bin" >"$out" 2>"$tmp/decoder.err"; rc=$?; [ $rc -ne 0 ]; then
    reason="decoder exited with status $rc (see decoder.err)"
  elif ! "$nasm" -f bin "$out" -o "$re" 2>"$tmp/nasm-decoded.err"; then
    reason="decoder output does not assemble: $(head -n 1 "$tmp/nasm-decoded.err")"
  elif ! cmp -s "$bin" "$re"; then
    first=$(cmp -l "$bin" "$re" 2>/dev/null | head -n 1 | awk '{ print $1 - 1 }')
    if [ -n "$first" ]; then
      reason="bytes differ at offset $first (0x$(printf '%x' "$first"))"
    else
      reason="length differs: $(($(wc -c <"$bin"))) bytes vs $(($(wc -c <"$re"))) bytes"
    fi
  fi

  if [ -z "$reason" ]; then
    echo "PASS $src"
  else
    echo "FAIL $src: $reason"
    status=1
    if [ -n "$keep" ]; then
      name=$(basename "$src" .asm)
      [ -e "$keep/$name" ] && name="$name.$(basename "$(dirname "$src")")"
      n=2; base=$name
      while [ -e "$keep/$name" ]; do name="$base.$n"; n=$((n + 1)); done
      mkdir -p "$keep/$name"
      cp "$tmp"/* "$keep/$name/" 2>/dev/null
      echo "     kept: $keep/$name/"
    fi
  fi
  rm -rf "$tmp"
done

exit $status
