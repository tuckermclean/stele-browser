#!/usr/bin/env bash
# rustc wrapper: run rustc with -Zunstable-options first.
#
# Why: cargo-auditable asks $RUSTC for the custom target's cfg
# (`rustc --print=cfg --target=<custom json>`) without -Zunstable-options, and
# the pinned nightly gates custom target JSON specs behind that flag. The i486
# build already passes -Zunstable-options to every compile via RUSTFLAGS, so
# export RUSTC to this script for that build.
#
# STELE_REAL_RUSTC overrides which rustc is run (default: `rustc` from PATH,
# i.e. the rustup proxy that resolves rust-toolchain.toml's pin).
# fdeflate enables simd-adler32's default std feature transitively. Cargo
# features are additive, so default-features=false on a direct edge cannot
# turn it off. Select the crate's existing no_std implementation only for
# the floor target. It chooses at compile time (scalar here), avoiding
# Rust's unconditional CPUID in std_detect on the first PNG row.
case " $* " in
    *" --crate-name simd_adler32 "*)
        case " $* " in
            *" --target "*i486-monolith-linux-musl*)
                args=()
                while (( $# )); do
                    if [[ $1 == --cfg && ${2-} == 'feature="std"' ]]; then
                        shift 2
                    else
                        args+=("$1")
                        shift
                    fi
                done
                set -- "${args[@]}"
                ;;
        esac
        ;;
esac
exec "${STELE_REAL_RUSTC:-rustc}" -Zunstable-options "$@"
