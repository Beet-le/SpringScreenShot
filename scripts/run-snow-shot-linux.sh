#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/snow-linux-environment.sh"
if [[ "${1:-}" == --help ]]; then
    echo 'Usage: run-snow-shot-linux.sh [Linux-preset] [--clean] [--no-build] [-- APP_ARGUMENTS...]'
    echo '--no-build launches the existing build output without rebuilding it.'
    exit 0
fi
snow_require_linux
preset=''
if [[ $# -gt 0 && "$1" != --* ]]; then preset="$1"; shift; fi
snow_select_preset "$preset"
clean=false
build=true
while [[ $# -gt 0 ]]; do
    case "$1" in
        --clean) clean=true; shift ;;
        --no-build) build=false; shift ;;
        --) shift; break ;;
        *) snow_die "Unknown argument: $1" ;;
    esac
done
if [[ "$build" == false && "$clean" == true ]]; then
    snow_die '--clean cannot be combined with --no-build'
fi
executable="$snow_build_dir/snow_shot/snow_shot"
if [[ "$build" == true ]]; then
    build_args=("$snow_preset" --target snow_shot)
    if [[ "$clean" == true ]]; then build_args+=(--clean); fi
    "$(dirname "$0")/build-linux.sh" "${build_args[@]}"
fi
[[ -x "$executable" ]] || snow_die "Snow Shot was not found for $snow_preset ($executable). Run without --no-build to build it."
if [[ "${XDG_SESSION_TYPE:-}" == wayland || -n "${WAYLAND_DISPLAY:-}" ]]; then
    printf 'Warning: a Wayland session was detected. Snow Shot requires an X11/Xorg session for screen capture.\n' >&2
fi
exec "$executable" "$@"
