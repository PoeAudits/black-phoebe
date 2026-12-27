use rune::{Color, El, el};

use crate::ledger::{Colour, Drawing};

mod headings;
mod houses;
mod pen;

use pen::{Affine, Pen};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HouseLook {
    Craftsman,
    Ranch,
    Mission,
    AFrame,
}

impl HouseLook {
    pub fn nth(n: usize) -> HouseLook {
        match n % 4 {
            0 => HouseLook::Craftsman,
            1 => HouseLook::Ranch,
            2 => HouseLook::Mission,
            _ => HouseLook::AFrame,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Wide,
    Thumb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Go,
    Back,
    Plus,
    Check,
    Edit,
    Trash,
    Car,
    Close,
    Search,
    Highlighter,
}

pub fn house(look: HouseLook, frame: Frame) -> El {
    el().fill(houses::SKY.color())
        .shape_with(move |size, _| houses::draw(look, frame, size))
}

pub fn heading(drawing: Drawing, colour: Colour) -> El {
    el().shape(headings::draw(drawing, colour))
}

pub fn icon(icon: Icon, color: Color) -> El {
    let d = match icon {
        Icon::Go => "M5 12 H19 M13 6 L19 12 L13 18",
        Icon::Back => "M19 12 H5 M11 6 L5 12 L11 18",
        Icon::Plus => "M12 5 V19 M5 12 H19",
        Icon::Check => "M5 12.5 L10 17.5 L19 7",
        Icon::Edit => "M4.5 19.5 L5.5 15 L15.5 5 L19 8.5 L9 18.5 Z M13 7.5 L16.5 11",
        Icon::Trash => {
            "M4 7 H20 M9 7 V4.5 H15 V7 M6.5 7 L7.5 19.5 H16.5 L17.5 7 M10 11 V16 M14 11 V16"
        }
        Icon::Car => "M4 16 V12 L6.5 7.5 H17.5 L20 12 V16 Z M7 16 V18.5 M17 16 V18.5 M4 12 H20",
        Icon::Close => "M7 7 L17 17 M17 7 L7 17",
        Icon::Search => {
            "M17 10.5 C17 14.1 14.1 17 10.5 17 C6.9 17 4 14.1 4 10.5 C4 6.9 6.9 4 10.5 4 C14.1 4 17 6.9 17 10.5 Z M15.2 15.2 L20 20"
        }
        Icon::Highlighter => {
            "M9 11 L16.5 3.5 L20.5 7.5 L13 15 Z M9 11 L7.5 14.5 L9.5 16.5 L13 15 M7.5 15.5 L5.5 18 H8.5 M4 21.5 H20"
        }
    };
    let mut pen = Pen::new(Affine::IDENTITY);
    pen.stroke(d, 2.2, color);
    el().shape(pen.finish().view_box(24.0, 24.0))
}

pub fn receipt() -> El {
    let mut pen = Pen::new(Affine::IDENTITY);
    houses::receipt(&mut pen);
    el().shape(pen.finish().view_box(64.0, 64.0))
}

pub fn bird(body: Color, eye: Color) -> El {
    let mut pen = Pen::new(Affine::IDENTITY);
    pen.fill(
        "M4 20 C 8 12 14 8 21 8 C 25 8 28 10 29 13 L 25 14 C 24 20 18 25 10 25 L 6 30 L 7 24 C 5 23 4 22 4 20 Z",
        body,
    );
    pen.circle([23.5, 11.5], 1.2, eye);
    el().shape(pen.finish().view_box(32.0, 32.0))
}
