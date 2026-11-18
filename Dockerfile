FROM rust:1.99-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/api ./apps/api
COPY migrations ./migrations

ARG CARGO_FEATURES=""
RUN if [ -n "$CARGO_FEATURES" ]; then \
      cargo build --release --features "$CARGO_FEATURES" --bin reconly-api --bin reconly-migrate; \
    else \
      cargo build --release --bin reconly-api --bin reconly-migrate; \
    fi

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl poppler-utils tesseract-ocr tesseract-ocr-eng \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home reconly

COPY --from=builder /app/target/release/reconly-api /usr/local/bin/reconly-api
COPY --from=builder /app/target/release/reconly-migrate /usr/local/bin/reconly-migrate

USER reconly
EXPOSE 8080

ENV PORT=8080
HEALTHCHECK --interval=10s --timeout=3s --start-period=15s --retries=5 \
    CMD curl -fsS http://localhost:8080/ready || exit 1
CMD ["reconly-api"]
