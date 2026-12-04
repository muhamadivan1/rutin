# syntax=docker/dockerfile:1
#
# Build multi-stage:
#   1. builder : image Rust lengkap (compiler, gcc) untuk mengompilasi binary.
#   2. runtime : Debian slim yang hanya berisi binary hasil build.
# Image akhir kecil (puluhan MB) dan tidak membawa compiler atau kode sumber.

ARG RUST_VERSION=1.100
ARG DEBIAN_RELEASE=trixie

# ---------- Tahap 1: build ----------
FROM rust:${RUST_VERSION}-slim-${DEBIAN_RELEASE} AS builder
WORKDIR /app

# Semua yang dibutuhkan kompilasi: kode, template Askama (dikompilasi ke
# dalam binary), dan migration SQLx (ditanam lewat `sqlx::migrate!`).
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY templates ./templates
COPY migrations ./migrations

# Cache mount menyimpan registry crate dan folder target di antara build,
# jadi build ulang hanya mengompilasi kode yang berubah. Folder target tidak
# ikut masuk image, karena itu binary disalin keluar dulu.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/rutin /usr/local/bin/rutin

# ---------- Tahap 2: runtime ----------
FROM debian:${DEBIAN_RELEASE}-slim AS runtime

# Jalankan sebagai pengguna biasa, bukan root.
RUN groupadd --system --gid 10001 rutin \
    && useradd --system --uid 10001 --gid rutin --no-create-home rutin \
    && mkdir /data \
    && chown rutin:rutin /data

COPY --from=builder /usr/local/bin/rutin /usr/local/bin/rutin

ENV APP_HOST=0.0.0.0 \
    APP_PORT=3000 \
    DATABASE_URL=sqlite:///data/rutin.db \
    SESSION_SECURE=false \
    RUST_LOG=rutin=info,tower_http=info

# Database SQLite disimpan di volume supaya tidak hilang saat container dibuat ulang.
VOLUME ["/data"]
WORKDIR /data
USER rutin
EXPOSE 3000

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD ["rutin", "healthcheck"]

# Bentuk exec (array): binary menjadi PID 1 dan menerima SIGTERM dari
# `docker stop`, sehingga graceful shutdown berjalan.
CMD ["rutin"]
