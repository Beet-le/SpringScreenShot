//! Linux X11 capture backend.
//!
//! M1 targets X11 (including XWayland). Wayland-native capture is out of
//! scope; sessions without a reachable X11 display surface
//! `BackendUnavailable` through the usual error mapping.

pub(crate) mod error;
pub(crate) mod input;
pub(crate) mod shm;

mod composite;
mod shm_capturer;
mod window;
mod xrandr;

use std::sync::{Arc, Mutex};

use x11rb::rust_connection::RustConnection;

use crate::backend::{
    AutoBackendPolicy, CaptureBackend, CaptureBackendKind, CaptureMode, MonitorCapturer,
};
use crate::error::{CaptureError, CaptureResult};
use crate::monitor::MonitorId;
use crate::region::{MonitorGeometry, MonitorLayout};
use crate::window::WindowId;

use self::shm_capturer::LinuxCapturer;

pub(crate) struct LinuxBackend {
    kind: CaptureBackendKind,
    connection: Mutex<Option<Arc<RustConnection>>>,
}

impl LinuxBackend {
    fn new(kind: CaptureBackendKind) -> Self {
        Self {
            kind,
            connection: Mutex::new(None),
        }
    }

    fn connection(&self) -> CaptureResult<Arc<RustConnection>> {
        let mut guard = self.connection.lock().map_err(|_| {
            CaptureError::platform(anyhow::anyhow!("X11 connection lock is poisoned"))
        })?;
        if let Some(connection) = guard.as_ref() {
            return Ok(Arc::clone(connection));
        }
        let connection = connect_single()?;
        *guard = Some(Arc::clone(&connection));
        Ok(connection)
    }
}

fn connect_single() -> CaptureResult<Arc<RustConnection>> {
    let (connection, _) = RustConnection::connect(None)?;
    Ok(Arc::new(connection))
}

pub(crate) fn build_backend(
    kind: CaptureBackendKind,
    auto_policy: Option<AutoBackendPolicy>,
) -> CaptureResult<Arc<dyn CaptureBackend>> {
    let requested_composite = matches!(kind, CaptureBackendKind::X11Composite);
    let resolved = match kind {
        CaptureBackendKind::Auto => auto_policy
            .unwrap_or_default()
            .normalized_priority()
            .into_iter()
            .find(|candidate| {
                matches!(
                    candidate,
                    CaptureBackendKind::X11Shm | CaptureBackendKind::X11Composite
                )
            })
            .unwrap_or(CaptureBackendKind::X11Shm),
        CaptureBackendKind::X11Shm | CaptureBackendKind::X11Composite => kind,
        other => {
            return Err(CaptureError::BackendUnavailable(format!(
                "requested backend {} is unavailable on Linux",
                other.as_str()
            )));
        }
    };
    let kind = if resolved == CaptureBackendKind::X11Composite {
        match connect_single() {
            Ok(connection) => match composite::is_available(&connection) {
                Ok(true) => CaptureBackendKind::X11Composite,
                Ok(false) if requested_composite => {
                    return Err(CaptureError::BackendUnavailable(
                        "X11 Composite extension is unavailable".into(),
                    ));
                }
                Err(error) if requested_composite => return Err(error),
                Ok(false) | Err(_) => CaptureBackendKind::X11Shm,
            },
            Err(error) if requested_composite => return Err(error),
            Err(_) => CaptureBackendKind::X11Shm,
        }
    } else {
        resolved
    };
    Ok(Arc::new(LinuxBackend::new(kind)))
}

pub(crate) fn layout(selected: Option<&[MonitorId]>) -> CaptureResult<MonitorLayout> {
    let connection = connect_single()?;
    let monitors = xrandr::query_monitors(&connection)?;
    let geometries = monitors
        .into_iter()
        .filter_map(|monitor| {
            let id = monitor.to_monitor_id();
            if selected.is_some_and(|selected| {
                !selected.iter().any(|candidate| candidate.key() == id.key())
            }) {
                return None;
            }
            Some(MonitorGeometry {
                monitor: id,
                x: monitor.x,
                y: monitor.y,
                width: monitor.width,
                height: monitor.height,
            })
        })
        .collect();
    build_layout(geometries)
}

fn build_layout(monitors: Vec<MonitorGeometry>) -> CaptureResult<MonitorLayout> {
    let left = monitors
        .iter()
        .map(|monitor| i64::from(monitor.x))
        .min()
        .ok_or(CaptureError::NoPrimaryMonitor)?;
    let top = monitors
        .iter()
        .map(|monitor| i64::from(monitor.y))
        .min()
        .ok_or(CaptureError::NoPrimaryMonitor)?;
    let right = monitors
        .iter()
        .map(|monitor| i64::from(monitor.x) + i64::from(monitor.width))
        .max()
        .unwrap_or(left);
    let bottom = monitors
        .iter()
        .map(|monitor| i64::from(monitor.y) + i64::from(monitor.height))
        .max()
        .unwrap_or(top);
    Ok(MonitorLayout {
        monitors,
        virtual_left: i32::try_from(left).map_err(|_| CaptureError::BufferOverflow)?,
        virtual_top: i32::try_from(top).map_err(|_| CaptureError::BufferOverflow)?,
        virtual_width: u32::try_from(right - left).map_err(|_| CaptureError::BufferOverflow)?,
        virtual_height: u32::try_from(bottom - top).map_err(|_| CaptureError::BufferOverflow)?,
    })
}

impl CaptureBackend for LinuxBackend {
    fn create_target_capturer(
        &self,
        _target: &crate::CaptureTarget,
        options: crate::CaptureOptions,
    ) -> CaptureResult<Option<Box<dyn MonitorCapturer>>> {
        if !matches!(options.backend_tuning, crate::BackendTuning::Default) {
            return Err(CaptureError::BackendUnavailable(
                "Windows capture tuning is unavailable on Linux".into(),
            ));
        }
        Ok(None)
    }

    fn enumerate_monitors(&self) -> CaptureResult<Vec<MonitorId>> {
        let connection = self.connection()?;
        Ok(xrandr::query_monitors(&connection)?
            .iter()
            .map(xrandr::X11Monitor::to_monitor_id)
            .collect())
    }

    fn primary_monitor(&self) -> CaptureResult<MonitorId> {
        let connection = self.connection()?;
        let monitors = xrandr::query_monitors(&connection)?;
        monitors
            .iter()
            .find(|monitor| monitor.primary)
            .or_else(|| monitors.first())
            .map(xrandr::X11Monitor::to_monitor_id)
            .ok_or(CaptureError::NoPrimaryMonitor)
    }

    fn monitor_layout(&self) -> CaptureResult<MonitorLayout> {
        layout(None)
    }

    fn inspect_window(&self, window: &WindowId) -> CaptureResult<crate::CaptureTargetInfo> {
        let connection = self.connection()?;
        let root = window::root_window(&connection)?;
        window::inspect_window(&connection, root, window)
    }

    fn create_monitor_capturer(
        &self,
        monitor: &MonitorId,
    ) -> CaptureResult<Box<dyn MonitorCapturer>> {
        let capturer =
            LinuxCapturer::new_monitor(monitor, self.kind, crate::CaptureWorkload::Snapshot)?;
        Ok(Box::new(capturer))
    }

    fn create_monitor_capturer_for_mode(
        &self,
        monitor: &MonitorId,
        mode: CaptureMode,
    ) -> CaptureResult<Box<dyn MonitorCapturer>> {
        let capturer = LinuxCapturer::new_monitor(monitor, self.kind, mode)?;
        Ok(Box::new(capturer))
    }

    fn create_window_capturer(&self, window: &WindowId) -> CaptureResult<Box<dyn MonitorCapturer>> {
        let capturer =
            LinuxCapturer::new_window(window, self.kind, crate::CaptureWorkload::Snapshot)?;
        Ok(Box::new(capturer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_and_macos_backends_are_rejected_on_linux() {
        for kind in [
            CaptureBackendKind::DxgiDuplication,
            CaptureBackendKind::WindowsGraphicsCapture,
            CaptureBackendKind::Gdi,
            CaptureBackendKind::ScreenCaptureKit,
        ] {
            let error = build_backend(kind, None)
                .err()
                .expect("other-platform backends must fail on Linux");
            assert!(matches!(error, CaptureError::BackendUnavailable(_)));
        }
    }

    #[test]
    fn x11_backends_are_accepted_without_requiring_a_display() {
        assert!(build_backend(CaptureBackendKind::X11Shm, None).is_ok());
        assert!(build_backend(CaptureBackendKind::Auto, None).is_ok());
        assert!(
            build_backend(
                CaptureBackendKind::Auto,
                Some(AutoBackendPolicy::prefer(CaptureBackendKind::X11Composite)),
            )
            .is_ok()
        );
    }

    #[test]
    fn x11_backend_captures_a_frame_when_a_display_is_available() {
        use x11rb::connection::Connection as _;

        let Ok((probe, _)) = RustConnection::connect(None) else {
            return;
        };
        let backend =
            build_backend(CaptureBackendKind::Auto, None).expect("Linux auto backend must build");
        let monitors = backend
            .enumerate_monitors()
            .expect("X11 display must expose monitors");
        assert!(
            !monitors.is_empty(),
            "X11 display must expose at least one monitor"
        );
        let primary = backend.primary_monitor().expect("primary monitor");
        assert!(
            monitors
                .iter()
                .any(|monitor| monitor.key() == primary.key())
        );

        let layout = backend.monitor_layout().expect("monitor layout");
        assert!(!layout.monitors.is_empty());
        assert!(layout.virtual_width > 0 && layout.virtual_height > 0);

        let mut capturer = backend
            .create_monitor_capturer(&primary)
            .expect("monitor capturer");
        let frame = capturer.capture(None).expect("first capture");
        let width = frame.width();
        let height = frame.height();
        assert!(width > 0 && height > 0);
        let expected_len = (width as usize) * (height as usize) * 4;
        assert_eq!(frame.as_bytes().len(), expected_len);

        let frame = capturer.capture(Some(frame)).expect("reused capture");
        assert_eq!((frame.width(), frame.height()), (width, height));
        assert_eq!(frame.as_bytes().len(), expected_len);

        capturer
            .set_output_pixel_format(crate::CapturePixelFormat::Bgra8)
            .expect("pixel format switch");
        let frame = capturer
            .capture(Some(frame))
            .expect("capture after format switch");
        assert_eq!(frame.pixel_format(), crate::CapturePixelFormat::Bgra8);
        assert_eq!(frame.as_bytes().len(), expected_len);

        let _cursor = capturer.sample_cursor().expect("cursor sample");

        let root = probe.setup().roots[0].root;
        let info = backend
            .inspect_window(&WindowId::from_x11_id(root))
            .expect("root window inspection");
        assert!(info.width > 0 && info.height > 0);
    }
}
