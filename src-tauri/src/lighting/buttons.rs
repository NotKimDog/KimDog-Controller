//! Static button LED colours and brightness, stored on the steering wheel itself.
//!
//! Register addresses come from the MOZA command table the previous KimDog app
//! used. Every write is confirmed by reading the register back.

use crate::{devices::moza, state::AppState, wheelbase::apply};
use serde::Serialize;
use std::{
    io::{self, Read, Write},
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

type Wheel<T> = apply::Session<T>;

/// The wheel answers on this address behind the base.
const RIM: u8 = 0x17;
pub const BUTTONS: u8 = 14;
const BRIGHTNESS: [u8; 3] = [27, 1, 255];

fn colour_register(button: u8) -> [u8; 4] {
    [31, 1, 255, button]
}

#[derive(Serialize)]
pub struct Buttons {
    pub model: String,
    /// One entry per button the wheel answered for, in order.
    pub colours: Vec<String>,
    pub brightness: Option<u8>,
}

pub(super) fn read<T: Read + Write>(
    port: &mut Wheel<T>,
    register: &[u8],
    width: usize,
) -> io::Result<Vec<u8>> {
    let mut probe = vec![0; width];
    probe[width - 1] = 1;
    let reply = port.query(0x40, RIM, register, &probe, register)?;
    if reply.len() == width {
        Ok(reply)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected wheel reply.",
        ))
    }
}

pub(super) fn write<T: Read + Write>(
    port: &mut Wheel<T>,
    register: &[u8],
    value: &[u8],
) -> io::Result<()> {
    if read(port, register, value.len())? == value {
        return Ok(());
    }
    // Sent again if it has not shown: an older rim can miss one or be slow.
    for _ in 0..3 {
        port.send(0x3f, RIM, register, value)?;
        for _ in 0..4 {
            if read(port, register, value.len())? == value {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(60));
        }
    }
    Err(io::Error::other("The wheel did not confirm the change."))
}

fn fetch<T: Read + Write>(port: &mut Wheel<T>, model: String) -> io::Result<Buttons> {
    let mut colours = Vec::new();
    for button in 0..BUTTONS {
        match read(port, &colour_register(button), 3) {
            Ok(rgb) => colours.push(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])),
            // Wheels with fewer buttons stop answering after the last one.
            Err(error) if error.kind() == io::ErrorKind::TimedOut => break,
            Err(error) => return Err(error),
        }
    }
    let brightness = read(port, &BRIGHTNESS, 1).ok().map(|value| value[0]);
    Ok(Buttons {
        model,
        colours,
        brightness,
    })
}

/// Opens the wheel for one short job, asking the RGB worker to let go of the port.
pub(super) fn with_wheel<R>(
    state: &AppState,
    job: impl FnOnce(&mut Wheel<Box<dyn serialport::SerialPort>>, String) -> Result<R, String>,
) -> Result<R, String> {
    let (port_name, model) = state
        .devices
        .read()
        .iter()
        .find(|device| {
            device.kind == crate::devices::DeviceKind::Wheelbase
                && device.connected
                && device.manufacturer.eq_ignore_ascii_case("MOZA")
        })
        .and_then(|device| Some((device.port.clone()?, device.model.clone())))
        .ok_or("Connect a MOZA wheelbase first.")?;
    if apply::pit_house_running(&mut sysinfo::System::new()) {
        return Err("Close Pit House to let KimDog Controller use the wheel.".into());
    }
    state.serial_yield.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_millis(900);
    let result = {
        // The worker may have been part way through opening the port, so only
        // go ahead once it is closed while we hold the gate.
        let _guard = loop {
            let guard = state.serial_gate.lock();
            if !state.wheel_serial_open.load(Ordering::Acquire) || Instant::now() >= deadline {
                break guard;
            }
            drop(guard);
            thread::sleep(Duration::from_millis(5));
        };
        apply::open_device(&port_name, &model).and_then(|mut port| {
            let rim = match port.identity_of(RIM) {
                Ok(rim) => rim,
                // Some rims stop giving their name but still take settings.
                Err(_) => {
                    read(&mut port, &super::watch::LIGHT_MODE, 1).map_err(|_| {
                        "No steering wheel answered. Check that the rim is attached."
                    })?;
                    let watched = state.wheel_rim.read().clone();
                    watched.unwrap_or_else(|| super::watch::UNNAMED.into())
                }
            };
            *state.wheel_rim.write() = Some(rim.clone());
            job(&mut port, rim)
        })
    };
    state.serial_yield.store(false, Ordering::Release);
    result
}

pub(crate) fn pixels(colours: &[String]) -> Vec<[u8; 3]> {
    colours
        .iter()
        .filter_map(|text| crate::lighting::parse_colour(text).map(|(r, g, b)| [r, g, b]))
        .collect()
}

/// The colours stored on an already open wheel. Empty when it has none.
pub(crate) fn stored<T: Read + Write>(port: &mut Wheel<T>) -> io::Result<Vec<[u8; 3]>> {
    fetch(port, String::new()).map(|found| pixels(&found.colours))
}

/// Streams live colours over the stored ones. Nothing is saved on the wheel.
pub(crate) fn stream<T: Read + Write>(port: &mut Wheel<T>, frame: &[[u8; 3]]) -> io::Result<()> {
    for payload in stream_commands(frame) {
        port.send(0x3f, RIM, &payload, &[])?;
    }
    Ok(())
}

/// Hands the button LEDs back to their stored colours.
pub(crate) fn release<T: Read + Write>(port: &mut Wheel<T>) -> io::Result<()> {
    port.send(0x3f, RIM, &mask_command(0, usize::from(BUTTONS)), &[])
}

/// Which button LEDs are lit, then which ones the wheel has, both 32 bits.
/// The firmware ignores the live colours without the second half.
fn mask_command(lit: u32, count: usize) -> Vec<u8> {
    let window = (1u32 << count) - 1;
    let mut payload = vec![26, 1];
    payload.extend((lit & window).to_le_bytes());
    payload.extend(window.to_le_bytes());
    payload
}

fn stream_commands(frame: &[[u8; 3]]) -> Vec<Vec<u8>> {
    let frame = &frame[..frame.len().min(usize::from(BUTTONS))];
    // The last packet is left short: filler entries can upset the wheel's
    // button inputs, and a zero filler would black out the first LED.
    let mut commands: Vec<Vec<u8>> = frame
        .chunks(5)
        .enumerate()
        .map(|(packet, group)| {
            let mut payload = vec![25, 1];
            for (i, pixel) in group.iter().enumerate() {
                payload.push((packet * 5 + i) as u8);
                payload.extend_from_slice(pixel);
            }
            payload
        })
        .collect();
    commands.push(mask_command(u32::MAX, frame.len()));
    commands
}
/// `None` when the attached wheel has no button colours. Any wheel that answers
/// for its button registers has them.
pub fn load(state: &AppState) -> Result<Option<Buttons>, String> {
    let found = with_wheel(state, |port, rim| {
        if moza::plain_rim(&rim) {
            return Ok(Buttons {
                model: rim,
                colours: Vec::new(),
                brightness: None,
            });
        }
        fetch(port, rim).map_err(|error| error.to_string())
    })?;
    *state.wheel_buttons.write() = Some(pixels(&found.colours));
    Ok((!found.colours.is_empty()).then_some(found))
}

pub fn save(state: &AppState, colours: &[String], brightness: u8) -> Result<Buttons, String> {
    let colours = colours
        .iter()
        .map(|text| {
            crate::lighting::parse_colour(text)
                .map(|(r, g, b)| [r, g, b])
                .ok_or_else(|| format!("{text} is not a colour."))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if colours.len() > usize::from(BUTTONS) || brightness > 100 {
        return Err("Those button settings are outside the supported range.".into());
    }
    let saved = with_wheel(state, |port, rim| {
        if moza::plain_rim(&rim) || read(port, &colour_register(0), 3).is_err() {
            return Err(format!(
                "{rim} has no button colours KimDog Controller can set."
            ));
        }
        (|| {
            for (button, colour) in (0..BUTTONS).zip(&colours) {
                write(port, &colour_register(button), colour)?;
            }
            write(port, &BRIGHTNESS, &[brightness])?;
            fetch(port, rim)
        })()
        .map_err(|error| error.to_string())
    })?;
    *state.wheel_buttons.write() = Some(pixels(&saved.colours));
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers like a rim that misses the first `missed` writes.
    struct SlowRim {
        value: u8,
        missed: usize,
        reply: std::collections::VecDeque<u8>,
    }

    impl Read for SlowRim {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.reply.len().min(buffer.len());
            for (slot, byte) in buffer.iter_mut().zip(self.reply.drain(..count)) {
                *slot = byte;
            }
            Ok(count)
        }
    }

    impl Write for SlowRim {
        fn write(&mut self, frame: &[u8]) -> io::Result<usize> {
            // Start, length, group, device, the two register bytes, the value.
            if frame[2] == 0x3f && self.missed > 0 {
                self.missed -= 1;
            } else if frame[2] == 0x3f {
                self.value = frame[6];
            } else {
                let answer = [frame[4], frame[5], self.value];
                let wire = crate::devices::moza::protocol::encode(0xc0, 0x71, &answer)
                    .map_err(io::Error::other)?;
                self.reply.extend(wire);
            }
            Ok(frame.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_change_the_rim_missed_is_sent_again() {
        let rim = |missed| {
            apply::Session::new(SlowRim {
                value: 1,
                missed,
                reply: Default::default(),
            })
        };
        assert!(write(&mut rim(2), &[29, 0], &[4]).is_ok());
        assert!(write(&mut rim(99), &[29, 0], &[4]).is_err());
    }

    #[test]
    fn button_registers_follow_the_wheel_command_table() {
        assert_eq!(colour_register(0), [31, 1, 255, 0]);
        assert_eq!(colour_register(13), [31, 1, 255, 13]);
    }

    #[test]
    fn live_button_frames_are_packed_five_to_a_packet() {
        let commands = stream_commands(&[[1, 2, 3]; 14]);
        assert_eq!(commands.len(), 4);
        assert_eq!(&commands[2][..6], &[25, 1, 10, 1, 2, 3]);
        assert_eq!(commands[2].len(), 2 + 4 * 4);
        assert_eq!(commands[3], vec![26, 1, 0xff, 0x3f, 0, 0, 0xff, 0x3f, 0, 0]);
    }

    /// Read-only: prints what the attached wheel reports.
    /// `KIMDOG_PORT=COM6 cargo test ... -- --ignored --nocapture read_attached_wheel`
    #[test]
    #[ignore = "needs a MOZA wheel on KIMDOG_PORT"]
    fn read_attached_wheel() {
        let name = std::env::var("KIMDOG_PORT").expect("set KIMDOG_PORT");
        let port = serialport::new(&name, 115_200)
            .timeout(Duration::from_millis(45))
            .dtr_on_open(false)
            .open()
            .expect("open the wheelbase port");
        let mut port = apply::Session::new(port);
        println!("base: {}", port.identity_of(0x13).expect("base identity"));
        let rim = port.identity_of(RIM).expect("wheel identity");
        println!("wheel: {rim}");
        let found = fetch(&mut port, rim).expect("button readback");
        println!("brightness: {:?}", found.brightness);
        println!("colours: {}", found.colours.join(" "));
    }

    /// Turns button 1 green for two seconds, then puts its colour back.
    #[test]
    #[ignore = "writes to the MOZA wheel on KIMDOG_PORT"]
    fn write_and_restore_attached_wheel() {
        let name = std::env::var("KIMDOG_PORT").expect("set KIMDOG_PORT");
        let port = serialport::new(&name, 115_200)
            .timeout(Duration::from_millis(45))
            .dtr_on_open(false)
            .open()
            .expect("open the wheelbase port");
        let mut port = apply::Session::new(port);
        let register = colour_register(0);
        let original = read(&mut port, &register, 3).expect("read button 1");
        let changed = write(&mut port, &register, &[0, 255, 0]);
        thread::sleep(Duration::from_secs(2));
        write(&mut port, &register, &original).expect("restore button 1");
        changed.expect("change button 1");
        assert_eq!(read(&mut port, &register, 3).expect("read back"), original);
    }
}
