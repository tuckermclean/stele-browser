#!/bin/sh
# rustc wrapper: run rustc with -Zunstable-options first, all other args unchanged.
#
# Why: cargo-auditable asks $RUSTC for the custom target's cfg
# (`rustc --print=cfg --target=<custom json>`) without -Zunstable-options, and
# the pinned nightly gates custom target JSON specs behind that flag. The i486
# build already passes -Zunstable-options to every compile via RUSTFLAGS, so
# this wrapper changes nothing else; export RUSTC to this script for that build.
#
# STELE_REAL_RUSTC overrides which rustc is run (default: `rustc` from PATH,
# i.e. the rustup proxy that resolves rust-toolchain.toml's pin).
exec "${STELE_REAL_RUSTC:-rustc}" -Zunstable-options "$@"
