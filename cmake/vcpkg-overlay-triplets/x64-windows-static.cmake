# LTCG is intentionally left off for the static vcpkg tree: every port would emit /GL
# intermediate language, and the merged Snow Shot .iobj then exceeds the 4 GB image
# limit (LNK1248) once opencv, libjxl, heif and ffmpeg are linked together. The app
# executable keeps its own IPO pass through the release preset.
set(VCPKG_TARGET_ARCHITECTURE x64)
set(VCPKG_CRT_LINKAGE static)
set(VCPKG_LIBRARY_LINKAGE static)
set(VCPKG_BUILD_TYPE release)
string(APPEND VCPKG_C_FLAGS_RELEASE " /O2 /Gw /Gy")
string(APPEND VCPKG_CXX_FLAGS_RELEASE " /O2 /Gw /Gy")
string(APPEND VCPKG_LINKER_FLAGS_RELEASE " /OPT:REF /OPT:ICF")
set(VCPKG_PROVIDED_FORTRAN ON)
include("${CMAKE_CURRENT_LIST_DIR}/../vcpkg-windows-triplet-environment.cmake")
