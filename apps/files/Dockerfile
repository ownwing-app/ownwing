# Files: one image with the Rust server and the built web app.
# Built by the OwnWing stack (`./ownwing up --build`), or from the repo root:
#   docker build --build-context crates=packages/crates -t ownwing-files apps/files

FROM node:24.22.3-trixie-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build && find dist -type f \( -name '*.js' -o -name '*.mjs' -o -name '*.css' -o -name '*.html' -o -name '*.svg' -o -name '*.webmanifest' -o -name '*.bcmap' \) -exec gzip -9 -k {} \;

FROM files-dev:1 AS server
# the DAV layer and the stack's trust crate, by path (server/Cargo.toml): compose passes packages/crates/ as a build context
COPY --from=crates dav /packages/crates/dav
COPY --from=crates stack /packages/crates/stack
COPY server/ /src/server/
WORKDIR /src/server
RUN --mount=type=cache,id=files-cargo,sharing=locked,target=/cargo/registry cargo build --release --locked && cp /target/release/files /files

FROM debian:trixie-20261123-slim
# libvips (pictures, HEIC, PDFs) and ffmpeg (video frames) make the thumbnails. They read people's
# own files with access to every drive, so the decoders are cut to what thumbnails use: libvips's
# ImageMagick loader is removed (libvips needs ImageMagick's library, so it stays installed) and
# ImageMagick's policy denies every coder, module, delegate and path. Pictures go through libvips's
# own loaders (serve.rs blocks its untrusted ones), PDFs through poppler, video and BMP through ffmpeg.
RUN apt-get update && apt-get install -y --no-install-recommends \
      libvips-tools libheif-plugin-libde265 libheif-plugin-x265 ffmpeg ca-certificates curl tzdata \
 && rm -rf /var/lib/apt/lists/* \
 && rm -f /usr/lib/*/vips-modules-*/vips-magick.so \
 && ! vips -l foreign | grep -q magickload \
 && for d in /etc/ImageMagick-*; do printf '%s\n' \
      '<policymap>' \
      '  <policy domain="delegate" rights="none" pattern="*"/>' \
      '  <policy domain="module" rights="none" pattern="*"/>' \
      '  <policy domain="coder" rights="none" pattern="*"/>' \
      '  <policy domain="filter" rights="none" pattern="*"/>' \
      '  <policy domain="path" rights="none" pattern="@*"/>' \
      '  <policy domain="url" rights="none" pattern="*"/>' \
      '</policymap>' > "$d/policy.xml"; done
COPY --from=server /files /usr/local/bin/files
COPY --from=web /web/dist /app/web
# the catalogs of the pages the server words itself (tools/scripts/i18n/i18n build)
COPY server/locales /app/locales
ENV FILES_DATA=/data FILES_USERS_ROOT=/users FILES_WEB=/app/web FILES_LOCALES=/app/locales FILES_BIND=0.0.0.0:8080 TZ=UTC RUST_LOG=info
EXPOSE 8080
USER 1000:1000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD curl -fsS -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/api/me | grep -q 401 || exit 1
CMD ["files", "serve"]
