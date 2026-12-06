# Calendar and Reminders: one image with the Rust server and the built web app.
# Built by the OwnWing stack (`./ownwing up --build`): compose.yaml passes the DAV layer and the stack's trust crate (`crates`)
# and the SDK (`sdk`) as extra build contexts, since the server uses them by path. By hand, from
# the repo root:
#   docker build --build-context crates=packages/crates --build-context sdk=packages/sdk -t ownwing-calendar apps/calendar

FROM node:24.22.3-trixie-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build && find dist -type f \( -name '*.js' -o -name '*.css' -o -name '*.html' -o -name '*.svg' -o -name '*.webmanifest' \) -exec gzip -9 -k {} \;

FROM rust:1.100.0-trixie AS server
COPY --from=crates dav /src/packages/crates/dav
COPY --from=crates stack /src/packages/crates/stack
COPY --from=sdk rust /src/packages/sdk/rust
COPY server/ /src/apps/calendar/server/
WORKDIR /src/apps/calendar/server
RUN --mount=type=cache,id=calendar-cargo,sharing=locked,target=/usr/local/cargo/registry \
    cargo build --release --locked && cp target/release/calendar /calendar

FROM debian:trixie-20261123-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=server /calendar /usr/local/bin/calendar
COPY --from=web /web/dist /app/web
# the catalogs of the server's own words (tools/scripts/i18n/i18n build)
COPY server/locales /app/locales
ENV CALENDAR_DATA=/data CALENDAR_USERS_ROOT=/users CALENDAR_WEB=/app/web CALENDAR_LOCALES=/app/locales CALENDAR_BIND=0.0.0.0:8080 TZ=UTC RUST_LOG=info
EXPOSE 8080
USER 1000:1000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD curl -fsS -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/api/me | grep -q 401 || exit 1
CMD ["calendar", "serve"]
