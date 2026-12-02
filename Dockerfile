FROM rust:1.100-bookworm AS build
WORKDIR /game
RUN rustup target add wasm32-unknown-unknown

# The CLI must match the wasm-bindgen crate in Cargo.lock.
RUN cargo install --locked wasm-bindgen-cli --version 0.2.130
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY assets/ assets/
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/game/target \
    cargo build --locked --release --target wasm32-unknown-unknown && \
    wasm-bindgen --target web --no-typescript --out-dir /site --out-name game \
        target/wasm32-unknown-unknown/release/bevy-tdfd.wasm

FROM caddy:2-alpine
COPY --from=build /site/ /usr/share/caddy/
COPY assets/ /usr/share/caddy/assets/
COPY web/index.html /usr/share/caddy/index.html
