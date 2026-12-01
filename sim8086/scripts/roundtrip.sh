#!/usr/bin/env bash
# roundtrip.sh — assemble each listing, decode it, reassemble the decoder's output, compare bytes.
#
# usage: ./roundtrip.sh [-v | -q] path/to/decoder listing.asm [listing.asm ...]
#
#   -v   verbose: decoder stderr goes straight to the terminal, the decoded output is printed,
#        and failures show full nasm errors and a disassembly diff (needs ndisasm)
#   -q   quiet: one PASS/FAIL line per listing; decoder stderr is captured to decoder.err
#
# With exactly one listing, -v is the default; with several, -q is. run_tests.sh sets
# ROUNDTRIP_QUIET=1 so it always gets the one-line form unless you pass it -v.
#
# env:
#   ROUNDTRIP_KEEP=dir   on failure, keep the intermediate files under dir/<listing-name>/
#   ROUNDTRIP_QUIET=1    default to -q even for a single listing
#   NASM=path            nasm binary to use (default: nasm on PATH)
#
# Exit status is 0 only if every listing passed. Written for the bash 3.2 that ships with macOS.

set -u

usage() { echo "usage: $0 [-v | -q] path/to/decoder listing.asm [listing.asm ...]" >&2; exit 2; }

verbose=""
while getopts "vqh" opt; do
  case $opt in
    v) verbose=1 ;;
    q) verbose=0 ;;
    *) usage ;;
  esac
done
shift $((OPTIND - 1))
[ $# -lt 2 ] && usage

dec=$1; shift
nasm=${NASM:-nasm}
keep=${ROUNDTRIP_KEEP:-}
if [ -z "$verbose" ]; then
  if [ $# -eq 1 ] && [ -z "${ROUNDTRIP_QUIET:-}" ]; then verbose=1; else verbose=0; fi
fi
status=0

if [ -t 1 ]; then bold=$'\033[1m'; plain=$'\033[0m'; else bold=""; plain=""; fi
section() { [ $verbose = 1 ] && printf '\n%s-- %s%s\n' "$bold" "$1" "$plain"; }

for src in "$@"; do
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/roundtrip.XXXXXX")
  bin=$tmp/original.bin
  out=$tmp/decoded.asm
  re=$tmp/reassembled.bin
  reason=""
  [ $verbose = 1 ] && printf '%s== %s%s\n' "$bold" "$src" "$plain"

  if [ ! -f "$src" ]; then
    reason="file not found"
  elif ! "$nasm" -f bin "$src" -o "$bin" 2>"$tmp/nasm-original.err"; then
    reason="original listing does not assemble"
    [ $verbose = 1 ] && cat "$tmp/nasm-original.err"
  else
    # Decoder stdout is always captured: it's the assembly that gets reassembled.
    # Its stderr goes to the terminal in verbose mode, and to decoder.err otherwise.
    if [ $verbose = 1 ]; then
      section "decoder stderr"
      "$dec" "$bin" >"$out"; rc=$?
    else
      "$dec" "$bin" >"$out" 2>"$tmp/decoder.err"; rc=$?
    fi
    if [ $verbose = 1 ]; then
      section "decoder output"
      cat "$out"
    fi

    if [ $rc -ne 0 ]; then
      reason="decoder exited with status $rc"
      [ $verbose = 0 ] && reason="$reason (see decoder.err)"
    elif ! "$nasm" -f bin "$out" -o "$re" 2>"$tmp/nasm-decoded.err"; then
      reason="decoder output does not assemble: $(head -n 1 "$tmp/nasm-decoded.err")"
      if [ $verbose = 1 ]; then section "nasm errors on decoder output"; cat "$tmp/nasm-decoded.err"; fi
    elif ! cmp -s "$bin" "$re"; then
      first=$(cmp -l "$bin" "$re" 2>/dev/null | head -n 1 | awk '{ print $1 - 1 }')
      if [ -n "$first" ]; then
        reason="bytes differ at offset $first (0x$(printf '%x' "$first"))"
      else
        reason="length differs: $(($(wc -c <"$bin"))) bytes vs $(($(wc -c <"$re"))) bytes"
      fi
      if [ $verbose = 1 ]; then
        if command -v ndisasm >/dev/null 2>&1; then
          section "disassembly diff (- original, + your reassembled output)"
          ndisasm -b 16 "$bin" >"$tmp/original.dis"
          ndisasm -b 16 "$re" >"$tmp/reassembled.dis"
          diff -u "$tmp/original.dis" "$tmp/reassembled.dis" | tail -n +3
        else
          section "differing bytes (offset, original, yours; octal)"
          cmp -l "$bin" "$re" 2>&1 | head -n 20
        fi
      fi
    fi
  fi

  [ $verbose = 1 ] && echo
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
