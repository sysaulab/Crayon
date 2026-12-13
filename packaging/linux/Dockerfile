# Linux build environment for Crayon: installs the native development
# libraries that the app's `-sys` crates (ALSA, libudev, GTK3, libxdo, Wayland)
# probe at build time. Built per-architecture (arm64 native, amd64 emulated).

FROM rust:bookworm

RUN apt-get update && apt-get install -y --no-install-recommends \
        libasound2-dev \
        libudev-dev \
        libgtk-3-dev \
        libxdo-dev \
        libwayland-dev \
        pkg-config \
    && rm -rf /var/lib/apt/lists/*

# Both Linux std targets so one image can build either architecture natively.
RUN rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu

WORKDIR /app
