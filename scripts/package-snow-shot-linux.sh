#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/snow-linux-environment.sh"
if [[ "${1:-}" == --help ]]; then
    echo 'Usage: package-snow-shot-linux.sh [snow-shot-linux-x64-release] [--parallel JOBS] [--skip-build]'
    echo 'Builds Linux .tar.gz and .deb packages from the release preset.'
    exit 0
fi
snow_require_linux
preset=''
if [[ $# -gt 0 && "$1" != --* ]]; then preset="$1"; shift; fi
snow_select_preset "${preset:-snow-shot-linux-$(snow_default_arch)-release}"
[[ "$snow_preset" == *-release ]] || snow_die 'Packaging requires a Linux release preset.'
parallelism=4
skip_build=0
while [[ $# -gt 0 ]]; do
    case "$1" in
        --parallel) [[ $# -ge 2 ]] || snow_die '--parallel needs a positive integer'; parallelism="$2"; shift 2 ;;
        --skip-build) skip_build=1; shift ;;
        *) snow_die "Unknown argument: $1" ;;
    esac
done
[[ "$parallelism" =~ ^[1-9][0-9]*$ ]] || snow_die '--parallel needs a positive integer'
snow_setup_tools
if [[ "$skip_build" == 0 ]]; then
    "$snow_repo_root/scripts/build-linux.sh" "$snow_preset" --target snow_shot --parallel "$parallelism"
fi
cache="$snow_build_dir/CMakeCache.txt"
[[ -f "$cache" ]] || snow_die "CMake cache was not found: $cache"
for entry in \
    'CMAKE_BUILD_TYPE:STRING=Release' \
    'SNOW_APPS_BUILD_TESTS:BOOL=OFF' \
    'SNOW_APPS_BUILD_BENCHMARKS:BOOL=OFF' \
    'SNOW_APPS_PACKAGE_SNOW_SHOT:BOOL=ON' \
    'SNOW_SHOT_ENABLE_RECORDING:BOOL=ON'; do
    grep -Fqx "$entry" "$cache" || snow_die "Release cache is not production-safe; missing '$entry'."
done
grep -Eq "^VCPKG_TARGET_TRIPLET:.*=$snow_vcpkg_triplet$" "$cache" ||
    snow_die 'Release cache does not use the Linux vcpkg triplet.'
cd "$snow_repo_root"
cpack --preset "package-$snow_preset"
version="$(sed -n 's/^set(SNOW_SHOT_VERSION "\([^"]*\)").*/\1/p' "$snow_repo_root/CMakeLists.txt")"
numeric_version="${version%%-*}"
case "$snow_arch" in
    x64) debian_architecture=amd64 ;;
    arm64) debian_architecture=arm64 ;;
    *) snow_die "Unsupported Debian architecture for $snow_arch" ;;
esac
archive="$snow_build_dir/SpringScreenShot-$version-linux-${snow_arch}.tar.gz"
[[ -f "$archive" ]] || snow_die "The packaged archive was not found: $archive"
package="$snow_build_dir/SpringScreenShot_${numeric_version}_${debian_architecture}.deb"
[[ -f "$package" ]] || snow_die "The packaged Debian package was not found: $package"
printf 'Created %s\n' "$archive"
printf 'Created %s\n' "$package"
