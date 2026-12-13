//! INSTMENT.LIB: the Universal Librarian's instrument definitions (SpG 4.11), and the
//! SysEx they describe: dump requests, uploads (receive), downloads (transmit) and
//! audition. Format notes in docs/spec/instment-lib.md.
//!
//! Three protocols are handled, chosen from each data block's parameters:
//! - bulk: one request, one reply holding the whole bank (Yamaha DX7);
//! - per program: one request and reply per program, data optionally sent as nibble
//!   pairs (Oberheim Matrix-1000);
//! - Roland: one RQ1 request at the block's address, data back in DT1 packets
//!   addressed within the block (Roland D-70).

use anyhow::{bail, Result};

pub const MAGIC: u16 = 0x0645;
const DIR_ENTRY: usize = 27;
const HEADER: usize = 0x54;
const BLOCK: usize = 442;
const SLOT: usize = 0x31;
const FIRST_SLOT: usize = 0x73;
/// Data bytes per Roland DT1 packet when transmitting (as the D-70 sends its dumps).
const ROLAND_PACKET: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Protocol {
    Bulk,
    PerProgram,
    Roland,
    /// GENERIC: no requests; every SysEx message that comes in is the next program, and
    /// Transmit sends them back as they are. Also NAMES ONLY / PAUSE (no data at all).
    Generic,
    /// Roland with 4-byte addresses, one program made of separately addressed parts
    /// (JV-1080: Patch Common + 4 Patch Tones). Built-in definitions only.
    RolandParts,
}

/// Address layout for `Protocol::RolandParts` (all addresses 7-bit packed).
#[derive(Clone, Debug, Default)]
pub struct RolandParts {
    pub model: u8,
    /// Device ID for channel 1 (Roland unit number 17 = 10h).
    pub dev_base: u8,
    /// Address of program 1 and the step to the next program.
    pub base: u32,
    pub step: u32,
    /// (offset within the program, size) of each part.
    pub parts: Vec<(u32, usize)>,
}

#[derive(Clone, Debug)]
pub struct BlockDef {
    pub name: String,
    pub programs: usize,
    /// Bytes per program as sent.
    pub size: usize,
    /// 2: data sent as nibble pairs (low nibble first).
    pub encoding: usize,
    pub protocol: Protocol,
    /// Program name position and length in the (decoded) program data.
    pub name_off: usize,
    pub name_len: usize,
    /// Templates: 0 request, 1 reply header, 2 send header, 3 send trailer, 4 audition
    /// header, 5 audition trailer (raw, up to the FF 02 end mark).
    pub templates: [Vec<u8>; 6],
    pub roland: Option<RolandParts>,
}

#[derive(Clone, Debug)]
pub struct InstDef {
    pub id: u16,
    pub name: String,
    /// Bank file extension, e.g. ".B13".
    pub ext: String,
    pub flags: u16,
    pub blocks: Vec<BlockDef>,
}

fn u16_at(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

fn cstr(b: &[u8]) -> String {
    b.iter().take_while(|&&c| c != 0).map(|&c| cp437(c)).collect::<String>().trim_end().to_string()
}

fn cp437(c: u8) -> char {
    match c {
        0xE0 => 'α',
        0x20..=0x7E => c as char,
        _ => '?',
    }
}

/// Instruments added to the original's list (not in INSTMENT.LIB, which is from 1992),
/// written from the manufacturers' published SysEx documentation.
pub fn builtin() -> Vec<InstDef> {
    // Roland JV-1080 owner's manual, MIDI Implementation: model 6Ah, device = unit# − 1
    // (17 → 10h), 4-byte addresses; User patch n at 11 nn 00 00: Patch Common (48h bytes,
    // name = first 12) at 00 00, Patch Tone 1-4 (101h = 129 bytes) at 10 00, 12 00, 14 00,
    // 16 00 (the manual's RQ1 example for USER:02 tone 2: 11 01 12 00, size 00 00 01 01).
    let tone = 129;
    let jv_patch = BlockDef {
        name: "USER PATCH".into(),
        programs: 128,
        size: 72 + 4 * tone,
        encoding: 1,
        protocol: Protocol::RolandParts,
        name_off: 0,
        name_len: 12,
        templates: Default::default(),
        roland: Some(RolandParts {
            model: 0x6A,
            dev_base: 0x10,
            base: 0x11 << 21,
            step: 1 << 14,
            parts: vec![(0, 72), (0x10 << 7, tone), (0x12 << 7, tone), (0x14 << 7, tone), (0x16 << 7, tone)],
        }),
    };
    vec![InstDef { id: 1001, name: "ROLAND JV-1080".into(), ext: ".J80".into(), flags: 0, blocks: vec![jv_patch] }]
}

/// Read the whole library.
pub fn parse(d: &[u8]) -> Result<Vec<InstDef>> {
    if d.len() < 4 || u16_at(d, 0) != MAGIC {
        bail!("not an INSTMENT.LIB file");
    }
    let n = u16_at(d, 2) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let e = 4 + DIR_ENTRY * i;
        if e + DIR_ENTRY > d.len() {
            bail!("directory truncated");
        }
        let name = cstr(&d[e..e + 17]);
        let id = u16_at(d, e + 17);
        let off = u32::from_le_bytes([d[e + 19], d[e + 20], d[e + 21], d[e + 22]]) as usize;
        let len = u16_at(d, e + 23) as usize;
        let flags = u16_at(d, e + 25);
        let Some(r) = d.get(off..off + len) else { bail!("record {name} outside the file") };
        out.push(parse_record(r, name, id, flags)?);
    }
    Ok(out)
}

fn parse_record(r: &[u8], name: String, id: u16, flags: u16) -> Result<InstDef> {
    if r.len() < HEADER + BLOCK || u16_at(r, 0) != MAGIC {
        bail!("bad record {name}");
    }
    let nblocks = (u16_at(r, 0x15) as usize).max(1).min((r.len() - HEADER) / BLOCK);
    let ext = cstr(&r[0x2F..0x2F + 8]);
    let blocks = (0..nblocks).map(|b| parse_block(&r[HEADER + BLOCK * b..HEADER + BLOCK * (b + 1)])).collect();
    Ok(InstDef { id, name, ext, flags, blocks })
}

fn parse_block(b: &[u8]) -> BlockDef {
    let p = |o: usize| u16_at(b, o) as usize;
    let protocol = match (p(4), p(6), p(8)) {
        (_, 5, _) => Protocol::Roland,
        // No program size: the special instruments (GENERIC, NAMES ONLY, PAUSE).
        (_, _, 0) => Protocol::Generic,
        (1, _, _) => Protocol::Bulk,
        _ => Protocol::PerProgram,
    };
    let templates = std::array::from_fn(|k| {
        let s = &b[FIRST_SLOT + SLOT * k..FIRST_SLOT + SLOT * (k + 1)];
        let mut t = vec![];
        let mut i = 0;
        while i < s.len() {
            if s[i] == 0xFF && s.get(i + 1) == Some(&0x02) {
                break;
            }
            t.push(s[i]);
            i += 1;
        }
        t
    });
    BlockDef {
        name: cstr(&b[0x5C..0x5C + 17]),
        programs: p(0).max(1),
        size: p(8),
        encoding: p(0x0A).max(1),
        protocol,
        name_off: p(0x5C + 17),
        name_len: p(0x5C + 19),
        templates,
        roland: None,
    }
}

// ---------------------------------------------------------------- templates

/// Values a template may refer to.
#[derive(Clone, Copy, Default)]
pub struct Ctx<'a> {
    /// MIDI channel 1-16.
    pub channel: u8,
    pub program: usize,
    /// Program data as sent (already encoded) and decoded (for checksums).
    pub data: Option<&'a [u8]>,
    pub decoded: Option<&'a [u8]>,
    /// Roland address (7-bit packed).
    pub address: u32,
}

/// Expand a template. Returns the bytes and a pause after them (ms, FF 0A n = n×10).
pub fn expand(t: &[u8], c: &Ctx) -> (Vec<u8>, u64) {
    let mut out = vec![];
    let mut pause = 0;
    let mut i = 0;
    while i < t.len() {
        if t[i] != 0xFF || i + 1 >= t.len() {
            out.push(t[i]);
            i += 1;
            continue;
        }
        let code = t[i + 1];
        let arg = t.get(i + 2).copied().unwrap_or(0);
        i += 2;
        match code {
            // Channel ORed into a byte.
            0x00 => {
                out.push((c.channel.clamp(1, 16) - 1) | arg);
                i += 1;
            }
            0x01 => out.push((c.program & 0x7F) as u8),
            0x0A => {
                pause += arg as u64 * 10;
                i += 1;
            }
            0x0C | 0x0F => out.extend_from_slice(c.data.unwrap_or(&[])),
            // Checksum: sum of the decoded data (Oberheim).
            0x0D => out.push((c.decoded.or(c.data).unwrap_or(&[]).iter().map(|&b| b as u32).sum::<u32>() & 0x7F) as u8),
            // Checksum: two's complement of the data sum (Yamaha).
            0x0E => out.push((0x80 - (c.data.unwrap_or(&[]).iter().map(|&b| b as u32).sum::<u32>() & 0x7F)) as u8 & 0x7F),
            // Address of n bytes, 7 bits each, high first (Roland).
            0x11 => {
                for k in (0..arg as u32).rev() {
                    out.push(((c.address >> (7 * k)) & 0x7F) as u8);
                }
                i += 1;
            }
            // A literal FF.
            0xFF => out.push(0xFF),
            _ => {}
        }
    }
    (out, pause)
}

fn finish(mut m: Vec<u8>) -> Vec<u8> {
    if m.first() == Some(&0xF0) && m.last() != Some(&0xF7) {
        m.push(0xF7);
    }
    m
}

fn addr7(b: &[u8]) -> u32 {
    b.iter().fold(0, |a, &x| (a << 7) | (x & 0x7F) as u32)
}

fn roland_checksum(b: &[u8]) -> u8 {
    ((0x80 - (b.iter().map(|&x| x as u32).sum::<u32>() & 0x7F)) & 0x7F) as u8
}

/// The instruments that are not real instruments (manual pp. 201–203).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Generic,
    NamesOnly,
    Pause,
}

impl InstDef {
    pub fn kind(&self) -> Kind {
        match self.name.trim() {
            "GENERIC" => Kind::Generic,
            "NAMES ONLY" => Kind::NamesOnly,
            "PAUSE" => Kind::Pause,
            _ => Kind::Normal,
        }
    }
}

impl BlockDef {
    /// Program names kept beside the data (GENERIC, NAMES ONLY: name offset FFFFh).
    pub fn external_names(&self) -> bool {
        self.name_off == 0xFFFF
    }

    /// Decoded bytes per program.
    pub fn program_len(&self) -> usize {
        self.size / self.encoding
    }

    fn encode(&self, d: &[u8]) -> Vec<u8> {
        if self.encoding == 2 {
            d.iter().flat_map(|&b| [b & 0x0F, b >> 4]).collect()
        } else {
            d.to_vec()
        }
    }

    fn decode(&self, d: &[u8]) -> Vec<u8> {
        if self.encoding == 2 {
            d.chunks(2).map(|p| (p[0] & 0x0F) | (p.get(1).copied().unwrap_or(0) << 4)).collect()
        } else {
            d.to_vec()
        }
    }

    /// Roland base address of the block (from its RQ1 request).
    fn roland_base(&self) -> u32 {
        let (req, _) = expand(&self.templates[0], &Ctx { channel: 1, ..Default::default() });
        req.get(5..8).map(addr7).unwrap_or(0)
    }

    /// The messages that ask the instrument for this block ((message, pause ms)).
    pub fn requests(&self, channel: u8) -> Vec<(Vec<u8>, u64)> {
        let one = |p: usize| {
            let (m, pause) = expand(&self.templates[0], &Ctx { channel, program: p, ..Default::default() });
            (finish(m), pause)
        };
        match self.protocol {
            Protocol::Generic => vec![],
            Protocol::PerProgram => (0..self.programs).map(one).collect(),
            Protocol::RolandParts => {
                let r = self.roland.as_ref().unwrap();
                let (last_off, last_size) = *r.parts.last().unwrap();
                let size = add7(last_off, last_size as u32);
                (0..self.programs)
                    .map(|p| {
                        let a = program_addr(r, p);
                        let mut m = vec![0xF0, 0x41, r.dev_base + channel.clamp(1, 16) - 1, r.model, 0x11];
                        let body: Vec<u8> = be4(a).into_iter().chain(be4(size)).collect();
                        m.extend(&body);
                        m.push(roland_checksum(&body));
                        m.push(0xF7);
                        (m, 0)
                    })
                    .collect()
            }
            _ => vec![one(0)],
        }
    }

    /// The messages that send a bank of decoded programs to the instrument.
    pub fn transmit(&self, channel: u8, programs: &[Vec<u8>]) -> Vec<(Vec<u8>, u64)> {
        match self.protocol {
            Protocol::Bulk => {
                let all: Vec<u8> = programs.iter().flat_map(|p| self.encode(p)).collect();
                let ctx = Ctx { channel, data: Some(&all), ..Default::default() };
                let (mut m, p1) = expand(&self.templates[2], &ctx);
                let (t, p2) = expand(&self.templates[3], &ctx);
                m.extend(t);
                vec![(finish(m), p1 + p2)]
            }
            Protocol::PerProgram => programs
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let enc = self.encode(p);
                    let ctx = Ctx { channel, program: i, data: Some(&enc), decoded: Some(p), ..Default::default() };
                    let (mut m, p1) = expand(&self.templates[2], &ctx);
                    let (t, p2) = expand(&self.templates[3], &ctx);
                    m.extend(t);
                    (finish(m), p1 + p2)
                })
                .collect(),
            Protocol::Generic => programs.iter().filter(|p| !p.is_empty()).map(|p| (p.clone(), 20)).collect(),
            Protocol::RolandParts => {
                let r = self.roland.as_ref().unwrap();
                let dev = r.dev_base + channel.clamp(1, 16) - 1;
                let mut out = vec![];
                for (p, data) in programs.iter().enumerate() {
                    let mut at = 0;
                    for &(off, size) in &r.parts {
                        let a = add7(program_addr(r, p), lin7(off));
                        let mut body = be4(a).to_vec();
                        body.extend_from_slice(&data[at..(at + size).min(data.len())]);
                        at += size;
                        let mut m = vec![0xF0, 0x41, dev, r.model, 0x12];
                        m.extend(&body);
                        m.push(roland_checksum(&body));
                        m.push(0xF7);
                        out.push((m, 20));
                    }
                }
                out
            }
            Protocol::Roland => {
                let all: Vec<u8> = programs.iter().flat_map(|p| self.encode(p)).collect();
                let base = self.roland_base();
                all.chunks(ROLAND_PACKET)
                    .enumerate()
                    .map(|(i, chunk)| {
                        let address = add7(base, (i * ROLAND_PACKET) as u32);
                        let (mut m, _) = expand(&self.templates[1], &Ctx { channel, address, ..Default::default() });
                        m.extend_from_slice(chunk);
                        let cs = roland_checksum(&m[5..]);
                        m.push(cs);
                        (finish(m), 20)
                    })
                    .collect()
            }
        }
    }

    /// Send one program to the instrument's edit buffer (Audition), if it has one.
    pub fn audition(&self, channel: u8, program: &[u8]) -> Option<Vec<u8>> {
        if self.templates[4].is_empty() {
            return None;
        }
        let enc = self.encode(program);
        let ctx = Ctx { channel, data: Some(&enc), decoded: Some(program), ..Default::default() };
        let (mut m, _) = expand(&self.templates[4], &ctx);
        m.extend(expand(&self.templates[5], &ctx).0);
        Some(finish(m))
    }

    pub fn program_name(&self, data: &[u8]) -> String {
        let n = data.get(self.name_off..(self.name_off + self.name_len).min(data.len())).unwrap_or(&[]);
        n.iter()
            .map(|&c| {
                let c = c & 0x7F;
                // 6-bit names (Oberheim) and control codes as letters.
                (if c < 0x20 { c + 0x40 } else { c }) as char
            })
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    pub fn set_program_name(&self, data: &mut [u8], name: &str) {
        let mut chars = name.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' });
        for i in 0..self.name_len {
            let c = chars.next().unwrap_or(b' ');
            if let Some(b) = data.get_mut(self.name_off + i) {
                *b = if self.encoding == 2 { c & 0x3F } else { c };
            }
        }
    }
}

/// Add n to a 7-bit packed address (Roland: 7 bits per byte).
fn add7(a: u32, n: u32) -> u32 {
    let lin = lin7(a) + n;
    ((lin >> 21) & 0x7F) << 21 | ((lin >> 14) & 0x7F) << 14 | ((lin >> 7) & 0x7F) << 7 | (lin & 0x7F)
}

fn be4(a: u32) -> [u8; 4] {
    [((a >> 21) & 0x7F) as u8, ((a >> 14) & 0x7F) as u8, ((a >> 7) & 0x7F) as u8, (a & 0x7F) as u8]
}

/// 4-byte 7-bit address of program p.
fn program_addr(r: &RolandParts, p: usize) -> u32 {
    add7(r.base, lin7(r.step) * p as u32)
}

/// 7-bit packed address (up to 4 bytes) to a linear number.
fn lin7(a: u32) -> u32 {
    ((a >> 21) & 0x7F) << 21 | ((a >> 14) & 0x7F) << 14 | ((a >> 7) & 0x7F) << 7 | (a & 0x7F)
}

// ---------------------------------------------------------------- receiving

/// Collects a block's dump from incoming SysEx messages.
pub struct Upload {
    pub block: BlockDef,
    pub channel: u8,
    data: Vec<Option<Vec<u8>>>,
    roland: Vec<u8>,
    roland_got: usize,
    /// RolandParts: parts received per program.
    parts_got: Vec<usize>,
}

impl Upload {
    pub fn new(block: &BlockDef, channel: u8) -> Self {
        Upload {
            block: block.clone(),
            channel,
            data: vec![None; block.programs],
            roland: vec![0; block.programs * block.size],
            roland_got: 0,
            parts_got: vec![0; block.programs],
        }
    }

    /// Feed one complete SysEx message. True when it belonged to this block.
    pub fn feed(&mut self, m: &[u8]) -> bool {
        let b = &self.block;
        match b.protocol {
            Protocol::Generic => match self.data.iter().position(|d| d.is_none()) {
                Some(i) => {
                    self.data[i] = Some(m.to_vec());
                    true
                }
                None => false,
            },
            Protocol::Bulk => {
                let (h, _) = expand(&b.templates[1], &Ctx { channel: self.channel, ..Default::default() });
                if !m.starts_with(&h) || m.len() < h.len() + b.programs * b.size {
                    return false;
                }
                let d = &m[h.len()..h.len() + b.programs * b.size];
                for (i, p) in d.chunks(b.size).enumerate() {
                    self.data[i] = Some(b.decode(p));
                }
                true
            }
            Protocol::PerProgram => {
                for p in 0..b.programs {
                    let (h, _) = expand(&b.templates[1], &Ctx { channel: self.channel, program: p, ..Default::default() });
                    if m.starts_with(&h) && m.len() >= h.len() + b.size {
                        self.data[p] = Some(b.decode(&m[h.len()..h.len() + b.size]));
                        return true;
                    }
                }
                false
            }
            Protocol::RolandParts => {
                // F0 41 dev model 12 a1 a2 a3 a4 data… cs F7
                let r = b.roland.as_ref().unwrap();
                if m.len() < 12 || m[1] != 0x41 || m[3] != r.model || m[4] != 0x12 {
                    return false;
                }
                let at = addr7(&m[5..9]);
                if at < r.base {
                    return false;
                }
                let (p, off) = (((at - r.base) / r.step) as usize, (at - r.base) % r.step);
                if p >= b.programs {
                    return false;
                }
                let Some(k) = r.parts.iter().position(|&(o, _)| o == off) else { return false };
                let start: usize = r.parts[..k].iter().map(|x| x.1).sum();
                let data = &m[9..m.len() - 2];
                let buf = self.data[p].get_or_insert_with(|| vec![0; b.size]);
                let n = data.len().min(r.parts[k].1);
                buf[start..start + n].copy_from_slice(&data[..n]);
                self.parts_got[p] |= 1 << k;
                true
            }
            Protocol::Roland => {
                // F0 41 dev model 12 a1 a2 a3 data… cs F7
                let (h, _) = expand(&b.templates[1], &Ctx { channel: self.channel, ..Default::default() });
                let hl = h.len().min(5);
                if m.len() < 10 || m[..hl] != h[..hl] {
                    return false;
                }
                let base = lin7(b.roland_base());
                let at = lin7(addr7(&m[5..8]));
                if at < base {
                    return false;
                }
                let off = (at - base) as usize;
                let data = &m[8..m.len() - 2];
                if off >= self.roland.len() {
                    return false;
                }
                let end = (off + data.len()).min(self.roland.len());
                self.roland[off..end].copy_from_slice(&data[..end - off]);
                self.roland_got += end - off;
                if self.roland_got >= self.roland.len() {
                    for (i, p) in self.roland.chunks(b.size).enumerate() {
                        self.data[i] = Some(b.decode(p));
                    }
                }
                true
            }
        }
    }

    pub fn done(&self) -> bool {
        match &self.block.roland {
            Some(r) => self.parts_got.iter().all(|&g| g == (1 << r.parts.len()) - 1),
            None => self.data.iter().all(|d| d.is_some()),
        }
    }

    pub fn received(&self) -> usize {
        match self.block.protocol {
            Protocol::Roland => self.roland_got / self.block.size.max(1),
            Protocol::Generic => self.data.iter().filter(|d| d.is_some()).count(),
            Protocol::RolandParts => {
                let all = (1 << self.block.roland.as_ref().map(|r| r.parts.len()).unwrap_or(0)) - 1;
                self.parts_got.iter().filter(|&&g| g == all).count()
            }
            _ => self.data.iter().filter(|d| d.is_some()).count(),
        }
    }

    /// The programs (missing ones empty). A Roland dump that stops part way keeps the
    /// programs that came in (the D-70 can break off a long dump).
    pub fn programs(&self) -> Vec<Vec<u8>> {
        let b = &self.block;
        let n = b.program_len();
        if b.protocol == Protocol::Roland && !self.done() {
            let full = self.roland_got / b.size.max(1);
            return self.roland.chunks(b.size).enumerate().map(|(i, p)| if i < full { b.decode(p) } else { vec![0; n] }).collect();
        }
        self.data.iter().map(|d| d.clone().unwrap_or_else(|| vec![0; n])).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> Option<Vec<InstDef>> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../references/installed/INSTMENT.LIB");
        parse(&std::fs::read(p).ok()?).ok()
    }

    fn inst<'a>(l: &'a [InstDef], n: &str) -> &'a InstDef {
        l.iter().find(|i| i.name == n).unwrap()
    }

    #[test]
    fn directory() {
        let Some(l) = lib() else { return };
        assert_eq!(l.len(), 144);
        assert_eq!(l[0].name, " GENERIC"); // indented in the Instrument window
        assert!(l.iter().any(|i| i.name == "ROLAND αJUNO 1/2"));
        let dx = inst(&l, "YAMAHA DX7/TX");
        assert_eq!((dx.id, dx.ext.as_str(), dx.blocks.len()), (13, ".B13", 1));
        let b = &dx.blocks[0];
        assert_eq!((b.name.as_str(), b.programs, b.size, b.protocol.clone(), b.name_off, b.name_len), ("VOICE DATA", 32, 128, Protocol::Bulk, 118, 10));
    }

    #[test]
    fn dx7_request_and_round_trip() {
        let Some(l) = lib() else { return };
        let b = &inst(&l, "YAMAHA DX7/TX").blocks[0];
        // Yamaha's documented bank request on channel 1: F0 43 20 09 F7.
        assert_eq!(b.requests(1), vec![(vec![0xF0, 0x43, 0x20, 0x09, 0xF7], 0)]);
        let progs: Vec<Vec<u8>> = (0..32).map(|i| (0..128).map(|k| ((i * 7 + k) % 100) as u8).collect()).collect();
        let tx = b.transmit(1, &progs);
        let m = &tx[0].0;
        assert_eq!(&m[..6], &[0xF0, 0x43, 0x00, 0x09, 0x20, 0x00]);
        assert_eq!(m.len(), 4104);
        let sum: u32 = m[6..6 + 4096].iter().map(|&b| b as u32).sum();
        assert_eq!((sum + m[4102] as u32) & 0x7F, 0); // Yamaha checksum
        let mut up = Upload::new(b, 1);
        assert!(up.feed(m));
        assert!(up.done());
        assert_eq!(up.programs(), progs);
    }

    #[test]
    fn matrix1000_per_patch() {
        let Some(l) = lib() else { return };
        let mx = inst(&l, "OBER MATRIX-1000");
        let b = &mx.blocks[0];
        assert_eq!((b.programs, b.size, b.encoding, b.protocol.clone(), b.name_off, b.name_len), (100, 268, 2, Protocol::PerProgram, 0, 8));
        let r = b.requests(1);
        assert_eq!(r.len(), 100);
        assert_eq!(r[5].0, vec![0xF0, 0x10, 0x06, 0x04, 0x01, 5, 0xF7]);
        let mut p: Vec<u8> = (0..134).map(|k| (k * 3 % 128) as u8).collect();
        b.set_program_name(&mut p, "BRASS");
        assert_eq!(b.program_name(&p), "BRASS");
        let tx = b.transmit(1, std::slice::from_ref(&p));
        let m = &tx[0].0;
        assert_eq!(&m[..5], &[0xF0, 0x10, 0x06, 0x01, 0x00]);
        assert_eq!(m.len(), 5 + 268 + 2);
        assert_eq!(m[5 + 268] as u32, p.iter().map(|&x| x as u32).sum::<u32>() & 0x7F);
        let mut up = Upload::new(b, 1);
        assert!(up.feed(m));
        assert_eq!(up.programs()[0], p);
        // Audition: single patch to the edit buffer (opcode 0D).
        assert_eq!(&b.audition(1, &p).unwrap()[..5], &[0xF0, 0x10, 0x06, 0x0D, 0x00]);
    }

    #[test]
    fn jv1080_from_the_manual() {
        let jv = &builtin()[0];
        let b = &jv.blocks[0];
        let r = b.requests(1);
        assert_eq!(r.len(), 128);
        // USER:02 (program index 1), whole patch: common + 4 tones up to 16 00 + 01 01.
        assert_eq!(r[1].0, vec![0xF0, 0x41, 0x10, 0x6A, 0x11, 0x11, 0x01, 0x00, 0x00, 0x00, 0x00, 0x17, 0x01, 0x56, 0xF7]); // Roland checksum: 80h − 2Ah
        let progs: Vec<Vec<u8>> = (0..128)
            .map(|i| {
                let mut v: Vec<u8> = (0..b.size).map(|k| ((i + k) % 100) as u8).collect();
                b.set_program_name(&mut v, &format!("PATCH {i:03}"));
                v
            })
            .collect();
        let tx = b.transmit(1, &progs);
        assert_eq!(tx.len(), 128 * 5);
        // Tone 2 of USER:02 at the manual's address 11 01 12 00.
        assert_eq!(&tx[5 + 2].0[..9], &[0xF0, 0x41, 0x10, 0x6A, 0x12, 0x11, 0x01, 0x12, 0x00]);
        let mut up = Upload::new(b, 1);
        for (m, _) in &tx {
            assert!(up.feed(m));
        }
        assert!(up.done());
        assert_eq!(up.programs(), progs);
        assert_eq!(b.program_name(&progs[7]), "PATCH 007");
    }

    #[test]
    fn d70_roland() {
        let Some(l) = lib() else { return };
        let d = inst(&l, "ROLAND D-70");
        let b = &d.blocks[1];
        assert_eq!((b.name.as_str(), b.programs, b.size, b.protocol.clone()), ("PATCH", 128, 87, Protocol::Roland));
        let r = b.requests(1);
        // RQ1 at the patch area, size 128 × 87, Roland checksum.
        assert_eq!(r[0].0, vec![0xF0, 0x41, 0x00, 0x39, 0x11, 0x01, 0x1E, 0x01, 0x00, 0x57, 0x00, 0x09, 0xF7]);
        let progs: Vec<Vec<u8>> = (0..128).map(|i| (0..87).map(|k| ((i + k) % 128) as u8).collect()).collect();
        let tx = b.transmit(1, &progs);
        assert_eq!(tx.len(), 44); // 43 × 256 + 128, as the D-70 itself sends it
        assert_eq!(&tx[0].0[..8], &[0xF0, 0x41, 0x00, 0x39, 0x12, 0x01, 0x1E, 0x01]);
        let mut up = Upload::new(b, 1);
        for (m, _) in &tx {
            assert!(up.feed(m));
        }
        assert!(up.done());
        assert_eq!(up.programs(), progs);
    }
}
