FROM rust:1-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends libasound2-dev pkg-config
WORKDIR /src
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends libasound2 && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/eco-server /usr/local/bin/
USER nobody
ENTRYPOINT ["eco-server"]
