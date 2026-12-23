FROM node:24-trixie-slim AS dashboard
WORKDIR /ui
COPY ui/package.json ui/package-lock.json ./
RUN npm ci --no-fund --no-audit
COPY ui/ ./
COPY docs/manual /docs/manual
RUN npm run build

FROM rust:1.98-trixie AS build
ARG CARGO_BUILD_JOBS=8
ARG SSP_APP_FEATURES="mimalloc"
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY migrations migrations
COPY docs/manual docs/manual
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p ssp-app ${SSP_APP_FEATURES:+--features "$SSP_APP_FEATURES"} \
    && install -m 0755 target/release/ssp-app /usr/local/bin/ssp-app

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*
RUN groupadd --gid 10001 ssp \
    && useradd --uid 10001 --gid 10001 --home-dir /app --no-create-home --shell /usr/sbin/nologin ssp \
    && install -d -o 10001 -g 10001 -m 0750 /app/data
COPY --from=build /usr/local/bin/ssp-app /usr/local/bin/ssp-app
COPY --from=dashboard /ui/dist /app/ui/dist
ENV TZ=Asia/Kolkata
USER 10001:10001
EXPOSE 47450
ENTRYPOINT ["/usr/local/bin/ssp-app"]
