// SPDX-License-Identifier: MIT
//! A single-threaded, user-mode LE audio host for the verified MT7922 function.
mod att;
mod bond;
mod host;
mod session;
mod smp;
mod usb;

pub use session::Session;
type Result<T> = std::result::Result<T, String>;

fn u16le(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
