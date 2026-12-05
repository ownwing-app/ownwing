# Development + build image for photos-server: Rust toolchain plus the native libraries the server links
# (libvips with HEIF/WebP/AVIF, ffmpeg, exiftool). Used by scripts/dev.sh; the runtime image reuses the same apt set.
FROM rust:1.100.0-trixie
RUN apt-get update && apt-get install -y --no-install-recommends \
      libvips-dev libvips-tools libheif-dev libheif-examples libheif-plugin-x265 libheif-plugin-libde265 libheif-plugin-aomenc libheif-plugin-dav1d \
      libimage-exiftool-perl ffmpeg clang libclang-dev pkg-config inotify-tools sqlite3 \
    && rm -rf /var/lib/apt/lists/*
ENV CARGO_HOME=/cargo CARGO_TARGET_DIR=/target
WORKDIR /src
