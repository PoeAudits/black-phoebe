use rune::{Color, Shape};

use super::pen::{Affine, Pen};
use super::{Frame, HouseLook};
use crate::look::{self, Srgb};

const G: f32 = 236.0;

struct Palette {
    sun: Color,
    hill: Color,
    ground: Color,
    wall: Color,
    roof: Color,
    roof_dark: Color,
    window: Color,
    door: Color,
    trim: Color,
    bush: Color,
}

pub const SKY: Srgb = Srgb::hex(0xefdccb);

fn palette() -> Palette {
    Palette {
        sun: Srgb::hex(0xf7e8da).color(),
        hill: Srgb::hex(0xe5c6ac).color(),
        ground: Srgb::hex(0xd9ad8e).color(),
        wall: Srgb::hex(0xfbf3ea).color(),
        roof: look::ACCENT.color(),
        roof_dark: Srgb::hex(0x8c432c).color(),
        window: Srgb::hex(0xebc2a3).color(),
        door: Srgb::hex(0x6e3725).color(),
        trim: Srgb::hex(0xddaa8b).color(),
        bush: Srgb::hex(0xc99474).color(),
    }
}

pub fn draw(look: HouseLook, frame: Frame, [w, h]: [f32; 2]) -> Shape {
    let [vx, vy, vw, vh] = match frame {
        Frame::Wide => [44.0, -60.0, 472.0, 330.0],
        Frame::Narrow => [84.0, -180.0, 406.0, 460.0],
        Frame::Thumb => [150.0, 60.0, 260.0, 200.0],
    };
    let s = (w / vw).max(h / vh);
    let at = Affine::translate((w - vw * s) / 2.0 - vx * s, h - (vy + vh) * s).of(Affine::scale(s));
    let p = palette();
    let mut pen = Pen::new(at);
    land(&mut pen, &p, vx, vx + vw);
    match look {
        HouseLook::Craftsman => craftsman(&mut pen, &p),
        HouseLook::Ranch => pen.within(Affine::translate(-34.0, 0.0), |pen| ranch(pen, &p)),
        HouseLook::Mission => mission(&mut pen, &p),
        HouseLook::AFrame => a_frame(&mut pen, &p),
    }
    pen.finish()
}

fn land(pen: &mut Pen, p: &Palette, x0: f32, x1: f32) {
    let at = |t: f32| x0 + (x1 - x0) * t;
    pen.circle([448.0_f32.min(x1 - 60.0), 70.0], 42.0, p.sun);
    pen.fill(
        &format!(
            "M{x0} {} C {} {} {} {} {} {} S {} {} {x1} {} V280 H{x0} Z",
            G - 26.0,
            at(0.22),
            G - 62.0,
            at(0.46),
            G - 38.0,
            at(0.6),
            G - 34.0,
            at(0.9),
            G - 54.0,
            G - 44.0
        ),
        p.hill,
    );
    pen.fill(
        &format!(
            "M{x0} {G} C {} {} {} {} {x1} {} V280 H{x0} Z",
            at(0.32),
            G - 10.0,
            at(0.68),
            G - 6.0,
            G + 2.0
        ),
        p.ground,
    );
}

fn window(pen: &mut Pen, p: &Palette, [x, y, w, h]: [f32; 4]) {
    pen.rect([x, y, w, h], 2.0, p.window);
    pen.rect([x + w / 2.0 - 1.5, y, 3.0, h], 0.0, p.wall);
    pen.rect([x - 3.0, y + h, w + 6.0, 4.0], 1.0, p.trim);
}

fn arch(x: f32, y: f32, w: f32, h: f32) -> String {
    let r = w / 2.0;
    let k = r * 0.552_284_8;
    let cx = x + r;
    let cy = y + r;
    format!(
        "M{x} {} V{cy} C{x} {} {} {y} {cx} {y} C{} {y} {} {} {} {cy} V{} Z",
        y + h,
        cy - k,
        cx - k,
        cx + k,
        x + w,
        cy - k,
        x + w,
        y + h
    )
}

fn door(pen: &mut Pen, p: &Palette, [x, y, w, h]: [f32; 4]) {
    pen.fill(&arch(x, y, w, h), p.door);
}

fn arch_window(pen: &mut Pen, p: &Palette, [x, y, w, h]: [f32; 4]) {
    pen.fill(&arch(x, y, w, h), p.window);
    pen.rect([x + w / 2.0 - 1.5, y + 4.0, 3.0, h - 4.0], 0.0, p.wall);
    pen.rect([x - 3.0, y + h, w + 6.0, 4.0], 1.0, p.trim);
}

fn scaffold(pen: &mut Pen, p: &Palette, x: f32, w: f32, top: f32) {
    let mid = (top + G) / 2.0;
    pen.rect([x, top, 5.0, G - top], 0.0, p.door);
    pen.rect([x + w, top, 5.0, G - top], 0.0, p.door);
    pen.stroke(
        &format!(
            "M{} {} L{} {mid} M{} {} L{} {}",
            x + 4.0,
            top + 20.0,
            x + w,
            x + 4.0,
            mid + 6.0,
            x + w,
            G - 4.0
        ),
        3.0,
        p.door.alpha(0.55),
    );
    pen.rect([x - 8.0, top + 20.0, w + 21.0, 7.0], 1.0, p.roof_dark);
    pen.rect([x - 8.0, mid, w + 21.0, 7.0], 1.0, p.roof_dark);
}

fn ladder(pen: &mut Pen, p: &Palette, x: f32, h: f32) {
    pen.stroke(
        &format!(
            "M{x} {G} L{} {} M{} {G} L{} {}",
            x + 38.0,
            G - h,
            x + 18.0,
            x + 56.0,
            G - h
        ),
        4.0,
        p.door,
    );
    for t in [0.14, 0.32, 0.5, 0.68, 0.86] {
        pen.stroke(
            &format!(
                "M{} {} L{} {}",
                x + 38.0 * t,
                G - h * t,
                x + 18.0 + 38.0 * t,
                G - h * t
            ),
            3.0,
            p.door,
        );
    }
}

fn pine(pen: &mut Pen, p: &Palette, x: f32, s: f32) {
    pen.within(Affine::translate(x, G).of(Affine::scale(s)), |pen| {
        pen.rect([-3.0, -22.0, 6.0, 22.0], 0.0, p.door);
        pen.fill(
            "M-32 -18 L0 -72 L32 -18 Z M-26 -50 L0 -102 L26 -50 Z M-19 -82 L0 -124 L19 -82 Z",
            p.bush,
        );
    });
}

fn craftsman(pen: &mut Pen, p: &Palette) {
    pen.rect([336.0, 86.0, 18.0, 44.0], 0.0, p.roof_dark);
    pen.rect([180.0, 128.0, 200.0, G - 128.0], 0.0, p.wall);
    pen.fill("M158 136 L280 72 L402 136 Z", p.roof);
    pen.fill("M200 128 L280 88 L360 128 Z", p.wall);
    window(pen, p, [259.0, 102.0, 42.0, 20.0]);
    pen.rect([168.0, 166.0, 224.0, 10.0], 1.0, p.roof_dark);
    pen.rect([186.0, 176.0, 12.0, G - 176.0], 0.0, p.trim);
    pen.rect([362.0, 176.0, 12.0, G - 176.0], 0.0, p.trim);
    window(pen, p, [212.0, 188.0, 38.0, 30.0]);
    window(pen, p, [310.0, 188.0, 38.0, 30.0]);
    door(pen, p, [266.0, 188.0, 28.0, G - 188.0]);
    pen.rect([256.0, G - 4.0, 48.0, 6.0], 1.0, p.trim);
    pen.ellipse([196.0, G], 30.0, 13.0, p.bush);
    pen.ellipse([364.0, G], 30.0, 13.0, p.bush);
    pen.rect([440.0, 192.0, 5.0, G - 192.0], 0.0, p.door);
    pen.rect([418.0, 176.0, 50.0, 30.0], 3.0, p.wall);
    pen.outline([418.0, 176.0, 50.0, 30.0], 3.0, 3.0, p.roof);
    pen.stroke("M430 190 L439 198 L456 182", 4.0, p.roof);
}

fn ranch(pen: &mut Pen, p: &Palette) {
    pen.rect([160.0, 156.0, 250.0, G - 156.0], 0.0, p.wall);
    pen.fill("M140 162 L202 114 L368 114 L430 162 Z", p.roof);
    pen.fill("M236 114 L322 114 L338 142 L226 142 Z", p.trim);
    window(pen, p, [184.0, 182.0, 46.0, 30.0]);
    pen.rect([330.0, 182.0, 50.0, 30.0], 0.0, p.roof_dark);
    pen.stroke("M330 190 H380 M330 202 H380", 4.0, p.trim);
    door(pen, p, [266.0, 186.0, 28.0, G - 186.0]);
    scaffold(pen, p, 124.0, 36.0, 128.0);
    pen.rect([446.0, 204.0, 78.0, G - 204.0], 3.0, p.roof);
    pen.rect([442.0, 198.0, 86.0, 9.0], 2.0, p.roof_dark);
    pen.fill(
        "M456 198 L466 182 L478 198 Z M486 198 L500 188 L506 198 Z",
        p.door,
    );
    pen.within(Affine::rotate(-18.0, 485.0, 187.0), |pen| {
        pen.rect([470.0, 184.0, 30.0, 6.0], 1.0, p.trim);
    });
}

fn mission(pen: &mut Pen, p: &Palette) {
    let parapet =
        "M200 142 V124 Q226 124 240 110 Q260 88 280 88 Q300 88 320 110 Q334 124 360 124 V142";
    pen.rect([113.0, 196.0, 6.0, G - 196.0], 0.0, p.door);
    pen.ellipse([116.0, 150.0], 20.0, 58.0, p.bush);
    pen.rect([358.0, 176.0, 74.0, G - 176.0], 0.0, p.wall);
    pen.fill("M350 182 L368 164 L428 164 L444 182 Z", p.roof);
    arch_window(pen, p, [382.0, 192.0, 26.0, 30.0]);
    pen.rect([200.0, 140.0, 160.0, G - 140.0], 0.0, p.wall);
    pen.fill(&format!("{parapet} Z"), p.wall);
    pen.stroke(parapet, 5.0, p.trim);
    pen.circle([280.0, 112.0], 9.0, p.window);
    arch_window(pen, p, [214.0, 160.0, 30.0, 50.0]);
    arch_window(pen, p, [316.0, 160.0, 30.0, 50.0]);
    pen.fill("M244 174 L316 174 L324 186 L236 186 Z", p.roof);
    door(pen, p, [266.0, 192.0, 28.0, G - 192.0]);
    ladder(pen, p, 150.0, 96.0);
    pen.rect([456.0, 216.0, 22.0, 20.0], 2.0, p.roof);
    pen.rect([453.0, 212.0, 28.0, 6.0], 2.0, p.roof_dark);
}

fn a_frame(pen: &mut Pen, p: &Palette) {
    pine(pen, p, 128.0, 0.82);
    pine(pen, p, 168.0, 1.12);
    pen.rect([328.0, 74.0, 10.0, 60.0], 0.0, p.roof_dark);
    pen.fill("M176 236 L280 56 L384 236 Z", p.roof);
    pen.fill("M206 236 L280 108 L354 236 Z", p.wall);
    pen.fill("M260 166 L280 132 L300 166 Z", p.window);
    pen.rect([244.0, 190.0, 18.0, 26.0], 2.0, p.window);
    pen.rect([298.0, 190.0, 18.0, 26.0], 2.0, p.window);
    door(pen, p, [268.0, 186.0, 24.0, G - 186.0]);
    pen.rect([196.0, G - 6.0, 168.0, 7.0], 1.0, p.trim);
    pen.rect([388.0, 194.0, 88.0, 7.0], 1.0, p.trim);
    pen.stroke(
        "M404 201 L396 236 M416 201 L424 236 M448 201 L440 236 M460 201 L468 236",
        4.0,
        p.door,
    );
}

pub fn receipt(pen: &mut Pen) {
    let p = palette();
    pen.within(Affine::rotate(-8.0, 32.0, 32.0), |pen| {
        pen.fill(
            "M14 8 Q14 6 16 6 H44 Q46 6 46 8 V55 L42.5 52 L39 55 L35.5 52 L32 55 L28.5 52 L25 55 L21.5 52 L18 55 L14 52 Z",
            p.wall,
        );
        pen.rect([19.0, 13.0, 14.0, 4.0], 2.0, p.roof);
        pen.rect([19.0, 23.0, 22.0, 3.0], 1.5, p.trim);
        pen.rect([19.0, 30.0, 17.0, 3.0], 1.5, p.trim);
        pen.rect([19.0, 37.0, 20.0, 3.0], 1.5, p.trim);
        pen.rect([19.0, 44.0, 22.0, 3.5], 1.75, p.roof_dark);
    });
}
