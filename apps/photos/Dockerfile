# Photos: one image with the Rust server and the built web app.
# Built by the OwnWing stack (`./ownwing up --build`), or from the repo root:
#   docker build --build-context crates=packages/crates -t ownwing-photos:<version> apps/photos

FROM node:24.22.3-trixie-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build && find dist -type f \( -name '*.js' -o -name '*.css' -o -name '*.html' -o -name '*.svg' -o -name '*.webmanifest' \) -exec gzip -9 -k {} \;

FROM photos-dev:1 AS server
# the stack's trust crate, by path (server/Cargo.toml): compose passes packages/crates/ as a build context
COPY --from=crates stack /packages/crates/stack
COPY server/ /src/server/
WORKDIR /src/server
RUN --mount=type=cache,id=photos-cargo,sharing=locked,target=/cargo/registry cargo build --release --locked && cp /target/release/photos /photos

FROM debian:trixie-20261123-slim
RUN sed -i 's/Components: main/Components: main non-free non-free-firmware/' /etc/apt/sources.list.d/debian.sources \
 && apt-get update && apt-get install -y --no-install-recommends \
      libvips42t64=8.16.1-1+deb13u2 libheif-plugin-libde265 libheif-plugin-x265 libheif-plugin-dav1d libheif-plugin-aomenc \
      libimage-exiftool-perl=13.25+dfsg-1 ffmpeg=7:7.1.5-0+deb13u1 intel-media-va-driver-non-free=25.2.3+ds1-1 \
      ca-certificates curl tzdata \
 && rm -rf /var/lib/apt/lists/*
COPY --from=server /photos /usr/local/bin/photos
COPY --from=web /web/dist /app/web
COPY server/locales /app/locales
ENV PHOTOS_DATA=/data PHOTOS_LIBRARY=/photos PHOTOS_APPDATA=/appdata PHOTOS_WEB=/app/web PHOTOS_LOCALES=/app/locales PHOTOS_BIND=0.0.0.0:8080 \
    LIBVA_DRIVER_NAME=iHD TZ=UTC RUST_LOG=info
EXPOSE 8080
USER 1000:1000
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s CMD curl -fsS http://127.0.0.1:8080/api/session >/dev/null || exit 1
CMD ["photos", "serve"]
