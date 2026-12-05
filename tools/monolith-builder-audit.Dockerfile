# The builder image plus the audit tools, so A6/C11 audit runs need no install at run time.
# FROM must equal the reference in ci/monolith-builder.image literally (D73); a re-pin
# changes both. The tool versions are exact pins, not floors, and must equal
# CARGO_AUDITABLE_VERSION / CARGO_AUDIT_VERSION in ci/ensure-audit-tools.sh (a test
# enforces it). Built and pushed by .github/workflows/rebuild-monolith-builder.yml.
FROM ghcr.io/tuckermclean/monolith-builder@sha256:c8978fe3b56cf6ec1714b1b878997c7082cbf9786caa2b8cbcdbd986169c0daf

RUN cargo install cargo-auditable --version 0.7.6 --locked --root /usr/local \
    && cargo install cargo-audit --version 0.22.2 --locked --root /usr/local \
    && rm -rf "${CARGO_HOME:-/root/.cargo}/registry" "${CARGO_HOME:-/root/.cargo}/git"
