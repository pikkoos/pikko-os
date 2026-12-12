# Debug image for hunting compositor crashes: the rig image plus Ubuntu's
# wlroots and labwc sources rebuilt with AddressSanitizer, under /opt/asan.
# A use-after-free in the compositor then stops it with the stack that freed
# the memory, even when the unlucky run would have survived.
#   docker build -t pikko-rig-asan - <os/pikko-labwc/debug/asan.Dockerfile
# (FROM needs the pikko-rig image: desktop/docker/rig-run.sh true builds it.)
# Run the rig tests against it with
#   RIG_IMAGE=pikko-rig-asan RIG_LABWC=/opt/asan/labwc-asan.sh desktop/docker/rig-run.sh ...
FROM pikko-rig
USER root
ENV DEBIAN_FRONTEND=noninteractive
RUN sed -i 's/^Types: deb$/Types: deb deb-src/' /etc/apt/sources.list.d/ubuntu.sources \
 && apt-get update \
 && apt-get build-dep -y wlroots labwc \
 && apt-get install -y --no-install-recommends libasan8 gdb \
 && rm -rf /var/lib/apt/lists/*
RUN apt-get update && mkdir /build && cd /build \
 && apt-get source wlroots \
 && cd wlroots-*/ \
 && meson setup b --prefix=/opt/asan --buildtype=debugoptimized -Db_sanitize=address -Db_lundef=false -Dexamples=false \
 && ninja -C b install
RUN apt-get update && cd /build \
 && apt-get source labwc \
 && cd labwc-*/ \
 && PKG_CONFIG_PATH=$(echo /opt/asan/lib/*/pkgconfig) \
    meson setup b --prefix=/opt/asan --buildtype=debugoptimized -Db_sanitize=address -Db_lundef=false \
 && ninja -C b install
RUN printf '%s\n' '#!/bin/bash' \
      'export LD_LIBRARY_PATH="$(echo /opt/asan/lib/*)"' \
      'export ASAN_OPTIONS=detect_leaks=0:abort_on_error=1:log_path=${RIG_OUT:-/tmp}/asan' \
      'exec /opt/asan/bin/labwc "$@"' > /opt/asan/labwc-asan.sh \
 && chmod 755 /opt/asan/labwc-asan.sh
