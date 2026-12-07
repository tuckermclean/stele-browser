#!/bin/sh
# ci/vendor.sh -- vendor every crate the i486 build needs into vendor/ (D77, charter C8).
#
#   ci/vendor.sh                  vendor into vendor/ and write vendor/cargo-config.toml
#   ci/vendor.sh --checksums      the same, then regenerate ci/vendor-checksums.txt
#
# `cargo vendor --locked --versioned-dirs` takes the registry and git crates from
# Cargo.lock; rust-src's library crates (the -Zbuild-std std crates) are a second
# source. vendor/ is never committed (it is in .gitignore). The [source]
# replacement cargo prints goes to vendor/cargo-config.toml, NOT to
# .cargo/config.toml, so a checkout without vendor/ builds as it always did. Build
# offline from the repository root with:
#
#   cargo build --offline --locked --config vendor/cargo-config.toml ...
#
# (relative `directory = "vendor"` paths resolve against the current directory,
# so run cargo from the repository root.)
#
# Regenerate ci/vendor-checksums.txt (--checksums) whenever Cargo.lock changes or
# the toolchain pin (rust-toolchain.toml) moves: the std crates and git packages
# listed there are the ones Cargo.lock carries no checksum for.
set -eu

cd "$(dirname "$0")/.."

regen=0
for arg in "$@"; do
  case "$arg" in
    --checksums) regen=1 ;;
    *) echo "usage: ci/vendor.sh [--checksums]" >&2; exit 2 ;;
  esac
done

sysroot=$(rustc --print sysroot)
std_manifest="$sysroot/lib/rustlib/src/rust/library/Cargo.toml"
if [ ! -f "$std_manifest" ]; then
  echo "ci/vendor.sh: rust-src not installed ($std_manifest missing)" >&2
  exit 3
fi

cfg=vendor/cargo-config.toml
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
cargo vendor --locked --versioned-dirs -s "$std_manifest" vendor >"$tmp"
cp "$tmp" "$cfg"
echo "ci/vendor.sh: vendored into vendor/, source replacement in $cfg" >&2

if [ "$regen" = 1 ]; then
  python3 -I ci/check-vendor.py --lock Cargo.lock --vendor vendor \
    --write-checksums ci/vendor-checksums.txt
fi
