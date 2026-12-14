# syntax=docker/dockerfile:1

# Stage 1: Builder (Compile Frontend Dioxus WASM + Backend Axum Server)
FROM rust:latest AS builder

WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    curl \
    && rm -rf /var/lib/apt/lists/*

RUN rustup target add wasm32-unknown-unknown \
    && cargo install dioxus-cli --locked

COPY Cargo.toml ./
COPY .cargo ./.cargo
COPY shared ./shared
COPY backend ./backend
COPY frontend ./frontend
COPY migrations ./migrations

# Compile Frontend Dioxus (WASM + assets) dan normalkan hasil ke /app/dist
RUN cd /app/frontend && dx build --release --platform web --verbose && cd /app && \
    mkdir -p /app/dist && \
    if [ -d /app/target/dx/frontend/release/web/public ]; then \
        cp -r /app/target/dx/frontend/release/web/public/* /app/dist/; \
    elif [ -d /app/target/dx/frontend/release/web ]; then \
        cp -r /app/target/dx/frontend/release/web/* /app/dist/; \
    elif [ -d /app/frontend/dist ]; then \
        cp -r /app/frontend/dist/* /app/dist/; \
    elif [ -d /app/dist/public ]; then \
        cp -r /app/dist/public/* /app/dist/; \
    fi && \
    test -f /app/dist/index.html

# Compile Backend Server dengan optimasi ukuran biner [profile.release] lalu strip biner ELF
RUN cargo build --release --bin server && strip /app/target/release/server

# Stage 2: Minimal Production Runtime
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    libssl3 \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -m -s /usr/sbin/nologin pustaka

WORKDIR /app

COPY --from=builder /app/target/release/server /usr/local/bin/server
COPY --from=builder /app/dist /app/dist
COPY --from=builder /app/migrations /app/migrations

RUN chown -R pustaka:pustaka /app

USER pustaka

ENV PORT=8080
ENV RUST_LOG=info

EXPOSE 8080

CMD ["/usr/local/bin/server"]
