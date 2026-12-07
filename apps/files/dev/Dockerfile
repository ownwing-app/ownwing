# Development + build image for the Files server: the Rust toolchain plus the tools thumbnails use at
# run time (libvips for pictures and PDFs, ffmpeg for video frames, poppler as a PDF fallback).
# Used by scripts/dev.sh; the runtime image installs the same tools.
FROM rust:1.100.0-trixie
# Like the runtime image, no ImageMagick loader in libvips and a policy that denies every coder
# (see ../Dockerfile), so the thumbnail tests run with the same decoders.
RUN apt-get update && apt-get install -y --no-install-recommends \
      libvips-tools libheif-plugin-libde265 libheif-plugin-x265 ffmpeg poppler-utils sqlite3 zip unzip \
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
ENV CARGO_HOME=/cargo CARGO_TARGET_DIR=/target
WORKDIR /src
