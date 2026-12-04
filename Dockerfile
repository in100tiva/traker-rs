# syntax=docker/dockerfile:1

FROM node:22-bookworm-slim AS web-builder
WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY index.html tsconfig.json tsconfig.app.json tsconfig.node.json vite.config.ts vitest.config.ts tailwind.config.ts postcss.config.js ./
COPY public ./public
COPY scripts ./scripts
COPY frontend ./frontend

RUN npm run build

FROM rust:1.100.1-bookworm AS rust-builder
WORKDIR /build

COPY Cargo.toml Cargo.lock build.rs rust-toolchain.toml ./
RUN mkdir -p src database/migrations database/schema \
    && printf 'pub fn __docker_stub() {}\n' > src/lib.rs \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo build --release --locked \
    && cargo clean -p traker --release \
    && rm -rf src database

COPY database ./database
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

RUN groupadd --system traker \
    && useradd --system --gid traker --home-dir /app --shell /usr/sbin/nologin traker

COPY --from=rust-builder /build/target/release/traker /app/traker
COPY --from=web-builder /app/public /app/public
COPY resources/views /app/resources/views
COPY --from=web-builder /app/resources/views/app.html /app/resources/views/app.html
COPY docker/entrypoint.sh /app/docker/entrypoint.sh

RUN chmod +x /app/docker/entrypoint.sh \
    && mkdir -p /app/storage/app /app/storage/logs \
    && chown -R traker:traker /app

ENV APP_ENV=production \
    APP_DEBUG=false \
    APP_URL=http://localhost:8000 \
    APP_BASE_PATH=/app \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000

USER traker
EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${SERVER_PORT:-8000}/health" || exit 1

ENTRYPOINT ["/app/docker/entrypoint.sh"]
CMD []
