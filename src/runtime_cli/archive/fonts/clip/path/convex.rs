//! Clip each contour against successive half-planes. Keeping the Bezier
//! controls until rasterization avoids snapping intermediate sample points.
use super::*;

fn eval(mut v: [f64; 4], degree: usize, t: f64) -> f64 {
    for n in (1..=degree).rev() {
        for i in 0..n {
            v[i] += t * (v[i + 1] - v[i]);
        }
    }
    v[0]
}

// Between consecutive roots of the derivative the signed distance to a
// line is monotone. Tangencies do not change the inside/outside state.
fn crossings(v: [f64; 4], degree: usize) -> Vec<f64> {
    let mut cuts = Vec::new();
    if degree == 1 {
        if (v[0] < 0. && v[1] > 0.) || (v[0] > 0. && v[1] < 0.) {
            cuts.push(v[0] / (v[0] - v[1]));
        }
        return cuts;
    }
    let mut derivative = [0.; 4];
    for i in 0..degree {
        derivative[i] = v[i + 1] - v[i];
    }
    let mut left = 0.;
    for right in crossings(derivative, degree - 1).into_iter().chain([1.]) {
        let x = eval(v, degree, left);
        let y = eval(v, degree, right);
        if (x < 0. && y > 0.) || (x > 0. && y < 0.) {
            let (mut lo, mut hi) = (left, right);
            for _ in 0..54 {
                let mid = (lo + hi) * 0.5;
                if (eval(v, degree, mid) < 0.) == (x < 0.) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            cuts.push((lo + hi) * 0.5);
        } else if y == 0. && right < 1. {
            cuts.push(right);
        }
        left = right;
    }
    cuts
}

fn split(mut p: [Point; 4], n: usize, t: f64) -> ([Point; 4], [Point; 4]) {
    let mut left = p;
    for step in 1..=n {
        for i in 0..=n - step {
            for axis in 0..2 {
                p[i][axis] += t * (p[i + 1][axis] - p[i][axis]);
            }
        }
        left[step] = p[0];
    }
    (left, p)
}

#[derive(Default)]
struct Contour {
    first: Option<Point>,
    last: Point,
}
impl Contour {
    fn add(&mut self, p: [Point; 4], n: usize, out: &mut Vec<Segment>) {
        if self.first.is_none() {
            self.first = Some(p[0]);
            out.push(Segment::point(0, p[0]));
        } else if self.last != p[0] {
            out.push(Segment::point(1, p[0]));
        }
        out.push(Segment {
            kind: n as i32,
            points: [p[1], p[2], p[3]],
        });
        self.last = p[n];
    }
    fn close(&mut self, out: &mut Vec<Segment>) {
        if self.first.take().is_some() {
            out.push(Segment::point(4, [0.; 2]));
        }
    }
}

fn plane(input: &[Segment], edge_a: Point, edge_b: Point, sign: f64) -> Vec<Segment> {
    let side = |p| cross(edge_a, edge_b, p) * sign;
    let mut out = Vec::new();
    let mut contour = Contour::default();
    let mut start = [0.; 2];
    let mut prev = start;
    for seg in input.iter().copied().chain([Segment::point(4, [0.; 2])]) {
        let close = seg.kind == 0 || seg.kind == 4;
        let [a, b, c] = seg.points;
        let mut p = if close {
            [prev, start, start, start]
        } else {
            [prev, a, b, c]
        };
        let n = seg.count().max(1);
        if !close || prev != start {
            let d = p.map(&side);
            if d[..=n].iter().all(|v| *v >= 0.) {
                contour.add(p, n, &mut out);
            } else if d[..=n].iter().any(|v| *v > 0.) {
                let mut from = 0.;
                for to in crossings(d, n)
                    .into_iter()
                    .filter(|&t| t > 0. && t < 1.)
                    .chain([1.])
                {
                    let (mut piece, mut rest) = if to == 1. {
                        (p, p)
                    } else {
                        split(p, n, (to - from) / (1. - from))
                    };
                    // Keep axis-aligned clip boundaries exact. An ULP beyond
                    // an integer edge can add a whole pixel to getBounds().
                    if to < 1. {
                        for i in 0..2 {
                            if edge_a[i] == edge_b[i] {
                                piece[n][i] = edge_a[i];
                                rest[0][i] = edge_a[i];
                            }
                        }
                    }
                    if eval(d, n, (from + to) * 0.5) >= 0. {
                        contour.add(piece, n, &mut out);
                    }
                    p = rest;
                    from = to;
                }
            }
        }
        if close {
            contour.close(&mut out);
            if seg.kind == 0 {
                start = a;
            }
            prev = start;
        } else {
            prev = seg.points[n - 1];
        }
    }
    out
}

pub(super) fn intersect(path: &Path, polygon: &[Point]) -> Clip {
    let mut commands = vec![];
    if polygon.len() >= 3 {
        let area = polygon[1..]
            .windows(2)
            .map(|p| cross(polygon[0], p[0], p[1]))
            .sum::<f64>();
        if area.is_finite() && area != 0. {
            commands = path.commands.clone();
            for (&a, &b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                commands = plane(&commands, a, b, area.signum());
            }
        }
    }
    Clip::from_path(Path {
        rule: path.rule,
        commands,
        tight: path.tight,
    })
}
