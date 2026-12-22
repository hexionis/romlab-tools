# syntax=docker/dockerfile:1
FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    rustup target add wasm32-unknown-unknown \
    && cargo web \
    && cargo build --release --locked -p romlab-server \
    && mv dist /dist \
    && cp target/release/romlab-server /romlab-server

FROM gcr.io/distroless/cc-debian13:nonroot
WORKDIR /app
COPY --from=build /romlab-server /app/romlab-server
COPY --from=build /dist /app/dist
ENV PORT=8080
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=4s --start-period=10s --retries=3 CMD ["/app/romlab-server", "health"]
ENTRYPOINT ["/app/romlab-server"]
