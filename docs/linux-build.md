# Building and Packaging Snow Shot on Linux

Linux support targets Ubuntu 24.04 or newer on x86_64. Screen capture uses X11;
run Snow Shot from an "Ubuntu on Xorg" session when the desktop defaults to
Wayland. Screen recording encodes H.264 through FFmpeg and libx264; the
automatic updater and crash reporting are disabled in the Linux build.

## Prerequisites

Install the build tools and X11 development dependencies:

```bash
sudo apt install -y build-essential ninja-build pkg-config python3 curl zip unzip tar \
    patchelf dpkg-dev autoconf automake libtool xvfb \
    libx11-dev libx11-xcb-dev libxcb1-dev libxcb-cursor-dev libxcb-icccm4-dev \
    libxcb-image0-dev libxcb-keysyms1-dev libxcb-randr0-dev libxcb-render-util0-dev \
    libxcb-shape0-dev libxcb-shm0-dev libxcb-sync-dev libxcb-xfixes0-dev \
    libxcb-xinerama0-dev libxcb-xinput-dev libxcb-xkb-dev libxkbcommon-dev \
    libxkbcommon-x11-dev libgl1-mesa-dev libegl1-mesa-dev libdbus-1-dev \
    libfontconfig1-dev libfreetype-dev libglib2.0-dev libxi-dev libsm-dev libice-dev \
    libssl-dev liblzma-dev libbz2-dev libzstd-dev
```

The toolchain versions are pinned by `scripts/build-toolchain.json` and
`scripts/qt-toolchain.json`:

- CMake 4.2 or newer and Ninja.
- Rust (rustup) with the stable toolchain from `scripts/build-toolchain.json` plus
  the OCR nightly toolchain pinned by `snow-crates/crates/simd-paddle-ocr-rs/rust-toolchain.toml`.
- Shared Qt 6.12.0 desktop kit (`linux_gcc_64`). Install it with aqtinstall:

  ```bash
  python3 -m aqt install-qt linux desktop 6.12.0 linux_gcc_64 -O "$HOME/Qt"
  ```

  The scripts look for Qt under `$HOME/Qt/6.12.0/gcc_64`; point `Qt6_DIR` at the
  `lib/cmake/Qt6` directory to use another location.

Git submodules must be initialized before building:

```bash
git submodule update --init --recursive
```

## Scripts

| Script | Purpose |
| --- | --- |
| `scripts/bootstrap-linux.sh [preset]` | Validates the toolchains and Qt kit and installs the vcpkg dependencies for the `x64-linux-snow-shot` triplet. |
| `scripts/build-linux.sh [preset] [--target T] [--parallel N] [--clean]` | Configures and builds a preset. Defaults to the `snow-shot` target. |
| `scripts/run-snow-shot-linux.sh [preset] [--no-build] [-- APP_ARGS...]` | Builds (unless `--no-build`) and launches Snow Shot, warning when a Wayland session is detected. |
| `scripts/package-snow-shot-linux.sh [snow-shot-linux-x64-release] [--skip-build]` | Builds the release preset and creates the `.tar.gz` and `.deb` packages. |
| `scripts/test-linux-build-support.py` | Contract tests for the Linux presets, CMake gates, and scripts. |

Presets: `snow-shot-linux-x64-{debug,performance,release,fast}`. The debug preset
builds tests; `snow-shot-linux-x64-release` configures packaging and disables
tests and benchmarks. `.tools/linux-dev/bin` takes precedence on
`PATH` so the repository can pin CMake; `cargo` and `rustup` come from rustup.

## Testing

Run only the tests that cover your change, for example:

```bash
ctest --preset test-snow-shot-linux-x64-debug -R snow-shot-<feature>
```

Use `xvfb-run` for offscreen runs. Linux-scoped Rust tests run per crate from
`snow-crates/`; `snow-crates/crates/snow-capture` includes X11 injection tests
that need an X server (for example Xvfb with XTest enabled).

## Packaging

`scripts/package-snow-shot-linux.sh` requires a Release cache with
`SNOW_APPS_PACKAGE_SNOW_SHOT=ON`, `SNOW_SHOT_ENABLE_RECORDING=ON`, tests and
benchmarks off, and the `x64-linux-snow-shot` triplet. It runs
`cpack --preset package-snow-shot-linux-x64-release` and verifies both outputs
in `build/snow-shot-linux-x64-release/`:

- `snow-shot-<version>-linux-x64.tar.gz` — relocatable archive whose top-level
  directory contains `opt/snow-shot/{bin,lib,share}`.
- `snow-shot_<version>_amd64.deb` — installs the same tree under `/opt/snow-shot`
  and adds `/usr/bin/snow-shot`, a desktop entry, and the application icon.

Both packages are staged by `cmake/SnowShotLinuxPackage.cmake` and
`cmake/SnowShotLinuxDeploy.cmake.in`:

- `snow_shot`, `snow-ocr-process`, and the MCP bridge are installed to `bin/`,
  with the QR models under `bin/assets/qrcode` and license notices under
  `share/snow-shot/licenses`.
- `file(GET_RUNTIME_DEPENDENCIES)` collects the transitive closure of Qt and
  vcpkg shared libraries into `lib/`; system libraries stay on the host.
- The Qt plugins needed on X11 (`platforms/libqxcb.so`, input contexts, GL
  integrations, image formats, TLS, network information, SVG icon engine) are
  copied to `lib/qt6/plugins` and `bin/qt.conf` points Qt at the bundled layout.
- `patchelf` rewrites the runpath of every bundled ELF to `$ORIGIN` relative
  paths so the tree has no build-host paths.
- `dpkg-shlibdeps` computes the Debian `Depends` field from the staged binaries;
  Qt and vcpkg libraries inside the package are skipped while their system
  dependencies are recorded.

Without a Linux OCR asset manifest the Linux build installs the OCR worker but
OCRed text requires the runtime assets to be provisioned; see the OCR asset
documentation for the manifest format.
