// SPDX-License-Identifier: GPL-3.0-or-later

//! OneiOS on-screen keyboard for macOS guests: hit testing on the touch side, painting on the scanout side.
//! It needs nothing from the guest, so it also works on the login and lock screens. US QWERTY HID usages.

use std::os::fd::RawFd;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use super::wire;

static ROTATE: AtomicU32 = AtomicU32::new(u32::MAX);
static OPEN: AtomicBool = AtomicBool::new(false);
static TOP: AtomicBool = AtomicBool::new(false);
static SHIFT: AtomicBool = AtomicBool::new(false);

const CLOSE: u32 = 0;
const MOVE: u32 = 1;
const LSHIFT: u32 = 0xE1;

type Key = (&'static str, u32, f32);

#[rustfmt::skip]
const ROWS: [&[Key]; 5] = [
    &[("1", 0x1e, 1.0), ("2", 0x1f, 1.0), ("3", 0x20, 1.0), ("4", 0x21, 1.0), ("5", 0x22, 1.0), ("6", 0x23, 1.0),
      ("7", 0x24, 1.0), ("8", 0x25, 1.0), ("9", 0x26, 1.0), ("0", 0x27, 1.0), ("<", 0x2a, 1.5)],
    &[("Q", 0x14, 1.0), ("W", 0x1a, 1.0), ("E", 0x08, 1.0), ("R", 0x15, 1.0), ("T", 0x17, 1.0), ("Y", 0x1c, 1.0),
      ("U", 0x18, 1.0), ("I", 0x0c, 1.0), ("O", 0x12, 1.0), ("P", 0x13, 1.0), ("-", 0x2d, 1.0)],
    &[("A", 0x04, 1.0), ("S", 0x16, 1.0), ("D", 0x07, 1.0), ("F", 0x09, 1.0), ("G", 0x0a, 1.0), ("H", 0x0b, 1.0),
      ("J", 0x0d, 1.0), ("K", 0x0e, 1.0), ("L", 0x0f, 1.0), (";", 0x33, 1.0), (">", 0x28, 1.5)],
    &[("^", LSHIFT, 1.5), ("Z", 0x1d, 1.0), ("X", 0x1b, 1.0), ("C", 0x06, 1.0), ("V", 0x19, 1.0), ("B", 0x05, 1.0),
      ("N", 0x11, 1.0), ("M", 0x10, 1.0), (",", 0x36, 1.0), (".", 0x37, 1.0), ("/", 0x38, 1.0), ("=", 0x2e, 1.0)],
    &[("X", CLOSE, 1.5), ("HAUT", MOVE, 2.0), ("ONEIOS", 0x2c, 7.0)],
];

/// The button shown while the keyboard is closed: x, y, width, height in landscape units.
const BUTTON: [f32; 4] = [0.865, 0.885, 0.125, 0.10];

/// Called at every session start: `None` turns the keyboard off (iOS, or trackpad input).
pub fn set_rotation(rotate: Option<u32>) {
    ROTATE.store(rotate.unwrap_or(u32::MAX), Relaxed);
    OPEN.store(false, Relaxed);
    SHIFT.store(false, Relaxed);
}

pub fn enabled() -> bool {
    ROTATE.load(Relaxed) != u32::MAX
}

/// Visible keys with their rectangles in landscape unit coordinates.
fn keys() -> Vec<([f32; 4], Key)> {
    if !OPEN.load(Relaxed) {
        return vec![(BUTTON, ("ONEIOS", MOVE, 1.0))];
    }
    let top = if TOP.load(Relaxed) { 0.0 } else { 0.5 };
    let mut out = Vec::new();
    for (r, row) in ROWS.iter().enumerate() {
        let units: f32 = row.iter().map(|k| k.2).sum();
        let mut x = 0.0;
        for &key in row.iter() {
            let w = key.2 / units;
            out.push(([x, top + r as f32 * 0.1, w, 0.1], key));
            x += w;
        }
    }
    out
}

/// A finger went down at `(x, y)` (landscape units). True when the keyboard takes it; HID records go to `out`.
pub fn tap(x: f32, y: f32, out: &mut Vec<u8>) -> bool {
    if !enabled() {
        return false;
    }
    let open = OPEN.load(Relaxed);
    let inside = |r: &[f32; 4]| (r[0]..r[0] + r[2]).contains(&x) && (r[1]..r[1] + r[3]).contains(&y);
    let Some((_, (_, usage, _))) = keys().into_iter().find(|(r, _)| inside(r)) else {
        return false;
    };
    match usage {
        _ if !open => OPEN.store(true, Relaxed),
        CLOSE => OPEN.store(false, Relaxed),
        MOVE => {
            TOP.fetch_xor(true, Relaxed);
        }
        LSHIFT => {
            SHIFT.fetch_xor(true, Relaxed);
        }
        _ => {
            let page = u32::from(wire::PAGE_KEYBOARD);
            let shift = SHIFT.swap(false, Relaxed);
            if shift {
                out.extend_from_slice(&wire::key(page, LSHIFT, true));
            }
            out.extend_from_slice(&wire::key(page, usage, true));
            out.extend_from_slice(&wire::key(page, usage, false));
            if shift {
                out.extend_from_slice(&wire::key(page, LSHIFT, false));
            }
        }
    }
    // A hover moves the guest pointer, which makes macOS present a new frame for us to paint on.
    out.extend_from_slice(&wire::pointer(0, true, x, y));
    true
}

#[rustfmt::skip]
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' | '0' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' | '5' => [31, 16, 30, 1, 1, 17, 14],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        ';' => [0, 12, 12, 0, 12, 4, 8],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '<' => [2, 4, 8, 16, 8, 4, 2],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        '^' => [4, 10, 17, 0, 0, 0, 0],
        _ => [0; 7],
    }
}

/// Paints into a linear 32-bit scanout buffer, turned the same way as the touch coordinates.
struct Canvas<'a> {
    px: &'a mut [u32],
    pitch: usize,
    w: usize,
    h: usize,
    rotate: u32,
}

impl Canvas<'_> {
    fn landscape(&self) -> (f32, f32) {
        if self.rotate == 90 || self.rotate == 270 {
            (self.h as f32, self.w as f32)
        } else {
            (self.w as f32, self.h as f32)
        }
    }

    /// A rectangle in landscape pixels.
    fn fill(&mut self, x: f32, y: f32, rw: f32, rh: f32, grey: u32) {
        let (lw, lh) = self.landscape();
        let (x, y, rw, rh) = match self.rotate {
            90 => (y, lw - x - rw, rh, rw),
            180 => (lw - x - rw, lh - y - rh, rw, rh),
            270 => (lh - y - rh, x, rh, rw),
            _ => (x, y, rw, rh),
        };
        let x0 = (x.max(0.0) as usize).min(self.w);
        let x1 = ((x + rw).max(0.0) as usize).min(self.w);
        let y0 = (y.max(0.0) as usize).min(self.h);
        let y1 = ((y + rh).max(0.0) as usize).min(self.h);
        for row in y0..y1 {
            self.px[row * self.pitch + x0..row * self.pitch + x1].fill(0xff00_0000 | (grey * 0x01_0101));
        }
    }

    fn keyboard(&mut self) {
        let (lw, lh) = self.landscape();
        let s = (lh / 180.0).floor().max(2.0);
        for (r, (label, usage, _)) in keys() {
            let (x, y, w, h) = (r[0] * lw, r[1] * lh, r[2] * lw, r[3] * lh);
            let lit = usage == LSHIFT && SHIFT.load(Relaxed);
            self.fill(x, y, w, h, 20);
            self.fill(x + 4.0, y + 4.0, w - 8.0, h - 8.0, if lit { 140 } else { 60 });
            let mut cx = x + (w - (label.len() as f32 * 6.0 - 1.0) * s) / 2.0;
            let cy = y + (h - 7.0 * s) / 2.0;
            for c in label.chars() {
                for (gy, bits) in glyph(c).into_iter().enumerate() {
                    for gx in 0..5 {
                        if bits & (16 >> gx) != 0 {
                            self.fill(cx + gx as f32 * s, cy + gy as f32 * s, s, s, 255);
                        }
                    }
                }
                cx += 6.0 * s;
            }
        }
    }
}

/// `struct dma_buf_sync` ioctl: `_IOW('b', 0, u64)`, flags WRITE (2) with START (0) or END (4).
fn sync(fd: RawFd, flags: u64) {
    // SAFETY: the ioctl only reads one u64 from a live variable.
    unsafe { libc::ioctl(fd, 0x4008_6200u32 as _, &flags as *const u64) };
}

/// Draws over a finished frame. `fence` is the GPU's acquire fence: painting before it signals would be lost.
pub fn paint(dmabuf: RawFd, fence: Option<RawFd>, w: u32, h: u32, stride: u32, offset: u32) {
    let rotate = ROTATE.load(Relaxed);
    let (w, h, stride, offset) = (w as usize, h as usize, stride as usize, offset as usize);
    if rotate == u32::MAX || stride < w * 4 || !stride.is_multiple_of(4) || !offset.is_multiple_of(4) {
        return;
    }
    if let Some(fd) = fence {
        let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd.
        if unsafe { libc::poll(&mut p, 1, 100) } <= 0 {
            return;
        }
    }
    let len = offset + stride * h;
    let prot = libc::PROT_READ | libc::PROT_WRITE;
    // SAFETY: a new shared mapping of a dma-buf we hold open.
    let map = unsafe { libc::mmap(std::ptr::null_mut(), len, prot, libc::MAP_SHARED, dmabuf, 0) };
    if map == libc::MAP_FAILED {
        return;
    }
    sync(dmabuf, 2);
    // SAFETY: `offset + stride * h` bytes are mapped, 4-byte aligned, and unused elsewhere in this process.
    let px = unsafe { std::slice::from_raw_parts_mut(map.cast::<u8>().add(offset).cast::<u32>(), stride / 4 * h) };
    Canvas { px, pitch: stride / 4, w, h, rotate }.keyboard();
    sync(dmabuf, 2 | 4);
    // SAFETY: unmaps exactly the mapping made above; `px` is no longer used.
    unsafe { libc::munmap(map, len) };
}
