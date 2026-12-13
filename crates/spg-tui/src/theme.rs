//! Display Setup fields and colour presets (manual pp. 160–163).

use ratatui::style::{Color, Modifier, Style};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pc {
    Black,
    Blue,
    Green,
    Cyan,
    Red,
    Magenta,
    Brown,
    White,
}

impl Pc {
    pub const ALL: [Pc; 8] = [Pc::Black, Pc::Blue, Pc::Green, Pc::Cyan, Pc::Red, Pc::Magenta, Pc::Brown, Pc::White];
    pub fn name(&self) -> &'static str {
        match self {
            Pc::Black => "Black",
            Pc::Blue => "Blue",
            Pc::Green => "Green",
            Pc::Cyan => "Cyan",
            Pc::Red => "Red",
            Pc::Magenta => "Magenta",
            Pc::Brown => "Brown",
            Pc::White => "White",
        }
    }
    /// CGA palette (dim and bright variants).
    pub fn rgb(&self, bright: bool) -> Color {
        let (r, g, b) = match (self, bright) {
            (Pc::Black, false) => (0, 0, 0),
            (Pc::Blue, false) => (0, 0, 170),
            (Pc::Green, false) => (0, 170, 0),
            (Pc::Cyan, false) => (0, 170, 170),
            (Pc::Red, false) => (170, 0, 0),
            (Pc::Magenta, false) => (170, 0, 170),
            (Pc::Brown, false) => (170, 85, 0),
            (Pc::White, false) => (170, 170, 170),
            (Pc::Black, true) => (85, 85, 85),
            (Pc::Blue, true) => (85, 85, 255),
            (Pc::Green, true) => (85, 255, 85),
            (Pc::Cyan, true) => (85, 255, 255),
            (Pc::Red, true) => (255, 85, 85),
            (Pc::Magenta, true) => (255, 85, 255),
            (Pc::Brown, true) => (255, 255, 85),
            (Pc::White, true) => (255, 255, 255),
        };
        Color::Rgb(r, g, b)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attr {
    pub fg: Pc,
    pub bg: Pc,
    pub bright: bool,
    pub blink: bool,
}

impl Attr {
    const fn new(fg: Pc, bg: Pc, bright: bool, blink: bool) -> Self {
        Attr { fg, bg, bright, blink }
    }
    pub fn style(&self) -> Style {
        let mut s = Style::default().fg(self.fg.rgb(self.bright)).bg(self.bg.rgb(false));
        if self.blink {
            s = s.add_modifier(Modifier::SLOW_BLINK);
        }
        s
    }
}

/// Field order as in the Display Setup window.
pub const FIELD_NAMES: [&str; 13] = [
    "Text", "Sel Text", "Acnt Text", "Headings", "Labels", "Flash", "Border", "Indicators", "Notes", "Sel Notes", "Bars",
    "Sel Bars", "Ind Bars",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub fields: [Attr; 13],
}

pub mod f {
    pub const TEXT: usize = 0;
    pub const SEL_TEXT: usize = 1;
    pub const ACNT_TEXT: usize = 2;
    pub const HEADINGS: usize = 3;
    pub const LABELS: usize = 4;
    pub const FLASH: usize = 5;
    pub const BORDER: usize = 6;
    pub const INDICATORS: usize = 7;
    pub const NOTES: usize = 8;
    pub const SEL_NOTES: usize = 9;
    pub const BARS: usize = 10;
    pub const SEL_BARS: usize = 11;
    pub const IND_BARS: usize = 12;
}

use Pc::*;

impl Theme {
    pub const PRESETS: [&'static str; 6] = ["Color", "Blue-color", "Reverse-color", "Monochrome", "Hybrid", "LCD-C1"];

    /// "Color" — dark background (manual p.161 default values).
    pub fn color() -> Self {
        Theme {
            fields: [
                Attr::new(White, Black, false, false),
                Attr::new(Black, White, false, false),
                Attr::new(White, Black, true, false),
                Attr::new(Blue, Black, true, false),
                Attr::new(White, Black, true, false),
                Attr::new(White, Black, false, true),
                Attr::new(White, Black, false, false),
                Attr::new(White, Black, true, false),
                Attr::new(White, Black, false, false),
                Attr::new(White, Black, true, false),
                Attr::new(White, Black, false, false),
                Attr::new(Black, White, false, false),
                Attr::new(White, Black, true, false),
            ],
        }
    }

    /// "Blue-color" — the colours of an installed SpG 4.11 (read from its Display
    /// Setup window): white on blue, yellow-on-red labels, red borders, green bars.
    pub fn blue() -> Self {
        Theme {
            fields: [
                Attr::new(White, Blue, false, false),
                Attr::new(White, Magenta, true, false),
                Attr::new(White, Blue, true, false),
                Attr::new(Cyan, Blue, false, false),
                Attr::new(Brown, Red, true, false),
                Attr::new(Green, Magenta, true, false),
                Attr::new(Red, Blue, false, false),
                Attr::new(White, Blue, true, false),
                Attr::new(Red, Blue, false, false),
                Attr::new(Brown, Blue, true, false),
                Attr::new(Green, Blue, false, false),
                Attr::new(White, Red, true, false),
                Attr::new(Brown, Blue, true, false),
            ],
        }
    }

    /// "Reverse-color" — light grey background.
    pub fn reverse() -> Self {
        Theme {
            fields: [
                Attr::new(Black, White, false, false),
                Attr::new(White, Blue, true, false),
                Attr::new(Blue, White, false, false),
                Attr::new(Blue, White, false, false),
                Attr::new(Red, White, false, false),
                Attr::new(Red, White, false, true),
                Attr::new(Black, White, false, false),
                Attr::new(Blue, White, false, false),
                Attr::new(Black, White, false, false),
                Attr::new(Red, White, false, false),
                Attr::new(Black, White, false, false),
                Attr::new(White, Blue, true, false),
                Attr::new(Blue, White, false, false),
            ],
        }
    }

    pub fn mono() -> Self {
        let n = Attr::new(White, Black, false, false);
        let b = Attr::new(White, Black, true, false);
        let r = Attr::new(Black, White, false, false);
        Theme { fields: [n, r, b, b, b, Attr::new(White, Black, true, true), n, b, n, b, n, r, b] }
    }

    pub fn hybrid() -> Self {
        let mut t = Self::mono();
        t.fields[f::HEADINGS] = Attr::new(Cyan, Black, true, false);
        t.fields[f::SEL_BARS] = Attr::new(Black, Cyan, false, false);
        t
    }

    pub fn lcd() -> Self {
        let n = Attr::new(Black, White, false, false);
        let r = Attr::new(White, Black, true, false);
        Theme { fields: [n, r, n, n, n, Attr::new(Black, White, false, true), n, n, n, r, n, r, n] }
    }

    pub fn preset(name: &str) -> Self {
        match name {
            "Blue-color" => Self::blue(),
            "Reverse-color" => Self::reverse(),
            "Monochrome" => Self::mono(),
            "Hybrid" => Self::hybrid(),
            "LCD-C1" => Self::lcd(),
            _ => Self::color(),
        }
    }

    pub fn s(&self, field: usize) -> Style {
        self.fields[field].style()
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::blue()
    }
}
