# Dockerfile for Android UI MCP Server — development & testing image.
#
# The Tauri desktop app requires a display and platform APIs that don't run
# inside a container, so this image is intended for:
#   - Running the full `npm run verify` suite (lint, clippy, fmt, deny, machete, tests)
#   - Building the Rust crates (mcp-server, mcp-common, android-mcp-proxy)
#   - Building the UI bundle (vite)
#   - Running e2e tests against the proxy + MCP TCP listener (no GUI)
#
# Usage:
#   docker build -t android-ui-mcp-server:dev .
#   docker run --rm android-ui-mcp-server:dev npm run verify
#   docker run --rm android-ui-mcp-server:dev cargo test --workspace
#   docker run --rm android-ui-mcp-server:dev npm run test:unit:run
#
# The image does NOT build the Tauri app or the Windows installer — those
# require platform-specific toolchains (MSVC, macOS SDK) and are handled by
# the CI matrix workflows.

FROM node:20-bookworm-slim

# Install Rust toolchain (stable) + system deps for native modules.
RUN apt-get update && apt-get install -y --no-install-recommends \
    curl \
    ca-certificates \
    build-essential \
    pkg-config \
    libssl-dev \
    git \
    && rm -rf /var/lib/apt/lists/*

# Install Rust via rustup (stable toolchain + clippy + rustfmt).
ENV RUSTUP_HOME=/usr/local/rustup
ENV CARGO_HOME=/usr/local/cargo
ENV PATH=/usr/local/cargo/bin:${PATH}
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --component clippy,rustfmt

# Install Rust quality tools used by `npm run verify`.
RUN cargo install cargo-deny --version 0.20.2 --locked \
    && cargo install cargo-machete --version 0.9.2 --locked

WORKDIR /app

# Copy package manifests first for better layer caching.
COPY package.json package-lock.json ./
RUN npm ci

# Copy the rest of the source.
COPY . .

# Pre-build the Rust workspace to warm the cargo cache.
RUN cargo build --workspace || true

# Default command: run the full verification suite.
CMD ["npm", "run", "verify"]
