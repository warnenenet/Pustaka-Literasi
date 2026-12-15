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

# Pinned PDFium WASM binary release (PDFium 161.0.8206.0 from bblanchon/pdfium-binaries)
ARG PDFIUM_WASM_VERSION=chromium/8206

# Compile Frontend Dioxus (WASM + assets) dan normalkan hasil ke /app/dist
RUN cd /app/frontend && dx build --release --platform web --verbose && cd /app && \
    mkdir -p /app/dist /app/frontend/dist && \
    if [ -d /app/target/dx/frontend/release/web/public ]; then \
        cp -r /app/target/dx/frontend/release/web/public/* /app/dist/; \
    elif [ -d /app/target/dx/frontend/release/web ]; then \
        cp -r /app/target/dx/frontend/release/web/* /app/dist/; \
    elif [ -d /app/frontend/dist ]; then \
        cp -r /app/frontend/dist/* /app/dist/; \
    elif [ -d /app/dist/public ]; then \
        cp -r /app/dist/public/* /app/dist/; \
    fi && \
    curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/${PDFIUM_WASM_VERSION}/pdfium-wasm.tgz" \
      -o /tmp/pdfium-wasm.tgz && \
    tar -xzf /tmp/pdfium-wasm.tgz -C /tmp lib/pdfium.js lib/pdfium.wasm && \
    cp /tmp/lib/pdfium.js /tmp/lib/pdfium.wasm /app/dist/ && \
    cp /tmp/lib/pdfium.js /tmp/lib/pdfium.wasm /app/frontend/dist/ && \
    rm -rf /tmp/pdfium-wasm.tgz /tmp/lib && \
    perl -0777 -i -pe 'my $tag = q{<script>window.Module=window.Module||{};window.Module.locateFile=function(f){return "/"+String(f).replace(/^\/+/,"");};window.__pdfiumReady=window.__pdfiumReady||new Promise(function(resolve,reject){var settled=false;function ok(m){if(settled)return;settled=true;window.PDFiumModuleInstance=m;window.__pdfiumRuntimeReady=true;resolve(m);}function fail(e){if(settled)return;settled=true;window.__pdfiumLoadError=String(e||"PDFium WASM gagal dimuat");reject(new Error(window.__pdfiumLoadError));}var prev=window.Module.onRuntimeInitialized;window.Module.onRuntimeInitialized=function(){if(typeof prev==="function"){try{prev();}catch(_){}}ok(window.Module);};window.Module.onAbort=function(e){fail("PDFium abort: "+String(e||""));};window.__onPdfiumScriptLoad=function(){if(typeof window.PDFiumModule==="function"){Promise.resolve(window.PDFiumModule({locateFile:window.Module.locateFile})).then(ok,fail);}else if(window.Module&&window.Module.calledRun&&window.Module.HEAPU8){ok(window.Module);}};window.__onPdfiumScriptError=function(){fail("Gagal mengunduh /pdfium.js");};});</script><script id="pustaka-pdfium-js" src="/pdfium.js" onload="window.__onPdfiumScriptLoad()" onerror="window.__onPdfiumScriptError()"></script></head>}; s|</head>|$tag|i;' /app/dist/index.html && \
    test -f /app/dist/index.html && \
    test -f /app/dist/pdfium.js && \
    test -f /app/dist/pdfium.wasm && \
    grep -q '/pdfium.js' /app/dist/index.html && \
    find /app/dist -name "*.css" | grep -q .

# Compile Backend Server dengan optimasi ukuran biner [profile.release] lalu strip biner ELF
RUN cargo build --release --bin server && strip /app/target/release/server

# Stage 2: Minimal All-in-One Production Runtime (Axum + Dioxus WASM + PostgreSQL)
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    libssl3 \
    ca-certificates \
    postgresql \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -m -s /usr/sbin/nologin pustaka \
    && mkdir -p /var/lib/postgresql/data /var/run/postgresql \
    && chown -R postgres:postgres /var/lib/postgresql /var/run/postgresql

WORKDIR /app

COPY --from=builder /app/target/release/server /usr/local/bin/server
COPY --from=builder /app/dist /app/dist
COPY --from=builder /app/migrations /app/migrations
COPY docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh

RUN chown -R pustaka:pustaka /app \
    && chmod +x /usr/local/bin/docker-entrypoint.sh

VOLUME ["/var/lib/postgresql/data"]

ENV PORT=8080
ENV RUST_LOG=info
ENV PGDATA=/var/lib/postgresql/data

EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/docker-entrypoint.sh"]
