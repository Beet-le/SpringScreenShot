if(NOT TARGET snow_shot)
    message(FATAL_ERROR "SNOW_APPS_PACKAGE_SNOW_SHOT requires SNOW_APPS_BUILD_SNOW_SHOT=ON")
endif()

find_program(SNOW_SHOT_PATCHELF_EXECUTABLE patchelf
    DOC "patchelf used to make the packaged Linux runtime relocatable")
if(NOT SNOW_SHOT_PATCHELF_EXECUTABLE)
    message(FATAL_ERROR
        "Packaging Snow Shot on Linux requires patchelf (for example: apt install patchelf).")
endif()

# Locate the shared Qt installation through the imported Qt6::Core target so
# the deploy script can bundle the Qt libraries and plugins actually linked.
get_target_property(_snow_qt_core_location Qt6::Core IMPORTED_LOCATION_RELEASE)
if(NOT _snow_qt_core_location)
    get_target_property(_snow_qt_core_location Qt6::Core IMPORTED_LOCATION)
endif()
if(NOT _snow_qt_core_location)
    message(FATAL_ERROR "Unable to locate Qt6::Core for the Linux package.")
endif()
get_filename_component(SNOW_SHOT_LINUX_QT_LIB_DIR "${_snow_qt_core_location}" DIRECTORY)
get_filename_component(SNOW_SHOT_LINUX_QT_ROOT "${SNOW_SHOT_LINUX_QT_LIB_DIR}" DIRECTORY)
set(SNOW_SHOT_LINUX_QT_PLUGINS_DIR "${SNOW_SHOT_LINUX_QT_ROOT}/plugins")
if(NOT IS_DIRECTORY "${SNOW_SHOT_LINUX_QT_PLUGINS_DIR}")
    message(FATAL_ERROR "The Qt plugin directory was not found: ${SNOW_SHOT_LINUX_QT_PLUGINS_DIR}")
endif()

if(NOT VCPKG_INSTALLED_DIR OR NOT VCPKG_TARGET_TRIPLET)
    message(FATAL_ERROR "Linux packaging requires VCPKG_INSTALLED_DIR and VCPKG_TARGET_TRIPLET.")
endif()
if(CMAKE_BUILD_TYPE STREQUAL "Debug")
    set(_snow_vcpkg_library_subdir "debug/lib")
else()
    set(_snow_vcpkg_library_subdir "lib")
endif()
set(SNOW_SHOT_LINUX_VCPKG_LIB_DIR
    "${VCPKG_INSTALLED_DIR}/${VCPKG_TARGET_TRIPLET}/${_snow_vcpkg_library_subdir}")
if(NOT IS_DIRECTORY "${SNOW_SHOT_LINUX_VCPKG_LIB_DIR}")
    message(FATAL_ERROR "The vcpkg library directory was not found: ${SNOW_SHOT_LINUX_VCPKG_LIB_DIR}")
endif()
set(SNOW_SHOT_LINUX_DESKTOP_ICON
    "${CMAKE_CURRENT_LIST_DIR}/../snow_shot/resources/app-icon.svg")

set(CPACK_PACKAGE_NAME "SpringScreenShot")
set(CPACK_PACKAGE_VENDOR "${SNOW_SHOT_VENDOR}")
set(CPACK_PACKAGE_DESCRIPTION_SUMMARY "${SNOW_SHOT_PRODUCT_NAME} utility")
set(CPACK_PACKAGE_DESCRIPTION "${SNOW_SHOT_DESCRIPTION}")
set(CPACK_PACKAGE_HOMEPAGE_URL "${SNOW_SHOT_HOMEPAGE_URL}")
set(CPACK_PACKAGE_VERSION "${SNOW_SHOT_VERSION_NUMERIC}")
set(CPACK_PACKAGE_FILE_NAME "SpringScreenShot-${SNOW_SHOT_VERSION}-${SNOW_LINUX_PLATFORM}")
set(CPACK_PACKAGE_DIRECTORY "${CMAKE_BINARY_DIR}")
set(CPACK_PACKAGE_CHECKSUM SHA256)
set(CPACK_RESOURCE_FILE_LICENSE "${CMAKE_CURRENT_LIST_DIR}/../snow_shot/LICENSE")
set(CPACK_RESOURCE_FILE_README "${CMAKE_CURRENT_LIST_DIR}/../snow_shot/packaging/README.txt")
set(CPACK_PACKAGING_INSTALL_PREFIX "/opt/snow-shot")
set(CPACK_GENERATOR "TGZ;DEB")
# Debian package names are lowercase; the artifact keeps the SpringScreenShot brand.
set(CPACK_DEBIAN_PACKAGE_NAME "springscreenshot")
if(SNOW_LINUX_ARCHITECTURE STREQUAL "arm64")
    set(_snow_debian_architecture "arm64")
else()
    set(_snow_debian_architecture "amd64")
endif()
set(CPACK_DEBIAN_FILE_NAME
    "SpringScreenShot_${SNOW_SHOT_VERSION_NUMERIC}_${_snow_debian_architecture}.deb")
set(CPACK_DEBIAN_PACKAGE_MAINTAINER "${SNOW_SHOT_VENDOR} <${SNOW_SHOT_SUPPORT_EMAIL}>")
set(CPACK_DEBIAN_PACKAGE_SECTION "graphics")
set(CPACK_DEBIAN_PACKAGE_PRIORITY "optional")
set(CPACK_DEBIAN_PACKAGE_HOMEPAGE "${SNOW_SHOT_HOMEPAGE_URL}")
# dpkg-shlibdeps derives Depends from the staged ELF files: bundled Qt and
# vcpkg libraries are found inside the package and skipped, while their system
# dependencies (X11, OpenGL, fontconfig, ...) are recorded automatically.
set(CPACK_DEBIAN_PACKAGE_SHLIBDEPS ON)
# Do not ship SDK headers, static archives or other projects' install rules.
set(CPACK_INSTALL_CMAKE_PROJECTS "${CMAKE_BINARY_DIR};${CMAKE_PROJECT_NAME};SnowShot;/")

configure_file(
    "${CMAKE_CURRENT_LIST_DIR}/SnowShotLinuxDeploy.cmake.in"
    "${CMAKE_BINARY_DIR}/snow_shot_linux_deploy.cmake"
    @ONLY)
install(SCRIPT "${CMAKE_BINARY_DIR}/snow_shot_linux_deploy.cmake" COMPONENT SnowShot)
include(CPack)
