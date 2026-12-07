# syntax=docker/dockerfile:1
# The MCP gateway: one Rust binary (`mcp`). Built by the OwnWing stack (`./ownwing up --build`):
# compose.yaml passes the SDK (`sdk`) as an extra build context, since the server uses it by path.
# By hand, from the repo root:  docker build --build-context sdk=packages/sdk -t ownwing-mcp apps/mcp
FROM rust:1.100.0-trixie AS server
COPY --from=sdk rust /src/packages/sdk/rust
COPY server/ /src/apps/mcp/server/
WORKDIR /src/apps/mcp/server
RUN --mount=type=cache,id=mcp-cargo,sharing=locked,target=/usr/local/cargo/registry \
    --mount=type=cache,id=mcp-target,sharing=locked,target=/src/apps/mcp/server/target \
    cargo build --release --locked --bin mcp && cp target/release/mcp /mcp

FROM debian:trixie-20261123-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=server /mcp /usr/local/bin/mcp
ENV MCP_BIND=0.0.0.0:8080 RUST_LOG=info
EXPOSE 8080
USER 65534:65534
CMD ["mcp"]
