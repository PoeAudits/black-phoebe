use rune::{Color, LineCap, Path, Shape};

const KAPPA: f32 = 0.552_284_8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine([f32; 6]);

impl Affine {
    pub const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub fn translate(x: f32, y: f32) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub fn scale(s: f32) -> Affine {
        Affine([s, 0.0, 0.0, s, 0.0, 0.0])
    }

    pub fn rotate(degrees: f32, cx: f32, cy: f32) -> Affine {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Affine::translate(cx, cy)
            .of(Affine([cos, sin, -sin, cos, 0.0, 0.0]))
            .of(Affine::translate(-cx, -cy))
    }

    pub fn of(self, inner: Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [p, q, r, s, t, u] = inner.0;
        Affine([
            a * p + c * q,
            b * p + d * q,
            a * r + c * s,
            b * r + d * s,
            a * t + c * u + e,
            b * t + d * u + f,
        ])
    }

    fn apply(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d, e, f] = self.0;
        [a * x + c * y + e, b * x + d * y + f]
    }

    fn stretch(self) -> f32 {
        let [a, b, c, d, _, _] = self.0;
        (a * d - b * c).abs().sqrt()
    }
}

pub struct Pen {
    shape: Shape,
    at: Affine,
}

impl Pen {
    pub fn new(at: Affine) -> Pen {
        Pen {
            shape: Shape::new(),
            at,
        }
    }

    pub fn finish(self) -> Shape {
        self.shape
    }

    pub fn within(&mut self, inner: Affine, draw: impl FnOnce(&mut Pen)) {
        let outer = self.at;
        self.at = outer.of(inner);
        draw(self);
        self.at = outer;
    }

    pub fn fill(&mut self, d: &str, color: Color) {
        let path = parse(d, self.at);
        self.fill_path(&path, color);
    }

    pub fn stroke(&mut self, d: &str, width: f32, color: Color) {
        let path = parse(d, self.at);
        let width = width * self.at.stretch();
        let shape = std::mem::replace(&mut self.shape, Shape::new());
        self.shape = shape.stroke_path(&path, width, LineCap::Round, color);
    }

    pub fn rect(&mut self, [x, y, w, h]: [f32; 4], r: f32, color: Color) {
        let path = rounded(x, y, w, h, r, self.at);
        self.fill_path(&path, color);
    }

    pub fn outline(&mut self, [x, y, w, h]: [f32; 4], r: f32, width: f32, color: Color) {
        let path = rounded(x, y, w, h, r, self.at);
        let width = width * self.at.stretch();
        let shape = std::mem::replace(&mut self.shape, Shape::new());
        self.shape = shape.stroke_path(&path, width, LineCap::Round, color);
    }

    pub fn ellipse(&mut self, [cx, cy]: [f32; 2], rx: f32, ry: f32, color: Color) {
        let path = oval(cx, cy, rx, ry, self.at);
        self.fill_path(&path, color);
    }

    pub fn circle(&mut self, centre: [f32; 2], r: f32, color: Color) {
        self.ellipse(centre, r, r, color);
    }

    pub fn ring(&mut self, [cx, cy]: [f32; 2], r: f32, width: f32, color: Color) {
        let path = oval(cx, cy, r, r, self.at);
        let width = width * self.at.stretch();
        let shape = std::mem::replace(&mut self.shape, Shape::new());
        self.shape = shape.stroke_path(&path, width, LineCap::Round, color);
    }

    fn fill_path(&mut self, path: &Path, color: Color) {
        let shape = std::mem::replace(&mut self.shape, Shape::new());
        self.shape = shape.fill_path(path, color);
    }
}

fn oval(cx: f32, cy: f32, rx: f32, ry: f32, at: Affine) -> Path {
    let (kx, ky) = (rx * KAPPA, ry * KAPPA);
    let p = |x: f32, y: f32| at.apply([cx + x, cy + y]);
    Path::new()
        .move_to(p(rx, 0.0))
        .cubic_to(p(rx, ky), p(kx, ry), p(0.0, ry))
        .cubic_to(p(-kx, ry), p(-rx, ky), p(-rx, 0.0))
        .cubic_to(p(-rx, -ky), p(-kx, -ry), p(0.0, -ry))
        .cubic_to(p(kx, -ry), p(rx, -ky), p(rx, 0.0))
        .close()
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32, at: Affine) -> Path {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * (1.0 - KAPPA);
    let p = |px: f32, py: f32| at.apply([px, py]);
    let (x1, y1) = (x + w, y + h);
    Path::new()
        .move_to(p(x + r, y))
        .line_to(p(x1 - r, y))
        .cubic_to(p(x1 - k, y), p(x1, y + k), p(x1, y + r))
        .line_to(p(x1, y1 - r))
        .cubic_to(p(x1, y1 - k), p(x1 - k, y1), p(x1 - r, y1))
        .line_to(p(x + r, y1))
        .cubic_to(p(x + k, y1), p(x, y1 - k), p(x, y1 - r))
        .line_to(p(x, y + r))
        .cubic_to(p(x, y + k), p(x + k, y), p(x + r, y))
        .close()
}

enum Token {
    Command(char),
    Number(f32),
}

fn tokens(d: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut number = String::new();
    let flush = |number: &mut String, out: &mut Vec<Token>| {
        if let Ok(value) = number.parse() {
            out.push(Token::Number(value));
        }
        number.clear();
    };
    for c in d.chars() {
        match c {
            '0'..='9' | '.' => number.push(c),
            '-' => {
                flush(&mut number, &mut out);
                number.push(c);
            }
            c if c.is_ascii_alphabetic() => {
                flush(&mut number, &mut out);
                out.push(Token::Command(c));
            }
            _ => flush(&mut number, &mut out),
        }
    }
    flush(&mut number, &mut out);
    out
}

fn parse(d: &str, at: Affine) -> Path {
    let tokens = tokens(d);
    let mut path = Path::new();
    let mut i = 0;
    let mut command = 'M';
    let mut current = [0.0, 0.0];
    let mut start = [0.0, 0.0];
    let mut last_control = None;
    let numbers = |i: &mut usize, n: usize| -> Option<Vec<f32>> {
        let mut found = Vec::with_capacity(n);
        for _ in 0..n {
            match tokens.get(*i) {
                Some(Token::Number(v)) => found.push(*v),
                _ => return None,
            }
            *i += 1;
        }
        Some(found)
    };
    while i < tokens.len() {
        if let Token::Command(c) = tokens[i] {
            command = c;
            i += 1;
            if c == 'Z' || c == 'z' {
                path = path.close();
                current = start;
                last_control = None;
                continue;
            }
        }
        let p = |xy: [f32; 2]| at.apply(xy);
        match command {
            'M' => {
                let Some(v) = numbers(&mut i, 2) else { break };
                current = [v[0], v[1]];
                start = current;
                path = path.move_to(p(current));
                command = 'L';
                last_control = None;
            }
            'L' => {
                let Some(v) = numbers(&mut i, 2) else { break };
                current = [v[0], v[1]];
                path = path.line_to(p(current));
                last_control = None;
            }
            'H' => {
                let Some(v) = numbers(&mut i, 1) else { break };
                current = [v[0], current[1]];
                path = path.line_to(p(current));
                last_control = None;
            }
            'V' => {
                let Some(v) = numbers(&mut i, 1) else { break };
                current = [current[0], v[0]];
                path = path.line_to(p(current));
                last_control = None;
            }
            'Q' => {
                let Some(v) = numbers(&mut i, 4) else { break };
                current = [v[2], v[3]];
                path = path.quad_to(p([v[0], v[1]]), p(current));
                last_control = None;
            }
            'C' => {
                let Some(v) = numbers(&mut i, 6) else { break };
                let second = [v[2], v[3]];
                current = [v[4], v[5]];
                path = path.cubic_to(p([v[0], v[1]]), p(second), p(current));
                last_control = Some(second);
            }
            'S' => {
                let Some(v) = numbers(&mut i, 4) else { break };
                let first = last_control.map_or(current, |[x, y]: [f32; 2]| {
                    [2.0 * current[0] - x, 2.0 * current[1] - y]
                });
                let second = [v[0], v[1]];
                current = [v[2], v[3]];
                path = path.cubic_to(p(first), p(second), p(current));
                last_control = Some(second);
            }
            _ => break,
        }
    }
    path
}
