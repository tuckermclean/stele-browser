#!/usr/bin/env bash
# QEMU's 486 model allows CPUID. Early DX2s trap on it, even when
# a library is only asking whether SIMD is available for a PNG checksum.
set -euo pipefail
if ! hit=$(LC_ALL=C objdump -d --no-show-raw-insn "$1" |
    awk '$2 == "cpuid" { if (!ip) ip=$1 } END { if (ip) print ip }'); then
    echo "A1: cannot disassemble the i486 release binary"
    exit 1
fi
if [[ -n $hit ]]; then
    echo "A1: CPUID at $hit illegal on early 486DX2"
    exit 1
fi
echo "A1: no CPUID in the i486 release code"
