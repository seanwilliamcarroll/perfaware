#!/usr/bin/env bash
# run_tests.sh — run roundtrip.sh over the listings named in one or more manifest files.
#
# usage: ./run_tests.sh [-k keepdir] [-x] [-q] path/to/decoder manifest.txt [manifest.txt ...]
#
#   -k DIR   keep intermediate files for failing listings under DIR (wiped at the start of each run)
#   -x       stop at the first unexpected failure
#   -q       quiet: only print failures, surprises and the summary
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

here=$(cd "$(dirname "$0")" && pwd)
roundtrip=${ROUNDTRIP:-$here/roundtrip.sh}

keep=""
stop_first=0
quiet=0
while getopts "k:xqh" opt; do
  case $opt in
    k) keep=$OPTARG ;;
    x) stop_first=1 ;;
    q) quiet=1 ;;
    h) awk 'NR > 1 && !/^#/ { exit } NR > 1 { sub(/^# ?/, ""); print }' "$0"; exit 0 ;;
    *) echo "usage: $0 [-k keepdir] [-x] [-q] path/to/decoder manifest.txt [...]" >&2; exit 2 ;;
  esac
done
shift $((OPTIND - 1))

if [ $# -lt 2 ]; then
  echo "usage: $0 [-k keepdir] [-x] [-q] path/to/decoder manifest.txt [...]" >&2
  exit 2
fi
decoder=$1; shift

if [ ! -x "$decoder" ]; then
  echo "error: decoder '$decoder' is not an executable file (did you build it?)" >&2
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

# ---- collect entries: parallel lists of paths and "expect failure" flags --------------------
paths=()
xfails=()
missing=0
seen=$'\n'

add_entry() { # path xfail
  set -- "${1#"$PWD"/}" "$2"                         # show paths under the current folder as relative
  case "$seen" in *$'\n'"$1"$'\n'*) return ;; esac   # skip duplicates
  seen="$seen$1"$'\n'
  paths+=("$1")
  xfails+=("$2")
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
          echo "MISSING $manifest:$lineno: pattern matched nothing: $line"
          missing=$((missing + 1))
        else
          for f in "${matches[@]}"; do add_entry "$f" "$xfail"; done
        fi
        ;;
      *)
        if [ -f "$pattern" ]; then
          add_entry "$pattern" "$xfail"
        else
          echo "MISSING $manifest:$lineno: $line"
          missing=$((missing + 1))
        fi
        ;;
    esac
  done <"$manifest"
done
shopt -u nullglob

# ---- run -------------------------------------------------------------------------------------
pass=0; fail=0; xfail_n=0; xpass=0
total=${#paths[@]}

i=0
while [ $i -lt $total ]; do
  f=${paths[$i]}
  expect_fail=${xfails[$i]}
  i=$((i + 1))

  out=$(bash "$roundtrip" "$decoder" "$f")
  rc=$?

  if [ $rc -eq 0 ] && [ "$expect_fail" = 0 ]; then
    pass=$((pass + 1))
    [ $quiet = 1 ] || echo "$out"
  elif [ $rc -ne 0 ] && [ "$expect_fail" = 1 ]; then
    xfail_n=$((xfail_n + 1))
    [ $quiet = 1 ] || echo "X$out"
  elif [ $rc -eq 0 ]; then
    xpass=$((xpass + 1))
    echo "XPASS $f  (marked '!' but passes now: remove the '!' from the manifest)"
  else
    fail=$((fail + 1))
    echo "$out"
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
