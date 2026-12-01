#!/usr/bin/env bash
#
# a1-elf-check.sh <path> — acceptance check A1: the binary is a statically
# linked, i386-class ELF. Decided from the ELF header bytes (bash + od only),
# never from `file`'s wording, which changed from "Intel 80386" to "Intel i386"
# (issue #117) and broke the old grep. Prints one line; exit 0 pass, 1 fail.
set -u

f="${1:-}"
fail() { echo "A1: $1"; exit 1; }

# u <offset> <len>: little-endian unsigned integer at offset ("" if short/unreadable).
u() {
  local b v=0 i
  b="$(od -An -v -tu1 -j "$1" -N "$2" -- "$f" 2>/dev/null)" || return 0
  set -- $b "$2"
  [ $(($# - 1)) -eq "${@: -1}" ] || return 0
  for ((i = $# - 1; i >= 1; i--)); do v=$((v * 256 + ${!i})); done
  echo "$v"
}

[ -f "$f" ] && [ "$(od -An -v -tx1 -N4 -- "$f" 2>/dev/null | tr -d ' \n')" = 7f454c46 ] \
  || fail "not an ELF"
[ "$(u 4 1)" = 1 ] || fail "not 32-bit (EI_CLASS != ELFCLASS32)"
[ "$(u 18 2)" = 3 ] || fail "not EM_386"

phoff="$(u 28 4)"; phentsize="$(u 42 2)"; phnum="$(u 44 2)"
[ -n "$phoff" ] && [ -n "$phentsize" ] && [ -n "$phnum" ] \
  || fail "not statically linked (truncated ELF header)"
for ((n = 0; n < phnum; n++)); do
  t="$(u $((phoff + n * phentsize)) 4)"
  [ -n "$t" ] || fail "not statically linked (truncated program header table)"
  [ "$t" = 3 ] && fail "not statically linked (has PT_INTERP)"
done
echo "A1: statically linked, i386-class ELF"
