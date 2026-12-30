//! Synthetic pointer input through the XTEST extension.
//!
//! Only wheel scrolling is needed in M1: long-screenshot capture reuses the
//! same path as Windows/macOS scroll stitching.

use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::errors::ConnectionError;
use x11rb::protocol::xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, MOTION_NOTIFY_EVENT};
use x11rb::protocol::xtest::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

use crate::error::{CaptureError, CaptureResult};

/// Upper bound for the number of wheel clicks injected per axis per call so a
/// runaway caller cannot flood the X server.
const MAX_STEPS_PER_AXIS: u32 = 64;

pub(crate) fn send_wheel_scroll(
    x: i32,
    y: i32,
    vertical_steps: i32,
    horizontal_steps: i32,
) -> CaptureResult<()> {
    let buttons = wheel_buttons(vertical_steps, horizontal_steps);
    if buttons.is_empty() {
        return Ok(());
    }
    let (conn, screen_num) = RustConnection::connect(None)?;
    let screen = conn
        .setup()
        .roots
        .get(screen_num)
        .or_else(|| conn.setup().roots.first())
        .ok_or(CaptureError::NoPrimaryMonitor)?;
    let root = screen.root;
    let max_x = i32::from(screen.width_in_pixels.saturating_sub(1));
    let max_y = i32::from(screen.height_in_pixels.saturating_sub(1));

    match conn.extension_information(xtest::X11_EXTENSION_NAME) {
        Ok(Some(_)) => {}
        Ok(None) | Err(ConnectionError::UnsupportedExtension) => {
            return Err(CaptureError::BackendUnavailable(
                "XTest extension is unavailable".into(),
            ));
        }
        Err(error) => return Err(error.into()),
    }
    conn.xtest_get_version(2, 2)?.reply()?;

    let x = x.clamp(0, max_x);
    let y = y.clamp(0, max_y);
    let root_x = i16::try_from(x).unwrap_or(i16::MAX);
    let root_y = i16::try_from(y).unwrap_or(i16::MAX);
    conn.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, 0, root, root_x, root_y, 0)?
        .check()?;
    for button in buttons {
        conn.xtest_fake_input(BUTTON_PRESS_EVENT, button, 0, root, 0, 0, 0)?
            .check()?;
        conn.xtest_fake_input(BUTTON_RELEASE_EVENT, button, 0, root, 0, 0, 0)?
            .check()?;
    }
    conn.flush()?;
    Ok(())
}

/// X11 core wheel button numbers: 4 up, 5 down, 6 left, 7 right.
fn wheel_buttons(vertical_steps: i32, horizontal_steps: i32) -> Vec<u8> {
    let vertical = vertical_steps.unsigned_abs().min(MAX_STEPS_PER_AXIS) as usize;
    let vertical_button = if vertical_steps >= 0 { 4 } else { 5 };
    let horizontal = horizontal_steps.unsigned_abs().min(MAX_STEPS_PER_AXIS) as usize;
    let horizontal_button = if horizontal_steps >= 0 { 7 } else { 6 };
    let mut buttons = Vec::with_capacity(vertical + horizontal);
    buttons.extend(std::iter::repeat_n(vertical_button, vertical));
    buttons.extend(std::iter::repeat_n(horizontal_button, horizontal));
    buttons
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_buttons_map_directions_to_x11_button_events() {
        assert!(wheel_buttons(0, 0).is_empty());
        assert_eq!(wheel_buttons(2, 0), vec![4, 4]);
        assert_eq!(wheel_buttons(-2, 0), vec![5, 5]);
        assert_eq!(wheel_buttons(0, 1), vec![7]);
        assert_eq!(wheel_buttons(0, -1), vec![6]);
        assert_eq!(wheel_buttons(1, -1), vec![4, 6]);
    }

    #[test]
    fn wheel_button_count_is_capped_per_axis() {
        assert_eq!(
            wheel_buttons(i32::MAX, 0).len(),
            MAX_STEPS_PER_AXIS as usize
        );
        assert_eq!(
            wheel_buttons(i32::MIN, 0).len(),
            MAX_STEPS_PER_AXIS as usize
        );
        assert_eq!(
            wheel_buttons(0, i32::MIN).len(),
            MAX_STEPS_PER_AXIS as usize
        );
    }
}
