//! A baseline JPEG encoder: the OV2640's JPEG engine, as a stop-gap.
//!
//! rsemu's `camera.sensor` passes a JPEG scene through in JPEG mode and
//! sends an empty frame for any other scene ("nothing here encodes one",
//! `rsemu_dev_periph::camera::render`, rsemu#311). The Cardware
//! firmware only ever runs its OV2640 in JPEG mode, so the board encodes
//! the picture in front of the lens itself, at the frame size the firmware
//! programs, and shows the sensor that JPEG. It goes when the sensor
//! encodes.
//!
//! What it writes is what the OV2640 sends (its datasheet's JPEG output:
//! baseline, YCbCr 4:2:2): ITU-T T.81 baseline sequential DCT, 8-bit
//! samples, three components with Y sampled 2 x 1 and Cb, Cr 1 x 1, the
//! example quantisation tables of Annex K.1 scaled to a quality, the
//! typical Huffman tables of Annex K.3. Integer arithmetic only (the DCT
//! with 12-bit cosines), so the bytes are the same on every host.

use alloc::vec::Vec;

use rsemu_dev_periph::camera::{Image, PixelFormat, Render, YuvOrder, render};

/// The forward DCT's basis, `C(u) cos((2x + 1) u pi / 16)` with `C(0) =
/// 1 / sqrt 2`, times 4096 (T.81 A.3.3).
const COS: [[i64; 8]; 8] = [
    [2896, 2896, 2896, 2896, 2896, 2896, 2896, 2896],
    [4017, 3406, 2276, 799, -799, -2276, -3406, -4017],
    [3784, 1567, -1567, -3784, -3784, -1567, 1567, 3784],
    [3406, -799, -4017, -2276, 2276, 4017, 799, -3406],
    [2896, -2896, -2896, 2896, 2896, -2896, -2896, 2896],
    [2276, -4017, 799, 3406, -3406, -799, 4017, -2276],
    [1567, -3784, 3784, -1567, -1567, 3784, -3784, 1567],
    [799, -2276, 3406, -4017, 4017, -3406, 2276, -799],
];

/// The zig-zag order (T.81 Figure A.6): `ZIGZAG[k]` is the row-major
/// index of the `k`-th coefficient.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// T.81 Table K.1, luminance, row-major.
const Q_LUMA: [u16; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

/// T.81 Table K.2, chrominance, row-major.
const Q_CHROMA: [u16; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

/// T.81 Table K.3: luminance DC, code counts by length and the values.
const DC_LUMA_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
/// T.81 Table K.4: chrominance DC.
const DC_CHROMA_BITS: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
/// The DC categories 0-11, the values of both DC tables.
const DC_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

/// T.81 Table K.5: luminance AC.
const AC_LUMA_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d];
const AC_LUMA_VALS: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
    0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5,
    0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

/// T.81 Table K.6: chrominance AC.
const AC_CHROMA_BITS: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77];
const AC_CHROMA_VALS: [u8; 162] = [
    0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
    0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0,
    0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
    0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
    0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
    0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
    0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

/// A Huffman table's codes by symbol (T.81 Annex C): `(code, length)`.
struct Codes([(u16, u8); 256]);

impl Codes {
    fn new(bits: &[u8; 16], vals: &[u8]) -> Codes {
        let mut out = [(0u16, 0u8); 256];
        let mut code = 0u16;
        let mut k = 0;
        for (i, &n) in bits.iter().enumerate() {
            for _ in 0..n {
                out[usize::from(vals[k])] = (code, i as u8 + 1);
                code += 1;
                k += 1;
            }
            code <<= 1;
        }
        Codes(out)
    }
}

/// The entropy-coded segment being written, with byte stuffing (T.81
/// B.1.1.5: a 0xFF data byte is followed by 0x00).
struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u16, len: u8) {
        if len == 0 {
            return;
        }
        self.acc = (self.acc << len) | (u32::from(value) & ((1 << len) - 1));
        self.n += u32::from(len);
        while self.n >= 8 {
            let b = (self.acc >> (self.n - 8)) as u8;
            self.out.push(b);
            if b == 0xFF {
                self.out.push(0);
            }
            self.n -= 8;
        }
        self.acc &= (1 << self.n) - 1;
    }

    /// Pad the last byte with ones (T.81 F.1.2.3).
    fn flush(&mut self) {
        if self.n > 0 {
            let pad = 8 - self.n as u8;
            self.put((1 << pad) - 1, pad);
        }
    }
}

/// The magnitude category of `v` and its bits (T.81 F.1.2.1).
fn category(v: i32) -> (u8, u16) {
    let size = (32 - v.unsigned_abs().leading_zeros()) as u8;
    let bits = if v < 0 { v - 1 } else { v };
    (size, bits as u16 & ((1u32 << size) - 1) as u16)
}

/// A quantisation table scaled to `quality` (1-100), as libjpeg's
/// `jpeg_quality_scaling` and the IJG's convention do; row-major.
fn scaled(table: &[u16; 64], quality: u8) -> [u16; 64] {
    let q = u32::from(quality.clamp(1, 100));
    let scale = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let mut out = [0u16; 64];
    for (o, &t) in out.iter_mut().zip(table) {
        *o = ((u32::from(t) * scale + 50) / 100).clamp(1, 255) as u16;
    }
    out
}

/// One 8 x 8 block, level-shifted samples in, quantised coefficients out
/// (row-major).
fn fdct_quant(block: &[i32; 64], q: &[u16; 64]) -> [i32; 64] {
    let mut out = [0i32; 64];
    for v in 0..8 {
        for u in 0..8 {
            let mut s: i64 = 0;
            for y in 0..8 {
                let mut row: i64 = 0;
                for x in 0..8 {
                    row += COS[u][x] * i64::from(block[y * 8 + x]);
                }
                s += COS[v][y] * row;
            }
            // 1/4 C(u) C(v) sum: the two cosines carry 2^24 and C().
            let d = 1i64 << 26;
            let coef = if s >= 0 {
                (s + d / 2) / d
            } else {
                (s - d / 2) / d
            };
            let qv = i64::from(q[v * 8 + u]);
            let qc = if coef >= 0 {
                (coef + qv / 2) / qv
            } else {
                (coef - qv / 2) / qv
            };
            out[v * 8 + u] = qc as i32;
        }
    }
    out
}

/// Entropy-code one block (T.81 F.1.2).
fn code_block(bits: &mut Bits, coef: &[i32; 64], prev_dc: &mut i32, dc: &Codes, ac: &Codes) {
    let diff = coef[0] - *prev_dc;
    *prev_dc = coef[0];
    let (s, b) = category(diff);
    let (c, l) = dc.0[usize::from(s)];
    bits.put(c, l);
    bits.put(b, s);
    let mut run = 0u8;
    for &zz in &ZIGZAG[1..] {
        let v = coef[zz];
        if v == 0 {
            run += 1;
            continue;
        }
        while run > 15 {
            let (c, l) = ac.0[0xF0];
            bits.put(c, l);
            run -= 16;
        }
        let (s, b) = category(v);
        let (c, l) = ac.0[usize::from((run << 4) | s)];
        bits.put(c, l);
        bits.put(b, s);
        run = 0;
    }
    if run > 0 {
        let (c, l) = ac.0[0x00];
        bits.put(c, l);
    }
}

fn segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
}

fn dht(body: &mut Vec<u8>, class_id: u8, bits: &[u8; 16], vals: &[u8]) {
    body.push(class_id);
    body.extend_from_slice(bits);
    body.extend_from_slice(vals);
}

/// `image` (or black, with none), area-averaged to `width x height` by
/// rsemu's camera scaler (the frame a sensor would deliver in YUV), and
/// encoded at `quality`. `width` must be even.
pub fn encode(image: Option<&Image>, width: u32, height: u32, quality: u8) -> Vec<u8> {
    let lines = render(
        image,
        &Render::new(PixelFormat::Yuv422(YuvOrder::Yuyv), width, height),
    );
    let (w, h) = (width as usize, height as usize);
    // Planes: Y at full size, Cb and Cr at half width.
    let mut yp = alloc::vec![0u8; w * h];
    let mut cb = alloc::vec![0u8; w / 2 * h];
    let mut cr = alloc::vec![0u8; w / 2 * h];
    for (row, line) in lines.iter().enumerate().take(h) {
        for pair in 0..w / 2 {
            let at = |i: usize| line.get(4 * pair + i).map_or(0, |&s| s as u8);
            yp[row * w + 2 * pair] = at(0);
            cb[row * (w / 2) + pair] = at(1);
            yp[row * w + 2 * pair + 1] = at(2);
            cr[row * (w / 2) + pair] = at(3);
        }
    }

    let ql = scaled(&Q_LUMA, quality);
    let qc = scaled(&Q_CHROMA, quality);
    let mut out = Vec::new();
    out.extend_from_slice(&[0xFF, 0xD8]);
    // DQT: two 8-bit tables, in zig-zag order (T.81 B.2.4.1).
    let mut body = Vec::new();
    for (id, t) in [(0u8, &ql), (1, &qc)] {
        body.push(id);
        body.extend(ZIGZAG.iter().map(|&i| t[i] as u8));
    }
    segment(&mut out, 0xDB, &body);
    // SOF0: 8-bit, the size, Y 2x1 on table 0, Cb and Cr 1x1 on table 1.
    let mut body = alloc::vec![8];
    body.extend_from_slice(&(height as u16).to_be_bytes());
    body.extend_from_slice(&(width as u16).to_be_bytes());
    body.extend_from_slice(&[3, 1, 0x21, 0, 2, 0x11, 1, 3, 0x11, 1]);
    segment(&mut out, 0xC0, &body);
    // DHT: the four Annex K tables.
    let mut body = Vec::new();
    dht(&mut body, 0x00, &DC_LUMA_BITS, &DC_VALS);
    dht(&mut body, 0x10, &AC_LUMA_BITS, &AC_LUMA_VALS);
    dht(&mut body, 0x01, &DC_CHROMA_BITS, &DC_VALS);
    dht(&mut body, 0x11, &AC_CHROMA_BITS, &AC_CHROMA_VALS);
    segment(&mut out, 0xC4, &body);
    // SOS: the three components, full spectral range.
    segment(&mut out, 0xDA, &[3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);

    let dc_l = Codes::new(&DC_LUMA_BITS, &DC_VALS);
    let ac_l = Codes::new(&AC_LUMA_BITS, &AC_LUMA_VALS);
    let dc_c = Codes::new(&DC_CHROMA_BITS, &DC_VALS);
    let ac_c = Codes::new(&AC_CHROMA_BITS, &AC_CHROMA_VALS);
    let mut bits = Bits {
        out: Vec::new(),
        acc: 0,
        n: 0,
    };
    let (mut py, mut pb, mut pr) = (0i32, 0i32, 0i32);
    // A block of `plane` (`pw` wide, `ph` high) at (bx, by), its edge
    // samples repeated past the picture (T.81 A.2.4 leaves them free).
    let block = |plane: &[u8], pw: usize, ph: usize, bx: usize, by: usize| -> [i32; 64] {
        let mut b = [0i32; 64];
        for y in 0..8 {
            for x in 0..8 {
                let sx = (bx + x).min(pw - 1);
                let sy = (by + y).min(ph - 1);
                b[y * 8 + x] = i32::from(plane[sy * pw + sx]) - 128;
            }
        }
        b
    };
    for my in (0..h).step_by(8) {
        for mx in (0..w).step_by(16) {
            for x in [mx, mx + 8] {
                let c = fdct_quant(&block(&yp, w, h, x, my), &ql);
                code_block(&mut bits, &c, &mut py, &dc_l, &ac_l);
            }
            let c = fdct_quant(&block(&cb, w / 2, h, mx / 2, my), &qc);
            code_block(&mut bits, &c, &mut pb, &dc_c, &ac_c);
            let c = fdct_quant(&block(&cr, w / 2, h, mx / 2, my), &qc);
            code_block(&mut bits, &c, &mut pr, &dc_c, &ac_c);
        }
    }
    bits.flush();
    out.extend_from_slice(&bits.out);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every AC table holds each (run, size) symbol once: run 0-15, size
    /// 1-10, and EOB and ZRL (T.81 F.1.2.2).
    #[test]
    fn the_ac_tables_hold_every_symbol_once() {
        for (bits, vals) in [
            (&AC_LUMA_BITS, &AC_LUMA_VALS),
            (&AC_CHROMA_BITS, &AC_CHROMA_VALS),
        ] {
            assert_eq!(bits.iter().map(|&b| usize::from(b)).sum::<usize>(), 162);
            let mut seen = [false; 256];
            for &v in vals {
                assert!(!seen[usize::from(v)], "{v:#x} twice");
                seen[usize::from(v)] = true;
            }
            for r in 0..16u8 {
                for s in 1..=10u8 {
                    assert!(seen[usize::from(r << 4 | s)], "{r}/{s} missing");
                }
            }
            assert!(seen[0x00] && seen[0xF0]);
        }
    }

    #[test]
    fn categories() {
        assert_eq!(category(0), (0, 0));
        assert_eq!(category(1), (1, 1));
        assert_eq!(category(-1), (1, 0));
        assert_eq!(category(5), (3, 5));
        assert_eq!(category(-5), (3, 2));
    }

    /// A flat block is its DC alone: 8 x level x 8 / 8, quantised.
    #[test]
    fn a_flat_block_has_only_dc() {
        let block = [100i32; 64];
        let q = [1u16; 64];
        let c = fdct_quant(&block, &q);
        assert_eq!(c[0], 800);
        assert!(c[1..].iter().all(|&v| v == 0));
    }

    #[test]
    fn a_frame_is_a_whole_baseline_jpeg() {
        let img = Image::gray8(4, 4, alloc::vec![255; 16]).unwrap();
        let j = encode(Some(&img), 320, 240, 50);
        assert_eq!(&j[..2], &[0xFF, 0xD8]);
        assert_eq!(&j[j.len() - 2..], &[0xFF, 0xD9]);
        // SOF0 with the size.
        let sof = j.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        assert_eq!(&j[sof + 5..sof + 9], &[0, 240, 1, 64]);
        // No marker inside the entropy-coded data.
        let sos = j.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
        let data = &j[sos + 14..j.len() - 2];
        assert!(data.windows(2).all(|w| w[0] != 0xFF || w[1] == 0));
        // The same every time.
        assert_eq!(j, encode(Some(&img), 320, 240, 50));
    }
}
