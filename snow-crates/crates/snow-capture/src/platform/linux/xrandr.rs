//! Monitor enumeration for X11 through RandR 1.5 with pre-1.5 fallbacks.

use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::randr::{self, ConnectionExt as _, Rotation, SetConfig};
use x11rb::protocol::xproto::{ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

use crate::error::{CaptureError, CaptureResult};
use crate::monitor::{MonitorDesktopGeometry, MonitorId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct X11Monitor {
    pub(crate) output: Option<u32>,
    pub(crate) name: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) primary: bool,
}

impl X11Monitor {
    pub(crate) fn to_monitor_id(&self) -> MonitorId {
        let fallback = fnv1a_64(self.name.as_bytes());
        let (output_id, raw_handle) = match self.output {
            Some(output) => (u64::from(output), output as isize),
            None => (fallback, fallback as isize),
        };
        MonitorId::from_parts(0, output_id, raw_handle, self.name.clone(), self.primary)
            .with_desktop_geometry(MonitorDesktopGeometry {
                x: f64::from(self.x),
                y: f64::from(self.y),
                width: f64::from(self.width),
                height: f64::from(self.height),
                pixel_width: self.width,
                pixel_height: self.height,
            })
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub(crate) fn query_monitors(conn: &RustConnection) -> CaptureResult<Vec<X11Monitor>> {
    let (root, screen_width, screen_height) = screen_geometry(conn)?;
    let mut monitors = if randr_present(conn)? {
        let mut monitors = query_randr_monitors(conn, root)?;
        if monitors.is_empty() {
            monitors = query_screen_resources(conn, root)?;
        }
        monitors
    } else {
        Vec::new()
    };
    if monitors.is_empty() {
        monitors.push(X11Monitor {
            output: None,
            name: "screen".into(),
            x: 0,
            y: 0,
            width: screen_width,
            height: screen_height,
            primary: true,
        });
    }
    ensure_primary(&mut monitors);
    Ok(monitors)
}

fn screen_geometry(conn: &RustConnection) -> CaptureResult<(Window, u32, u32)> {
    let screen = conn
        .setup()
        .roots
        .first()
        .ok_or(CaptureError::NoPrimaryMonitor)?;
    Ok((
        screen.root,
        u32::from(screen.width_in_pixels),
        u32::from(screen.height_in_pixels),
    ))
}

fn randr_present(conn: &RustConnection) -> CaptureResult<bool> {
    match conn.extension_information(randr::X11_EXTENSION_NAME) {
        Ok(info) => Ok(info.is_some()),
        Err(ConnectionError::UnsupportedExtension) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn query_randr_monitors(conn: &RustConnection, root: Window) -> CaptureResult<Vec<X11Monitor>> {
    match conn.randr_query_version(1, 5)?.reply() {
        Ok(reply) if (reply.major_version, reply.minor_version) >= (1, 5) => {}
        Ok(_) | Err(ReplyError::X11Error(_)) => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    }
    let primary_output = primary_output(conn, root);
    let reply = match conn.randr_get_monitors(root, true)?.reply() {
        Ok(reply) => reply,
        Err(ReplyError::X11Error(_)) => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut monitors = Vec::with_capacity(reply.monitors.len());
    for (index, monitor) in reply.monitors.into_iter().enumerate() {
        if monitor.width == 0 || monitor.height == 0 {
            continue;
        }
        let name = match conn.get_atom_name(monitor.name)?.reply() {
            Ok(reply) => String::from_utf8_lossy(&reply.name).into_owned(),
            Err(ReplyError::X11Error(_)) => String::new(),
            Err(error) => return Err(error.into()),
        };
        let name = if name.is_empty() {
            format!("monitor-{index}")
        } else {
            name
        };
        let primary = monitor.primary
            || primary_output.is_some_and(|output| monitor.outputs.contains(&output));
        monitors.push(X11Monitor {
            output: monitor.outputs.first().copied(),
            name,
            x: i32::from(monitor.x),
            y: i32::from(monitor.y),
            width: u32::from(monitor.width),
            height: u32::from(monitor.height),
            primary,
        });
    }
    Ok(monitors)
}

fn primary_output(conn: &RustConnection, root: Window) -> Option<u32> {
    match conn.randr_get_output_primary(root).ok()?.reply() {
        Ok(reply) if reply.output != 0 => Some(reply.output),
        _ => None,
    }
}

fn query_screen_resources(conn: &RustConnection, root: Window) -> CaptureResult<Vec<X11Monitor>> {
    let resources = match conn.randr_get_screen_resources_current(root)?.reply() {
        Ok(reply) => reply,
        Err(ReplyError::X11Error(_)) => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let primary = primary_output(conn, root);
    let mut monitors = Vec::new();
    for output in resources.outputs {
        let output_info = match conn
            .randr_get_output_info(output, resources.config_timestamp)?
            .reply()
        {
            Ok(reply) => reply,
            Err(ReplyError::X11Error(_)) => continue,
            Err(error) => return Err(error.into()),
        };
        if output_info.crtc == 0 || output_info.status != SetConfig::SUCCESS {
            continue;
        }
        let crtc = match conn
            .randr_get_crtc_info(output_info.crtc, resources.config_timestamp)?
            .reply()
        {
            Ok(reply) => reply,
            Err(ReplyError::X11Error(_)) => continue,
            Err(error) => return Err(error.into()),
        };
        if crtc.width == 0 || crtc.height == 0 {
            continue;
        }
        let (width, height) = oriented_size(crtc.width, crtc.height, crtc.rotation);
        let name = String::from_utf8_lossy(&output_info.name)
            .trim_end_matches('\0')
            .to_owned();
        let name = if name.is_empty() {
            format!("output-{output}")
        } else {
            name
        };
        monitors.push(X11Monitor {
            output: Some(output),
            name,
            x: i32::from(crtc.x),
            y: i32::from(crtc.y),
            width,
            height,
            primary: primary == Some(output),
        });
    }
    Ok(monitors)
}

fn oriented_size(width: u16, height: u16, rotation: Rotation) -> (u32, u32) {
    let quarter_turn = u16::from(Rotation::ROTATE90) | u16::from(Rotation::ROTATE270);
    if u16::from(rotation) & quarter_turn != 0 {
        (u32::from(height), u32::from(width))
    } else {
        (u32::from(width), u32::from(height))
    }
}

fn ensure_primary(monitors: &mut [X11Monitor]) {
    if monitors.is_empty() || monitors.iter().any(|monitor| monitor.primary) {
        return;
    }
    let index = monitors
        .iter()
        .position(|monitor| {
            monitor.x <= 0
                && monitor.y <= 0
                && i64::from(monitor.x) + i64::from(monitor.width) > 0
                && i64::from(monitor.y) + i64::from(monitor.height) > 0
        })
        .unwrap_or(0);
    monitors[index].primary = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_identity_tracks_output_ids_and_name_hashes() {
        let monitor = X11Monitor {
            output: Some(42),
            name: "DP-1".into(),
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
            primary: true,
        };
        assert_eq!(
            monitor.to_monitor_id().stable_id(),
            "0000000000000000-000000000000002a"
        );
        assert_eq!(monitor.to_monitor_id().raw_handle(), 42);
        assert_eq!(
            monitor
                .to_monitor_id()
                .desktop_geometry()
                .unwrap()
                .pixel_width,
            2560
        );
        let unnamed = X11Monitor {
            output: None,
            ..monitor.clone()
        };
        let id = unnamed.to_monitor_id();
        assert_eq!(
            id.stable_id(),
            format!("0000000000000000-{:016x}", fnv1a_64(b"DP-1"))
        );
        assert_eq!(id.raw_handle(), fnv1a_64(b"DP-1") as isize);
    }

    #[test]
    fn primary_falls_back_to_the_monitor_covering_the_origin() {
        let make = |x: i32, primary: bool| X11Monitor {
            output: None,
            name: format!("m{x}"),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            primary,
        };
        let mut monitors = vec![make(1920, false), make(0, false)];
        ensure_primary(&mut monitors);
        assert!(monitors[1].primary);
        assert!(!monitors[0].primary);
        let mut already = vec![make(1920, true), make(0, false)];
        ensure_primary(&mut already);
        assert!(already[0].primary);
        assert!(!already[1].primary);
    }

    #[test]
    fn rotated_outputs_swap_oriented_extents() {
        assert_eq!(oriented_size(1920, 1080, Rotation::ROTATE0), (1920, 1080));
        assert_eq!(oriented_size(1920, 1080, Rotation::ROTATE90), (1080, 1920));
        assert_eq!(oriented_size(1920, 1080, Rotation::ROTATE180), (1920, 1080));
        assert_eq!(oriented_size(1920, 1080, Rotation::ROTATE270), (1080, 1920));
    }
}
