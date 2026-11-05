FROM rust:1.98-trixie AS build
ARG CARGO_BUILD_JOBS=8
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p ssp-feed \
    && install -m 0755 target/release/ssp-feed /usr/local/bin/ssp-feed

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*
RUN groupadd --gid 10001 ssp \
    && useradd --uid 10001 --gid 10001 --home-dir /app --no-create-home --shell /usr/sbin/nologin ssp
COPY --from=build /usr/local/bin/ssp-feed /usr/local/bin/ssp-feed
ENV TZ=Asia/Kolkata MALLOC_ARENA_MAX=1 MALLOC_MMAP_THRESHOLD_=131072
USER 10001:10001
EXPOSE 47451
ENTRYPOINT ["/usr/local/bin/ssp-feed"]
