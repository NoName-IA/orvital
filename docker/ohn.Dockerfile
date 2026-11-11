# Nodo de salud a bordo (OHN): compilación reproducible + imagen mínima.
FROM rust:1-slim-trixie AS build
WORKDIR /src/onboard
COPY onboard/ ./
RUN cargo build --release --locked -p orv-ohn

FROM debian:trixie-slim
RUN useradd --system --uid 10001 orvital
COPY --from=build /src/onboard/target/release/orv-ohn /usr/local/bin/orv-ohn
USER orvital
ENTRYPOINT ["orv-ohn"]
CMD ["--help"]
