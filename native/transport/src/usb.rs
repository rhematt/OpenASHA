// SPDX-License-Identifier: MIT
//! Only the interface published by OpenASHA.Radio. No bus scan, driver
//! selection, firmware upload, or user-supplied controller commands.
use crate::{u16le, Result};
use std::{
    cell::UnsafeCell,
    collections::VecDeque,
    ffi::c_void,
    io,
    ptr::{null, null_mut},
    thread,
    time::Duration,
};

type Handle = *mut c_void;
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const APP: Guid = Guid(
    0x8da29b65,
    0xf5b4,
    0x4b03,
    [0x92, 3, 12, 0xd5, 0x82, 0xbc, 0x27, 0x14],
);
#[repr(C)]
struct Overlap {
    internal: usize,
    high: usize,
    offset: u64,
    event: Handle,
}
#[repr(C, packed)]
struct Setup {
    request_type: u8,
    request: u8,
    value: u16,
    index: u16,
    length: u16,
}
#[repr(C)]
#[derive(Default)]
struct Pipe {
    kind: u32,
    id: u8,
    max: u16,
    interval: u8,
}
#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Get_Device_Interface_ListW(
        guid: &Guid,
        id: *const u16,
        buf: *mut u16,
        len: u32,
        flags: u32,
    ) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sa: Handle,
        creation: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
    fn CloseHandle(h: Handle) -> i32;
    fn CreateEventW(sa: Handle, manual: i32, initial: i32, name: *const u16) -> Handle;
    fn ResetEvent(h: Handle) -> i32;
    fn WaitForMultipleObjects(n: u32, events: *const Handle, all: i32, timeout: u32) -> u32;
    fn CancelIoEx(file: Handle, overlap: *mut Overlap) -> i32;
}
#[link(name = "winusb")]
extern "system" {
    fn WinUsb_Initialize(file: Handle, dev: *mut Handle) -> i32;
    fn WinUsb_Free(dev: Handle) -> i32;
    fn WinUsb_QueryInterfaceSettings(dev: Handle, alternate: u8, descriptor: *mut u8) -> i32;
    fn WinUsb_QueryPipe(dev: Handle, alternate: u8, index: u8, pipe: &mut Pipe) -> i32;
    fn WinUsb_SetPipePolicy(dev: Handle, id: u8, policy: u32, len: u32, value: *const u32) -> i32;
    fn WinUsb_ReadPipe(
        dev: Handle,
        id: u8,
        buf: *mut u8,
        len: u32,
        n: *mut u32,
        overlap: *mut Overlap,
    ) -> i32;
    fn WinUsb_WritePipe(
        dev: Handle,
        id: u8,
        buf: *const u8,
        len: u32,
        n: *mut u32,
        overlap: *mut Overlap,
    ) -> i32;
    fn WinUsb_GetOverlappedResult(
        dev: Handle,
        overlap: *mut Overlap,
        n: *mut u32,
        wait: i32,
    ) -> i32;
    fn WinUsb_ControlTransfer(
        dev: Handle,
        setup: Setup,
        buf: *mut u8,
        len: u32,
        n: *mut u32,
        overlap: *mut Overlap,
    ) -> i32;
}
fn os(what: &str) -> String {
    format!("{}: {}", what, io::Error::last_os_error())
}

pub(crate) enum Packet {
    Event(Vec<u8>),
    Acl(Vec<u8>),
}
struct Port {
    // The driver can hold references until completion. Both allocations have
    // stable addresses and are drained before closing the file.
    id: u8,
    event: Handle,
    state: Box<UnsafeCell<Overlap>>,
    buf: Box<UnsafeCell<[u8; 4096]>>,
    pending: bool,
    inline: bool,
    bytes: Vec<u8>,
}
impl Port {
    fn new(id: u8) -> Result<Self> {
        let event = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
        if event.is_null() {
            return Err(os("Create USB completion"));
        }
        Ok(Self {
            id,
            event,
            state: Box::new(UnsafeCell::new(Overlap {
                internal: 0,
                high: 0,
                offset: 0,
                event,
            })),
            buf: Box::new(UnsafeCell::new([0; 4096])),
            pending: false,
            inline: false,
            bytes: Vec::new(),
        })
    }
    fn post(&mut self, h: Handle) -> Result<()> {
        unsafe {
            // SAFETY: no previous read is pending. Do not take Rust
            // references to either driver-owned allocation before completion.
            if ResetEvent(self.event) == 0 {
                return Err(os("Reset USB completion"));
            }
            self.state.get().write(Overlap {
                internal: 0,
                high: 0,
                offset: 0,
                event: self.event,
            });
            self.inline = WinUsb_ReadPipe(
                h,
                self.id,
                self.buf.get().cast(),
                4096,
                null_mut(),
                self.state.get(),
            ) != 0;
            if !self.inline && io::Error::last_os_error().raw_os_error() != Some(997) {
                return Err(os("Submit USB read"));
            }
        }
        self.pending = true;
        Ok(())
    }
    fn complete(&mut self, h: Handle, queue: &mut VecDeque<Packet>) -> Result<()> {
        let mut n = 0;
        if unsafe { WinUsb_GetOverlappedResult(h, self.state.get(), &mut n, 0) } == 0 {
            return Err(os("Receive USB packet"));
        }
        self.pending = false;
        // SAFETY: WinUsb_GetOverlappedResult returned success, so the
        // buffer is ours until the next post.
        let completed = unsafe { &*self.buf.get() };
        self.bytes.extend_from_slice(
            completed
                .get(..n as usize)
                .ok_or("Invalid USB transfer size")?,
        );
        self.post(h)?;
        let events = self.id == 0x81;
        let header = if events { 2 } else { 4 };
        while self.bytes.len() >= header {
            let n = header
                + if events {
                    self.bytes[1] as usize
                } else {
                    u16le(&self.bytes[2..]) as usize
                };
            if n > 4096 {
                return Err("Invalid USB HCI length".into());
            }
            if self.bytes.len() < n {
                break;
            }
            let packet = self.bytes.drain(..n).collect();
            queue.push_back(if events {
                Packet::Event(packet)
            } else {
                Packet::Acl(packet)
            });
        }
        Ok(())
    }
}
impl Drop for Port {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.event);
        }
    }
}
pub(crate) struct Usb {
    file: Handle,
    h: Handle,
    ports: [Port; 2],
    queue: VecDeque<Packet>,
    pub route: u8,
}
impl Drop for Usb {
    fn drop(&mut self) {
        unsafe {
            for port in &mut self.ports {
                if port.pending {
                    CancelIoEx(self.file, port.state.get());
                    let mut n = 0;
                    WinUsb_GetOverlappedResult(self.h, port.state.get(), &mut n, 1);
                }
            }
            if !self.h.is_null() {
                WinUsb_Free(self.h);
            }
            CloseHandle(self.file);
        }
    }
}

impl Usb {
    pub fn open() -> Result<Self> {
        let ports = [Port::new(0x81)?, Port::new(0x82)?];
        let mut path = [0u16; 2048];
        let result = unsafe {
            CM_Get_Device_Interface_ListW(&APP, null(), path.as_mut_ptr(), path.len() as u32, 0)
        };
        let end = path
            .iter()
            .position(|c| *c == 0)
            .ok_or("Invalid USB path")?;
        if result != 0
            || path.get(end + 1) != Some(&0)
            || !String::from_utf16_lossy(&path[..end])
                .to_ascii_lowercase()
                .starts_with(r"\\?\usb#vid_0489&pid_e0f5&mi_00#")
        {
            return Err("Expected exactly one OpenASHA MT7922 USB interface.".into());
        }
        let file = unsafe {
            CreateFileW(
                path.as_ptr(),
                0xc0000000,
                3,
                null_mut(),
                3,
                0x40000000,
                null_mut(),
            )
        };
        if file as isize == -1 {
            return Err(os("Open MT7922"));
        }
        let mut usb = Self {
            file,
            h: null_mut(),
            ports,
            queue: VecDeque::new(),
            route: 0x21,
        };
        if unsafe { WinUsb_Initialize(file, &mut usb.h) } == 0 {
            return Err(os("Initialize WinUSB"));
        }
        let mut desc = [0u8; 9];
        if unsafe { WinUsb_QueryInterfaceSettings(usb.h, 0, desc.as_mut_ptr()) } == 0
            || desc[2] != 0
            || desc[4] < 3
        {
            return Err("Unexpected Bluetooth interface".into());
        }
        let mut found = 0;
        for index in 0..desc[4] {
            let mut pipe = Pipe::default();
            if unsafe { WinUsb_QueryPipe(usb.h, 0, index, &mut pipe) } == 0 {
                return Err(os("Read pipe layout"));
            }
            found |= match (pipe.id, pipe.kind) {
                (0x81, 3) => 1,
                (0x82, 2) => 2,
                (2, 2) => 4,
                _ => 0,
            };
        }
        if found != 7 {
            return Err("Unexpected Bluetooth endpoint layout".into());
        }
        for endpoint in [0, 2] {
            if unsafe { WinUsb_SetPipePolicy(usb.h, endpoint, 3, 4, &1000) } == 0 {
                return Err(os("Set USB timeout"));
            }
        }
        usb.power()?;
        for p in &mut usb.ports {
            p.post(usb.h)?
        }
        Ok(usb)
    }
    fn control(&self, ty: u8, cmd: u8, value: u16, index: u16, b: &mut [u8]) -> Result<usize> {
        let mut n = 0;
        let setup = Setup {
            request_type: ty,
            request: cmd,
            value,
            index,
            length: b.len() as u16,
        };
        if unsafe {
            WinUsb_ControlTransfer(
                self.h,
                setup,
                b.as_mut_ptr(),
                b.len() as u32,
                &mut n,
                null_mut(),
            )
        } == 0
        {
            return Err(os("USB control transfer"));
        }
        if ty & 0x80 == 0 && n as usize != b.len() {
            return Err("Incomplete USB command".into());
        }
        Ok(n as usize)
    }
    fn function(&self, enable: bool) -> Result<u16> {
        let mut p = [
            0x6f,
            0xfc,
            6,
            1,
            6,
            2,
            0,
            if enable { 0 } else { 4 },
            enable as u8,
        ];
        self.control(0x20, 0, 0, 0, &mut p)?;
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(30));
            let mut b = [0; 64];
            let n = self.control(0xc0, 1, 48, 0, &mut b)?;
            if n == 0 {
                continue;
            }
            if n != if enable { 7 } else { 9 }
                || b[..7] != [0xe4, (n - 2) as u8, 2, 6, (n - 6) as u8, 0, 0]
            {
                return Err("Unexpected MediaTek reply".into());
            }
            return Ok(u16::from_be_bytes([b[7], b[8]]));
        }
        Err("MediaTek function query timed out".into())
    }
    fn power(&self) -> Result<()> {
        for (address, id) in [(0x70010200u32, 0x7922), (0x80021004, 0x8a00)] {
            let mut bytes = [0; 4];
            if self.control(
                0xc0,
                0x63,
                (address >> 16) as u16,
                address as u16,
                &mut bytes,
            )? != 4
                || u32::from_le_bytes(bytes) != id
            {
                return Err("Unsupported MediaTek chip or revision".into());
            }
        }
        match self.function(false)? {
            0x0404 => return Ok(()),
            0x0400 => {
                self.function(true)?;
            }
            0x0420 => {}
            _ => return Err("Unexpected MediaTek power state".into()),
        }
        for _ in 0..8 {
            thread::sleep(Duration::from_millis(100));
            match self.function(false)? {
                0x0404 => return Ok(()),
                0x0400 | 0x0420 => (),
                _ => break,
            }
        }
        Err("MediaTek function failed to start".into())
    }
    pub fn command(&mut self, op: u16, args: &[u8]) -> Result<()> {
        let mut b = zeroize::Zeroizing::new(Vec::with_capacity(3 + args.len()));
        b.extend(op.to_le_bytes());
        b.push(args.len() as u8);
        b.extend_from_slice(args);
        self.control(self.route, 0, 0, 0, &mut b)?;
        Ok(())
    }
    pub fn acl(&mut self, b: &[u8]) -> Result<()> {
        let mut n = 0;
        if unsafe { WinUsb_WritePipe(self.h, 2, b.as_ptr(), b.len() as u32, &mut n, null_mut()) }
            == 0
        {
            return Err(os("USB ACL write"));
        }
        if n as usize != b.len() {
            return Err("Incomplete ACL write".into());
        }
        Ok(())
    }
    pub fn poll(&mut self, ms: u32) -> Result<Option<Packet>> {
        if let Some(packet) = self.queue.pop_front() {
            return Ok(Some(packet));
        }
        let events = [self.ports[0].event, self.ports[1].event];
        let index = if let Some(i) = self.ports.iter().position(|port| port.inline) {
            i as u32
        } else {
            unsafe { WaitForMultipleObjects(2, events.as_ptr(), 0, ms) }
        };
        match index {
            0 | 1 => self.ports[index as usize].complete(self.h, &mut self.queue)?,
            258 => return Ok(None),
            _ => return Err(os("Wait for USB packet")),
        }
        Ok(self.queue.pop_front())
    }
}
