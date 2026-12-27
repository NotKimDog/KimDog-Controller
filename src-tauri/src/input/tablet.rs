//! The buttons on a paired phone or tablet. Each tap is a short press of one of the last
//! twelve buttons on the virtual controller, which a game can be bound to like any other.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const BUTTONS: usize = 12;
/// Long enough for a game that looks only once a frame.
const PRESS: Duration = Duration::from_millis(150);

static UNTIL: Mutex<[Option<Instant>; BUTTONS]> = parking_lot::const_mutex([None; BUTTONS]);
/// Once a button has been used, the virtual controller is kept, so games do not see it leave.
static USED: AtomicBool = AtomicBool::new(false);

/// Presses button 1 to 12.
pub fn press(button: u8) -> Result<(), String> {
    let index = usize::from(button)
        .checked_sub(1)
        .filter(|index| *index < BUTTONS)
        .ok_or("There is no such button.")?;
    if !cfg!(windows) {
        return Err("Tablet buttons need a Windows PC.".into());
    }
    if !crate::app::requirements::vjoy_installed() {
        return Err("Install vJoy on your PC to use these buttons.".into());
    }
    UNTIL.lock()[index] = Some(Instant::now() + PRESS);
    USED.store(true, Ordering::Release);
    Ok(())
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn in_use() -> bool {
    USED.load(Ordering::Acquire)
}

/// Adds the buttons being pressed to a report of `count` buttons, on the last ones it has.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn add_to(pressed: &mut [bool; 128], count: usize) {
    add(pressed, count, *UNTIL.lock(), Instant::now());
}

fn add(pressed: &mut [bool; 128], count: usize, until: [Option<Instant>; BUTTONS], now: Instant) {
    let first = count.min(pressed.len()).saturating_sub(BUTTONS);
    for (index, until) in until.into_iter().enumerate() {
        if until.is_some_and(|until| now < until) && first + index < count {
            pressed[first + index] = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_land_on_the_last_buttons_and_let_go() {
        let now = Instant::now();
        let mut until = [None; BUTTONS];
        until[0] = Some(now + PRESS);
        until[11] = Some(now);
        let mut pressed = [false; 128];
        add(&mut pressed, 128, until, now);
        assert!(pressed[116]);
        assert!(!pressed[127], "a press that has ended is let go");
        let mut few = [false; 128];
        add(&mut few, 8, until, now);
        assert!(few[0]);
        assert!(press(0).is_err() && press(13).is_err());
    }
}
