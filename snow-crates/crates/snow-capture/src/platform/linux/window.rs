//! X11 window geometry queries.
//!
//! Window enumeration for a future window picker (EWMH `_NET_CLIENT_LIST_STACKING`)
//! is intentionally left for a later milestone; M1 only needs geometry so the
//! capturer can clip a requested window to the root screen.

use x11rb::connection::Connection as _;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

use crate::error::{CaptureError, CaptureResult};
use crate::{CaptureTargetInfo, WindowId};

use super::error::{map_connection_error, map_x11_error};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowGeometry {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

pub(crate) fn root_window(conn: &RustConnection) -> CaptureResult<Window> {
    conn.setup()
        .roots
        .first()
        .map(|screen| screen.root)
        .ok_or(CaptureError::NoPrimaryMonitor)
}

pub(crate) fn inspect_window(
    conn: &RustConnection,
    root: Window,
    window: &WindowId,
) -> CaptureResult<CaptureTargetInfo> {
    let xid = window.x11_id()?;
    let geometry = window_geometry(conn, root, xid)?;
    Ok(CaptureTargetInfo {
        origin_x: geometry.x,
        origin_y: geometry.y,
        width: geometry.width,
        height: geometry.height,
    })
}

pub(crate) fn window_geometry(
    conn: &RustConnection,
    root: Window,
    window: Window,
) -> CaptureResult<WindowGeometry> {
    let (mut x, mut y) = translate_to_root(conn, root, window)?;
    let geometry_reply = conn
        .get_geometry(window)?
        .reply()
        .map_err(|error| map_window_error(error, window))?;
    let mut width = u32::from(geometry_reply.width);
    let mut height = u32::from(geometry_reply.height);
    if let Some([left, right, top, bottom]) = frame_extents(conn, window)? {
        let left = i32::try_from(left).unwrap_or(i32::MAX);
        let top = i32::try_from(top).unwrap_or(i32::MAX);
        x = x.saturating_sub(left);
        y = y.saturating_sub(top);
        width = width.saturating_add(left as u32).saturating_add(right);
        height = height.saturating_add(top as u32).saturating_add(bottom);
    }
    if width == 0 || height == 0 {
        return Err(CaptureError::InvalidTarget(format!(
            "X11 window {window} has zero size"
        )));
    }
    Ok(WindowGeometry {
        x,
        y,
        width,
        height,
    })
}

fn translate_to_root(
    conn: &RustConnection,
    root: Window,
    window: Window,
) -> CaptureResult<(i32, i32)> {
    let reply = conn
        .translate_coordinates(window, root, 0, 0)?
        .reply()
        .map_err(|error| map_window_error(error, window))?;
    if !reply.same_screen {
        return Err(CaptureError::InvalidTarget(format!(
            "X11 window {window} is on a different screen"
        )));
    }
    Ok((i32::from(reply.dst_x), i32::from(reply.dst_y)))
}

fn map_window_error(error: ReplyError, window: Window) -> CaptureError {
    match error {
        ReplyError::X11Error(x11_error)
            if matches!(
                x11_error.error_kind,
                x11rb::protocol::ErrorKind::Window
                    | x11rb::protocol::ErrorKind::Drawable
                    | x11rb::protocol::ErrorKind::Match
                    | x11rb::protocol::ErrorKind::Value
            ) =>
        {
            CaptureError::InvalidTarget(format!("X11 window {window} is not available"))
        }
        ReplyError::X11Error(x11_error) => map_x11_error(x11_error),
        ReplyError::ConnectionError(error) => map_connection_error(error),
    }
}

fn frame_extents(conn: &RustConnection, window: Window) -> CaptureResult<Option<[u32; 4]>> {
    let property = atom(conn, "_NET_FRAME_EXTENTS")?;
    let reply = match conn
        .get_property(false, window, property, AtomEnum::CARDINAL, 0, 4)?
        .reply()
    {
        Ok(reply) => reply,
        Err(ReplyError::X11Error(_)) => return Ok(None),
        Err(ReplyError::ConnectionError(error)) => return Err(map_connection_error(error)),
    };
    if reply.format != 32 || reply.type_ == 0 {
        return Ok(None);
    }
    let values = parse_u32_property(&reply.value);
    if values.len() < 4 {
        return Ok(None);
    }
    Ok(Some([values[0], values[1], values[2], values[3]]))
}

fn atom(conn: &RustConnection, name: &str) -> CaptureResult<u32> {
    Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
}

fn parse_u32_property(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn u32_properties_decode_native_endian_words_and_ignore_trailing_bytes() {
        let bytes = [1u32.to_ne_bytes(), 0xdead_beefu32.to_ne_bytes()].concat();
        assert_eq!(parse_u32_property(&bytes), vec![1, 0xdead_beef]);
        assert_eq!(parse_u32_property(&bytes[..7]), vec![1]);
        assert!(parse_u32_property(&bytes[..3]).is_empty());
    }
}
