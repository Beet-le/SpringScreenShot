# Shared by the Linux entry points; compatible with GNU Bash.
set -euo pipefail
snow_repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
snow_die() { printf '%s\n' "$*" >&2; exit 1; }
snow_require_linux() {
    [[ "$(uname -s)" == Linux ]] || snow_die 'This entry point requires Linux.'
}
snow_default_arch() {
    case "$(uname -m)" in
        x86_64) printf x64 ;;
        *) snow_die 'Unsupported host architecture. Only Linux x64 is supported for now.' ;;
    esac
}
snow_load_qt_policy() {
    snow_qt_version="$(python3 "$snow_repo_root/scripts/validate-static-qt.py" --print-version)" || snow_die 'The Qt toolchain policy is invalid.'
}
snow_require_cmake() {
    local version
    version="$(cmake --version | head -n 1)"
    if [[ ! "$version" =~ ^cmake[[:space:]]version[[:space:]]([0-9]+)\.([0-9]+) ]] ||
        (( BASH_REMATCH[1] < 4 || (BASH_REMATCH[1] == 4 && BASH_REMATCH[2] < 2) )); then
        snow_die "CMake 4.2 or newer is required; found: ${version:-unknown}"
    fi
}
snow_require_rust() {
    local minimum version
    minimum="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["rustMinimum"])' \
        "$snow_repo_root/scripts/build-toolchain.json")"
    version="$(cd "$snow_repo_root" && rustc --version)" || snow_die 'Unable to determine the active Rust version.'
    python3 - "$version" "$minimum" <<'PY' || snow_die "Rust $minimum or newer is required; found: $version"
import re
import sys

match = re.match(r"rustc (\d+)\.(\d+)\.(\d+)", sys.argv[1])
minimum = tuple(map(int, sys.argv[2].split(".")))
sys.exit(0 if match and tuple(map(int, match.groups())) >= minimum else 1)
PY
}
snow_select_preset() {
    snow_preset="${1:-snow-shot-linux-$(snow_default_arch)-debug}"
    [[ "$snow_preset" =~ ^snow-shot-linux-(x64)-(debug|performance|release|fast)$ ]] ||
        snow_die "Unsupported Linux preset: $snow_preset"
    snow_arch=x64
    snow_rust_target=x86_64-unknown-linux-gnu
    snow_vcpkg_triplet=x64-linux-snow-shot
    snow_vcpkg_installed="$snow_repo_root/.tools/linux/installed/dynamic"
    snow_build_dir="$snow_repo_root/build/$snow_preset"
}
snow_setup_qt() {
    # Linux builds use the official shared Qt kit installed by aqtinstall
    # (linux desktop <version> linux_gcc_64) or the Qt online installer.
    snow_qt_dir="${Qt6_DIR:-${SNOW_QT_DIR:-$HOME/Qt/$snow_qt_version/gcc_64/lib/cmake/Qt6}}"
    [[ -f "$snow_qt_dir/Qt6Config.cmake" ]] || snow_die \
        "Set Qt6_DIR to the Qt $snow_qt_version linux_gcc_64 lib/cmake/Qt6 directory. Install it with: python3 -m aqt install-qt linux desktop $snow_qt_version linux_gcc_64 -O \"\$HOME/Qt\""
    snow_qt_dir="$(cd "$snow_qt_dir" && pwd)"
    local candidate marker_found=0
    for candidate in "$snow_qt_dir/Qt6ConfigVersionImpl.cmake" "$snow_qt_dir/Qt6ConfigVersion.cmake"; do
        if [[ -f "$candidate" ]] && grep -Fq "PACKAGE_VERSION \"$snow_qt_version\"" "$candidate"; then
            marker_found=1
        fi
    done
    [[ "$marker_found" == 1 ]] || snow_die \
        "Qt $snow_qt_version is required; found a different or unknown Qt version in $snow_qt_dir."
    export Qt6_DIR="$snow_qt_dir"
}
snow_setup_tools() {
    export PATH="$snow_repo_root/.tools/linux-dev/bin:$PATH"
    for tool in cmake ninja cargo rustc rustup pkg-config python3; do
        command -v "$tool" >/dev/null || snow_die "Missing $tool. Install the prerequisites listed in docs/linux-build.md."
    done
    snow_require_cmake
    snow_require_rust
    snow_load_qt_policy
    snow_setup_qt
    export CARGO_NET_GIT_FETCH_WITH_CLI=true
}
snow_require_initialized_submodules() {
    if git -C "$snow_repo_root" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
        if git -C "$snow_repo_root" submodule status --recursive | grep -q '^-'; then
            snow_die 'Git submodules are not initialized. Run: git submodule update --init --recursive'
        fi
    fi
    local required_file
    for required_file in \
        snow-crates/crates/simd-paddle-ocr-rs/rust-toolchain.toml \
        snow-draw-engine/Cargo.toml \
        snow_draw_qt/CMakeLists.txt; do
        [[ -f "$snow_repo_root/$required_file" ]] ||
            snow_die "Missing $required_file. Run: git submodule update --init --recursive"
    done
}
snow_cache_aligned() {
    local cache_path="$1"
    local cached_qt
    [[ -f "$cache_path" ]] || return 1
    cached_qt="$(sed -n 's/^Qt6_DIR:[^=]*=//p' "$cache_path" | head -n 1)"
    [[ "$cached_qt" == "$snow_qt_dir" ]] &&
        grep -Eq "^VCPKG_TARGET_TRIPLET:.*=$snow_vcpkg_triplet$" "$cache_path" &&
        grep -Fqx "VCPKG_INSTALLED_DIR:PATH=$snow_vcpkg_installed" "$cache_path" &&
        grep -Fqx "CMAKE_HOME_DIRECTORY:INTERNAL=$snow_repo_root" "$cache_path" &&
        grep -Fqx 'CMAKE_GENERATOR:INTERNAL=Ninja' "$cache_path"
}
