// SPDX-License-Identifier: MIT
//! Bluetooth Core, Vol 3, Part H. Enroll a user-selected pair through
//! LE Secure Connections Just Works only. No legacy or MITM downgrade,
//! BR/EDR key derivation, background pairing or peer-initiated replacement.
use crate::{
    bond::{random, Address, Bond, Identity},
    host::{Host, SMP},
    Result,
};
use aes::Aes128;
use cmac::{Cmac, Mac};
use p256::{ecdh::diffie_hellman, elliptic_curve::sec1::ToEncodedPoint, PublicKey, SecretKey};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

fn cmac(key: &[u8; 16], parts: &[&[u8]]) -> [u8; 16] {
    let mut mac = Cmac::<Aes128>::new(key.into());
    for part in parts {
        mac.update(part)
    }
    mac.finalize().into_bytes().into()
}
fn reverse<const N: usize>(mut b: [u8; N]) -> [u8; N] {
    b.reverse();
    b
}
// Inputs and outputs are Bluetooth little endian, except the P-256 X
// coordinates and DH result, which are already in big endian SEC1 order.
fn f4(bx: &[u8], ax: &[u8], nb: [u8; 16]) -> [u8; 16] {
    reverse(cmac(&reverse(nb), &[bx, ax, &[0]]))
}
fn f5(shared: &[u8], na: [u8; 16], nb: [u8; 16], a: Address, b: Address) -> ([u8; 16], [u8; 16]) {
    const SALT: [u8; 16] = 0x6c888391aaf5a53860370bdb5a6083be_u128.to_be_bytes();
    let t = Zeroizing::new(cmac(&SALT, &[shared]));
    let derive = |counter: u8| {
        reverse(cmac(
            &t,
            &[
                &[counter],
                b"btle",
                &reverse(na),
                &reverse(nb),
                &reverse(a.wire()),
                &reverse(b.wire()),
                &[1, 0],
            ],
        ))
    };
    (derive(0), derive(1))
}
fn f6(k: [u8; 16], n1: [u8; 16], n2: [u8; 16], io: &[u8], a: Address, b: Address) -> [u8; 16] {
    reverse(cmac(
        &reverse(k),
        &[
            &reverse(n1),
            &reverse(n2),
            &[0; 16],
            &[io[2], io[1], io[0]],
            &reverse(a.wire()),
            &reverse(b.wire()),
        ],
    ))
}
struct Exchange<'a> {
    h: &'a mut Host,
    i: usize,
    cancel: &'a dyn Fn() -> bool,
}
impl Exchange<'_> {
    fn next<const N: usize>(&mut self, op: u8) -> Result<[u8; N]> {
        let b = self.h.receive(self.i, SMP, 12000, self.cancel)?;
        if b[0] == 5 && b.len() == 2 {
            return Err(format!("Hearing aid declined pairing ({:02x})", b[1]));
        }
        if b.len() != N + 1 || b[0] != op {
            return Err("Unexpected pairing response".into());
        }
        Ok(b[1..].try_into().unwrap())
    }
    fn reject(&mut self, reason: u8, message: &str) -> Result<Bond> {
        let _ = self.h.write(self.i, SMP, &[5, reason]);
        Err(message.into())
    }
    fn send(&mut self, op: u8, p: &[u8]) -> Result<()> {
        if (self.cancel)() {
            return Err("Cancelled".into());
        }
        let mut v = Zeroizing::new(vec![op]);
        v.extend_from_slice(p);
        self.h.write(self.i, SMP, &v)
    }
    fn pair(mut self, id: &Identity) -> Result<Bond> {
        let i = self.i;
        let a = self.h.local;
        let b = self.h.links[i].peer;
        // NoInputNoOutput, no OOB, bonding + SC + CT2, 128-bit key,
        // distribute identity in both directions. Never request a link key.
        const OFFER: [u8; 6] = [3, 0, 0x29, 16, 3, 3];
        self.send(1, &OFFER)?;
        let response = self.next::<6>(2)?;
        if response[0] > 4
            || response[1] != 0
            || response[2] & 0x0f != 9
            || response[3] != 16
            || response[4] & !3 != 0
            || response[5] & !3 != 0
            || response[4] & 2 == 0
            || response[5] & 2 == 0
        {
            return self.reject(
                3,
                "The aid did not agree to 128-bit Secure Connections bonding and identity exchange",
            );
        }
        let private = SecretKey::from_slice(&*Zeroizing::new(random::<32>()?))
            .map_err(|_| "Invalid ephemeral key")?;
        let local = private.public_key().to_encoded_point(false);
        let mut wire = local.as_bytes()[1..].to_vec();
        wire[..32].reverse();
        wire[32..].reverse();
        self.send(12, &wire)?;
        let mut peer = self.next::<64>(12)?;
        peer[..32].reverse();
        peer[32..].reverse();
        // Reject the fixed Bluetooth debug key and reflected keys.
        const DEBUG_X: [u8; 32] = [
            0x20, 0xb0, 0x03, 0xd2, 0xf2, 0x97, 0xbe, 0x2c, 0x5e, 0x2c, 0x83, 0xa7, 0xe9, 0xf9,
            0xa5, 0xb9, 0xef, 0xf4, 0x91, 0x11, 0xac, 0xf4, 0xfd, 0xdb, 0xcc, 0x03, 0x01, 0x48,
            0x0e, 0x35, 0x9d, 0xe6,
        ];
        if peer[..32] == local.as_bytes()[1..33] || peer[..32] == DEBUG_X {
            return self.reject(10, "Invalid peer public key");
        }
        let mut sec1 = [4; 65];
        sec1[1..].copy_from_slice(&peer);
        let point =
            PublicKey::from_sec1_bytes(&sec1).map_err(|_| "Invalid Bluetooth public key")?;
        let dh = diffie_hellman(private.to_nonzero_scalar(), point.as_affine());
        let confirm = self.next::<16>(3)?;
        let na = random::<16>()?;
        self.send(4, &na)?;
        let nb = self.next::<16>(4)?;
        if !bool::from(confirm.ct_eq(&f4(&peer[..32], &local.as_bytes()[1..33], nb))) {
            return self.reject(4, "Pairing confirmation failed");
        }
        let (mut mac, ltk) = f5(dh.raw_secret_bytes(), na, nb, a, b);
        let local_check = f6(mac, na, nb, &OFFER, a, b);
        let peer_check = f6(mac, nb, na, &response, b, a);
        mac.zeroize();
        self.send(13, &local_check)?;
        if !bool::from(peer_check.ct_eq(&self.next::<16>(13)?)) {
            return self.reject(11, "Pairing DHKey check failed");
        }
        self.h.encrypt(i, [0; 8], 0, &ltk, self.cancel)?;
        let key = self.next::<16>(8)?;
        let remote = self.next::<7>(9)?;
        if key == [0; 16]
            || remote[0] > 1
            || remote[0] == 1 && remote[6] & 0xc0 != 0xc0
            || b.is_private() && !b.resolved(key)
        {
            return self.reject(10, "Invalid hearing aid identity");
        }
        let identity = Address {
            ty: remote[0],
            bytes: remote[1..].try_into().unwrap(),
        };
        if !b.is_private() && b != identity {
            return self.reject(10, "Unexpected hearing aid identity");
        }
        self.send(8, &id.irk)?;
        let mut local_identity = [0; 7];
        local_identity[0] = id.local.ty;
        local_identity[1..].copy_from_slice(&id.local.bytes);
        self.send(9, &local_identity)?;
        Ok(Bond {
            id: id.clone(),
            peer: identity,
            peer_irk: Some(key),
            ltk,
            rand: [0; 8],
            ediv: 0,
            set: [0; 8],
        })
    }
}
impl Host {
    pub fn pair(&mut self, i: usize, id: &Identity, cancel: &dyn Fn() -> bool) -> Result<Bond> {
        Exchange { h: self, i, cancel }.pair(id)
    }
}
