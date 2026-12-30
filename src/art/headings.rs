use rune::Shape;

use super::pen::{Affine, Pen};
use crate::ledger::{Colour, Drawing};
use crate::look::{self, DARK, PAPER};

struct Palette {
    roof: rune::Color,
    deep: rune::Color,
    door: rune::Color,
    wall: rune::Color,
    trim: rune::Color,
    window: rune::Color,
    wood: rune::Color,
}

pub fn draw(drawing: Drawing, colour: Colour) -> Shape {
    let c = look::heading(colour);
    let p = Palette {
        roof: c.color(),
        deep: c.mix(0.72, DARK).color(),
        door: c.mix(0.55, DARK).color(),
        wall: PAPER.color(),
        trim: c.tint(0.5).color(),
        window: c.tint(0.3).color(),
        wood: c.tint(0.68).color(),
    };
    let mut pen = Pen::new(Affine::IDENTITY);
    match drawing {
        Drawing::Keys => keys(&mut pen, &p),
        Drawing::Bank => bank(&mut pen, &p),
        Drawing::Lumber => lumber(&mut pen, &p),
        Drawing::Hammer => hammer(&mut pen, &p),
        Drawing::Papers => papers(&mut pen, &p),
        Drawing::Bulb => bulb(&mut pen, &p),
        Drawing::Handshake => handshake(&mut pen, &p),
        Drawing::Coins => coins(&mut pen, &p),
        Drawing::Car => car(&mut pen, &p),
    }
    pen.finish().view_box(64.0, 64.0)
}

fn keys(pen: &mut Pen, p: &Palette) {
    pen.ring([22.0, 20.0], 10.0, 3.5, p.door);
    pen.stroke("M26 26 L44 44 M38 38 L43 33 M42 42 L47 37", 6.0, p.roof);
    pen.circle([26.0, 27.0], 7.0, p.roof);
    pen.circle([26.0, 27.0], 2.4, p.wall);
    pen.stroke("M18 30 L14 50 M14 50 L19 51 M15 44 L20 45", 5.0, p.trim);
    pen.circle([18.0, 28.0], 6.0, p.trim);
    pen.circle([18.0, 28.0], 2.0, p.wall);
}

fn bank(pen: &mut Pen, p: &Palette) {
    pen.fill("M8 22 L32 9 L56 22 Z", p.roof);
    pen.rect([10.0, 22.0, 44.0, 5.0], 1.5, p.deep);
    for x in [14.0, 25.0, 36.0, 47.0] {
        pen.rect([x, 29.0, 5.0, 17.0], 1.5, p.trim);
    }
    pen.rect([8.0, 47.0, 48.0, 6.0], 2.0, p.door);
    pen.circle([32.0, 17.0], 2.6, p.wall);
}

fn lumber(pen: &mut Pen, p: &Palette) {
    pen.rect([6.0, 36.0, 46.0, 11.0], 2.5, p.wood);
    pen.rect([12.0, 24.0, 46.0, 11.0], 2.5, p.trim);
    pen.rect([8.0, 12.0, 42.0, 11.0], 2.5, p.wood);
    pen.ellipse([52.0, 41.5], 3.5, 5.5, p.window);
    pen.ellipse([58.0, 29.5], 3.5, 5.5, p.window);
    pen.ellipse([50.0, 17.5], 3.5, 5.5, p.window);
    pen.stroke("M14 41 H30 M20 29 H40 M14 17 H28", 1.6, p.deep.alpha(0.45));
    pen.rect([4.0, 50.0, 56.0, 4.0], 2.0, p.door.alpha(0.25));
}

fn hammer(pen: &mut Pen, p: &Palette) {
    pen.within(Affine::rotate(-38.0, 32.0, 32.0), |pen| {
        pen.rect([29.0, 20.0, 7.0, 38.0], 3.5, p.trim);
        pen.fill(
            "M14 10 H46 Q50 10 50 14 V20 Q50 24 46 24 H14 L10 17 Z",
            p.door,
        );
        pen.stroke("M50 12 Q57 14 56 22", 4.0, p.door);
        pen.rect([29.0, 46.0, 7.0, 12.0], 3.5, p.roof);
    });
}

fn papers(pen: &mut Pen, p: &Palette) {
    pen.within(Affine::rotate(8.0, 34.0, 29.0), |pen| {
        pen.rect([18.0, 8.0, 32.0, 42.0], 3.0, p.trim);
    });
    pen.rect([12.0, 12.0, 32.0, 42.0], 3.0, p.wall);
    pen.outline([12.0, 12.0, 32.0, 42.0], 3.0, 2.0, p.trim);
    pen.stroke("M18 22 H38 M18 29 H38 M18 36 H30", 2.6, p.wood);
    pen.circle([38.0, 46.0], 8.0, p.roof);
    pen.stroke("M34.5 46 L37 48.5 L41.5 43.5", 2.2, p.wall);
}

fn bulb(pen: &mut Pen, p: &Palette) {
    pen.fill(
        "M32 8 C 21 8 15 16 15 24 C 15 31 20 35 23 39 C 24.5 41 25 43 25 45 H39 C39 43 39.5 41 41 39 C44 35 49 31 49 24 C49 16 43 8 32 8 Z",
        p.roof,
    );
    pen.stroke("M26 18 Q28 14 33 13", 3.0, p.wall);
    pen.rect([25.0, 46.0, 14.0, 4.0], 1.5, p.trim);
    pen.rect([26.0, 51.0, 12.0, 4.0], 1.5, p.trim);
    pen.stroke("M29 57 H35", 3.5, p.door);
}

fn handshake(pen: &mut Pen, p: &Palette) {
    pen.within(Affine::rotate(-18.0, 9.0, 32.0), |pen| {
        pen.rect([2.0, 22.0, 14.0, 20.0], 3.0, p.door);
    });
    pen.within(Affine::rotate(18.0, 55.0, 32.0), |pen| {
        pen.rect([48.0, 22.0, 14.0, 20.0], 3.0, p.roof);
    });
    pen.fill(
        "M14 26 L28 20 Q32 19 35 21 L46 30 Q48 33 45 35 L32 44 Q28 46 25 43 L15 37 Z",
        p.trim,
    );
    pen.fill(
        "M50 26 L38 22 Q34 21 30 24 L24 29 Q22 32 25 33 Q28 34 31 31 L35 29 L47 39 Z",
        p.window,
    );
    pen.stroke(
        "M33 37 L37 40 M30 40 L34 43 M36 34 L40 37",
        1.8,
        p.deep.alpha(0.5),
    );
}

fn coins(pen: &mut Pen, p: &Palette) {
    for (i, y) in [44.0, 37.0, 30.0, 23.0].into_iter().enumerate() {
        let side = if i % 2 == 1 { p.trim } else { p.wood };
        pen.rect([10.0, y, 30.0, 7.0], 0.0, side);
        pen.ellipse([25.0, y + 7.0], 15.0, 4.5, side);
        pen.ellipse([25.0, y], 15.0, 4.5, p.window);
    }
    pen.circle([45.0, 22.0], 11.0, p.deep);
    pen.stroke("M45 16 V28 M41 22 H49", 2.8, p.wall);
}

fn car(pen: &mut Pen, p: &Palette) {
    pen.rect([4.0, 50.0, 56.0, 4.0], 2.0, p.door.alpha(0.25));
    pen.fill(
        "M14 30 L20 17 Q21.5 14 25 14 H39 Q42.5 14 44 17 L50 30 Z",
        p.deep,
    );
    pen.fill(
        "M19.5 29 L24 19 H30.5 V29 Z M33.5 29 V19 H40 L44.5 29 Z",
        p.window,
    );
    pen.rect([7.0, 28.0, 50.0, 17.0], 6.0, p.roof);
    pen.rect([7.0, 38.0, 50.0, 3.0], 0.0, p.deep);
    pen.circle([12.5, 34.0], 2.6, p.wall);
    pen.circle([51.5, 34.0], 2.6, p.wall);
    for x in [18.0, 46.0] {
        pen.circle([x, 45.0], 7.0, p.door);
        pen.circle([x, 45.0], 2.8, p.trim);
    }
}
