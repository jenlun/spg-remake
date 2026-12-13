//! Instrument definition files: newer instruments for the Librarian, in the terms of
//! INSTMENT.LIB (`crate::instlib`) but written as TOML. The built-in ones are in
//! `crates/spg-io/instruments/`; users can add their own (Librarian path, folder
//! `Instruments`). The format is described in docs/instruments.md.

use crate::instlib::{BlockDef, Capture, InstDef, Protocol, RolandParts};
use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use std::path::Path;

/// Built-in definitions, in the order they are listed.
const BUILTIN: &[(&str, &str)] = &[
    ("roland-jv1080.toml", include_str!("../instruments/roland-jv1080.toml")),
    ("roland-jd990.toml", include_str!("../instruments/roland-jd990.toml")),
    ("emu-proteus2000.toml", include_str!("../instruments/emu-proteus2000.toml")),
    ("yamaha-tx816.toml", include_str!("../instruments/yamaha-tx816.toml")),
    ("nord-lead-a1.toml", include_str!("../instruments/nord-lead-a1.toml")),
    ("elektron-digitakt.toml", include_str!("../instruments/elektron-digitakt.toml")),
    ("elektron-digitone.toml", include_str!("../instruments/elektron-digitone.toml")),
    ("moog-slim-phatty.toml", include_str!("../instruments/moog-slim-phatty.toml")),
    ("moog-minitaur.toml", include_str!("../instruments/moog-minitaur.toml")),
];

/// Ids of instruments from definition files start here (INSTMENT.LIB uses 1–150).
const FIRST_ID: u16 = 1001;

pub fn builtin() -> Vec<InstDef> {
    BUILTIN
        .iter()
        .enumerate()
        .map(|(i, (file, text))| {
            let mut d = parse(text).unwrap_or_else(|e| panic!("built-in instrument {file}: {e:#}"));
            d.id = FIRST_ID + i as u16;
            d
        })
        .collect()
}

/// The user's own definitions: every `.toml` file in `dir`, sorted by file name. Files
/// that can't be read are reported, not loaded.
pub fn load_dir(dir: &Path) -> (Vec<InstDef>, Vec<String>) {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml"))).collect())
        .unwrap_or_default();
    files.sort();
    let (mut defs, mut errors) = (vec![], vec![]);
    for (i, f) in files.iter().enumerate() {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read_to_string(f).map_err(anyhow::Error::from).and_then(|t| parse(&t)) {
            Ok(mut d) => {
                d.id = FIRST_ID + 500 + i as u16;
                defs.push(d);
            }
            Err(e) => errors.push(format!("{name}: {e:#}")),
        }
    }
    (defs, errors)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDef {
    name: String,
    ext: String,
    #[serde(default)]
    about: String,
    #[serde(rename = "block")]
    blocks: Vec<BlockToml>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BlockToml {
    name: String,
    protocol: String,
    #[serde(default = "one")]
    programs: usize,
    #[serde(default)]
    size: usize,
    #[serde(default = "one")]
    encoding: usize,
    /// [offset, length] of the program name; none: names kept beside the data.
    name_at: Option<[usize; 2]>,
    #[serde(default)]
    request: String,
    #[serde(default)]
    reply: String,
    #[serde(default)]
    send: String,
    #[serde(default)]
    trailer: String,
    #[serde(default)]
    audition: String,
    #[serde(default)]
    audition_trailer: String,
    #[serde(default)]
    pause: u64,
    roland: Option<RolandToml>,
    capture: Option<CaptureToml>,
    #[serde(default)]
    ccs: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RolandToml {
    model: u8,
    #[serde(default = "roland_dev")]
    device: u8,
    base: String,
    step: String,
    parts: Vec<PartToml>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartToml {
    at: String,
    size: usize,
    #[serde(default = "one")]
    count: usize,
    /// Address step between repeated parts (default: the size).
    stride: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaptureToml {
    #[serde(default)]
    accept: String,
    #[serde(default)]
    start: Vec<String>,
    /// [byte offset, number of the first program].
    number_at: Option<[usize; 2]>,
    #[serde(default)]
    emu_checksum: bool,
}

fn one() -> usize {
    1
}

fn roland_dev() -> u8 {
    0x10
}

/// Read one definition file.
pub fn parse(text: &str) -> Result<InstDef> {
    let f: FileDef = toml::from_str(text)?;
    if f.blocks.is_empty() {
        bail!("no [[block]]");
    }
    let _ = f.about;
    let blocks = f.blocks.into_iter().map(block).collect::<Result<Vec<_>>>()?;
    let ext = if f.ext.starts_with('.') { f.ext.to_uppercase() } else { format!(".{}", f.ext.to_uppercase()) };
    Ok(InstDef { id: 0, name: f.name.to_uppercase(), ext, flags: 0, blocks })
}

fn block(b: BlockToml) -> Result<BlockDef> {
    let ctx = |what: &str| format!("block \"{}\", {what}", b.name);
    let protocol = match b.protocol.as_str() {
        "bulk" => Protocol::Bulk,
        "per_program" => Protocol::PerProgram,
        "roland" => Protocol::Roland,
        "roland_parts" => Protocol::RolandParts,
        "capture" => Protocol::Capture,
        "cc" => Protocol::Cc,
        p => bail!("{}: unknown protocol \"{p}\" (bulk, per_program, roland, roland_parts, capture, cc)", ctx("protocol")),
    };
    let t = |s: &str, what: &str| template(s).with_context(|| ctx(what));
    let templates = [t(&b.request, "request")?, t(&b.reply, "reply")?, t(&b.send, "send")?, t(&b.trailer, "trailer")?, t(&b.audition, "audition")?, t(&b.audition_trailer, "audition_trailer")?];
    let (name_off, name_len) = match b.name_at {
        Some([o, l]) => (o, l),
        None => (0xFFFF, 0),
    };
    let mut d = BlockDef { name: b.name.to_uppercase(), programs: b.programs.max(1), size: b.size, encoding: b.encoding.max(1), protocol: protocol.clone(), name_off, name_len, templates, pause: b.pause, ccs: b.ccs, ..Default::default() };
    match protocol {
        Protocol::RolandParts => {
            let r = b.roland.ok_or_else(|| anyhow!("{}: needs [block.roland]", ctx("roland_parts")))?;
            let addr = |s: &str| address(s).with_context(|| ctx("roland address"));
            let mut parts = vec![];
            for p in &r.parts {
                let at = addr(&p.at)?;
                let stride = match &p.stride {
                    Some(s) => addr(s)?,
                    None => p.size as u32,
                };
                for k in 0..p.count as u32 {
                    parts.push((at + k * stride, p.size));
                }
            }
            d.size = parts.iter().map(|p| p.1).sum();
            d.roland = Some(RolandParts { model: r.model, dev_base: r.device, base: addr(&r.base)?, step: addr(&r.step)?, parts });
        }
        Protocol::Capture => {
            let c = b.capture.unwrap_or(CaptureToml { accept: String::new(), start: vec![], number_at: None, emu_checksum: false });
            let pat = |s: &str| pattern(s).with_context(|| ctx("capture pattern"));
            d.size = 0;
            d.capture = Some(Capture {
                accept: pat(&c.accept)?,
                start: c.start.iter().map(|s| pat(s)).collect::<Result<_>>()?,
                number: c.number_at.map(|[a, n]| (a, n)),
                emu_checksum: c.emu_checksum,
            });
        }
        Protocol::Cc => {
            if d.ccs.is_empty() || d.ccs.iter().any(|&c| c > 119) {
                bail!("{}: needs ccs = [controller numbers 0-119]", ctx("cc"));
            }
            d.size = 0;
            d.name_off = 0xFFFF;
        }
        Protocol::Bulk | Protocol::PerProgram | Protocol::Roland => {
            if d.size == 0 {
                bail!("{}: needs size (bytes per program as sent)", ctx("size"));
            }
            if d.templates[0].is_empty() && d.templates[2].is_empty() {
                bail!("{}: needs request and send templates", ctx("templates"));
            }
        }
        Protocol::Generic => {}
    }
    Ok(d)
}

/// A template in words: hex bytes, `ch` / `ch|XX` (MIDI channel 0-15, ORed with XX),
/// `prog`, `data`, `sum` (7-bit sum of the decoded data), `csum` (Yamaha/Roland
/// checksum of the data), `addr:N` (Roland address in N bytes), `wait:MS`.
/// The result is INSTMENT.LIB's template code (FF escapes).
pub fn template(s: &str) -> Result<Vec<u8>> {
    let mut out = vec![];
    for w in s.split_whitespace() {
        let lw = w.to_ascii_lowercase();
        match lw.as_str() {
            "ch" => out.extend([0xFF, 0x00, 0x00]),
            "prog" => out.extend([0xFF, 0x01]),
            "data" => out.extend([0xFF, 0x0C]),
            "sum" => out.extend([0xFF, 0x0D]),
            "csum" => out.extend([0xFF, 0x0E]),
            "ff" => out.extend([0xFF, 0xFF]),
            _ => {
                if let Some(x) = lw.strip_prefix("ch|") {
                    out.extend([0xFF, 0x00, hex(x)?]);
                } else if let Some(n) = lw.strip_prefix("addr:") {
                    out.extend([0xFF, 0x11, n.parse::<u8>().map_err(|_| anyhow!("bad \"{w}\""))?]);
                } else if let Some(ms) = lw.strip_prefix("wait:") {
                    let ms: u64 = ms.parse().map_err(|_| anyhow!("bad \"{w}\""))?;
                    out.extend([0xFF, 0x0A, (ms / 10).min(254) as u8]);
                } else {
                    out.push(hex(&lw)?);
                }
            }
        }
    }
    // A template may end with F7; INSTMENT.LIB's leave it off (it is added).
    if out.last() == Some(&0xF7) && out.len() >= 2 && out[out.len() - 2] != 0xFF {
        out.pop();
    }
    Ok(out)
}

fn hex(w: &str) -> Result<u8> {
    let b = u8::from_str_radix(w, 16).map_err(|_| anyhow!("\"{w}\" is not a hex byte or a known word"))?;
    if w.len() != 2 {
        bail!("\"{w}\": write bytes as two hex digits");
    }
    Ok(b)
}

/// A message pattern: hex bytes and `??` for any byte.
pub fn pattern(s: &str) -> Result<Vec<Option<u8>>> {
    s.split_whitespace().map(|w| if w == "??" { Ok(None) } else { hex(&w.to_ascii_lowercase()).map(Some) }).collect()
}

/// A Roland address written as 7-bit hex bytes ("11 01 12 00") as a number.
pub fn address(s: &str) -> Result<u32> {
    let mut a = 0u32;
    for w in s.split_whitespace() {
        let b = hex(&w.to_ascii_lowercase())?;
        if b > 0x7F {
            bail!("\"{w}\": address bytes are 00-7F");
        }
        a = (a << 7) | b as u32;
    }
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_compile_to_instment_codes() {
        assert_eq!(template("F0 43 ch|20 09 F7").unwrap(), vec![0xF0, 0x43, 0xFF, 0x00, 0x20, 0x09]);
        assert_eq!(template("F0 10 06 01 prog data sum wait:40").unwrap(), vec![0xF0, 0x10, 0x06, 0x01, 0xFF, 0x01, 0xFF, 0x0C, 0xFF, 0x0D, 0xFF, 0x0A, 4]);
        assert!(template("F0 4").is_err());
        assert!(template("F0 xyz").is_err());
        assert_eq!(pattern("F0 18 ?? 55").unwrap(), vec![Some(0xF0), Some(0x18), None, Some(0x55)]);
        assert_eq!(address("11 01 12 00").unwrap(), 0x11 << 21 | 1 << 14 | 0x12 << 7);
    }

    #[test]
    fn all_builtins_parse() {
        let b = builtin();
        assert_eq!(b.len(), BUILTIN.len());
        for d in &b {
            assert!(d.name.len() <= 17, "{} is longer than the original's 17 characters", d.name);
            assert!(d.ext.len() == 4, "{}", d.ext);
        }
    }

    #[test]
    fn user_files_report_errors() {
        let dir = std::env::temp_dir().join(format!("spg-instdef-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.toml"), "name = \"MY SYNTH\"\next = \"MYS\"\n[[block]]\nname = \"SOUNDS\"\nprotocol = \"capture\"\nprograms = 64\n[block.capture]\naccept = \"F0 7D\"\n").unwrap();
        std::fs::write(dir.join("b.toml"), "name = \"BROKEN\"\n").unwrap();
        let (defs, errs) = load_dir(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(defs.len(), 1);
        assert_eq!((defs[0].name.as_str(), defs[0].ext.as_str(), defs[0].blocks[0].programs), ("MY SYNTH", ".MYS", 64));
        assert_eq!(errs.len(), 1);
        assert!(errs[0].starts_with("b.toml"));
    }
}
