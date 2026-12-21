//! Polynomial roots for java.awt.geom, in ascending coefficient order.
type Roots = (f64, f64, f64, i32);

fn quadratic(c: f64, b: f64, a: f64) -> Roots {
    if a == 0.0 {
        return if b == 0.0 {
            (0., 0., 0., -1)
        } else {
            (-c / b, 0., 0., 1)
        };
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return (0., 0., 0., 0);
    }
    // Choose the sign that avoids cancellation. Java returns both
    // occurrences of a repeated nonzero quadratic root.
    let delta = discriminant.sqrt();
    let q = -0.5 * (b + if b < 0.0 { -delta } else { delta });
    if q == 0.0 {
        (q / a, 0., 0., 1)
    } else {
        (q / a, c / q, 0., 2)
    }
}

pub(super) fn solve(c: f64, b: f64, a: f64, d: f64) -> Roots {
    if d == 0.0 {
        return quadratic(c, b, a);
    }
    // Shift to y^3 + 3py + 2q = 0. Use the original coefficients
    // for Newton corrections to limit cancellation after shifting back.
    let shift = a / d / 3.0;
    let p = b / d / 3.0 - shift * shift;
    let q = shift * shift * shift + 0.5 * (c / d - shift * (b / d));
    let disc = q * q + p * p * p;
    let eval = |x: f64| ((d * x + a) * x + b) * x + c;
    let polish = |mut x: f64| {
        for _ in 0..4 {
            let slope = (3.0 * d * x + 2.0 * a) * x + b;
            if slope == 0.0 {
                break;
            }
            let next = x - eval(x) / slope;
            if !next.is_finite() || eval(next).abs() >= eval(x).abs() {
                break;
            }
            x = next;
        }
        x
    };
    if disc < 0.0 {
        let radius = 2.0 * (-p).sqrt();
        let angle = (-q / (-(p * p * p)).sqrt()).clamp(-1., 1.).acos() / 3.0;
        let third = std::f64::consts::FRAC_PI_3;
        let mut roots = [
            polish(radius * angle.cos() - shift),
            polish(-radius * (angle + third).cos() - shift),
            polish(-radius * (angle - third).cos() - shift),
        ];
        roots.sort_by(f64::total_cmp);
        let [x, y, z] = roots;
        if x == y || y == z {
            return (x, z, 0., if x == z { 1 } else { 2 });
        }
        return (x, y, z, 3);
    }
    let u = (disc.sqrt() - q).cbrt();
    let v = -(disc.sqrt() + q).cbrt();
    let root = polish(u + v - shift);
    // A second, repeated root must be a turning point of the cubic.
    let (lo, hi, _, n) = quadratic(b, 2.0 * a, 3.0 * d);
    if n == 2 && lo != hi {
        let x = if (lo - root).abs() > (hi - root).abs() {
            lo
        } else {
            hi
        };
        let scale = ((d.abs() * x.abs() + a.abs()) * x.abs() + b.abs()) * x.abs() + c.abs();
        if eval(x).abs() <= 8.0 * f64::EPSILON * scale {
            return (root, x, 0., 2);
        }
    }
    (root, 0., 0., 1)
}
