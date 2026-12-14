//! Device-space convex clips. Intersect the geometric paths before
//! normalizing their vertices for the Java2D scan converter.
use super::*;
use affine::Matrix;
type Point = [f64; 2];
type Bounds = (i32, i32, i32, i32);

pub(super) struct Clip {
    integer: Option<Bounds>,
    pub(super) vertices: Vec<Point>,
    edges: Vec<[f64; 4]>,
}

fn transform([a, b, c, d, e, f]: Matrix, [x, y]: Point) -> Point {
    [a * x + c * y + e, b * x + d * y + f]
}

fn cross([x, y]: Point, [u, v]: Point, [a, b]: Point) -> f64 {
    (u - x) * (b - y) - (v - y) * (a - x)
}

fn intersect(mut polygon: Vec<Point>, quad: &[Point]) -> Vec<Point> {
    if quad.len() < 3 {
        return vec![];
    }
    let area = quad[1..]
        .windows(2)
        .map(|p| cross(quad[0], p[0], p[1]))
        .sum::<f64>();
    if area == 0. || !area.is_finite() {
        return vec![];
    }
    let direction = area.signum();
    for i in 0..quad.len() {
        let (a, b) = (quad[i], quad[(i + 1) % quad.len()]);
        let Some(mut prev) = polygon.last().copied() else {
            break;
        };
        let mut output = Vec::with_capacity(polygon.len() + 1);
        let mut d = cross(a, b, prev) * direction;
        for p in polygon {
            let e = cross(a, b, p) * direction;
            if d * e < 0. {
                let t = d / (d - e);
                output.push([
                    prev[0] + (p[0] - prev[0]) * t,
                    prev[1] + (p[1] - prev[1]) * t,
                ]);
            }
            if e >= 0. {
                output.push(p)
            }
            prev = p;
            d = e;
        }
        polygon = output;
    }
    polygon
}

fn bounds(points: impl Iterator<Item = Point>) -> Bounds {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in points {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    if !lo[0].is_finite() {
        return (0, 0, 0, 0);
    }
    let [x, y] = lo.map(|v| v.floor() as i32);
    let [r, b] = hi.map(|v| v.ceil() as i32);
    (x, y, r.saturating_sub(x), b.saturating_sub(y))
}

impl Clip {
    fn new(previous: Option<&Clip>, matrix: Matrix, [x, y, w, h]: [i32; 4]) -> Self {
        // Java integer Rectangle.intersection retains signed empty extents.
        let integer = if matrix[..4] == [1., 0., 0., 1.]
            && matrix[4].fract() == 0.
            && matrix[5].fract() == 0.
        {
            let x = x.wrapping_add(matrix[4] as i32);
            let y = y.wrapping_add(matrix[5] as i32);
            match previous {
                None => Some((x, y, w, h)),
                Some(old) => old.integer.map(|(a, b, c, d)| {
                    let size = |x: i32, w: i32, a: i32, c: i32| {
                        ((i64::from(x) + i64::from(w)).min(i64::from(a) + i64::from(c))
                            - i64::from(x.max(a)))
                        .max(i32::MIN as i64) as i32
                    };
                    (x.max(a), y.max(b), size(x, w, a, c), size(y, h, b, d))
                }),
            }
        } else {
            None
        };
        let [x, y, w, h] = [x, y, w, h].map(f64::from);
        let quad = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]].map(|p| transform(matrix, p));
        let vertices = if !quad.iter().flatten().all(|v| v.is_finite())
            || w <= 0.
            || h <= 0.
            || cross(quad[0], quad[1], quad[2]) == 0.
        {
            vec![]
        } else if let Some(old) = previous {
            intersect(old.vertices.clone(), &quad)
        } else {
            quad.to_vec()
        };
        Self::polygon(vertices, integer)
    }
    fn polygon(vertices: Vec<Point>, integer: Option<Bounds>) -> Self {
        let mut edges = Vec::new();
        let snap = |v: f64| (v + 0.25).floor() + 0.25;
        for i in 0..vertices.len() {
            let [x, y] = vertices[i].map(snap);
            let [u, v] = vertices[(i + 1) % vertices.len()].map(snap);
            if y != v {
                edges.push([x, y, u, v])
            }
        }
        Self {
            integer,
            vertices,
            edges,
        }
    }

    fn span(&self, row: i32, left: i32, right: i32) -> (i32, i32) {
        let y = row as f64 + 0.5;
        let mut lo = i32::MAX;
        let mut hi = i32::MIN;
        for &[x0, y0, x1, y1] in &self.edges {
            if y >= y0.min(y1) && y < y0.max(y1) {
                let x = (x0 + (x1 - x0) * (y - y0) / (y1 - y0) - 0.5).ceil() as i32;
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        let start = left.max(lo);
        let end = right.min(hi);
        if end <= start {
            (left, left)
        } else {
            (start, end)
        }
    }
}

fn matrix<T>(c: &Caller<'_, T>, tx: Option<Handle>, dx: i32, dy: i32) -> Result<Matrix> {
    Ok(affine::load(c, tx)?.unwrap_or([1., 0., 0., 1., dx as f64, dy as f64]))
}
fn store<T>(c: &mut Caller<'_, T>, clip: Clip) -> Result<(i32, i32, i32, i32, Handle, i32)> {
    let (x, y, w, h) = clip
        .integer
        .unwrap_or_else(|| bounds(clip.vertices.iter().copied()));
    let complex = clip.edges.iter().any(|[a, _, b, _]| a != b)
        || clip.vertices.iter().flatten().any(|v| v.fract() != 0.);
    Ok((x, y, w, h, ExternRef::new(c, clip)?, i32::from(complex)))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsClipPath.name(),
        |mut c: Caller<'_, T>,
         previous: Option<Handle>,
         src: Handle,
         tx: Option<Handle>,
         dx: i32,
         dy: i32,
         reverse: i32|
         -> Result<_> {
            let mut m = matrix(&c, tx, dx, dy)?;
            if reverse != 0 {
                m = affine::inverse(m).unwrap_or_default()
            }
            let mut vertices: Vec<_> = get::<Clip, _>(&c, &src)?
                .vertices
                .iter()
                .map(|&p| transform(m, p))
                .collect();
            if let Some(old) = previous {
                vertices = intersect(vertices, &get::<Clip, _>(&c, &old)?.vertices)
            }
            store(&mut c, Clip::polygon(vertices, None))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsContains.name(),
        |c: Caller<'_, T>, handle: Handle, x: f64, y: f64| -> Result<i32> {
            let path = &get::<Clip, _>(&c, &handle)?.vertices;
            let mut inside = false;
            for i in 0..path.len() {
                let [a, b] = path[i];
                let [u, v] = path[(i + 1) % path.len()];
                if (b > y) != (v > y) && x < a + (u - a) * (y - b) / (v - b) {
                    inside = !inside
                }
            }
            Ok(i32::from(inside))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsClip.name(),
        |mut c: Caller<'_, T>,
         old: Option<Handle>,
         tx: Option<Handle>,
         dx: i32,
         dy: i32,
         x: i32,
         y: i32,
         w: i32,
         h: i32|
         -> Result<_> {
            let m = matrix(&c, tx, dx, dy)?;
            let previous = old
                .as_ref()
                .map(|ref_| get::<Clip, _>(&c, ref_))
                .transpose()?;
            let clip = Clip::new(previous, m, [x, y, w, h]);
            store(&mut c, clip)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsClipBounds.name(),
        |c: Caller<'_, T>, handle: Handle, tx: Option<Handle>, dx: i32, dy: i32| -> Result<_> {
            let clip = get::<Clip, _>(&c, &handle)?;
            if let (Some((x, y, w, h)), None) = (clip.integer, tx.as_ref()) {
                return Ok((x.wrapping_sub(dx), y.wrapping_sub(dy), w, h));
            }
            let inv = affine::inverse(matrix(&c, tx, dx, dy)?).unwrap_or_default();
            Ok(bounds(clip.vertices.iter().map(|&p| transform(inv, p))))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GraphicsClipSpan.name(),
        |c: Caller<'_, T>, handle: Handle, y: i32, left: i32, right: i32| -> Result<_> {
            Ok(get::<Clip, _>(&c, &handle)?.span(y, left, right))
        },
    )?;
    Ok(())
}
