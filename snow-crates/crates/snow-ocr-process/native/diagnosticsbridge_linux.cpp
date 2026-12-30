// SPDX-License-Identifier: GPL-3.0-or-later
#include "diagnosticsbridge.h"

// Linux builds ship without the out-of-process crash handler. Keep the bridge
// contract linkable so the application and workspaces run with crash
// collection reported as unavailable.
int snow_diag_start(const char*, const char*, const char*, const char*, const char*) {
    return 0;
}
int snow_diag_attach(const char*, const char*, const char*, const char*, const char*,
                     const char*) {
    return 0;
}
void snow_diag_prepare(const char*, const char*, const char*) {}
const char* snow_diag_pipe(void) {
    return "";
}
const char* snow_diag_database(void) {
    return "";
}
void snow_diag_open_emergency(const char*) {}
void snow_diag_emergency(const char*, size_t) {}
void snow_diag_fatal(const char*) {}
void snow_diag_qt_fatal(const char*, const char*, size_t) {}
void snow_diag_breadcrumb(const char*, size_t) {}
void snow_diag_panic(const unsigned char*, size_t) {}
void snow_diag_shutdown(void) {}
