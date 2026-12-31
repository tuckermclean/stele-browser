#!/bin/sh
# Apply Stele's host adapter to the exact locked Lodestone source.
# Run from the root of a fresh Stele checkout before invoking Cargo.
set -eu
revision=$(sed -n '/^lodestone = .*git/s/.*rev = "\([a-f0-9]*\)".*/\1/p' Cargo.toml)
test "${#revision}" = 40
origin=$(sed -n '/^lodestone = .*git/s/.*git = "\([^"]*\)".*/\1/p' Cargo.toml)
mkdir -p target
stage=$(mktemp -d target/engine.XXXXXX)
trap 'rm -rf "$stage"' EXIT
git clone --quiet --no-checkout "${1:-$origin}" "$stage/upstream"
git -C "$stage/upstream" archive "$revision" > "$stage/source.tar"
mkdir "$stage/lodestone"
tar -xf "$stage/source.tar" -C "$stage/lodestone"
git -C "$stage/lodestone" apply -p1 <engine/lodestone.patch
cp engine/projection.rs "$stage/lodestone/src/projection.rs"
cp engine/text_runs.inc "$stage/lodestone/core/stele_text.inc"
if test -d target/lodestone; then
    diff -qr "$stage/lodestone" target/lodestone
else
    mv "$stage/lodestone" target/lodestone
fi
