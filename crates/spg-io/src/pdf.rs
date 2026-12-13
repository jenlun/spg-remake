//! A minimal text-only PDF writer (Courier, A4) for the Librarian's printed reports.

const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 48.0;
const SIZE: f32 = 10.0;
const LEADING: f32 = 12.0;

/// Lines per page.
pub fn lines_per_page() -> usize {
    ((PAGE_H - 2.0 * MARGIN) / LEADING) as usize
}

/// A PDF of monospaced text lines; a form feed ('\x0c') line starts a new page.
pub fn text_pdf(title: &str, lines: &[String]) -> Vec<u8> {
    let per = lines_per_page();
    let mut pages: Vec<Vec<&str>> = vec![vec![]];
    for l in lines {
        if l == "\x0c" {
            pages.push(vec![]);
            continue;
        }
        if pages.last().unwrap().len() == per {
            pages.push(vec![]);
        }
        pages.last_mut().unwrap().push(l);
    }
    if pages.len() > 1 && pages.last().unwrap().is_empty() {
        pages.pop();
    }
    // Objects: 1 catalog, 2 pages, 3 font, 4 info, then (page, content) pairs.
    let n = pages.len();
    let mut objs: Vec<Vec<u8>> = vec![];
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
    objs.push(format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());
    let mut info = b"<< /Producer (SPG Remake) /Title (".to_vec();
    info.extend(escape(title));
    info.extend(b") >>");
    objs.push(info);
    for (i, p) in pages.iter().enumerate() {
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 6 + 2 * i).into_bytes());
        let mut s = format!("BT /F1 {SIZE} Tf {LEADING} TL {MARGIN} {} Td\n", PAGE_H - MARGIN - SIZE).into_bytes();
        for l in p {
            s.push(b'(');
            s.extend(escape(l));
            s.extend(b") Tj T*\n");
        }
        s.extend(b"ET");
        let mut c = format!("<< /Length {} >>\nstream\n", s.len()).into_bytes();
        c.extend(s);
        c.extend(b"\nendstream");
        objs.push(c);
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).into_bytes());
    for o in offs {
        out.extend(format!("{o:010} 00000 n \n").into_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).into_bytes());
    out
}

/// A PDF string body: WinAnsi (Latin-1) bytes, with ( ) \ escaped.
fn escape(s: &str) -> Vec<u8> {
    let mut v = vec![];
    for c in s.chars() {
        let b = match c {
            '(' | ')' | '\\' => {
                v.push(b'\\');
                c as u8
            }
            c if (c as u32) < 0x20 => b' ',
            c if (c as u32) < 0x100 => c as u8,
            _ => b'?',
        };
        v.push(b);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_structure() {
        let lines: Vec<String> = (0..150).map(|i| format!("{i:3} PROGRAM (x)")).collect();
        let pdf = text_pdf("Test", &lines);
        let s = String::from_utf8_lossy(&pdf);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.ends_with("%%EOF\n"));
        // 150 lines at 62 a page = 3 pages.
        assert_eq!(lines_per_page(), 62);
        assert!(s.contains("/Count 3"));
        assert!(s.contains("PROGRAM \\(x\\)"));
        // The xref offsets point at the objects.
        let xref: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(pdf[xref..].starts_with(b"xref"));
        let first = String::from_utf8_lossy(&pdf[xref..]).lines().nth(3).unwrap().to_string();
        let off: usize = first[..10].parse().unwrap();
        assert!(pdf[off..].starts_with(b"1 0 obj"));
    }

    #[test]
    fn form_feed_starts_a_page() {
        let lines = vec!["a".to_string(), "\x0c".to_string(), "b".to_string()];
        assert!(String::from_utf8_lossy(&text_pdf("t", &lines)).contains("/Count 2"));
    }
}
