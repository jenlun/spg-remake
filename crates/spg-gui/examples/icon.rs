//! Render the app icon (1024x1024 PNG with alpha): `icon OUT.png`.
use spg_gui::render::Glyphs;

const BLUE: [u8; 3] = [0, 0, 170];
const RED: [u8; 3] = [170, 0, 0];
const YELLOW: [u8; 3] = [255, 255, 85];
const WHITE: [u8; 3] = [255, 255, 255];
const GRAY: [u8; 3] = [170, 170, 170];

struct Img {
    px: Vec<[u8; 4]>,
}

impl Img {
    fn set(&mut self, x: usize, y: usize, c: [u8; 3]) {
        if x < 1024 && y < 1024 && self.px[y * 1024 + x][3] != 0 {
            self.px[y * 1024 + x] = [c[0], c[1], c[2], 255];
        }
    }
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
    /// Text in the VGA font at `scale` (cell 8s x 16s).
    fn text(&mut self, g: &mut Glyphs, x: usize, y: usize, s: &str, fg: [u8; 3], bg: Option<[u8; 3]>) {
        let sc = g.scale();
        for (i, ch) in s.chars().enumerate() {
            let m = g.mask(ch).to_vec();
            let (cw, chh) = (8 * sc, 16 * sc);
            for yy in 0..chh {
                for xx in 0..cw {
                    let on = m[yy * cw + xx] != 0;
                    if on {
                        self.set(x + i * cw + xx, y + yy, fg);
                    } else if let Some(b) = bg {
                        self.set(x + i * cw + xx, y + yy, b);
                    }
                }
            }
        }
    }
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "icon.png".into());
    // macOS icon grid: an 824x824 rounded square centred in 1024.
    let (o, size, r) = (100usize, 824usize, 185.0f64);
    let mut img = Img { px: vec![[0, 0, 0, 0]; 1024 * 1024] };
    for y in 0..1024 {
        for x in 0..1024 {
            let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
            let (lo, hi) = (o as f64 + r, (o + size) as f64 - r);
            let dx = if fx < lo { lo - fx } else if fx > hi { fx - hi } else { 0.0 };
            let dy = if fy < lo { lo - fy } else if fy > hi { fy - hi } else { 0.0 };
            let inside = fx >= o as f64 && fx < (o + size) as f64 && fy >= o as f64 && fy < (o + size) as f64 && dx * dx + dy * dy <= r * r;
            if inside {
                img.px[y * 1024 + x] = [BLUE[0], BLUE[1], BLUE[2], 255];
            }
        }
    }
    // SpG's double frame in red.
    let (fo, t, gap) = (o + 70, 10, 12);
    for k in [0, t + gap] {
        let (a, w) = (fo + k, size - 140 - 2 * k);
        img.rect(a, a, w, t, RED);
        img.rect(a, a + w - t, w, t, RED);
        img.rect(a, a, t, w, RED);
        img.rect(a + w - t, a, t, w, RED);
    }
    // Title label, as on every SpG screen.
    let mut g = Glyphs::new(4);
    let title = " Main ";
    let tw = title.len() * 32;
    img.text(&mut g, 512 - tw / 2, fo - 26, title, YELLOW, Some(RED));
    // SPG, large.
    let mut big = Glyphs::new(13);
    img.text(&mut big, 512 - 3 * 104 / 2, 330, "SPG", YELLOW, None);
    let mut mid = Glyphs::new(5);
    img.text(&mut mid, 512 - 6 * 40 / 2, 560, "REMAKE", WHITE, None);
    // A few track rows.
    let mut small = Glyphs::new(3);
    for (i, row) in ["1 ----------", "2 ----------"].iter().enumerate() {
        img.text(&mut small, 512 - row.len() * 24 / 2, 680 + i * 52, row, GRAY, None);
    }
    std::fs::write(&out, png(&img.px)).expect("write");
}

/// A minimal PNG encoder (RGBA, stored deflate blocks).
fn png(px: &[[u8; 4]]) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, ty: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut c = ty.to_vec();
        c.extend(data);
        out.extend(&c);
        out.extend(crc(&c).to_be_bytes());
    }
    let mut raw = vec![];
    for y in 0..1024 {
        raw.push(0);
        for x in 0..1024 {
            raw.extend(px[y * 1024 + x]);
        }
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = vec![];
    ihdr.extend(1024u32.to_be_bytes());
    ihdr.extend(1024u32.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
