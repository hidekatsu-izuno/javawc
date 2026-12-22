//! Selections refer to visual caret indices. Mapping through pixel positions
//! loses logical offsets at coincident carets, especially in UTF-16 clusters.
use super::*;
use clip::path::{Path, Segment};

impl Layout {
    pub(super) fn visual_caret(&self, code: i32) -> usize {
        let n = self.edges.len();
        if code < 0 {
            return if self.base == 0 { 0 } else { n };
        }
        let i = code as usize / 2;
        if i >= n {
            return if self.base == 0 { n } else { 0 };
        }
        let v = self.order.as_ref().map_or(i, |o| o.visual[i]);
        v + usize::from((code & 1) as u8 != self.levels[i] & 1)
    }

    pub(super) fn ranges(&self, a: i32, b: i32) -> Vec<wasmtime::Val> {
        let (a, b) = (self.visual_caret(a), self.visual_caret(b));
        let selected = a.min(b)..a.max(b);
        let mut result = Vec::new();
        let mut inside = false;
        for i in 0..self.edges.len() {
            let visual = self.order.as_ref().map_or(i, |o| o.visual[i]);
            let include = selected.contains(&visual);
            if include != inside {
                result.push(wasmtime::Val::I32(i as i32));
                inside = include;
            }
        }
        if inside {
            result.push(wasmtime::Val::I32(self.edges.len() as i32));
        }
        result
    }

    // A shared caret bisects the space between the two run boundaries.
    fn caret_ends(&self, caret: usize) -> [f64; 2] {
        let edge = |v: usize, right: bool| {
            let i = self.order.as_ref().map_or(v, |o| o.logical[v]);
            let side = usize::from(right != (self.levels[i] & 1 != 0));
            let code = (i * 2 + side) as i32;
            [false, true].map(|bottom| self.caret_x(code, self.edges[i][side], bottom) as f64)
        };
        if caret == 0 {
            return edge(0, false);
        }
        if caret == self.edges.len() {
            return edge(caret - 1, true);
        }
        let before = edge(caret - 1, true);
        let after = edge(caret, false);
        [(before[0] + after[0]) * 0.5, (before[1] + after[1]) * 0.5]
    }

    pub(super) fn highlight(&self, visual: bool, a: i32, b: i32, rect: Option<[f64; 4]>) -> Path {
        let mut path = Path {
            tight: true,
            rule: 0,
            commands: Vec::new(),
        };
        let n = self.edges.len();
        if n == 0 {
            return path;
        }
        let [left, top, right, bottom] = rect.unwrap_or_else(|| {
            let mut left = f64::INFINITY;
            let mut right = f64::NEG_INFINITY;
            for (i, &edges) in self.edges.iter().enumerate() {
                for (side, x) in edges.into_iter().enumerate() {
                    for end in [false, true] {
                        let value = self.caret_x((2 * i + side) as i32, x, end) as f64;
                        left = left.min(value);
                        right = right.max(value);
                    }
                }
            }
            [left, -self.metrics[1] as f64, right, self.metrics[2] as f64]
        });
        if right < left || bottom < top {
            return path;
        }
        let mut strip = |from: [f64; 2], to: [f64; 2]| {
            let mut push = |kind, point| {
                path.commands.push(Segment {
                    kind,
                    points: [point, [0.; 2], [0.; 2]],
                })
            };
            // Clip each side to the rectangle, retaining the bend where a
            // slanted caret intersects a vertical edge.
            for (start, end, y0, y1, kind) in [
                (from[0], from[1], top, bottom, 0),
                (to[1], to[0], bottom, top, 1),
            ] {
                let clamp = |x: f64| x.max(left).min(right);
                push(kind, [clamp(start), y0]);
                let limits = if start < end {
                    [left, right]
                } else {
                    [right, left]
                };
                for x in limits {
                    if x > start.min(end) && x < start.max(end) {
                        push(1, [x, y0 + (y1 - y0) * (x - start) / (end - start)]);
                    }
                }
                push(1, [clamp(end), y1]);
            }
            push(4, [0.; 2]);
        };
        let (extend_left, extend_right) = if visual {
            let (first, last) = (self.visual_caret(a), self.visual_caret(b));
            strip(self.caret_ends(first), self.caret_ends(last));
            (first.min(last) == 0, first.max(last) == n)
        } else {
            let start = a.min(b) as usize;
            let end = a.max(b) as usize;
            if end > n {
                return path;
            }
            let mut i = start;
            if start == end {
                let edge = self.caret_ends(self.visual_caret(2 * a));
                strip(edge, edge);
            }
            while i < end {
                let begin = i;
                i += 1;
                while i < end && self.levels[i] & 1 == self.levels[begin] & 1 {
                    i += 1;
                }
                let first = self.visual_caret(2 * begin as i32);
                let last = self.visual_caret(2 * i as i32 - 1);
                strip(self.caret_ends(first), self.caret_ends(last));
            }
            let edges = (start == 0 && start != end, end == n && start != end);
            if self.base == 0 {
                edges
            } else {
                (edges.1, edges.0)
            }
        };
        if extend_left {
            strip([left; 2], self.caret_ends(0));
        }
        if extend_right {
            strip(self.caret_ends(n), [right; 2]);
        }
        self.map_polygons(&mut path, 0, [0.; 2]);
        path
    }
}
