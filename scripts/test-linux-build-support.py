#!/usr/bin/env python3
"""Linux build-support contract tests; no compiler, Qt, or network required."""
import json
import os
import re
import shutil
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PRESETS = json.loads((ROOT / 'CMakePresets.json').read_bytes())


def read(relative):
    return (ROOT / relative).read_text(encoding='utf-8')


def bash_executable():
    if os.name == 'nt':
        candidates = [
            Path(os.environ.get('ProgramFiles', 'C:/Program Files')) / 'Git/bin/bash.exe',
            Path(os.environ.get('LOCALAPPDATA', '')) / 'Programs/Git/bin/bash.exe',
        ]
        return next((str(path) for path in candidates if path.is_file()), None)
    return shutil.which('bash')


class PlatformGateFiles(unittest.TestCase):
    def test_platform_module_is_single_source_of_truth(self):
        content = read('cmake/SnowPlatform.cmake')
        for token in ('SNOW_PLATFORM_WINDOWS', 'SNOW_PLATFORM_MACOS', 'SNOW_PLATFORM_LINUX',
                      'SNOW_LINUX_ARCHITECTURE', 'SNOW_LINUX_PLATFORM', 'linux-x64',
                      'function(snow_platform_select', 'FATAL_ERROR'):
            self.assertIn(token, content)
        self.assertIn('set(SNOW_LINUX_PLATFORM "linux-arm64")', content)
        self.assertIn('set(SNOW_LINUX_PLATFORM "linux-x64")', content)

    def test_root_cmake_includes_platform_gate_before_subprojects(self):
        content = read('CMakeLists.txt')
        self.assertIn('cmake/SnowPlatform.cmake', content)
        self.assertIn('if(SNOW_APPS_PACKAGE_SNOW_SHOT AND SNOW_PLATFORM_LINUX)', content)
        self.assertIn('cmake/SnowShotLinuxPackage.cmake', content)
        # CPack NSIS must be Windows-only; non-Apple is no longer a Windows proxy.
        self.assertIn('if(SNOW_APPS_PACKAGE_SNOW_SHOT AND WIN32', content)
        self.assertNotIn('if(SNOW_APPS_PACKAGE_SNOW_SHOT AND NOT APPLE', content)
        self.assertIn('AND NOT SNOW_PLATFORM_LINUX', content)
        self.assertLess(content.index('cmake/SnowPlatform.cmake'),
                        content.index('add_subdirectory'))

    def test_linux_package_configuration(self):
        content = read('cmake/SnowShotLinuxPackage.cmake')
        self.assertIn('CPACK_GENERATOR "TGZ;DEB"', content)
        self.assertIn('SpringScreenShot-${SNOW_SHOT_VERSION}-${SNOW_LINUX_PLATFORM}', content)
        self.assertIn('CPACK_PACKAGING_INSTALL_PREFIX "/opt/snow-shot"', content)
        self.assertIn('CPACK_DEBIAN_PACKAGE_NAME "springscreenshot"', content)
        self.assertIn('SpringScreenShot_${SNOW_SHOT_VERSION_NUMERIC}_${_snow_debian_architecture}.deb',
                      content)
        self.assertIn('CPACK_DEBIAN_PACKAGE_SHLIBDEPS ON', content)
        self.assertIn('SnowShotLinuxDeploy.cmake.in', content)
        self.assertIn('install(SCRIPT', content)
        self.assertIn('include(CPack)', content)
        deploy = read('cmake/SnowShotLinuxDeploy.cmake.in')
        self.assertIn('GET_RUNTIME_DEPENDENCIES', deploy)
        self.assertIn('--set-rpath', deploy)
        self.assertIn('qt.conf', deploy)
        self.assertIn('snow-shot.desktop', deploy)
        # patchelf rewrites the bundled OCR worker in place, so the deploy
        # script must refresh the manifest's pinned size and SHA-256 after it.
        self.assertIn('asset-manifest.json', deploy)
        self.assertIn('runtime files 0 size', deploy)
        self.assertIn('runtime files 0 sha256', deploy)

    def test_workspace_triplet_dispatch_has_no_windows_fallback(self):
        content = read('cmake/SnowWorkspace.cmake')
        self.assertIn('elseif(SNOW_PLATFORM_LINUX)', content)
        self.assertIn('${SNOW_LINUX_ARCHITECTURE}-linux-snow-shot', content)
        self.assertIn('Unsupported platform for vcpkg triplet selection', content)
        self.assertNotRegex(content, r'else\(\)\s*\n\s*set\(_snow_default_triplet "x64-windows"\)')
        self.assertIn('^(x64|arm64)-(windows|linux)$', content)

    def test_updates_support_is_windows_only_with_linux_stub(self):
        content = read('cmake/SnowShotUpdates.cmake')
        self.assertIn('if(SNOW_PLATFORM_LINUX)', content)
        self.assertIn('updateservice_linux.cpp', content)
        self.assertNotIn('if(NOT APPLE AND', content)
        self.assertIn('if(WIN32 AND', content)
        self.assertTrue((ROOT / 'snow_shot/src/update/updateservice_linux.cpp').is_file())
        stub = read('snow_shot/src/update/updateservice_linux.cpp')
        self.assertIn('UpdateService::applyAtStartup', stub)
        self.assertIn('snow_shot/update/updateservice.h', stub)

    def test_diagnostics_support_has_linux_bridge(self):
        content = read('cmake/SnowDiagnostics.cmake')
        self.assertIn('diagnosticsbridge_linux.cpp', content)
        self.assertIn('if(SNOW_PLATFORM_LINUX)', content)
        bridge = read('snow-crates/crates/snow-ocr-process/native/diagnosticsbridge_linux.cpp')
        self.assertIn('diagnosticsbridge.h', bridge)
        self.assertIn('snow_diag_start', bridge)
        self.assertIn('snow_diag_shutdown', bridge)

    def test_rust_strip_directives_only_targets_windows_gnu(self):
        content = read('cmake/RustStaticLibrary.cmake')
        self.assertIn('windows-gnu$', content)
        self.assertNotRegex(content, r'MATCHES\s+"gnu\$"')


class LinuxBuildConfiguration(unittest.TestCase):
    def preset(self, name):
        for preset in PRESETS['configurePresets']:
            if preset['name'] == name:
                return preset
        self.fail(f'configure preset {name} is missing')

    def test_linux_triplet(self):
        content = read('cmake/vcpkg-overlay-triplets/x64-linux-snow-shot.cmake')
        self.assertIn('set(VCPKG_TARGET_ARCHITECTURE x64)', content)
        self.assertIn('set(VCPKG_CRT_LINKAGE dynamic)', content)
        self.assertIn('set(VCPKG_LIBRARY_LINKAGE dynamic)', content)
        self.assertIn('set(VCPKG_CMAKE_SYSTEM_NAME Linux)', content)
        # Without an explicit target system vcpkg treats the triplet as a Windows
        # target and rejects the non-Windows host.
        self.assertNotIn('VCPKG_CHAINLOAD_TOOLCHAIN_FILE', content)

    def test_linux_base_preset(self):
        base = self.preset('linux-base')
        self.assertTrue(base.get('hidden'))
        self.assertEqual(base['generator'], 'Ninja')
        self.assertEqual(base['condition'],
                         {'type': 'equals', 'lhs': '${hostSystemName}', 'rhs': 'Linux'})
        cache = base['cacheVariables']
        self.assertEqual(cache['VCPKG_TARGET_TRIPLET'], 'x64-linux-snow-shot')
        self.assertEqual(cache['VCPKG_INSTALLED_DIR'],
                         '${sourceDir}/.tools/linux/installed/dynamic')
        self.assertEqual(cache['VCPKG_OVERLAY_PORTS'], '${sourceDir}/cmake/vcpkg-overlay-ports')
        self.assertEqual(cache['VCPKG_OVERLAY_TRIPLETS'],
                         '${sourceDir}/cmake/vcpkg-overlay-triplets')
        self.assertEqual(cache['VCPKG_MANIFEST_FEATURES'], 'snow-shot')
        # Recording is enabled on every platform; presets do not override it.
        self.assertNotIn('SNOW_SHOT_ENABLE_RECORDING', cache)
        self.assertEqual(cache['SNOW_APPS_ENABLE_RELEASE_OPTIMIZATION'], 'OFF')
        self.assertEqual(cache['SNOW_APPS_BUILD_SNOW_SHOT_MINI'], 'OFF')
        self.assertEqual(cache['SNOW_APPS_BUILD_SNOW_SHOT'], 'ON')
        self.assertEqual(cache['SNOW_IMAGE_PROFILE'], 'redistributable')

    def test_linux_configure_presets(self):
        expected = {
            'snow-shot-linux-x64-debug': ('Debug', 'ON', 'OFF', 'OFF', 'https://test.snowshot.top'),
            'snow-shot-linux-x64-performance': ('Release', 'ON', 'ON', 'OFF', 'https://snowshot.top'),
            'snow-shot-linux-x64-release': ('Release', 'OFF', 'OFF', 'ON', 'https://snowshot.top'),
        }
        for name, (build_type, tests, benchmarks, package,
                   api_url) in expected.items():
            cache = self.preset(name)['cacheVariables']
            self.assertEqual(self.preset(name)['inherits'], 'linux-base')
            self.assertEqual(cache['CMAKE_BUILD_TYPE'], build_type)
            self.assertEqual(cache['SNOW_APPS_BUILD_TESTS'], tests)
            self.assertEqual(cache['SNOW_APPS_BUILD_BENCHMARKS'], benchmarks)
            self.assertEqual(cache['SNOW_APPS_PACKAGE_SNOW_SHOT'], package)
            self.assertEqual(cache['SNOW_APPS_API_BASE_URL'], api_url)
        fast = self.preset('snow-shot-linux-x64-fast')
        self.assertEqual(fast['inherits'], 'snow-shot-linux-x64-release')
        self.assertEqual(fast['cacheVariables']['SNOW_APPS_PACKAGE_SNOW_SHOT'], 'OFF')
        self.assertEqual(fast['cacheVariables']['SNOW_RUST_RELEASE_PROFILE'], 'release-fast')

    def test_linux_build_test_and_package_presets(self):
        configure_names = {preset['name'] for preset in PRESETS['configurePresets']}
        build_presets = {preset['name']: preset for preset in PRESETS['buildPresets']}
        for mode in ('debug', 'performance', 'release', 'fast'):
            name = f'build-snow-shot-linux-x64-{mode}'
            self.assertIn(name, build_presets)
            self.assertEqual(build_presets[name]['configurePreset'],
                             f'snow-shot-linux-x64-{mode}')
            self.assertEqual(build_presets[name]['targets'], ['snow-all'])
        test_presets = {preset['name']: preset for preset in PRESETS['testPresets']}
        for mode in ('debug', 'performance'):
            name = f'test-snow-shot-linux-x64-{mode}'
            self.assertIn(name, test_presets)
            self.assertEqual(test_presets[name]['configurePreset'],
                             f'snow-shot-linux-x64-{mode}')
            self.assertEqual(test_presets[name]['filter']['exclude']['label'],
                             'interactive|e2e|benchmark|windows')
        package_presets = {preset['name']: preset for preset in PRESETS['packagePresets']}
        package = package_presets['package-snow-shot-linux-x64-release']
        self.assertEqual(package['configurePreset'], 'snow-shot-linux-x64-release')
        self.assertEqual(package['generators'], ['TGZ', 'DEB'])
        for preset in list(build_presets.values()) + list(test_presets.values()):
            self.assertIn(preset['configurePreset'], configure_names)
        for name, preset in package_presets.items():
            if name.startswith('package-snow-shot-linux'):
                self.assertIn(preset['configurePreset'], configure_names)


class RecordingFeatureGate(unittest.TestCase):
    GATED_SOURCES = (
        'recordingexportprofile.cpp',
        'recordingtrimsession.cpp',
        'recordingclipexportjob.cpp',
        'recordingrenderjob.cpp',
        'screenrecordingcontroller.cpp',
        'recordingeffectpreview.cpp',
        'recordingeffectstyle.h',
    )

    def test_recording_is_enabled_for_linux(self):
        subproject = read('snow_shot/CMakeLists.txt')
        option = ('option(SNOW_SHOT_ENABLE_RECORDING\n'
                  '    "Build and link screen recording support." ON)')
        self.assertIn(option, subproject)
        self.assertIn('add_compile_definitions(SNOW_SHOT_HAS_RECORDING=1)', subproject)
        self.assertIn('add_compile_definitions(SNOW_SHOT_HAS_RECORDING=0)', subproject)
        root = read('CMakeLists.txt')
        self.assertIn(option, root)
        self.assertNotIn('_snow_shot_recording_default', root)
        self.assertNotIn('_snow_shot_recording_default', subproject)
        root_gate = re.search(
            r'if\(SNOW_SHOT_ENABLE_RECORDING\)\s*\n\s*list\(APPEND _snow_rust_ffi_targets'
            r'.*?endif\(\)\s*\n\s*endif\(\)', root, re.S)
        self.assertIsNotNone(root_gate)
        for target in ('snow_recording_c', 'snow_recording_effects_c'):
            self.assertIn(target, root_gate.group(0))
        # Linux has no UI selector crate; its FFI target is excluded there.
        self.assertRegex(
            root_gate.group(0),
            r'if\(NOT SNOW_PLATFORM_LINUX\)\s*\n'
            r'\s*list\(APPEND _snow_rust_ffi_targets snow_ui_selector_c\)')

    def test_recording_ffi_presentation_sources_are_gated(self):
        content = read('snow_shot/CMakeLists.txt')
        main_start = content.index('set(PROJECT_CXX_SOURCES')
        main_sources = content[main_start:content.index('\n)', main_start)]
        gate = re.search(
            r'if\(SNOW_SHOT_ENABLE_RECORDING\)\s*\n\s*# These presentation paths consume'
            r'.*?endif\(\)', content, re.S)
        self.assertIsNotNone(gate)
        for source in self.GATED_SOURCES:
            self.assertNotIn(source, main_sources)
            self.assertIn(source, gate.group(0))

    def test_recording_libraries_and_linkage_are_gated(self):
        content = read('snow_shot/CMakeLists.txt')
        self.assertIsNotNone(re.search(
            r'if\(SNOW_SHOT_ENABLE_RECORDING\)\s*\n\s*add_library\('
            r'snow_shot_recording_effects_source STATIC.*?endif\(\)', content, re.S))
        self.assertIn('if(SNOW_SHOT_ENABLE_RECORDING AND NOT TARGET snow_recording_c)', content)
        link_gate = re.search(
            r'if\(SNOW_SHOT_ENABLE_RECORDING\)\s*\n\s*target_link_libraries\(snow_shot PRIVATE'
            r'\s*\n\s*snow_recording_effects_c\s*\n\s*snow_recording_c\)\s*\n'
            r'\s*if\(NOT SNOW_PLATFORM_LINUX\)\s*\n'
            r'\s*target_link_libraries\(snow_shot PRIVATE snow_ui_selector_c\)\s*\n'
            r'\s*endif\(\)\s*\nendif\(\)', content)
        self.assertIsNotNone(link_gate)
        capture_gate = re.search(
            r'if\(SNOW_SHOT_ENABLE_RECORDING AND NOT SNOW_PLATFORM_LINUX\)\s*\n'
            r'\s*list\(APPEND _snow_capture_rust_targets\s+snow_ui_selector_c\)', content)
        self.assertIsNotNone(capture_gate)

    def test_linux_ffmpeg_recording_wiring(self):
        content = read('snow_shot/CMakeLists.txt')
        self.assertRegex(
            content,
            r'elseif\(SNOW_PLATFORM_LINUX\)\s*\n\s*find_package\(PkgConfig REQUIRED\)')
        self.assertRegex(
            content,
            r'pkg_check_modules\(SNOW_SHOT_FFMPEG REQUIRED IMPORTED_TARGET GLOBAL\s*\n'
            r'\s*libavfilter libavformat libavcodec libswresample libswscale libavutil\)')
        manifest = json.loads(read('vcpkg.json'))
        snow_shot_dependencies = manifest['features']['snow-shot']['dependencies']
        self.assertTrue(any(isinstance(dep, dict) and dep.get('name') == 'ffmpeg' and
                            dep.get('platform') == 'linux' and
                            'snow-shot-linux-minimal' in dep.get('features', [])
                            for dep in snow_shot_dependencies))
        port = read('cmake/vcpkg-overlay-ports/ffmpeg/vcpkg.json')
        self.assertIn('"snow-shot-linux-minimal"', port)
        portfile = read('cmake/vcpkg-overlay-ports/ffmpeg/portfile.cmake')
        self.assertIn('"snow-shot-linux-minimal" IN_LIST FEATURES', portfile)
        x265 = read('cmake/vcpkg-overlay-ports/x265/vcpkg.json')
        self.assertIn('(windows | osx | linux) & !uwp', x265)

    def test_linux_recording_capture_backend_prefers_auto(self):
        controller = read('snow_shot/src/presentation/recording/screenrecordingcontroller.cpp')
        match = re.search(
            r'uint32_t recordingCaptureBackendPreference\([^)]*\)\s*\{.*?\n\}',
            controller, re.S)
        self.assertIsNotNone(match)
        # Windows capture API settings (dxgi/wgc/gdi) do not map to X11; the
        # Linux branch must request Auto so the native session picks its backend.
        self.assertIn('#elif defined(Q_OS_LINUX)', match.group(0))
        self.assertIn('return SNOW_CAPTURE_BACKEND_AUTO;', match.group(0))

    def test_linux_scrolling_overlay_passes_pointer_input_through(self):
        overlay = read('snow_shot/src/presentation/overlay/screenshotoverlaywindow.cpp')
        match = re.search(
            r'void ScreenshotOverlayWindow::updateScrollingInputTransparency\(\)\s*\{.*?\n\}',
            overlay, re.S)
        self.assertIsNotNone(match)
        # X11 has no per-pixel input passthrough; the scrolling overlay must clear
        # its input shape or manual and injected wheel input stays on the overlay.
        self.assertIn('#elif defined(Q_OS_LINUX)', match.group(0))
        self.assertIn('platform::linux::setWindowInputTransparent', match.group(0))
        implementation = read('snow_shot/src/platform/linux/windowinputtransparent.cpp')
        self.assertIn('XShapeCombineRectangles', implementation)
        self.assertIn('ShapeInput', implementation)
        cmake = read('snow_shot/CMakeLists.txt')
        self.assertIn('src/platform/linux/windowinputtransparent.cpp', cmake)
        self.assertIn('target_link_libraries(snow_shot PRIVATE X11::X11 X11::Xext)', cmake)

    def test_linux_recording_area_passes_pointer_input_through(self):
        area = read('snow_shot/src/presentation/recording/screenrecordingareawindow.cpp')
        match = re.search(
            r'void ScreenRecordingAreaWindow::applyNativePassThrough\(bool enabled\)\s*\{.*?\n\}',
            area, re.S)
        self.assertIsNotNone(match)
        # X11 has no per-pixel input passthrough; the recording area must clear its
        # input shape or clicks stay on the overlay instead of the recorded app.
        self.assertIn('#elif defined(Q_OS_LINUX)', match.group(0))
        self.assertIn('platform::linux::setWindowInputTransparent', match.group(0))
        self.assertIn('mouseRoutingPointer', area)
        router = read('snow_shot/src/presentation/recording/recordingregioninputrouter.cpp')
        self.assertIn('#elif defined(Q_OS_LINUX)', router)
        self.assertIn('QTimer', router)

    def test_recording_entry_points_degrade_when_disabled(self):
        screenshot = read('snow_shot/src/presentation/services/screenshotcontroller.cpp')
        self.assertRegex(
            screenshot,
            r'#if SNOW_SHOT_HAS_RECORDING\s*\n\s*#include "snow_shot/presentation/screenrecordingcontroller\.h"')
        self.assertIn('bool recordingActive = false;', screenshot)
        mcp = read('snow_shot/src/app/mcp/mcpmediaservice.cpp')
        self.assertRegex(
            mcp,
            r'#if SNOW_SHOT_HAS_RECORDING\s*\n\s*#include "snow_shot/presentation/screenrecordingcontroller\.h"')
        self.assertIn('reply({}, QStringLiteral("unavailable"));', mcp)
        main = read('snow_shot/src/app/main.cpp')
        self.assertRegex(
            main, r'#if SNOW_SHOT_HAS_RECORDING\s*\n\s*#include "snow_recording\.h"')
        canvas = read('snow_shot/src/presentation/globalcanvas/globalcanvascontroller.cpp')
        self.assertRegex(
            canvas,
            r'#if SNOW_SHOT_HAS_RECORDING\s*\n\s*#include "\.\./recording/recordingeffectssource\.h"')
        self.assertIn('The laser pointer is unavailable', canvas)

    def test_linux_autostart_registration_uses_translations(self):
        content = read('snow_shot/src/platform/linux/autostartregistration.cpp')
        self.assertNotRegex(content, r'[\u4e00-\u9fff]')
        self.assertIn('QCoreApplication::translate("AutoStartRegistration"', content)
        self.assertIn('Unable to create the autostart directory', content)
        self.assertIn('Unable to remove the autostart entry', content)


class LinuxScripts(unittest.TestCase):
    SCRIPTS = ('snow-linux-environment.sh', 'bootstrap-linux.sh', 'build-linux.sh',
               'run-snow-shot-linux.sh', 'package-snow-shot-linux.sh')

    def test_scripts_exist_with_bash_prologue(self):
        for name in self.SCRIPTS:
            content = read(f'scripts/{name}')
            self.assertIn('set -euo pipefail', content, name)
            if name == 'snow-linux-environment.sh':
                continue
            self.assertTrue(content.startswith('#!/bin/bash\n'), name)
            self.assertIn('source "$(dirname "$0")/snow-linux-environment.sh"', content)

    def test_bash_syntax(self):
        bash = bash_executable()
        if not bash:
            self.skipTest('bash is not installed on this host')
        for name in self.SCRIPTS:
            result = subprocess.run([bash, '-n', str(ROOT / 'scripts' / name)],
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, f'{name}: {result.stderr}')

    def test_bootstrap_contract(self):
        content = read('scripts/bootstrap-linux.sh')
        self.assertIn('snow_require_initialized_submodules', content)
        environment = read('scripts/snow-linux-environment.sh')
        self.assertIn('git submodule update --init --recursive', environment)
        self.assertIn('--x-feature=snow-shot', content)
        self.assertIn('--triplet=$snow_vcpkg_triplet', content)
        self.assertIn('bootstrap-vcpkg.sh', content)
        self.assertIn('ocr_toolchain', content)
        baseline = re.search(r'vcpkg_baseline=([0-9a-f]{40})', content)
        self.assertIsNotNone(baseline)
        macos_baseline = re.search(r'vcpkg_baseline=([0-9a-f]{40})',
                                   read('scripts/bootstrap-macos.sh'))
        self.assertEqual(baseline.group(1), macos_baseline.group(1))

    def test_environment_contract(self):
        content = read('scripts/snow-linux-environment.sh')
        self.assertIn('snow_require_linux', content)
        self.assertIn('x64-linux-snow-shot', content)
        self.assertIn('x86_64-unknown-linux-gnu', content)
        self.assertIn('.tools/linux/installed/dynamic', content)
        self.assertIn('aqt install-qt linux desktop', content)
        self.assertIn('linux_gcc_64', content)
        self.assertIn('build-toolchain.json', content)
        self.assertIn('validate-static-qt.py', content)
        self.assertRegex(content, r'snow-shot-linux-\(x64\)-\(debug\|performance\|release\|fast\)')

    def test_build_script_preserves_cache_checks(self):
        content = read('scripts/build-linux.sh')
        self.assertIn('--build --preset "build-$snow_preset"', content)
        self.assertIn('cmake "${build[@]}"', content)
        self.assertIn('--fresh', content)
        self.assertIn('snow_cache_aligned', content)
        self.assertIn('bootstrap-linux.sh', content)

    def test_run_script_warns_about_wayland(self):
        content = read('scripts/run-snow-shot-linux.sh')
        self.assertIn('XDG_SESSION_TYPE', content)
        self.assertIn('WAYLAND_DISPLAY', content)
        self.assertIn('exec "$executable" "$@"', content)

    def test_package_script_verifies_release_cache(self):
        content = read('scripts/package-snow-shot-linux.sh')
        self.assertIn('cpack --preset "package-$snow_preset"', content)
        self.assertIn('CMAKE_BUILD_TYPE:STRING=Release', content)
        self.assertIn('SNOW_APPS_PACKAGE_SNOW_SHOT:BOOL=ON', content)
        self.assertIn('SNOW_SHOT_ENABLE_RECORDING:BOOL=ON', content)
        self.assertIn('tar.gz', content)
        self.assertIn('SpringScreenShot_${numeric_version}_${debian_architecture}.deb', content)
        self.assertIn('debian_architecture=amd64', content)

    def test_preset_selection_helper(self):
        bash = bash_executable()
        if not bash:
            self.skipTest('bash is not installed on this host')
        command = (
            'source scripts/snow-linux-environment.sh; '
            'snow_select_preset snow-shot-linux-x64-release; '
            'printf "%s %s %s %s" "$snow_preset" "$snow_vcpkg_triplet" '
            '"$snow_vcpkg_installed" "$snow_build_dir"'
        )
        result = subprocess.run([bash, '-c', command], cwd=str(ROOT),
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        preset, triplet, installed, build_dir = result.stdout.split(' ')
        self.assertEqual(preset, 'snow-shot-linux-x64-release')
        self.assertEqual(triplet, 'x64-linux-snow-shot')
        self.assertTrue(installed.endswith('.tools/linux/installed/dynamic'))
        self.assertTrue(build_dir.endswith('build/snow-shot-linux-x64-release'))
        rejected = subprocess.run(
            [bash, '-c', 'source scripts/snow-linux-environment.sh; '
                         'snow_select_preset snow-shot-macos-arm64-release'],
            cwd=str(ROOT), capture_output=True, text=True)
        self.assertNotEqual(rejected.returncode, 0)
        self.assertIn('Unsupported Linux preset', rejected.stderr)


if __name__ == '__main__':
    unittest.main()
