use rune::color::srgb_decode;
use rune::{Color, TextStyle};

use crate::ledger::Colour;

#[cfg(test)]
mod tests;

pub const FONTS: &[&[u8]] = &[include_bytes!("../../assets/fonts/bricolage.ttf")];
pub const FAMILY: &str = "Bricolage Grotesque 96pt ExtraBold";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Srgb {
    r: f32,
    g: f32,
    b: f32,
}

impl Srgb {
    pub const fn hex(value: u32) -> Srgb {
        Srgb {
            r: ((value >> 16) & 0xff) as f32 / 255.0,
            g: ((value >> 8) & 0xff) as f32 / 255.0,
            b: (value & 0xff) as f32 / 255.0,
        }
    }

    pub fn mix(self, t: f32, base: Srgb) -> Srgb {
        let m = |a: f32, b: f32| a * t + b * (1.0 - t);
        Srgb {
            r: m(self.r, base.r),
            g: m(self.g, base.g),
            b: m(self.b, base.b),
        }
    }

    pub fn tint(self, t: f32) -> Srgb {
        self.mix(t, PAPER)
    }

    pub fn shade(self, t: f32) -> Srgb {
        self.mix(1.0 - t, DARK)
    }

    pub fn color(self) -> Color {
        self.alpha(1.0)
    }

    pub fn alpha(self, a: f32) -> Color {
        Color {
            r: srgb_decode(self.r),
            g: srgb_decode(self.g),
            b: srgb_decode(self.b),
            a,
        }
    }

    fn is_light(self) -> bool {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b > 0.55
    }
}

pub const CREAM: Srgb = Srgb::hex(0xf4efe6);
pub const PAPER: Srgb = Srgb::hex(0xfdfaf5);
pub const WHITE: Srgb = Srgb::hex(0xffffff);
pub const INK: Srgb = Srgb::hex(0x27211e);
pub const INK_2: Srgb = Srgb::hex(0x5d534d);
pub const INK_3: Srgb = Srgb::hex(0x8d8279);
pub const DARK: Srgb = Srgb::hex(0x1d1612);
pub const SAND: Srgb = Srgb::hex(0xeee5da);
pub const OUTLINE: Srgb = Srgb::hex(0x2b2420);
pub const DAWN: Srgb = Srgb::hex(0xf7eadb);
pub const DARK_HOVER: Srgb = Srgb::hex(0x3a322d);
pub const ACCENT: Srgb = Srgb::hex(0xb65c3d);
pub const ACCENT_SOFT: Srgb = Srgb::hex(0xf0dfd0);
pub const ALARM: Srgb = Srgb::hex(0xa8432a);
pub const ALARM_SOFT: Srgb = Srgb::hex(0xf6dfd2);
pub const ALARM_DEEP: Srgb = Srgb::hex(0x7a2f1c);
pub const CREDIT: Srgb = Srgb::hex(0x2f7c4a);
pub const SAND_HOVER: Srgb = Srgb::hex(0xe6dacb);
pub const FAINT_ON_DARK: Srgb = Srgb::hex(0xc9bdb1);

pub fn on(fill: Srgb, base: Srgb) -> Srgb {
    match fill.is_light() {
        true => base.shade(0.62),
        false => WHITE,
    }
}

pub fn line() -> Color {
    INK.alpha(0.1)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tones {
    pub full: Srgb,
    pub soft: Srgb,
    pub tint: Srgb,
    pub lip: Srgb,
    pub ink: Srgb,
    pub on_full: Srgb,
}

pub fn heading(colour: Colour) -> Srgb {
    Srgb::hex(match colour {
        Colour::Red => 0xc0603f,
        Colour::Orange => 0xd9833f,
        Colour::Yellow => 0xd4a23c,
        Colour::Green => 0x7fa06a,
        Colour::Teal => 0x2f7c78,
        Colour::Blue => 0x4f6d8a,
        Colour::Purple => 0x8a5a83,
        Colour::Pink => 0xc98a8a,
        Colour::Brown => 0x8c6a4f,
        Colour::Grey => 0x8a8580,
    })
}

pub fn tag(colour: Colour) -> Srgb {
    Srgb::hex(match colour {
        Colour::Red => 0xffa798,
        Colour::Orange => 0xffc476,
        Colour::Yellow => 0xffe65a,
        Colour::Green => 0xb4ea7c,
        Colour::Teal => 0x86e6d6,
        Colour::Blue => 0x9dd3ff,
        Colour::Purple => 0xd6bafc,
        Colour::Pink => 0xffb3d6,
        Colour::Brown => 0xdcc09c,
        Colour::Grey => 0xd3d0cb,
    })
}

pub fn tones(colour: Colour) -> Tones {
    let full = heading(colour);
    Tones {
        full,
        soft: full.tint(0.46),
        tint: full.tint(0.14),
        lip: full.shade(0.28),
        ink: full.shade(if full.is_light() { 0.45 } else { 0.12 }),
        on_full: on(full, full),
    }
}

const fn style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

pub const TITLE: TextStyle = style(44.0, 680.0).tracking(-1.5);
pub const HEADING: TextStyle = style(32.0, 680.0).tracking(-1.0);
pub const NAME: TextStyle = style(26.0, 650.0).tracking(-0.6);
pub const PANEL: TextStyle = style(23.0, 680.0).tracking(-0.4);
pub const TILE: TextStyle = style(22.0, 680.0);
pub const BODY: TextStyle = style(20.0, 450.0);
pub const STRONG: TextStyle = style(20.0, 600.0);
pub const BUTTON: TextStyle = style(20.0, 600.0);
pub const NOTE: TextStyle = style(18.0, 450.0);
pub const ROW: TextStyle = style(18.0, 620.0);
pub const SMALL: TextStyle = style(17.0, 450.0);
pub const SMALL_STRONG: TextStyle = style(17.0, 660.0);
pub const SMALL_NOTE: TextStyle = style(16.0, 450.0);
pub const DETAIL: TextStyle = style(15.0, 450.0);
pub const DETAIL_STRONG: TextStyle = style(15.0, 680.0);
pub const TINY: TextStyle = style(13.0, 650.0);
pub const EYEBROW: TextStyle = style(14.0, 650.0).tracking(2.2);

pub const BIG: TextStyle = style(64.0, 700.0).tracking(-2.4);
pub const BIG_CENTS: TextStyle = style(34.0, 650.0).tracking(-0.8);
pub const ENTRY: TextStyle = style(64.0, 650.0).tracking(-2.0);
pub const AMOUNT: TextStyle = style(26.0, 700.0).tracking(-0.6);
pub const LINE_AMOUNT: TextStyle = style(21.0, 650.0).tracking(-0.3);
pub const SHARE: TextStyle = style(21.0, 720.0);
pub const CARD_AMOUNT: TextStyle = style(20.0, 720.0).tracking(-0.4);
pub const CARD_CREDIT: TextStyle = style(16.0, 720.0).tracking(-0.4);

pub fn tag_text(size: f32) -> TextStyle {
    style(size, 600.0)
}
