# Headless test rig for the Pikko desktop: labwc on the wlroots headless
# backend, GTK 4 + gtk4-layer-shell + WebKitGTK 6, grim, wtype, wlr-randr,
# AT-SPI and python3-dbusmock. No GPU and no screen.
# Nothing is copied in: desktop/docker/rig-run.sh mounts the repository at /src.
#   desktop/docker/rig-run.sh desktop/docker/rig/selftest.sh
FROM ubuntu:26.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl pkg-config procps \
      dbus-daemon \
      labwc \
      libgtk-4-dev libgtk4-layer-shell-dev libwebkitgtk-6.0-dev \
      grim wtype wlr-randr \
      python3-dbusmock python3-pyatspi gir1.2-atspi-2.0 at-spi2-core \
      python3-gi python3-pil libnotify-bin \
      mesa-libgallium libgl1-mesa-dri libegl1 \
      shellcheck \
      wayland-utils xkb-data libxkbcommon-dev libglib2.0-bin gir1.2-gtk-4.0 gir1.2-webkit-6.0 jq \
 && rm -rf /var/lib/apt/lists/*

# Tests run as the image's unprivileged `ubuntu` user (rig-run.sh), so the
# toolchain lives outside /root and cargo's home belongs to that user.
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo
ENV PATH=/usr/local/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --profile minimal --default-toolchain 1.93.1 \
           --component rustfmt,clippy \
 && chown -R ubuntu:ubuntu "$CARGO_HOME"

WORKDIR /src
CMD ["bash"]
