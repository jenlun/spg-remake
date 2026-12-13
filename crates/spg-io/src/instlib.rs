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
//!
//! Newer instruments (not in the 1992 library) come from definition files in the same
//! terms (`crate::instdef`, built-ins in `crates/spg-io/instruments/`), which add three
//! protocols: Roland with 4-byte addresses, capture (whatever SysEx the instrument sends
//! from its front panel) and CC snapshots (instruments without SysEx presets).

use anyhow::{bail, Result};

pub const MAGIC: u16 = 0x0645;
const DIR_ENTRY: usize = 27;
const HEADER: usize = 0x54;
const BLOCK: usize = 442;
const SLOT: usize = 0x31;
const FIRST_SLOT: usize = 0x73;
/// Data bytes per Roland DT1 packet when transmitting (as the D-70 sends its dumps).
const ROLAND_PACKET: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Protocol {
    Bulk,
    PerProgram,
    Roland,
    /// GENERIC: no requests; every SysEx message that comes in is the next program, and
    /// Transmit sends them back as they are. Also NAMES ONLY / PAUSE (no data at all).
    #[default]
    Generic,
    /// Roland with 4-byte addresses, one program made of separately addressed parts
    /// (JV-1080: Patch Common + 4 Patch Tones). Definition files only.
    RolandParts,
    /// The SysEx the instrument sends (from its front panel, or for a request), kept as
    /// it came: a program is one message, or a run of messages that starts with one
    /// matching `Capture::start`. Definition files only.
    Capture,
    /// A program is a set of controller values (instruments without SysEx presets).
    /// Receive records the controllers that come in; sending a program sends them all.
    Cc,
}

/// How `Protocol::Capture` tells its messages apart.
#[derive(Clone, Debug, Default)]
pub struct Capture {
    /// Only messages that start like this belong to the instrument (None = any byte).
    pub accept: Vec<Option<u8>>,
    /// A message that starts like one of these begins a new program; others continue
    /// the current one. Empty: every message is a program.
    pub start: Vec<Vec<Option<u8>>>,
    /// The program number in the first message: byte offset (14 bits, low 7 first) and
    /// the number of the block's first program. It places received programs, and is
    /// rewritten when a program is sent from another slot.
    pub number: Option<(usize, usize)>,
    /// E-mu packets: the byte before F7 is the 1's complement of the sum of the bytes
    /// from offset 9 (fixed after renaming).
    pub emu_checksum: bool,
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

#[derive(Clone, Debug, Default)]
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
    /// Pause after each message when transmitting, ms (0: 20 ms).
    pub pause: u64,
    pub capture: Option<Capture>,
    /// Cc: the controllers of a program, in the order they are sent.
    pub ccs: Vec<u8>,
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
    crate::instdef::builtin()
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
        ..Default::default()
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

    /// Bank files hold the programs by slot (JSON) rather than as the SysEx they are sent
    /// as: names beside the data, captured dumps, controller snapshots.
    pub fn json_bank(&self) -> bool {
        self.external_names() || matches!(self.protocol, Protocol::Capture | Protocol::Cc)
    }

    /// Decoded bytes per program (0: programs of any length, as received).
    pub fn program_len(&self) -> usize {
        self.size / self.encoding.max(1)
    }

    fn pause_ms(&self) -> u64 {
        if self.pause == 0 {
            20
        } else {
            self.pause
        }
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
            Protocol::Generic | Protocol::Cc => vec![],
            Protocol::Capture if self.templates[0].is_empty() => vec![],
            Protocol::PerProgram | Protocol::Capture => (0..self.programs).map(one).collect(),
            Protocol::RolandParts => {
                let r = self.roland.as_ref().unwrap();
                let size = r.span();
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
            Protocol::Capture => {
                let c = self.capture.clone().unwrap_or_default();
                let mut out = vec![];
                for (i, p) in programs.iter().enumerate() {
                    for (k, mut m) in split_sysex(p).into_iter().enumerate() {
                        if let (0, Some((at, base))) = (k, c.number) {
                            if m.len() > at + 2 {
                                let n = base + i;
                                m[at] = (n & 0x7F) as u8;
                                m[at + 1] = ((n >> 7) & 0x7F) as u8;
                            }
                        }
                        out.push((m, self.pause_ms()));
                    }
                }
                out
            }
            Protocol::Cc => programs.iter().flat_map(|p| self.cc_messages(channel, p)).collect(),
            Protocol::RolandParts => {
                let r = self.roland.as_ref().unwrap();
                let dev = r.dev_base + channel.clamp(1, 16) - 1;
                let mut out = vec![];
                for (p, data) in programs.iter().enumerate() {
                    let mut at = 0;
                    for &(off, size) in &r.parts {
                        let part = &data[at.min(data.len())..(at + size).min(data.len())];
                        at += size;
                        for (k, chunk) in part.chunks(ROLAND_PACKET).enumerate() {
                            let a = add7(program_addr(r, p), off + (k * ROLAND_PACKET) as u32);
                            let mut body = be4(a).to_vec();
                            body.extend_from_slice(chunk);
                            let mut m = vec![0xF0, 0x41, dev, r.model, 0x12];
                            m.extend(&body);
                            m.push(roland_checksum(&body));
                            m.push(0xF7);
                            out.push((m, self.pause_ms()));
                        }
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

    /// Cc: the controller messages of one program (unset controllers are left out).
    pub fn cc_messages(&self, channel: u8, program: &[u8]) -> Vec<(Vec<u8>, u64)> {
        let st = 0xB0 | (channel.clamp(1, 16) - 1);
        self.ccs
            .iter()
            .filter_map(|&cc| program.get(cc as usize).filter(|&&v| v < 0x80).map(|&v| (vec![st, cc, v], 2)))
            .collect()
    }

    /// Send one program to the instrument's edit buffer (Audition), if it has one.
    pub fn audition(&self, channel: u8, program: &[u8]) -> Option<Vec<(Vec<u8>, u64)>> {
        if self.protocol == Protocol::Cc {
            return Some(self.cc_messages(channel, program));
        }
        if self.templates[4].is_empty() {
            return None;
        }
        let enc = self.encode(program);
        let ctx = Ctx { channel, data: Some(&enc), decoded: Some(program), ..Default::default() };
        let (mut m, _) = expand(&self.templates[4], &ctx);
        m.extend(expand(&self.templates[5], &ctx).0);
        Some(vec![(finish(m), 0)])
    }

    pub fn program_name(&self, data: &[u8]) -> String {
        if self.external_names() {
            return String::new();
        }
        let n = data.get(self.name_off..(self.name_off + self.name_len).min(data.len())).unwrap_or(&[]);
        n.iter()
            .take_while(|&&c| !(c == 0 && self.protocol == Protocol::Capture))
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
        if self.external_names() || data.len() < self.name_off + self.name_len {
            return;
        }
        let mut chars = name.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' });
        for i in 0..self.name_len {
            let c = chars.next().unwrap_or(b' ');
            if let Some(b) = data.get_mut(self.name_off + i) {
                *b = if self.encoding == 2 { c & 0x3F } else { c };
            }
        }
        if self.capture.as_ref().is_some_and(|c| c.emu_checksum) {
            emu_fix_checksum(data, self.name_off);
        }
    }
}

/// The SysEx messages in a byte string (F0 … F7 each).
pub fn split_sysex(d: &[u8]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = vec![];
    let mut cur: Option<Vec<u8>> = None;
    for &b in d {
        if b == 0xF0 {
            cur = Some(vec![b]);
        } else if let Some(m) = cur.as_mut() {
            m.push(b);
            if b == 0xF7 {
                out.push(cur.take().unwrap());
            }
        }
    }
    out
}

/// E-mu: recompute the checksum of the packet that holds byte `at` of a dump.
fn emu_fix_checksum(data: &mut [u8], at: usize) {
    let mut start = 0;
    while start < data.len() {
        let Some(len) = data[start..].iter().position(|&b| b == 0xF7).map(|e| e + 1) else { return };
        if at < start + len {
            if len > 11 {
                let sum: u32 = data[start + 9..start + len - 2].iter().map(|&b| b as u32).sum();
                data[start + len - 2] = (!sum & 0x7F) as u8;
            }
            return;
        }
        start += len;
    }
}

fn matches(p: &[Option<u8>], m: &[u8]) -> bool {
    m.len() >= p.len() && p.iter().zip(m).all(|(p, &b)| p.is_none_or(|p| p == b))
}

impl RolandParts {
    /// Address span of one program (the RQ1 size): the end of the last part.
    pub fn span(&self) -> u32 {
        self.parts.iter().map(|&(o, s)| o + s as u32).max().unwrap_or(0)
    }

    /// Where address offset `a` (within a program) lands in the program's data.
    fn locate(&self, a: u32) -> Option<usize> {
        let mut start = 0;
        for &(o, s) in &self.parts {
            if a >= o && a < o + s as u32 {
                return Some(start + (a - o) as usize);
            }
            start += s;
        }
        None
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
    /// RolandParts: which bytes of each program have come in.
    got: Vec<Vec<bool>>,
    /// Capture / Cc: the slot the next program goes to, and the program being received
    /// (usize::MAX: one outside the block, skipped).
    next: usize,
    cur: Option<usize>,
}

impl Upload {
    pub fn new(block: &BlockDef, channel: u8) -> Self {
        let parts = block.protocol == Protocol::RolandParts;
        Upload {
            block: block.clone(),
            channel,
            data: vec![None; block.programs],
            roland: if block.protocol == Protocol::Roland { vec![0; block.programs * block.size] } else { vec![] },
            roland_got: 0,
            got: if parts { vec![vec![false; block.size]; block.programs] } else { vec![] },
            next: 0,
            cur: None,
        }
    }

    /// Capture / Cc: programs without a number of their own go to slots from `n` on.
    pub fn start_at(&mut self, n: usize) {
        self.next = n.min(self.block.programs);
    }

    /// Feed one complete message (SysEx; a controller change for Cc). True when it
    /// belonged to this block.
    pub fn feed(&mut self, m: &[u8]) -> bool {
        let b = &self.block;
        if b.protocol == Protocol::Cc {
            let ch = self.channel.clamp(1, 16) - 1;
            if m.len() != 3 || m[0] != 0xB0 | ch || !b.ccs.contains(&m[1]) || self.next >= b.programs {
                return false;
            }
            self.data[self.next].get_or_insert_with(|| vec![0xFF; 128])[m[1] as usize] = m[2];
            return true;
        }
        if m.first() != Some(&0xF0) {
            return false;
        }
        match b.protocol {
            Protocol::Cc => false,
            Protocol::Generic => match self.data.iter().position(|d| d.is_none()) {
                Some(i) => {
                    self.data[i] = Some(m.to_vec());
                    true
                }
                None => false,
            },
            Protocol::Capture => {
                let c = b.capture.clone().unwrap_or_default();
                if !matches(&c.accept, m) {
                    return false;
                }
                let starts = c.start.is_empty() || c.start.iter().any(|s| matches(s, m));
                match self.cur {
                    Some(usize::MAX) if !starts => {}
                    Some(i) if !starts => self.data[i].get_or_insert_with(Vec::new).extend_from_slice(m),
                    _ => {
                        let slot = match c.number {
                            Some((at, base)) if m.len() > at + 2 => {
                                let n = m[at] as usize | (m[at + 1] as usize) << 7;
                                n.checked_sub(base).filter(|&s| s < b.programs).unwrap_or(usize::MAX)
                            }
                            _ if self.next < b.programs => self.next,
                            _ => usize::MAX,
                        };
                        if slot != usize::MAX {
                            self.data[slot] = Some(m.to_vec());
                            self.next = slot + 1;
                        }
                        self.cur = Some(slot);
                    }
                }
                true
            }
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
                // F0 41 dev model 12 a1 a2 a3 a4 data… cs F7. The instrument may cut a
                // program into packets its own way: each byte goes where its address says.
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
                let data = &m[9..m.len() - 2];
                let mut any = false;
                for (j, &x) in data.iter().enumerate() {
                    if let Some(i) = r.locate(off + j as u32) {
                        self.data[p].get_or_insert_with(|| vec![0; b.size])[i] = x;
                        self.got[p][i] = true;
                        any = true;
                    }
                }
                any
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

    /// Everything has come in. Capture and Cc dumps end when the instrument goes quiet.
    pub fn done(&self) -> bool {
        match self.block.protocol {
            Protocol::RolandParts => self.got.iter().all(|g| g.iter().all(|&x| x)),
            Protocol::Capture | Protocol::Cc => false,
            _ => self.data.iter().all(|d| d.is_some()),
        }
    }

    pub fn received(&self) -> usize {
        match self.block.protocol {
            Protocol::Roland => self.roland_got / self.block.size.max(1),
            Protocol::RolandParts => self.got.iter().filter(|g| g.iter().all(|&x| x)).count(),
            _ => self.data.iter().filter(|d| d.is_some()).count(),
        }
    }

    /// The slots that came in (Capture / Cc go into a bank without replacing the rest).
    pub fn slots(&self) -> &[Option<Vec<u8>>] {
        &self.data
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
        assert_eq!(&b.audition(1, &p).unwrap()[0].0[..5], &[0xF0, 0x10, 0x06, 0x0D, 0x00]);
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

    fn built(n: &str) -> InstDef {
        builtin().into_iter().find(|d| d.name == n).unwrap()
    }

    #[test]
    fn jd990_from_the_manual() {
        let jd = built("ROLAND JD-990");
        let b = &jd.blocks[0];
        assert_eq!((b.programs, b.size), (64, 486));
        // The manual's RQ1 example asks for part of patch I-51 (index 32) at 06 20 00 21;
        // the whole patch is 06 20 00 00, size 00 00 03 66 (486 bytes).
        assert_eq!(b.requests(1)[32].0, vec![0xF0, 0x41, 0x10, 0x57, 0x11, 0x06, 0x20, 0x00, 0x00, 0x00, 0x00, 0x03, 0x66, 0x71, 0xF7]);
        let perf = &jd.blocks[1];
        assert_eq!((perf.programs, perf.size), (16, 144));
        let rhythm = &jd.blocks[2];
        assert_eq!(rhythm.size, 6524); // Total size 00 32 7C
        assert_eq!(&rhythm.requests(1)[0].0[9..13], &[0x00, 0x00, 0x32, 0x7C]);
        // Round trip; the JD-990 may cut its reply differently from how we send.
        let progs: Vec<Vec<u8>> = (0..64)
            .map(|i| {
                let mut v: Vec<u8> = (0..486).map(|k| ((i * 3 + k) % 100) as u8).collect();
                b.set_program_name(&mut v, &format!("JD PATCH {i}"));
                v
            })
            .collect();
        let tx = b.transmit(1, &progs);
        assert_eq!(tx.len(), 64 * 5);
        // Tone B of patch I-12 (index 1) at 06 01 01 52, as in the manual's example.
        assert_eq!(&tx[5 + 2].0[..9], &[0xF0, 0x41, 0x10, 0x57, 0x12, 0x06, 0x01, 0x01, 0x52]);
        let mut up = Upload::new(b, 1);
        for (m, _) in &tx {
            assert!(up.feed(m));
        }
        assert!(up.done());
        assert_eq!(up.programs(), progs);
        // The same patches cut into 200-byte packets across the part boundaries.
        let mut up = Upload::new(b, 1);
        for (p, all) in progs.iter().enumerate() {
            let a = program_addr(b.roland.as_ref().unwrap(), p);
            for (k, chunk) in all.chunks(200).enumerate() {
                let mut body = be4(add7(a, (k * 200) as u32)).to_vec();
                body.extend_from_slice(chunk);
                let mut m = vec![0xF0, 0x41, 0x10, 0x57, 0x12];
                m.extend(&body);
                m.push(roland_checksum(&body));
                m.push(0xF7);
                assert!(up.feed(&m));
            }
        }
        assert!(up.done());
        assert_eq!(b.program_name(&up.programs()[9]), "JD PATCH 9");
    }

    #[test]
    fn jv1080_performances() {
        let jv = built("ROLAND JV-1080");
        let b = &jv.blocks[1];
        assert_eq!((b.programs, b.size), (32, 64 + 16 * 19));
        // USER:02 at 10 01 00 00, through Part 16 at 1F 00 (13h bytes): size 00 00 1F 13.
        assert_eq!(&b.requests(1)[1].0[5..13], &[0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x1F, 0x13]);
    }

    fn proteus_preset(number: usize, name: &str) -> Vec<u8> {
        let mut h = vec![0xF0, 0x18, 0x0F, 0x00, 0x55, 0x10, 0x03, (number & 0x7F) as u8, (number >> 7) as u8];
        h.resize(35, 0x11);
        h.push(0xF7);
        let mut out = h;
        for (pkt, len) in [(1usize, 255usize), (2, 100)] {
            let mut m = vec![0xF0, 0x18, 0x0F, 0x00, 0x55, 0x10, 0x04, pkt as u8, 0];
            let mut d: Vec<u8> = (0..len - 11).map(|k| (k % 90) as u8 + 0x20).collect();
            if pkt == 1 {
                d[..16].copy_from_slice(format!("{name:<16}").as_bytes());
            }
            let sum: u32 = d.iter().map(|&b| b as u32).sum();
            m.extend(&d);
            m.push((!sum & 0x7F) as u8);
            m.push(0xF7);
            out.extend(m);
        }
        out
    }

    #[test]
    fn proteus_presets_are_captured_by_number() {
        let p2k = built("E-MU PROTEUS 2000");
        let b = &p2k.blocks[1];
        // Request user preset 5 of bank 1, open loop: F0 18 0F id 55 11 04 05 01 00 00 F7.
        assert_eq!(b.requests(1)[5].0, vec![0xF0, 0x18, 0x0F, 0x00, 0x55, 0x11, 0x04, 0x05, 0x01, 0x00, 0x00, 0xF7]);
        let mut up = Upload::new(b, 1);
        // Something else on the line is not taken.
        assert!(!up.feed(&[0xF0, 0x43, 0x00, 0x09, 0xF7]));
        for n in [130, 131] {
            for m in split_sysex(&proteus_preset(n, &format!("Preset {n}"))) {
                assert!(up.feed(&m));
            }
        }
        // A preset of another bank is swallowed, not stored.
        for m in split_sysex(&proteus_preset(5, "Bank 0")) {
            up.feed(&m);
        }
        assert_eq!(up.received(), 2);
        let mut progs = up.programs();
        assert!(progs[0].is_empty());
        assert_eq!(b.program_name(&progs[2]), "Preset 130");
        assert_eq!(b.program_name(&progs[3]), "Preset 131");
        // Rename: the packet checksum follows.
        b.set_program_name(&mut progs[2], "Big Pad");
        assert_eq!(b.program_name(&progs[2]), "Big Pad");
        let pk = &split_sysex(&progs[2])[1];
        let sum: u32 = pk[9..pk.len() - 2].iter().map(|&x| x as u32).sum();
        assert_eq!(pk[pk.len() - 2], (!sum & 0x7F) as u8);
        // Sent from slot 7 it becomes user preset 128 + 7.
        let mut bank = vec![vec![]; 128];
        bank[7] = progs[2].clone();
        let tx = b.transmit(1, &bank);
        assert_eq!(tx.len(), 3);
        assert_eq!(&tx[0].0[7..9], &[7, 1]);
    }

    #[test]
    fn front_panel_capture_and_cc_snapshot() {
        let nord = built("NORD LEAD A1");
        let b = &nord.blocks[0];
        assert!(b.requests(1).is_empty() && b.json_bank());
        let mut up = Upload::new(b, 1);
        up.start_at(10);
        assert!(up.feed(&[0xF0, 0x33, 1, 2, 0xF7]));
        assert!(up.feed(&[0xF0, 0x33, 3, 4, 0xF7]));
        assert!(!up.feed(&[0xF0, 0x7E, 0, 0xF7]));
        assert_eq!(up.slots()[11].as_deref(), Some(&[0xF0, 0x33, 3, 4, 0xF7][..]));
        assert_eq!(b.transmit(1, &up.programs()).len(), 2);

        let mt = built("MOOG MINITAUR");
        let b = &mt.blocks[0];
        let mut up = Upload::new(b, 3);
        up.start_at(4);
        assert!(up.feed(&[0xB2, 3, 64]));
        assert!(up.feed(&[0xB2, 81, 100]));
        assert!(!up.feed(&[0xB0, 81, 1])); // other channel
        assert!(!up.feed(&[0xB2, 64, 127])); // not a sound parameter
        let p = up.slots()[4].clone().unwrap();
        assert_eq!(b.audition(3, &p).unwrap(), vec![(vec![0xB2, 3, 64], 2), (vec![0xB2, 81, 100], 2)]);
    }
}

