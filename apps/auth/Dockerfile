# syntax=docker/dockerfile:1
# OwnWing ID: the Rust server serving its small web app, one binary (`ownwing-id`, a wire name).
# compose.yaml passes packages/crates (`crates`) as an extra build context. By hand, from the repo root:
#   docker build --build-context crates=packages/crates -t ownwing-id apps/auth
FROM node:24.22.3-alpine AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

FROM rust:1.100.0-trixie AS server
# the stack's trust crate, by path (server/Cargo.toml): compose passes packages/crates/ as a build context
COPY --from=crates stack /packages/crates/stack
WORKDIR /src
COPY server/ ./
RUN --mount=type=cache,id=id-cargo,sharing=locked,target=/usr/local/cargo/registry \
    --mount=type=cache,id=id-target,sharing=locked,target=/src/target \
    cargo build --release --bin ownwing-id && cp target/release/ownwing-id /ownwing-id

FROM debian:trixie-20261123-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=server /ownwing-id /usr/local/bin/ownwing-id
COPY --from=web /web/dist /app/web
COPY --from=server /src/locales /app/locales
ENV PORT=3000 WEB_DIR=/app/web OWNWING_ID_DATA=/data OWNWING_ID_LOCALES=/app/locales
EXPOSE 3000
USER 65534:65534
CMD ["ownwing-id"]
