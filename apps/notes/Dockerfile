# Notes: one image with the Rust server and the built web app.
# Built by the OwnWing stack (`./ownwing up --build`), or from the repo root:
#   docker build --build-context crates=packages/crates -t ownwing-notes:<version> apps/notes

FROM node:24.22.3-trixie-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build && find dist -type f \( -name '*.js' -o -name '*.mjs' -o -name '*.css' -o -name '*.html' -o -name '*.svg' -o -name '*.webmanifest' \) -exec gzip -9 -k {} \;

FROM rust:1.100.0-trixie AS server
ENV CARGO_HOME=/cargo CARGO_TARGET_DIR=/target
# the stack's trust crate, by path (server/Cargo.toml): compose passes packages/crates/ as a build context
COPY --from=crates stack /packages/crates/stack
COPY server/ /src/server/
WORKDIR /src/server
RUN --mount=type=cache,id=notes-cargo,sharing=locked,target=/cargo/registry cargo build --release --locked && cp /target/release/notes /notes

FROM debian:trixie-20261123-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=server /notes /usr/local/bin/notes
COPY --from=web /web/dist /app/web
# the catalogs of the pages the server words itself (tools/scripts/i18n/i18n build)
COPY server/locales /app/locales
ENV NOTES_DATA=/data NOTES_WEB=/app/web NOTES_LOCALES=/app/locales NOTES_BIND=0.0.0.0:8080 TZ=UTC RUST_LOG=info
EXPOSE 8080
USER 1000:1000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD curl -fsS -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/api/me | grep -q 401 || exit 1
CMD ["notes", "serve"]
