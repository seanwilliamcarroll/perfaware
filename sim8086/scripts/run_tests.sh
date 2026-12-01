#!/usr/bin/env bash
# run_tests.sh — run roundtrip.sh over the listings named in one or more manifest files.
#
# usage: ./run_tests.sh [-k keepdir] [-t text] [-x] [-q | -v] [manifest.txt ...]
#
# Run from the crate root. Builds the release binary with cargo, then tests it against
# tests.txt (or the manifests you name). Change DECODER below if your binary has another name.
#
#   -t TEXT  only run listings whose path contains TEXT, e.g. -t 0039. If that leaves exactly
#            one listing, it runs verbosely (decoder stderr live, decoded output, diffs).
#   -k DIR   keep intermediate files for failing listings under DIR (wiped at the start of each run)
#   -x       stop at the first unexpected failure
#   -q       quiet: only print failures, surprises and the summary
#   -v       verbose: full roundtrip.sh -v output for every listing
#
# Manifest format (one entry per line):
#
#   # comments start with '#', blank lines are ignored
#   listing_0037_single_register_mov.asm        # relative paths resolve from the manifest's folder
#   ../more/listing_0039_more_movs.asm
#   /abs/path/to/my_test.asm
#   ~/code/computer_enhance/perpetual_homework/part1/listing_0038_many_register_mov.asm
#   part1/listing_004*.asm                      # globs are expanded
#   ! listing_0041_add_sub_cmp_jnz.asm          # '!' = expected to fail (not implemented yet)
#
# Expected failures print XFAIL and don't fail the run. If one starts passing it prints XPASS,
# which does fail the run, as a reminder to drop the '!' from the manifest.
#
# Exit status: 0 if everything passed or failed as expected, 1 otherwise, 2 on usage errors.
# Needs roundtrip.sh next to this script (or set ROUNDTRIP=path). Written for macOS's bash 3.2.

set -u

DECODER=target/release/sim8086
MANIFEST=tests.txt

here=$(cd "$(dirname "$0")" && pwd)
roundtrip=${ROUNDTRIP:-$here/roundtrip.sh}

keep=""
stop_first=0
quiet=0
verbose=0
filter=""
while getopts "k:t:xqvh" opt; do
  case $opt in
    k) keep=$OPTARG ;;
    x) stop_first=1 ;;
    q) quiet=1 ;;
    v) verbose=1 ;;
    t) filter=$OPTARG ;;
    h) awk 'NR > 1 && !/^#/ { exit } NR > 1 { sub(/^# ?/, ""); print }' "$0"; exit 0 ;;
    *) echo "usage: $0 [-k keepdir] [-t text] [-x] [-q | -v] [manifest.txt ...]" >&2; exit 2 ;;
  esac
done
shift $((OPTIND - 1))

[ $# -eq 0 ] && set -- "$MANIFEST"
decoder=$DECODER

cargo build --release --quiet || { echo "error: cargo build failed" >&2; exit 2; }
if [ ! -x "$decoder" ]; then
  echo "error: $decoder not found after building; set DECODER at the top of $0" >&2
  exit 2
fi
if [ ! -f "$roundtrip" ]; then
  echo "error: can't find roundtrip.sh at $roundtrip (set ROUNDTRIP=path)" >&2
  exit 2
fi
command -v "${NASM:-nasm}" >/dev/null 2>&1 || { echo "error: nasm not found on PATH" >&2; exit 2; }

if [ -n "$keep" ]; then
  rm -rf "$keep"
  mkdir -p "$keep"
  export ROUNDTRIP_KEEP=$keep
fi
export ROUNDTRIP_QUIET=1

# ---- collect entries: parallel lists of paths and "expect failure" flags --------------------
paths=()
xfails=()
missing=0
seen=$'\n'

add_entry() { # path xfail
  set -- "${1#"$PWD"/}" "$2"                         # show paths under the current folder as relative
  case "$1" in *"$filter"*) ;; *) return ;; esac      # -t filter (empty filter matches all)
  case "$seen" in *$'\n'"$1"$'\n'*) return ;; esac   # skip duplicates
  seen="$seen$1"$'\n'
  paths+=("$1")
  xfails+=("$2")
}

report_missing() { # only count entries the -t filter would have selected
  case "$line" in *"$filter"*) ;; *) return ;; esac
  echo "MISSING $manifest:$lineno: $1"
  missing=$((missing + 1))
}

shopt -s nullglob
for manifest in "$@"; do
  if [ ! -f "$manifest" ]; then
    echo "error: manifest '$manifest' not found" >&2
    exit 2
  fi
  mdir=$(cd "$(dirname "$manifest")" && pwd)
  lineno=0
  while IFS= read -r line || [ -n "$line" ]; do
    lineno=$((lineno + 1))
    line=${line%%#*}                                  # strip comments
    line=${line%$'\r'}                                # tolerate CRLF manifests
    line="${line#"${line%%[![:space:]]*}"}"           # trim leading whitespace
    line="${line%"${line##*[![:space:]]}"}"           # trim trailing whitespace
    [ -z "$line" ] && continue

    xfail=0
    case "$line" in
      '!'*) xfail=1; line=${line#!}; line="${line#"${line%%[![:space:]]*}"}" ;;
    esac

    case "$line" in
      '~'|'~/'*) line=$HOME${line#\~} ;;               # expand ~ and ~/... to $HOME
    esac

    case "$line" in
      /*) pattern=$line ;;
      *)  pattern=$mdir/$line ;;
    esac

    case "$pattern" in
      *[\*\?\[]*)
        matches=()
        old_ifs=$IFS; IFS=$'\n'
        for f in $pattern; do matches+=("$f"); done
        IFS=$old_ifs
        if [ ${#matches[@]} -eq 0 ]; then
          report_missing "pattern matched nothing: $line"
        else
          for f in "${matches[@]}"; do add_entry "$f" "$xfail"; done
        fi
        ;;
      *)
        if [ -f "$pattern" ]; then
          add_entry "$pattern" "$xfail"
        else
          report_missing "$line"
        fi
        ;;
    esac
  done <"$manifest"
done
shopt -u nullglob

# ---- run -------------------------------------------------------------------------------------
pass=0; fail=0; xfail_n=0; xpass=0
total=${#paths[@]}

if [ $total -eq 0 ] && [ -n "$filter" ]; then
  echo "no listing in the manifest(s) matches '$filter'" >&2
  exit 2
fi
[ $total -eq 1 ] && [ -n "$filter" ] && [ $quiet = 0 ] && verbose=1

i=0
while [ $i -lt $total ]; do
  f=${paths[$i]}
  expect_fail=${xfails[$i]}
  i=$((i + 1))

  if [ $verbose = 1 ]; then
    bash "$roundtrip" -v "$decoder" "$f"; rc=$?     # print live; nothing to capture
    out=""
    [ "$expect_fail" = 1 ] && [ $rc -ne 0 ] && echo "(expected failure: marked '!' in the manifest)"
  else
    out=$(bash "$roundtrip" -q "$decoder" "$f"); rc=$?
  fi

  if [ $rc -eq 0 ] && [ "$expect_fail" = 0 ]; then
    pass=$((pass + 1))
    [ $quiet = 1 ] || [ -z "$out" ] || echo "$out"
  elif [ $rc -ne 0 ] && [ "$expect_fail" = 1 ]; then
    xfail_n=$((xfail_n + 1))
    [ $quiet = 1 ] || [ -z "$out" ] || echo "X$out"
  elif [ $rc -eq 0 ]; then
    xpass=$((xpass + 1))
    echo "XPASS $f  (marked '!' but passes now: remove the '!' from the manifest)"
  else
    fail=$((fail + 1))
    [ -z "$out" ] || echo "$out"
    if [ $stop_first = 1 ]; then
      echo "stopping at first failure (-x)"
      break
    fi
  fi
done

echo
echo "$total listings: $pass passed, $fail failed, $xfail_n expected failures, $xpass unexpected passes, $missing missing"
[ -n "$keep" ] && [ $((fail + xfail_n)) -gt 0 ] && echo "failure artifacts in: $keep/"

[ $fail -eq 0 ] && [ $xpass -eq 0 ] && [ $missing -eq 0 ]
