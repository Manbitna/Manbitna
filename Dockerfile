# syntax=docker/dockerfile:1.7
#
# The local demo (feature 010 US3; research R10): the demo school's dev server, the migration tool and the
# template seed, in one small image. `compose.yaml` runs it next to a throwaway PostgreSQL 17.
#
#   docker compose up --build        # then open http://localhost:8787
#
# Tags are pinned on purpose: the demo must build the same way next year. Bumping one is a change.

# ---- build ------------------------------------------------------------------------------------------------
FROM rust:1-bookworm AS build

WORKDIR /src

# The workspace's release profile is tuned for the Cloudflare Worker (size, fat LTO, one codegen unit): right
# for wasm, slow for a local binary. The demo builds for speed instead; nothing here ships to production.
ARG CARGO_PROFILE_RELEASE_OPT_LEVEL=2
ARG CARGO_PROFILE_RELEASE_STRIP=true
ENV CARGO_INCREMENTAL=0 \
    CARGO_PROFILE_RELEASE_OPT_LEVEL=${CARGO_PROFILE_RELEASE_OPT_LEVEL} \
    CARGO_PROFILE_RELEASE_LTO=false \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
    CARGO_PROFILE_RELEASE_STRIP=${CARGO_PROFILE_RELEASE_STRIP}

COPY . .

# BuildKit cache mounts keep the crates and the compiled dependencies between builds (the first build is
# about 8 minutes, the next ones a fraction of that).
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p devserver -p migrate -p seed --features devserver/demo \
 && mkdir -p /out \
 && cp target/release/devserver target/release/migrate target/release/seed /out/

# ---- run --------------------------------------------------------------------------------------------------
FROM debian:bookworm-slim AS run

# Never root: the demo needs no privilege.
RUN useradd --system --uid 10001 --create-home --home-dir /home/manbitna manbitna

WORKDIR /app

COPY --from=build /out/ /usr/local/bin/
# Fonts, htmx and icons are vendored in static/, so nothing is fetched once the image is built.
COPY static ./static
COPY migrations ./migrations
COPY locales ./locales
COPY tools/demo/entrypoint.sh /usr/local/bin/demo-entrypoint

ENV MANBITNA_ROOT=/app \
    MANBITNA_DEMO=1 \
    MANBITNA_BIND=0.0.0.0 \
    MANBITNA_PORT=8787

USER manbitna

EXPOSE 8787

# The entrance answers once the database is migrated and the template written.
HEALTHCHECK --interval=5s --timeout=3s --start-period=20s --retries=60 \
    CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/${MANBITNA_PORT} && printf 'GET / HTTP/1.0\\r\\nHost: localhost\\r\\n\\r\\n' >&3 && head -n1 <&3 | grep -q ' 200 '"]

ENTRYPOINT ["demo-entrypoint"]
