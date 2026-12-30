#include "snow_shot/platform/selectedfiles.h"

namespace snow_shot::platform {
namespace {
// X11 file managers do not expose a standard selection view contract; the
// Linux backend reports no capturable target.
class LinuxSelectedFileBackend final : public SelectedFileBackend {
  public:
    SelectedFileTarget captureTarget() const override {
        return {};
    }

    SelectedFileResult selectedFiles(const SelectedFileTarget&,
                                     const std::function<bool()>&) const override {
        return {{}, SelectedFileError::Unavailable};
    }
};
} // namespace

std::shared_ptr<SelectedFileBackend> createSelectedFileBackend() {
    return std::make_shared<LinuxSelectedFileBackend>();
}
} // namespace snow_shot::platform
