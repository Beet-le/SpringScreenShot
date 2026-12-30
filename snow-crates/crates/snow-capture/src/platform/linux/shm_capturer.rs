//! X11 monitor/window capturer: MIT-SHM fast path with an XGetImage fallback.

use std::sync::Arc;
use std::time::Instant;

use snow_core::timestamp::TickFormat;
use snow_cursor::{
    CursorCompositionMode, CursorShape, CursorShapeCapture, CursorSnapshot, MAX_CURSOR_DIMENSION,
};
use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::shm::{self, ConnectionExt as _};
use x11rb::protocol::xfixes::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{self, ConnectionExt as _, ImageFormat, ImageOrder};
use x11rb::rust_connection::RustConnection;

use crate::WindowId;
use crate::backend::{CaptureBackendKind, MonitorCapturer};
use crate::error::{CaptureError, CaptureResult};
use crate::frame::{CapturePixelFormat, Frame};
use crate::monitor::MonitorId;

use super::shm::ShmPool;
use super::{window, xrandr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Rect {
    fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    fn intersect(&self, other: &Rect) -> Option<Rect> {
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            return None;
        }
        Some(Rect {
            x: i32::try_from(left).ok()?,
            y: i32::try_from(top).ok()?,
            width: u32::try_from(right - left).ok()?,
            height: u32::try_from(bottom - top).ok()?,
        })
    }
}

enum LinuxTarget {
    Rect(Rect),
    Window { window: xproto::Window, rect: Rect },
}

impl LinuxTarget {
    fn stable_id(&self) -> String {
        match self {
            Self::Rect(rect) => format!(
                "x11-rect:{}x{}+{}+{}",
                rect.width, rect.height, rect.x, rect.y
            ),
            Self::Window { window, .. } => format!("x11:{window}"),
        }
    }
}

pub(crate) struct LinuxCapturer {
    conn: Arc<RustConnection>,
    root: xproto::Window,
    root_rect: Rect,
    target: LinuxTarget,
    backend_kind: CaptureBackendKind,
    output_format: CapturePixelFormat,
    cursor_visible: bool,
    pool: Arc<ShmPool>,
    shm_available: Option<bool>,
    cursor_extension: Option<bool>,
}

fn open_screen() -> CaptureResult<(Arc<RustConnection>, xproto::Window, Rect)> {
    let (conn, screen_num) = RustConnection::connect(None)?;
    let (root, root_rect) = {
        let setup = conn.setup();
        let screen = setup
            .roots
            .get(screen_num)
            .or_else(|| setup.roots.first())
            .ok_or(CaptureError::NoPrimaryMonitor)?;
        if setup.image_byte_order != ImageOrder::LSB_FIRST {
            return Err(CaptureError::UnsupportedFormat(
                "big-endian X11 pixel order is unsupported".into(),
            ));
        }
        let format = setup
            .pixmap_formats
            .iter()
            .find(|format| format.depth == screen.root_depth)
            .ok_or_else(|| {
                CaptureError::UnsupportedFormat(format!(
                    "X11 root depth {} has no pixmap format",
                    screen.root_depth
                ))
            })?;
        if format.bits_per_pixel != 32 {
            return Err(CaptureError::UnsupportedFormat(format!(
                "X11 {}-bit-per-pixel root is unsupported",
                format.bits_per_pixel
            )));
        }
        (
            screen.root,
            Rect {
                x: 0,
                y: 0,
                width: u32::from(screen.width_in_pixels),
                height: u32::from(screen.height_in_pixels),
            },
        )
    };
    Ok((Arc::new(conn), root, root_rect))
}

impl LinuxCapturer {
    pub(crate) fn new_monitor(
        monitor: &MonitorId,
        backend_kind: CaptureBackendKind,
        _mode: crate::backend::CaptureMode,
    ) -> CaptureResult<Self> {
        let (conn, root, root_rect) = open_screen()?;
        let monitors = xrandr::query_monitors(&conn)?;
        let candidate = monitors
            .iter()
            .find(|candidate| candidate.to_monitor_id().key() == monitor.key())
            .ok_or_else(|| {
                CaptureError::InvalidTarget(format!(
                    "X11 monitor {} is not connected",
                    monitor.stable_id()
                ))
            })?;
        let rect = Rect {
            x: candidate.x,
            y: candidate.y,
            width: candidate.width,
            height: candidate.height,
        };
        Ok(Self::from_parts(
            conn,
            root,
            root_rect,
            LinuxTarget::Rect(rect),
            backend_kind,
        ))
    }

    pub(crate) fn new_window(
        window: &WindowId,
        backend_kind: CaptureBackendKind,
        _mode: crate::backend::CaptureMode,
    ) -> CaptureResult<Self> {
        let xid = window.x11_id()?;
        let (conn, root, root_rect) = open_screen()?;
        let geometry = window::window_geometry(&conn, root, xid)?;
        let rect = Rect {
            x: geometry.x,
            y: geometry.y,
            width: geometry.width,
            height: geometry.height,
        };
        Ok(Self::from_parts(
            conn,
            root,
            root_rect,
            LinuxTarget::Window { window: xid, rect },
            backend_kind,
        ))
    }

    fn from_parts(
        conn: Arc<RustConnection>,
        root: xproto::Window,
        root_rect: Rect,
        target: LinuxTarget,
        backend_kind: CaptureBackendKind,
    ) -> Self {
        Self {
            pool: Arc::new(ShmPool::new(Arc::clone(&conn))),
            conn,
            root,
            root_rect,
            target,
            backend_kind,
            output_format: CapturePixelFormat::Rgba8,
            cursor_visible: true,
            shm_available: None,
            cursor_extension: None,
        }
    }

    fn current_rect(&mut self) -> CaptureResult<Rect> {
        match &mut self.target {
            LinuxTarget::Rect(rect) => Ok(*rect),
            LinuxTarget::Window { window, rect } => {
                let xid = *window;
                match window::window_geometry(&self.conn, self.root, xid) {
                    Ok(geometry) => {
                        *rect = Rect {
                            x: geometry.x,
                            y: geometry.y,
                            width: geometry.width,
                            height: geometry.height,
                        };
                        Ok(*rect)
                    }
                    Err(CaptureError::InvalidTarget(_)) => Err(CaptureError::MonitorLost),
                    Err(error) => Err(error),
                }
            }
        }
    }

    fn shm_ready(&mut self) -> CaptureResult<bool> {
        if let Some(ready) = self.shm_available {
            return Ok(ready);
        }
        let ready = match self.conn.extension_information(shm::X11_EXTENSION_NAME) {
            Ok(Some(_)) => match self.conn.shm_query_version()?.reply() {
                Ok(reply) => reply.major_version >= 1,
                Err(ReplyError::X11Error(_)) => false,
                Err(error) => return Err(error.into()),
            },
            Ok(None) | Err(ConnectionError::UnsupportedExtension) => false,
            Err(error) => return Err(error.into()),
        };
        self.shm_available = Some(ready);
        Ok(ready)
    }

    fn capture_via_shm(&mut self, rect: &Rect, len: usize) -> Result<Frame, AttemptError> {
        let mut pixels = match self.pool.acquire(len) {
            Ok(pixels) => pixels,
            Err(error @ (CaptureError::BufferOverflow | CaptureError::InvalidConfig(_))) => {
                return Err(AttemptError::Fatal(error));
            }
            Err(_) => return Err(AttemptError::Protocol),
        };
        let (x, y, width, height) = x11_coords(rect)?;
        let cookie = match self.conn.shm_get_image(
            self.root,
            x,
            y,
            width,
            height,
            u32::MAX,
            u8::from(ImageFormat::Z_PIXMAP),
            pixels.shmseg(),
            0,
        ) {
            Ok(cookie) => cookie,
            Err(ConnectionError::UnsupportedExtension) => {
                return Err(AttemptError::Protocol);
            }
            Err(error) => return Err(AttemptError::Fatal(error.into())),
        };
        let reply = match cookie.reply() {
            Ok(reply) => reply,
            Err(ReplyError::X11Error(_)) => return Err(AttemptError::Protocol),
            Err(ReplyError::ConnectionError(error)) => {
                return Err(AttemptError::Fatal(error.into()));
            }
        };
        if reply.depth == 0 {
            return Err(AttemptError::Protocol);
        }
        postprocess_pixels(pixels.as_mut_slice(), self.output_format);
        let width = u32::from(width);
        let height = u32::from(height);
        let frame = match self.output_format {
            CapturePixelFormat::Rgba8 => {
                Frame::from_mapped_packed(width, height, CapturePixelFormat::Rgba8, pixels)?
            }
            CapturePixelFormat::Bgra8 => Frame::from_mapped_bgra(width, height, pixels)?,
        };
        Ok(frame)
    }

    fn capture_via_cpu(&mut self, rect: &Rect, reuse: Option<Frame>) -> CaptureResult<Frame> {
        let (x, y, width, height) = x11_coords(rect)?;
        let reply = self
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.root,
                x,
                y,
                width,
                height,
                u32::MAX,
            )?
            .reply()?;
        if reply.depth == 0 {
            return Err(CaptureError::BackendUnavailable(
                "XGetImage returned an empty image".into(),
            ));
        }
        let width = u32::from(width);
        let height = u32::from(height);
        let expected = packed_len(width, height)?;
        if reply.data.len() < expected {
            return Err(CaptureError::BufferOverflow);
        }
        let mut frame = reuse.unwrap_or_else(Frame::empty);
        frame.prepare_for_overwrite(width, height, self.output_format)?;
        frame.as_mut_bytes()[..expected].copy_from_slice(&reply.data[..expected]);
        postprocess_pixels(&mut frame.as_mut_bytes()[..expected], self.output_format);
        Ok(frame)
    }

    fn cursor_shape(&mut self) -> CaptureResult<CursorShapeCapture> {
        if !self.cursor_extension_ready()? {
            return Ok(CursorShapeCapture::Unavailable);
        }
        let cookie = match self.conn.xfixes_get_cursor_image() {
            Ok(cookie) => cookie,
            Err(ConnectionError::UnsupportedExtension) => {
                self.cursor_extension = Some(false);
                return Ok(CursorShapeCapture::Unavailable);
            }
            Err(error) => return Err(error.into()),
        };
        match cookie.reply() {
            Ok(reply) => Ok(cursor_shape_from_xfixes(
                &reply.cursor_image,
                reply.width,
                reply.height,
                reply.xhot,
                reply.yhot,
            )),
            Err(ReplyError::X11Error(_)) => Ok(CursorShapeCapture::Unavailable),
            Err(ReplyError::ConnectionError(error)) => Err(error.into()),
        }
    }

    fn cursor_extension_ready(&mut self) -> CaptureResult<bool> {
        if let Some(ready) = self.cursor_extension {
            return Ok(ready);
        }
        let ready = match self.conn.extension_information(xfixes::X11_EXTENSION_NAME) {
            Ok(Some(_)) => match self.conn.xfixes_query_version(5, 0)?.reply() {
                Ok(reply) => reply.major_version >= 1,
                Err(ReplyError::X11Error(_)) => false,
                Err(error) => return Err(error.into()),
            },
            Ok(None) | Err(ConnectionError::UnsupportedExtension) => false,
            Err(error) => return Err(error.into()),
        };
        self.cursor_extension = Some(ready);
        Ok(ready)
    }
}

enum AttemptError {
    Protocol,
    Fatal(CaptureError),
}

impl From<CaptureError> for AttemptError {
    fn from(error: CaptureError) -> Self {
        Self::Fatal(error)
    }
}

impl MonitorCapturer for LinuxCapturer {
    fn capture(&mut self, reuse: Option<Frame>) -> CaptureResult<Frame> {
        let rect = self.current_rect()?;
        let clipped = rect.intersect(&self.root_rect).ok_or_else(|| {
            CaptureError::InvalidTarget(format!(
                "capture target {} is outside the X11 screen",
                self.target.stable_id()
            ))
        })?;
        if clipped.width == 0 || clipped.height == 0 {
            return Err(CaptureError::InvalidTarget(format!(
                "capture target {} has zero size",
                self.target.stable_id()
            )));
        }
        crate::admit_raster(clipped.width, clipped.height)?;
        let len = packed_len(clipped.width, clipped.height)?;
        let mut frame = if self.shm_ready()? {
            match self.capture_via_shm(&clipped, len) {
                Ok(frame) => frame,
                Err(AttemptError::Protocol) => {
                    self.shm_available = Some(false);
                    self.capture_via_cpu(&clipped, reuse)?
                }
                Err(AttemptError::Fatal(error)) => return Err(error),
            }
        } else {
            self.capture_via_cpu(&clipped, reuse)?
        };
        frame.metadata = Default::default();
        frame.metadata.backend_kind = self.backend_kind;
        frame
            .metadata
            .set_timing_with_format(Some(Instant::now()), None, TickFormat::Hns100);
        Ok(frame)
    }

    fn backend_kind(&self) -> CaptureBackendKind {
        self.backend_kind
    }

    fn set_output_pixel_format(&mut self, format: CapturePixelFormat) -> CaptureResult<()> {
        self.output_format = format;
        Ok(())
    }

    fn set_cursor_visible(&mut self, visible: bool) -> CaptureResult<()> {
        self.cursor_visible = visible;
        Ok(())
    }

    fn sample_cursor(&mut self) -> CaptureResult<Option<CursorSnapshot>> {
        let reply = self.conn.query_pointer(self.root)?.reply()?;
        let absolute_x = i32::from(reply.root_x);
        let absolute_y = i32::from(reply.root_y);
        if !reply.same_screen {
            return Ok(Some(CursorSnapshot {
                absolute_x,
                absolute_y,
                visible: false,
                shape: CursorShapeCapture::Unavailable,
            }));
        }
        let shape = self.cursor_shape()?;
        Ok(Some(CursorSnapshot {
            absolute_x,
            absolute_y,
            visible: self.cursor_visible,
            shape,
        }))
    }
}

fn postprocess_pixels(bytes: &mut [u8], output: CapturePixelFormat) {
    for pixel in bytes.chunks_exact_mut(4) {
        if output == CapturePixelFormat::Rgba8 {
            pixel.swap(0, 2);
        }
        pixel[3] = 0xFF;
    }
}

fn premultiplied_argb_to_rgba(pixel: u32) -> [u8; 4] {
    let alpha = (pixel >> 24) & 0xFF;
    if alpha == 0 {
        return [0, 0, 0, 0];
    }
    let unpremultiply =
        |channel: u32| -> u8 { (((channel * 255 + alpha / 2) / alpha).min(255)) as u8 };
    [
        unpremultiply((pixel >> 16) & 0xFF),
        unpremultiply((pixel >> 8) & 0xFF),
        unpremultiply(pixel & 0xFF),
        alpha as u8,
    ]
}

fn cursor_shape_from_xfixes(
    pixels: &[u32],
    width: u16,
    height: u16,
    xhot: u16,
    yhot: u16,
) -> CursorShapeCapture {
    let width = u32::from(width);
    let height = u32::from(height);
    if width == 0 || height == 0 || width > MAX_CURSOR_DIMENSION || height > MAX_CURSOR_DIMENSION {
        return CursorShapeCapture::Unavailable;
    }
    let Some(expected) = (width as usize).checked_mul(height as usize) else {
        return CursorShapeCapture::Unavailable;
    };
    if pixels.len() != expected {
        return CursorShapeCapture::Unavailable;
    }
    let mut rgba = Vec::with_capacity(expected * 4);
    for pixel in pixels {
        rgba.extend_from_slice(&premultiplied_argb_to_rgba(*pixel));
    }
    CursorShapeCapture::Captured(CursorShape::from_rgba(
        u32::from(xhot).min(width - 1),
        u32::from(yhot).min(height - 1),
        width,
        height,
        CursorCompositionMode::AlphaBlend,
        rgba,
    ))
}

fn packed_len(width: u32, height: u32) -> CaptureResult<usize> {
    let pixels = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or(CaptureError::BufferOverflow)?;
    pixels.checked_mul(4).ok_or(CaptureError::BufferOverflow)
}

fn x11_coords(rect: &Rect) -> CaptureResult<(i16, i16, u16, u16)> {
    let x = i16::try_from(rect.x).map_err(|_| CaptureError::BufferOverflow)?;
    let y = i16::try_from(rect.y).map_err(|_| CaptureError::BufferOverflow)?;
    let width = u16::try_from(rect.width).map_err(|_| CaptureError::BufferOverflow)?;
    let height = u16::try_from(rect.height).map_err(|_| CaptureError::BufferOverflow)?;
    Ok((x, y, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_intersection_clips_to_the_screen_bounds() {
        let screen = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let inside = Rect {
            x: 100,
            y: 100,
            width: 200,
            height: 200,
        };
        assert_eq!(inside.intersect(&screen), Some(inside));
        let left = Rect {
            x: -100,
            y: -50,
            width: 500,
            height: 400,
        };
        assert_eq!(
            left.intersect(&screen),
            Some(Rect {
                x: 0,
                y: 0,
                width: 400,
                height: 350,
            })
        );
        let corner = Rect {
            x: 1800,
            y: 1000,
            width: 400,
            height: 400,
        };
        assert_eq!(
            corner.intersect(&screen),
            Some(Rect {
                x: 1800,
                y: 1000,
                width: 120,
                height: 80,
            })
        );
        assert!(
            Rect {
                x: 1920,
                y: 0,
                width: 100,
                height: 100,
            }
            .intersect(&screen)
            .is_none()
        );
        assert!(
            Rect {
                x: -100,
                y: -100,
                width: 100,
                height: 100,
            }
            .intersect(&screen)
            .is_none()
        );
    }

    #[test]
    fn pixel_postprocessing_swaps_channels_and_sets_opaque_alpha() {
        let mut bgra = [1u8, 2, 3, 0x80, 10, 20, 30, 0];
        postprocess_pixels(&mut bgra, CapturePixelFormat::Bgra8);
        assert_eq!(bgra, [1, 2, 3, 0xFF, 10, 20, 30, 0xFF]);
        let mut rgba = [1u8, 2, 3, 0, 10, 20, 30, 0x40];
        postprocess_pixels(&mut rgba, CapturePixelFormat::Rgba8);
        assert_eq!(rgba, [3, 2, 1, 0xFF, 30, 20, 10, 0xFF]);
    }

    #[test]
    fn xfixes_argb_pixels_are_unpremultiplied_to_straight_rgba() {
        assert_eq!(premultiplied_argb_to_rgba(0), [0, 0, 0, 0]);
        assert_eq!(premultiplied_argb_to_rgba(0xFFFF_0000), [255, 0, 0, 255]);
        assert_eq!(
            premultiplied_argb_to_rgba(0x8080_8080),
            [255, 255, 255, 128]
        );
        assert_eq!(premultiplied_argb_to_rgba(0x8080_0000), [255, 0, 0, 128]);
    }

    #[test]
    fn xfixes_cursor_images_become_alpha_blended_cursor_shapes() {
        let shape = cursor_shape_from_xfixes(&[0xFFFF_0000], 1, 1, 0, 0);
        let CursorShapeCapture::Captured(shape) = shape else {
            panic!("expected captured cursor shape");
        };
        assert_eq!(shape.width, 1);
        assert_eq!(shape.height, 1);
        assert_eq!(shape.hotspot_x, 0);
        assert_eq!(shape.hotspot_y, 0);
        assert_eq!(shape.composition_mode, CursorCompositionMode::AlphaBlend);
        assert_eq!(&shape.shape_rgba[..], &[255, 0, 0, 255]);
        assert!(matches!(
            cursor_shape_from_xfixes(&[], 0, 1, 0, 0),
            CursorShapeCapture::Unavailable
        ));
        assert!(matches!(
            cursor_shape_from_xfixes(&[0xFFFF_0000], 2, 2, 0, 0),
            CursorShapeCapture::Unavailable
        ));
    }
}
