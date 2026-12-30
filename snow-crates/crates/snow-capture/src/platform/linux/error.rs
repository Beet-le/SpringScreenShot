//! Mapping from x11rb failures to [`CaptureError`].

use x11rb::errors::{ConnectError, ConnectionError, ReplyError, ReplyOrIdError};
use x11rb::protocol::ErrorKind;
use x11rb::x11_utils::X11Error;

use crate::error::CaptureError;

pub(crate) fn map_connect_error(error: ConnectError) -> CaptureError {
    match error {
        ConnectError::DisplayParsingError(_) | ConnectError::InvalidScreen => {
            CaptureError::BackendUnavailable(format!("cannot open X11 display: {error}"))
        }
        other => CaptureError::platform(anyhow::anyhow!("cannot open X11 display: {other}")),
    }
}

pub(crate) fn map_connection_error(error: ConnectionError) -> CaptureError {
    match error {
        ConnectionError::UnsupportedExtension => {
            CaptureError::BackendUnavailable("required X11 extension is unavailable".into())
        }
        other => CaptureError::platform(anyhow::anyhow!("X11 connection error: {other}")),
    }
}

pub(crate) fn map_reply_error(error: ReplyError) -> CaptureError {
    match error {
        ReplyError::ConnectionError(error) => map_connection_error(error),
        ReplyError::X11Error(error) => map_x11_error(error),
    }
}

pub(crate) fn map_reply_or_id_error(error: ReplyOrIdError) -> CaptureError {
    match error {
        ReplyOrIdError::IdsExhausted => {
            CaptureError::platform(anyhow::anyhow!("X11 resource IDs are exhausted"))
        }
        ReplyOrIdError::ConnectionError(error) => map_connection_error(error),
        ReplyOrIdError::X11Error(error) => map_x11_error(error),
    }
}

pub(crate) fn map_x11_error(error: X11Error) -> CaptureError {
    match error.error_kind {
        ErrorKind::Window | ErrorKind::Drawable | ErrorKind::Match | ErrorKind::Value => {
            CaptureError::InvalidTarget(format!("X11 target is not available: {error:?}"))
        }
        ErrorKind::Access => CaptureError::PermissionDenied,
        _ => CaptureError::platform(anyhow::anyhow!("X11 protocol error: {error:?}")),
    }
}

impl From<ConnectError> for CaptureError {
    fn from(error: ConnectError) -> Self {
        map_connect_error(error)
    }
}

impl From<ConnectionError> for CaptureError {
    fn from(error: ConnectionError) -> Self {
        map_connection_error(error)
    }
}

impl From<ReplyError> for CaptureError {
    fn from(error: ReplyError) -> Self {
        map_reply_error(error)
    }
}

impl From<ReplyOrIdError> for CaptureError {
    fn from(error: ReplyOrIdError) -> Self {
        map_reply_or_id_error(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use x11rb::protocol::ErrorKind;

    #[test]
    fn unsupported_extension_maps_to_backend_unavailable() {
        assert!(matches!(
            map_connection_error(ConnectionError::UnsupportedExtension),
            CaptureError::BackendUnavailable(_)
        ));
    }

    #[test]
    fn x11_errors_map_target_failures_and_access_denied() {
        let error = |error_kind| X11Error {
            error_kind,
            error_code: 0,
            sequence: 0,
            bad_value: 0,
            minor_opcode: 0,
            major_opcode: 0,
            extension_name: None,
            request_name: None,
        };
        assert!(matches!(
            map_x11_error(error(ErrorKind::Window)),
            CaptureError::InvalidTarget(_)
        ));
        assert!(matches!(
            map_x11_error(error(ErrorKind::Drawable)),
            CaptureError::InvalidTarget(_)
        ));
        assert!(matches!(
            map_x11_error(error(ErrorKind::Access)),
            CaptureError::PermissionDenied
        ));
        assert!(matches!(
            map_x11_error(error(ErrorKind::Length)),
            CaptureError::Platform(_)
        ));
    }
}
