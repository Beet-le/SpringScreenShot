//! X11 Composite extension availability probe.
//!
//! The M1 backend captures through MIT-SHM on the root window; Composite's
//! `NameWindowPixmap` is reserved for a later per-window enhancement.

use x11rb::connection::RequestConnection as _;
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::composite::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

use crate::error::CaptureResult;

pub(crate) fn is_available(conn: &RustConnection) -> CaptureResult<bool> {
    match conn.extension_information(composite::X11_EXTENSION_NAME) {
        Ok(Some(_)) => {}
        Ok(None) | Err(ConnectionError::UnsupportedExtension) => return Ok(false),
        Err(error) => return Err(error.into()),
    }
    match conn.composite_query_version(0, 4)?.reply() {
        Ok(reply) => Ok(reply.major_version > 0 || reply.minor_version >= 4),
        Err(ReplyError::X11Error(_)) => Ok(false),
        Err(error) => Err(error.into()),
    }
}
