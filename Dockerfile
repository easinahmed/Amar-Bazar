# Amar Bazar — production image for Render (Docker web service).
# Multi-stage: build server binary + WASM hydration bundle with cargo-leptos,
# then ship only the binary and the static site assets in a slim runtime.

FROM rust:1-bookworm AS builder
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

# WASM target for the hydration bundle.
RUN rustup target add wasm32-unknown-unknown

# cargo-leptos (builds bin + lib, runs wasm-bindgen and Tailwind).
RUN cargo install --locked cargo-leptos

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY style ./style
COPY public ./public

# Produces target/release/amar-bazar and target/site (pkg/ + assets + css).
RUN cargo leptos build --release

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
