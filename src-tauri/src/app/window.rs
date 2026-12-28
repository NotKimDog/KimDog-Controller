//! Brings the window to whoever asked for it. On a PC with a screen at the desk
//! and another at the rig, it can otherwise open on the one not being looked at.

use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// Where the window should go to be on `screen`, or nothing when it already is.
fn placed(window: Area, screen: Area) -> Option<Area> {
    let middle = (window.x + window.width / 2, window.y + window.height / 2);
    let there = (screen.x..screen.x + screen.width).contains(&middle.0)
        && (screen.y..screen.y + screen.height).contains(&middle.1);
    // The title bar has to be within reach, and the whole window able to fit.
    let fits = window.width <= screen.width && window.height <= screen.height;
    if there && fits && window.y >= screen.y {
        return None;
    }
    let width = window.width.min(screen.width);
    let height = window.height.min(screen.height);
    Some(Area {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height) / 2,
        width,
        height,
    })
}

/// Moves the window to the screen the mouse is on, if it is not there.
pub fn bring_into_view(window: &WebviewWindow) {
    let Ok(mouse) = window.cursor_position() else {
        return;
    };
    let Ok(Some(screen)) = window.monitor_from_point(mouse.x, mouse.y) else {
        return;
    };
    let (Ok(at), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    let free = screen.work_area();
    let area = Area {
        x: free.position.x,
        y: free.position.y,
        width: free.size.width as i32,
        height: free.size.height as i32,
    };
    let now = Area {
        x: at.x,
        y: at.y,
        width: size.width as i32,
        height: size.height as i32,
    };
    let maximised = window.is_maximized().unwrap_or(false);
    // A maximised window hangs a few pixels over every edge of its own screen.
    if maximised
        && window
            .current_monitor()
            .ok()
            .flatten()
            .is_some_and(|current| current.position() == screen.position())
    {
        return;
    }
    let Some(to) = placed(now, area) else {
        return;
    };
    if maximised {
        let _ = window.unmaximize();
    }
    if to.width < now.width || to.height < now.height {
        let _ = window.set_size(PhysicalSize::new(to.width as u32, to.height as u32));
    }
    let _ = window.set_position(PhysicalPosition::new(to.x, to.y));
    if maximised {
        let _ = window.maximize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIG: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };

    #[test]
    fn a_window_is_brought_to_the_screen_asked_from() {
        let at = |x, y, width, height| Area {
            x,
            y,
            width,
            height,
        };
        assert_eq!(placed(at(100, 100, 1280, 800), RIG), None);
        // On the desk screen, to the right.
        assert_eq!(
            placed(at(2400, 200, 1280, 800), RIG),
            Some(at(320, 120, 1280, 800))
        );
        // Taller than the screen, as a large Windows scale makes it.
        assert_eq!(
            placed(at(0, -80, 1600, 1200), RIG),
            Some(at(160, 0, 1600, 1040))
        );
    }
}
