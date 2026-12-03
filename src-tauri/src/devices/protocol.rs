//! Moza wire protocol (based on original C# MozaWireProtocol).
//! Framing: 0x7E + length + group + device + payload + checksum, with 0x7E escaping.

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MozaReply {
    pub group: u8,
    pub device: u8,
    pub payload: Vec<u8>,
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("payload length must be 1..=64, got {0}")]
    InvalidPayloadLength(usize),
    #[error("invalid frame")]
    InvalidFrame,
}

fn push_escaped(wire: &mut Vec<u8>, value: u8) {
    wire.push(value);
    if value == 0x7e {
        wire.push(value); // escape
    }
}

/// Encode a command into the wire format used by Moza devices.
pub fn encode(group: u8, device: u8, payload: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    if payload.is_empty() || payload.len() > 64 {
        return Err(ProtocolError::InvalidPayloadLength(payload.len()));
    }

    let mut wire = Vec::with_capacity(payload.len() + 16);
    wire.push(0x7e);
    wire.push(payload.len() as u8);

    push_escaped(&mut wire, group);
    push_escaped(&mut wire, device);
    for &b in payload {
        push_escaped(&mut wire, b);
    }

    let checksum = (13u8).wrapping_add(wire.iter().map(|&b| b as u16).sum::<u16>() as u8);
    push_escaped(&mut wire, checksum);

    Ok(wire)
}

/// Response device nibble swap used by the protocol.
pub fn response_device(device: u8) -> u8 {
    (device >> 4) | (device << 4)
}

/// Streaming decoder that resynchronises on noise / bad checksums.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    pub invalid_frames: u64,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Vec<MozaReply> {
        self.buffer.extend_from_slice(bytes);
        let mut replies = Vec::new();

        loop {
            let start = match self.buffer.iter().position(|&b| b == 0x7e) {
                Some(i) => i,
                None => {
                    self.buffer.clear();
                    break;
                }
            };

            if start > 0 {
                self.buffer.drain(..start);
            }
            if self.buffer.len() < 2 {
                break;
            }

            let length = self.buffer[1] as usize;
            if length < 1 || length > 64 {
                self.buffer.remove(0);
                self.invalid_frames += 1;
                continue;
            }

            let mut position = 2;
            let mut wire_sum: u16 = 13 + 0x7e + length as u16;
            let mut body = Vec::new();
            let mut incomplete = false;
            let mut invalid = false;

            while body.len() < length + 3 {
                if position >= self.buffer.len() {
                    incomplete = true;
                    break;
                }
                let value = self.buffer[position];
                position += 1;
                if value == 0x7e {
                    if position >= self.buffer.len() {
                        incomplete = true;
                        break;
                    }
                    if self.buffer[position] != 0x7e {
                        invalid = true;
                        break;
                    }
                    position += 1;
                }
                if body.len() < length + 2 {
                    wire_sum += if value == 0x7e {
                        value as u16 * 2
                    } else {
                        value as u16
                    };
                }
                body.push(value);
            }

            if incomplete {
                break;
            }
            if invalid || body.last().copied() != Some(wire_sum as u8) {
                self.buffer.remove(0);
                self.invalid_frames += 1;
                continue;
            }

            replies.push(MozaReply {
                group: body[0],
                device: body[1],
                payload: body[2..2 + length].to_vec(),
            });
            self.buffer.drain(..position);
        }

        replies
    }
}

/// Per-LED packet used by Moza LED serial (index 0..=9).
pub fn led_packet(index: u8, r: u8, g: u8, b: u8) -> Result<[u8; 12], ProtocolError> {
    if index > 9 {
        return Err(ProtocolError::InvalidPayloadLength(index as usize));
    }
    let checksum = (0x0Au8)
        .wrapping_add(index)
        .wrapping_sub(5)
        .wrapping_add(r)
        .wrapping_add(g)
        .wrapping_add(b)
        .wrapping_sub(255);
    Ok([
        0x7E, 0x07, 0x3F, 0x17, 0x1F, 0x00, 0xFF, index, r, g, b, checksum,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_basic() {
        let frame = encode(0x01, 0x20, &[0x10, 0x00]).unwrap();
        assert_eq!(frame[0], 0x7e);
        assert!(frame.len() > 5);
    }

    #[test]
    fn led_packet_index_range() {
        assert!(led_packet(0, 255, 0, 0).is_ok());
        assert!(led_packet(9, 0, 255, 0).is_ok());
        assert!(led_packet(10, 0, 0, 255).is_err());
    }
}
