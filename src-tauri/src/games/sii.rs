//! Opens the truck games' `.sii` files. Profiles are stored locked, as `ScsC`.

use aes::cipher::{block_padding::NoPadding, BlockModeDecrypt, KeyIvInit};
use std::io::Read;

/// The key every copy of the games uses, as published by the SII_Decrypt project.
const KEY: [u8; 32] = [
    0x2a, 0x5f, 0xcb, 0x17, 0x91, 0xd2, 0x2f, 0xb6, 0x02, 0x45, 0xb3, 0xd8, 0x36, 0x9e, 0xd0, 0xb2,
    0xc2, 0x73, 0x71, 0x56, 0x3f, 0xbf, 0x1f, 0x3c, 0x9e, 0xdf, 0x6b, 0x11, 0x82, 0x5a, 0x5d, 0x0a,
];
/// Signature, checksum, starting vector and the size once unpacked.
const HEADER: usize = 4 + 32 + 16 + 4;
/// Profiles are a few kilobytes. This stops a damaged file asking for more.
const LARGEST: u64 = 32 * 1024 * 1024;

/// What is inside a file, unlocked and unpacked if it needs to be.
pub fn open(file: &[u8]) -> Option<Vec<u8>> {
    if !file.starts_with(b"ScsC") {
        return Some(file.to_vec());
    }
    let iv: [u8; 16] = file.get(36..52)?.try_into().ok()?;
    let mut data = file.get(HEADER..)?.to_vec();
    let plain = cbc::Decryptor::<aes::Aes256>::new(&KEY.into(), &iv.into())
        .decrypt_padded::<NoPadding>(&mut data)
        .ok()?;
    let mut unpacked = Vec::new();
    flate2::read::ZlibDecoder::new(plain)
        .take(LARGEST)
        .read_to_end(&mut unpacked)
        .ok()?;
    Some(unpacked)
}
