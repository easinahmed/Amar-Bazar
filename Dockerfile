# Amar Bazar — production image for Render (Docker web service).
# Multi-stage: build server binary + WASM hydration bundle with cargo-leptos,
# then ship only the binary and the static site assets in a slim runtime.
#
# Render free build OOM (>8 GB) fix: everything below is about peak build
# memory, not runtime. Single-threaded cargo, no incremental, no LTO,
# many codegen units, and a prebuilt cargo-leptos instead of compiling it.
# Profile overrides are ENV-only, so local dev / InstaBox builds keep the
# Cargo.toml profiles (wasm-release LTO etc.) untouched.

FROM rust:1-bookworm AS builder
WORKDIR /app

# Cap peak rustc memory: one job at a time (Render builders have many
# cores, and parallel rustc on this crate is what blew past 8 GB).
ENV CARGO_BUILD_JOBS=1 \
    CARGO_INCREMENTAL=0 \
    MALLOC_ARENA_MAX=2 \
    CARGO_PROFILE_RELEASE_OPT_LEVEL=2 \
    CARGO_PROFILE_RELEASE_LTO=false \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
    CARGO_PROFILE_RELEASE_DEBUG=false \
    CARGO_PROFILE_RELEASE_STRIP=true \
    CARGO_PROFILE_WASM_RELEASE_OPT_LEVEL=s \
    CARGO_PROFILE_WASM_RELEASE_LTO=false \
    CARGO_PROFILE_WASM_RELEASE_CODEGEN_UNITS=16 \
    CARGO_PROFILE_WASM_RELEASE_DEBUG=false

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

# WASM target for the hydration bundle.
RUN rustup target add wasm32-unknown-unknown

# cargo-leptos (builds bin + lib, runs wasm-bindgen and Tailwind).
# Prebuilt release binary — `cargo install cargo-leptos` compiling from
# source was itself a multi-GB peak. Falls back to a locked source build
# (still jobs=1 via ENV above) if the download ever fails.
ARG CARGO_LEPTOS_VERSION=0.3.14
RUN set -eu; \
    url="https://github.com/leptos-rs/cargo-leptos/releases/download/v${CARGO_LEPTOS_VERSION}/cargo-leptos-x86_64-unknown-linux-gnu.tar.gz"; \
    if curl -fsSL --retry 3 "$url" -o /tmp/cargo-leptos.tar.gz; then \
        mkdir -p /tmp/cargo-leptos-dist; \
        tar -xzf /tmp/cargo-leptos.tar.gz -C /tmp/cargo-leptos-dist; \
        bin="$(find /tmp/cargo-leptos-dist -name cargo-leptos -type f | head -n 1)"; \
        test -n "$bin"; \
        install -m 0755 "$bin" /usr/local/bin/cargo-leptos; \
        rm -rf /tmp/cargo-leptos.tar.gz /tmp/cargo-leptos-dist; \
    else \
        echo "prebuilt cargo-leptos download failed, building from source"; \
        cargo install --locked --version "${CARGO_LEPTOS_VERSION}" cargo-leptos; \
    fi; \
    cargo leptos --version

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY style ./style
COPY public ./public

# Produces target/release/amar-bazar and target/site (pkg/ + assets + css).
# cargo-leptos already builds lib (wasm) then bin (server) sequentially;
# CARGO_BUILD_JOBS=1 caps parallelism inside each. Not split into
# --frontend-only/--server-only: the server build needs the wasm bundle
# hash from the same cargo-leptos run for correct hydration asset paths.
RUN cargo leptos build --release --cargo-locked

FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --no-create-home appuser

COPY --from=builder /app/target/release/amar-bazar /app/amar-bazar
COPY --from=builder /app/target/site /app/site

USER appuser

# Leptos runtime config. The binary binds 0.0.0.0:$PORT when PORT is set
# (Render injects PORT; see src/main.rs), else 127.0.0.1:3000 locally.
ENV LEPTOS_OUTPUT_NAME=amar-bazar \
    LEPTOS_SITE_ROOT=/app/site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_ENV=PROD

EXPOSE 3000
CMD ["/app/amar-bazar"]
