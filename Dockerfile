# syntax=docker/dockerfile:1
# Office Agent — image kecil untuk STB (ARM64 via buildx).
# Build:  docker buildx build --platform linux/arm64 -t office-agent .
# Jalankan: docker compose up -d   (lihat docker-compose.yml)

FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /build
COPY server/ server/
COPY worker/skills/manifest.json worker/skills/manifest.json
RUN cd server && cargo build --release && strip target/release/office-agent-server

FROM alpine:3
RUN apk add --no-cache ca-certificates tzdata
WORKDIR /app
COPY --from=build /build/server/target/release/office-agent-server /app/office-agent-server
COPY web/ /app/web/
COPY worker/inbox/_template/ /app/worker/inbox/_template/
ENV VO_DATA_DIR=/data \
    VO_WEB_DIR=/app/web \
    VO_WORKER_DIR=/data/worker \
    VO_PORT=8090
EXPOSE 8090
VOLUME ["/data"]
ENTRYPOINT ["/app/office-agent-server"]
