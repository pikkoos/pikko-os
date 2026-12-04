# Builds the pikko and pikko-desktop .debs inside Ubuntu 26.04, then installs
# and tests them in a clean image (desktop/docker/package-test.sh). From the
# repository root:
#   docker build -f desktop/docker/package.Dockerfile -t pikko-desktop-pkg .
#   docker run --rm pikko-desktop-pkg
# The test image holds the debs in /debs (CI copies them out and uploads them).
# Pinned, as ui.Dockerfile's base is (the same digest).
FROM ubuntu:26.04@sha256:d66b366dac61b575bee2aef07e9c26e8070096fbe84a3d4d3eb0da069b5d76db AS build
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl pkg-config \
      libgtk-4-dev libgtk4-layer-shell-dev libwebkitgtk-6.0-dev \
      nodejs npm \
 && rm -rf /var/lib/apt/lists/*
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain 1.93.1
ENV PATH=/root/.cargo/bin:$PATH
RUN cargo install cargo-deb --version ~2.12 --locked
WORKDIR /src
COPY core/ core/
COPY desktop/ desktop/
# The shell builds pikko-wl-protocols, whose bindings read these XML files.
COPY os/pikko-labwc/protocols/ os/pikko-labwc/protocols/
# pikko (agentd and the pikko command), which pikko-desktop depends on.
RUN cargo build --release --locked --manifest-path core/Cargo.toml -p agentd -p pikko-cli \
 && cargo deb --manifest-path core/Cargo.toml -p agentd --no-build --output /out/
# The shipped crates only: never rig-probe, never the test-hooks feature.
# pikko-shell's build.rs builds the UI (npm ci, node build.mjs) and embeds it.
RUN cargo build --release --locked --manifest-path desktop/Cargo.toml -p pikko-shell -p pikko-session \
 && cargo deb --manifest-path desktop/Cargo.toml -p pikko-shell --no-build --output /out/

FROM ubuntu:26.04@sha256:d66b366dac61b575bee2aef07e9c26e8070096fbe84a3d4d3eb0da069b5d76db AS test
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      binutils desktop-file-utils libglib2.0-bin lintian procps python3 systemd \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /out/ /debs/
# The UI build pikko-shell embedded (package-test.sh checks it has no test page).
COPY --from=build /src/desktop/ui/dist/ /ui-dist/
COPY desktop/docker/package-test.sh /package-test.sh
CMD ["bash", "/package-test.sh"]
