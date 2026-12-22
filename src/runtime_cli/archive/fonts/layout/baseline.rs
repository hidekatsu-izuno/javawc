//! Baseline coordinates are advance along the line and signed offset normal
//! to it. Keep these separate from the font's scaling and slant.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Basis {
    cos: f64,
    sin: f64,
    origin: [f64; 2],
}

impl Basis {
    pub const FLAT: Self = Self {
        cos: 1.,
        sin: 0.,
        origin: [0.; 2],
    };

    pub fn extract(strike: &mut Strike) -> Self {
        let [a, b, c, d, x, y] = strike.matrix;
        let len = a.hypot(b);
        let (cos, sin) = if len > 0. && len.is_finite() {
            (a / len, b / len)
        } else {
            (1., 0.)
        };
        // Superscript displacement is relative to the baseline.
        let origin = [x, y - strike.shift as f64];
        if cos != 1. || sin != 0. {
            strike.matrix = [
                len,
                0.,
                cos * c + sin * d,
                cos * d - sin * c,
                0.,
                strike.shift as f64,
            ];
        } else {
            strike.matrix[4] = 0.;
            strike.matrix[5] = strike.shift as f64;
        }
        Self { cos, sin, origin }
    }

    pub fn rotate(self, mut matrix: affine::Matrix) -> affine::Matrix {
        for col in matrix[..4].chunks_exact_mut(2) {
            let (x, y) = (col[0], col[1]);
            col[0] = self.cos * x - self.sin * y;
            col[1] = self.sin * x + self.cos * y;
        }
        matrix
    }
}

#[derive(Clone, Copy)]
pub(super) struct Segment {
    start: f64,
    end: f64,
    origin: [f64; 2],
    basis: Basis,
}

impl Segment {
    fn point(self, advance: f64, offset: f64) -> [f64; 2] {
        let Basis { cos, sin, .. } = self.basis;
        let t = advance - self.start;
        [
            self.origin[0] + cos * t - sin * offset,
            self.origin[1] + sin * t + cos * offset,
        ]
    }
    fn project(self, x: f64, y: f64) -> [f64; 2] {
        let (u, v) = (x - self.origin[0], y - self.origin[1]);
        let Basis { cos, sin, .. } = self.basis;
        [self.start + cos * u + sin * v, cos * v - sin * u]
    }
}

impl Layout {
    pub(super) fn rebuild_path(&mut self) {
        self.path.clear();
        if self.basis == Basis::FLAT && self.styles.iter().all(|s| s.basis == Basis::FLAT) {
            return;
        }
        let mut origin = [0., 0.];
        let mut start = 0.;
        let mut append = |basis: Basis, end: f64| {
            origin[0] += basis.origin[0];
            origin[1] += basis.origin[1];
            let seg = Segment {
                start,
                end,
                origin,
                basis,
            };
            self.path.push(seg);
            origin = seg.point(end, 0.);
            start = end;
        };
        let width = self.metrics[0] as f64;
        if self.styles.is_empty() {
            append(self.basis, width);
            return;
        }
        let mut previous: Option<(usize, u8)> = None;
        for v in 0..self.edges.len() {
            let i = self.order.as_ref().map_or(v, |o| o.logical[v]);
            let k = self.styles.partition_point(|s| s.end <= i);
            let run = (k, self.levels[i]);
            if let Some((prev, level)) = previous
                && (prev, level) != run
            {
                let [a, b] = self.edges[i];
                append(self.styles[prev].basis, a.min(b) as f64);
            }
            previous = Some(run);
        }
        if let Some((prev, _)) = previous {
            append(self.styles[prev].basis, width);
        }
    }

    pub(super) fn to_point(&self, x: f64, y: f64, preceding: bool) -> [f64; 2] {
        if self.path.is_empty() {
            return [x, y];
        }
        let index = self
            .path
            .partition_point(|s| s.end < x || (!preceding && s.end == x));
        self.path[index.min(self.path.len() - 1)].point(x, y)
    }

    pub(super) fn to_path(&self, x: f64, y: f64) -> ([f64; 2], bool) {
        let mut best = ([x, y], false);
        let mut distance = f64::INFINITY;
        for (i, &seg) in self.path.iter().enumerate() {
            let [mut advance, offset] = seg.project(x, y);
            if i > 0 {
                advance = advance.max(seg.start);
            }
            if i + 1 < self.path.len() {
                advance = advance.min(seg.end);
            }
            let [u, v] = seg.point(advance, 0.);
            let d = (x - u).powi(2) + (y - v).powi(2);
            if d <= distance {
                let mut candidate = ([advance, offset], false);
                if advance == seg.start && i > 0 {
                    let prev = self.path[i - 1];
                    let before = prev.project(x, y)[1];
                    if prev.point(prev.end, 0.) == seg.origin && before.abs() > offset.abs() {
                        candidate = ([advance, before], true);
                    }
                } else if advance == seg.end
                    && i + 1 < self.path.len()
                    && self.path[i + 1].origin != [u, v]
                {
                    candidate.1 = true;
                }
                best = candidate;
                distance = d;
            }
        }
        best
    }

    pub(super) fn placed(&self, mut g: Glyph) -> Glyph {
        if !self.path.is_empty() {
            let [x, y] = self.to_point(g.x as f64, g.y as f64, false);
            g.x = x as f32;
            g.y = y as f32;
        }
        g
    }
}

pub(super) fn link<T: 'static>(l: &mut Linker<T>) -> Result<()> {
    l.func_wrap(
        abi::MODULE,
        Import::TextHasPath.name(),
        |c: Caller<'_, T>, h: Handle| -> Result<i32> {
            Ok(i32::from(!get::<Layout, _>(&c, &h)?.path.is_empty()))
        },
    )?;
    l.func_wrap(
        abi::MODULE,
        Import::TextMapPoint.name(),
        |c: Caller<'_, T>,
         h: Handle,
         x: f64,
         y: f64,
         inverse: i32,
         preceding: i32|
         -> Result<(f64, f64, i32)> {
            let layout = get::<Layout, _>(&c, &h)?;
            let ([u, v], before) = if inverse != 0 {
                layout.to_path(x, y)
            } else {
                (layout.to_point(x, y, preceding != 0), false)
            };
            Ok((u, v, i32::from(before)))
        },
    )?;
    Ok(())
}

// Selection strips and decoration rectangles are polygons in baseline
// coordinates. Split them at bends so their edges follow each run.
impl Layout {
    pub(super) fn map_polygons(&self, path: &mut clip::path::Path, start: usize, origin: [f32; 2]) {
        use clip::path::Segment as Command;
        if self.path.is_empty() || path.commands.len() == start {
            return;
        }
        let [dx, dy] = origin.map(f64::from);
        let source = path.commands.split_off(start);
        for commands in source.split(|cmd| cmd.kind == 4).filter(|s| !s.is_empty()) {
            let points: Vec<_> = commands
                .iter()
                .map(|cmd| {
                    let [x, y] = cmd.points[0];
                    [x - dx, y - dy]
                })
                .collect();
            let left = points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
            let right = points
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            let first = self
                .path
                .partition_point(|s| s.end <= left)
                .min(self.path.len() - 1);
            for (i, seg) in self.path.iter().enumerate().skip(first) {
                if i > first && seg.start >= right {
                    break;
                }
                let mut piece = points.clone();
                if i > 0 && left < seg.start {
                    piece = clip_at(&piece, seg.start, true);
                }
                if i + 1 < self.path.len() && right > seg.end {
                    piece = clip_at(&piece, seg.end, false);
                }
                if piece.is_empty() {
                    continue;
                }
                for (j, [a, b]) in piece.into_iter().enumerate() {
                    let [x, y] = seg.point(a, b);
                    path.commands.push(Command {
                        kind: if j == 0 { 0 } else { 1 },
                        points: [[x + dx, y + dy], [0.; 2], [0.; 2]],
                    });
                }
                path.commands.push(Command {
                    kind: 4,
                    points: [[0.; 2]; 3],
                });
            }
        }
    }
}

fn clip_at(points: &[[f64; 2]], edge: f64, keep_right: bool) -> Vec<[f64; 2]> {
    let mut result = Vec::new();
    let Some(mut prev) = points.last().copied() else {
        return result;
    };

    let inside = |x| if keep_right { x >= edge } else { x <= edge };
    for &p in points {
        if inside(prev[0]) != inside(p[0]) {
            let t = (edge - prev[0]) / (p[0] - prev[0]);
            result.push([edge, prev[1] + (p[1] - prev[1]) * t]);
        }
        if inside(p[0]) {
            result.push(p);
        }
        prev = p;
    }
    result
}
