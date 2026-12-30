#include "snow_shot/runtime/memoryoptimizationcontroller.h"

#include <QDebug>

#include <cerrno>
#include <chrono>
#include <malloc.h>

namespace snow_shot::runtime {

MemoryOptimizationController::Options nativeMemoryOptimizationOptions() {
    MemoryOptimizationController::Options options;
#ifdef Q_OS_LINUX
    options.trim = [] {
        errno = 0;
        const int result = malloc_trim(0);
        return MemoryTrimResult{result != 0, result != 0 ? 0U : static_cast<std::uint32_t>(errno)};
    };
    options.report = [](const MemoryTrimReport& report) {
        const auto elapsed = std::chrono::duration<double, std::milli>(report.duration).count();
        qInfo() << "Memory trim: pressure=" << report.lowMemory
                << "succeeded=" << report.result.succeeded << "duration_ms=" << elapsed;
    };
#endif
    return options;
}

bool currentProcessOwnsForegroundWindow() {
    return false;
}
} // namespace snow_shot::runtime
