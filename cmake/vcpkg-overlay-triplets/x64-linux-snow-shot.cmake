set(VCPKG_TARGET_ARCHITECTURE x64)
# Must be explicit on a Linux host: without a target system name vcpkg treats
# the triplet as a Windows target and requires the Visual Studio Developer Prompt.
set(VCPKG_CMAKE_SYSTEM_NAME Linux)
set(VCPKG_CRT_LINKAGE dynamic)
set(VCPKG_LIBRARY_LINKAGE dynamic)
