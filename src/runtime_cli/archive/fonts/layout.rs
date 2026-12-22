//! Immutable results for TextLayout. Level indices address UTF-16 units.
use super::*;
mod decoration;
use decoration::Purpose;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Spacing {
    Fixed,
    Whitespace,
    Intercharacter,
}

impl Spacing {
    fn of(unit: u16) -> Self {
        if super::super::string_text::whitespace(unit) {
            Self::Whitespace
        } else if matches!(unit,0x4e00..=0x9fff|0xac00..=0xd7af|0xf900..=0xfaff) {
            Self::Intercharacter
        } else {
            Self::Fixed
        }
    }
}

#[derive(Clone)]
struct Layout {
    plain_features: i32,
    plain_lines: [f32; 4],
    plain_transform: Option<(f32, affine::Matrix)>,
    styles: Vec<Style>,
    glyphs: Vec<Glyph>,
    spacing: Vec<Spacing>,
    justified: bool,
    justify_ratio: f32,
    justify_limit: usize,
    base: u8,
    levels: Vec<u8>,
    order: Option<VisualOrder>,
    metrics: [f32; 8],
    baseline: usize,
    offsets: [f32; 3],
    edges: Vec<[f32; 2]>,
}

// Keep both permutations for mixed text. Plain LTR layouts use the
// identity mapping and need no extra storage.
#[derive(Clone)]
struct VisualOrder {
    logical: Vec<usize>,
    visual: Vec<usize>,
}

impl VisualOrder {
    fn new(levels: &[u8]) -> Option<Self> {
        if levels.iter().all(|level| level & 1 == 0) {
            return None;
        }
        let levels = levels
            .iter()
            .map(|&n| unicode_bidi::Level::new(n).unwrap())
            .collect::<Vec<_>>();
        let logical = unicode_bidi::BidiInfo::reorder_visual(&levels);
        let mut visual = vec![0; logical.len()];
        for (i, &offset) in logical.iter().enumerate() {
            visual[offset] = i;
        }
        Some(Self { logical, visual })
    }
}

impl Layout {
    fn justify(&mut self, width: f32) {
        let limit = self.justify_limit;
        if limit == 0 || self.justify_ratio == 0. {
            return;
        }
        let used: f32 = self.edges[..limit].iter().map(|[a, b]| (b - a).abs()).sum();
        let delta = (width - used) * self.justify_ratio;
        if delta == 0. {
            return;
        }
        // Whitespace takes priority. Only interior sides contribute to the
        // weight, so outer margins and trailing whitespace stay unchanged.
        let mut eligible = self
            .glyphs
            .iter()
            .enumerate()
            .filter(|(_, g)| (g.cluster as usize) < limit);
        let Some((first, _)) = eligible.next() else {
            return;
        };
        let Some((last, _)) = eligible.next_back() else {
            return;
        };
        let mut slots = vec![(Spacing::Fixed, 0.); self.glyphs.len()];
        let mut priority = Spacing::Intercharacter;
        let mut seen = vec![false; self.edges.len()];
        for i in first..=last {
            let g = self.glyphs[i];
            let k = g.cluster as usize;
            if k >= limit || g.advance == 0. || seen[k] {
                continue;
            }
            seen[k] = true;
            let kind = self.spacing[k];
            if kind == Spacing::Fixed {
                continue;
            }
            if kind == Spacing::Whitespace {
                priority = kind;
            }
            // A common factor cancels when the entire line has one font.
            let size = if self.styles.is_empty() {
                1.
            } else {
                self.styles[self.styles.partition_point(|s| s.end <= k)].size
            };
            slots[i] = (kind, size);
        }
        let total: f32 = slots
            .iter()
            .enumerate()
            .filter(|(_, (kind, _))| *kind == priority)
            .map(|(i, (_, size))| size * (usize::from(i != first) + usize::from(i != last)) as f32)
            .sum();
        if total == 0. {
            return;
        }
        let unit = delta / total;
        let mut offset = 0.;
        seen.fill(false);
        for (i, g) in self.glyphs.iter_mut().enumerate() {
            let k = g.cluster as usize;
            let (kind, size) = slots[i];
            let amount = if kind == priority { unit * size } else { 0. };
            let before = if i == first { 0. } else { amount };
            let after = if i == last { 0. } else { amount };
            if kind == Spacing::Intercharacter {
                offset += before;
            }
            g.x += offset;
            if k >= seen.len() || seen[k] {
                continue;
            }
            seen[k] = true;
            let left = usize::from(self.levels[k] & 1 != 0);
            self.edges[k][left] += offset;
            if kind == Spacing::Whitespace {
                g.advance += before + after;
                offset += before + after;
            }
            self.edges[k][1 - left] += offset;
            if kind == Spacing::Intercharacter {
                offset += after;
            }
        }
        self.metrics[0] += offset;
        self.metrics[4] += offset;
    }

    // Caret endpoints follow the hit run's natural height. At the two
    // paragraph boundaries use the full line metrics.
    fn caret_vertical(&self, code: i32, op: i32) -> f32 {
        let i = (code >> 1) as usize;
        let (top, bottom, offset) = if i >= self.edges.len() || self.styles.is_empty() {
            (-self.metrics[1], self.metrics[2], 0.)
        } else {
            let style = &self.styles[self.styles.partition_point(|s| s.end <= i)];
            if let Some(g) = style.graphic {
                let top = g.offset - g.ascent;
                let bottom = g.offset + g.descent;
                match g.alignment {
                    -1 => (top, bottom + 2., g.offset),
                    -2 => (top - 2., bottom, g.offset),
                    _ => (top, bottom, g.offset),
                }
            } else {
                let [a, d, _] = style.strike.lines(style.size);
                (-a, d, 0.)
            }
        };
        match op {
            11 => top,
            12 => bottom,
            _ => offset,
        }
    }

    fn navigate(&self, code: i32, op: i32) -> i32 {
        let n = self.edges.len();
        let logical = |i: usize| self.order.as_ref().map_or(i, |order| order.logical[i]);
        let visual = |i: usize| self.order.as_ref().map_or(i, |order| order.visual[i]);
        let rtl = |i: usize| self.levels[i] & 1 != 0;
        let left = if self.base == 0 { -1 } else { 2 * n as i32 };
        let right = if self.base == 0 { 2 * n as i32 } else { -1 };
        let edge = |i: usize, end: bool| {
            let offset = logical(i);
            2 * offset as i32 + i32::from(end != rtl(offset))
        };
        // A caret lies between two visual neighbors. Equal pixel positions
        // do not establish adjacency for combining marks or surrogate pairs.
        let mut caret = if code == left {
            0
        } else if code == right {
            n
        } else {
            let offset = code as usize / 2;
            if offset >= n {
                return i32::MIN;
            }
            visual(offset) + usize::from((code & 1 != 0) != rtl(offset))
        };
        if op == 5 {
            let before = if caret == 0 {
                left
            } else {
                edge(caret - 1, true)
            };
            let after = if caret == n {
                right
            } else {
                edge(caret, false)
            };
            return if before == code { after } else { before };
        }
        loop {
            caret = match op {
                3 if caret > 0 => caret - 1,
                4 if caret < n => caret + 1,
                _ => return i32::MIN,
            };
            if caret == 0 {
                return left;
            }
            if caret == n {
                return right;
            }
            let next = logical(caret);
            let previous = logical(caret - 1);
            let cluster = if rtl(next) { previous } else { next };
            let [a, b] = self.edges[cluster];
            if a != b || (rtl(next) && !rtl(previous)) {
                return edge(caret, false);
            }
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::FontLineMetrics.name(),
        |mut c: Caller<'_, T>, h: Handle, size: f32| {
            let (font, size) = Strike::load(&c, &h, size)?;
            let [ascent, descent, leading] = font.lines(size);
            let [strike, strike_size, underline, underline_size] = font.decorations(size);
            let metrics = [
                ascent + descent + leading,
                ascent,
                descent,
                leading,
                strike,
                strike_size,
                underline,
                underline_size,
            ];
            ExternRef::new(
                &mut c,
                Layout {
                    plain_features: 0,
                    plain_lines: [0.; 4],
                    plain_transform: None,
                    styles: vec![],
                    glyphs: Vec::new(),
                    spacing: Vec::new(),
                    justified: false,
                    justify_ratio: 1.,
                    justify_limit: 0,
                    base: 0,
                    levels: Vec::new(),
                    order: None,
                    edges: Vec::new(),
                    metrics,
                    baseline: 0,
                    offsets: font_offsets(ascent, descent),
                },
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextLayout.name(),
        |c: Caller<'_, T>, h: Handle, text: GuestArray, size: f32, fractional: i32| {
            plain_layout(c, h, text, size, fractional, 0.)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextLayoutTracked.name(),
        plain_layout::<T>,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextStyled.name(),
        |mut c: Caller<'_, T>,
         text: GuestArray,
         attrs: GuestArray,
         ends: GuestArray,
         fractional: i32| styled(&mut c, text, attrs, ends, fractional),
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextBackground.name(),
        |mut c: Caller<'_, T>, h: Handle, index: i32, x: f32, y: f32| -> Result<Handle> {
            let layout = get::<Layout, _>(&c, &h)?;
            let run = index as usize;
            wasmtime::ensure!(run < layout.styles.len().max(1), "invalid background run");
            let mut path = clip::path::Path {
                tight: true,
                rule: 1,
                commands: vec![],
            };
            layout.decorate(&mut path, run, [x, y], Purpose::Background);
            ExternRef::new(&mut c, std::sync::Mutex::new(path))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextDecoration.name(),
        |mut c: Caller<'_, T>, h: Handle, index: i32, x: f32, y: f32| -> Result<Option<Handle>> {
            let layout = get::<Layout, _>(&c, &h)?;
            let run = index.max(0) as usize;
            wasmtime::ensure!(run < layout.styles.len().max(1), "invalid decoration run");
            let mut path = clip::path::Path {
                tight: true,
                rule: 1,
                commands: vec![],
            };
            layout.decorate(&mut path, run, [x, y], Purpose::Draw);
            if path.commands.is_empty() {
                return Ok(None);
            }
            Ok(Some(ExternRef::new(&mut c, std::sync::Mutex::new(path))?))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextStyleRun.name(),
        |mut c: Caller<'_, T>, h: Handle, index: i32| {
            let layout = get::<Layout, _>(&c, &h)?;
            let style = layout
                .styles
                .get(index as usize)
                .context("invalid run index")?;
            let glyphs = style.indices.iter().map(|&i| layout.glyphs[i]).collect();
            let run = vector::placed(
                &style.strike.face,
                glyphs,
                (layout.metrics[0], 0.),
                style.size,
                0,
                style.strike.matrix,
            );
            ExternRef::new(&mut c, run)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextRun.name(),
        |mut c: Caller<'_, T>, h: Handle, font: Handle, size: f32| {
            let layout = get::<Layout, _>(&c, &h)?;
            let face = get::<Arc<Face>, _>(&c, &font)?;
            let run = if let Some((size, matrix)) = layout.plain_transform {
                vector::placed(
                    face,
                    layout.glyphs.clone(),
                    (layout.metrics[0], 0.),
                    size,
                    0,
                    matrix,
                )
            } else {
                vector::new(face, layout.glyphs.clone(), layout.metrics[0], size, 0)
            };
            ExternRef::new(&mut c, run)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextJustify.name(),
        |mut c: Caller<'_, T>, h: Handle, width: f32| {
            let mut layout = get::<Layout, _>(&c, &h)?.clone();
            layout.justify(width);
            layout.justified = true;
            ExternRef::new(&mut c, layout)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextGeometry.name(),
        |mut c: Caller<'_, T>,
         h: Handle,
         face: Handle,
         size: f32,
         op: i32,
         start: i32,
         end: i32,
         x: f32,
         y: f32| {
            let layout = get::<Layout, _>(&c, &h)?;
            let face = get::<Arc<Face>, _>(&c, &face)?;
            let shape = layout.geometry(face, size, op, start..end, [x, y]);
            ExternRef::new(&mut c, std::sync::Mutex::new(shape))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextRanges.name(),
        |mut c: Caller<'_, T>, h: Handle, start: f32, end: f32, template: GuestArray| {
            let layout = get::<Layout, _>(&c, &h)?;
            let mut ranges = Vec::new();
            let mut inside = false;
            for (index, &[a, b]) in layout.edges.iter().enumerate() {
                let middle = (a + b) / 2.;
                let selected = middle >= start.min(end) && middle < start.max(end);
                if selected != inside {
                    ranges.push(wasmtime::Val::I32(index as i32));
                    inside = selected;
                }
            }
            if inside {
                ranges.push(wasmtime::Val::I32(layout.edges.len() as i32));
            }
            super::super::http::array(&mut c, &template, &ranges)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextCaret.name(),
        |c: Caller<'_, T>, h: Handle, op: i32, index: i32, value: f32| -> Result<i32> {
            let layout = get::<Layout, _>(&c, &h)?;
            let edges = &layout.edges;
            let n = edges.len() as i32;
            let advance = layout.metrics[0];
            // Even codes are leading edges, odd codes are trailing edges.
            let position = |code: i32| {
                if code < 0 {
                    if layout.base == 0 { 0. } else { advance }
                } else if code >= 2 * n {
                    if layout.base == 0 { advance } else { 0. }
                } else {
                    edges[code as usize / 2][(code & 1) as usize]
                }
            };
            let x = position(index);
            Ok(match op {
                0 => x.to_bits() as i32,
                6 => i32::from(layout.justified),
                // Between separated glyphs the caret bisects the gap. Its
                // endpoints still identify the side belonging to this hit.
                11..=13 => layout.caret_vertical(index, op).to_bits() as i32,
                10 => {
                    let other = layout.navigate(index, 5);
                    if other == i32::MIN {
                        x.to_bits() as i32
                    } else {
                        ((x + position(other)) * 0.5).to_bits() as i32
                    }
                }
                // Graphic callbacks use the left edge even in an RTL run.
                8 => edges
                    .get(index as usize)
                    .map_or(0, |e| e[0].min(e[1]).to_bits() as i32),
                9 => layout
                    .styles
                    .get(index as usize)
                    .and_then(|s| s.graphic)
                    .map_or(0, |g| g.offset.to_bits() as i32),
                7 => {
                    let mut end = index;
                    while layout.spacing.get(end as usize) == Some(&Spacing::Whitespace) {
                        end += 1;
                    }
                    end
                }
                1 => {
                    let mut end = index;
                    let mut used = 0.;
                    for edge in edges.iter().skip(index as usize) {
                        used += (edge[1] - edge[0]).abs();
                        if used > value {
                            break;
                        }
                        end += 1;
                    }
                    end
                }
                2 => {
                    let mut best = 0;
                    let mut dist = f32::INFINITY;
                    for code in 0..2 * n {
                        let d = (position(code) - value).abs();
                        if d < dist || (d == dist && value >= position(code) && code % 2 == 0) {
                            best = code;
                            dist = d;
                        }
                    }
                    best
                }
                _ => layout.navigate(index, op),
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextLevel.name(),
        |c: Caller<'_, T>, h: Handle, index: i32| -> Result<i32> {
            let l = get::<Layout, _>(&c, &h)?;
            Ok(if index == -1 || index == l.levels.len() as i32 {
                l.base as i32
            } else {
                l.levels.get(index as usize).map_or(-1, |&n| n as i32)
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextMeasure.name(),
        |c: Caller<'_, T>, h: Handle, index: i32| -> Result<f32> {
            let l = get::<Layout, _>(&c, &h)?;
            Ok(match index {
                8 => l.baseline as f32,
                9..=11 => l.offsets[(index - 9) as usize],
                _ => *l
                    .metrics
                    .get(index as usize)
                    .context("invalid text metric")?,
            })
        },
    )?;
    Ok(())
}

impl Layout {
    fn geometry(
        &self,
        face: &Face,
        size: f32,
        op: i32,
        range: std::ops::Range<i32>,
        [x, y]: [f32; 2],
    ) -> clip::path::Path {
        use clip::path::{Path, Segment};
        let mut path = Path {
            tight: true,
            rule: 1,
            commands: Vec::new(),
        };
        let from = range.start.min(range.end);
        let to = range.end.max(range.start);
        if op == 4 {
            for &[a, b] in self
                .edges
                .iter()
                .skip(from as usize)
                .take((to - from) as usize)
            {
                if a == b {
                    continue;
                }
                let left = a.min(b) as f64;
                let right = a.max(b) as f64;
                let top = x as f64;
                let bottom = (x + y) as f64;
                for (kind, point) in [
                    (0, [left, top]),
                    (1, [right, top]),
                    (1, [right, bottom]),
                    (1, [left, bottom]),
                    (4, [0.; 2]),
                ] {
                    path.commands.push(Segment {
                        kind,
                        points: [point, [0.; 2], [0.; 2]],
                    });
                }
            }
            return path;
        }
        for g in &self.glyphs {
            if !(from..to).contains(&g.cluster) {
                continue;
            }
            let mut graphic = None;
            let mut transform = self.plain_transform;
            let (face, size) = if self.styles.is_empty() {
                (face, self.plain_transform.map_or(size, |t| t.0))
            } else {
                let style =
                    &self.styles[self.styles.partition_point(|s| s.end <= g.cluster as usize)];
                graphic = style.graphic;
                if graphic.is_none() {
                    transform = Some((style.size, style.strike.matrix));
                }
                (style.strike.face.as_ref(), style.size)
            };
            let p = |u: f32, v: f32| {
                if let Some((_, [a, b, c, d, _, _])) = transform {
                    [
                        a * u as f64 + c * v as f64 + (g.x + x) as f64,
                        b * u as f64 + d * v as f64 + (g.y + y) as f64,
                    ]
                } else {
                    [(u + g.x + x) as f64, (v + g.y + y) as f64]
                }
            };
            if op == 0 {
                // The guest appends the actual GraphicAttribute outline.
                if graphic.is_some() {
                    continue;
                }
                if let Some(outline) = face.outline(g.id as u32, size) {
                    vector::append_outline(&mut path, &outline, p);
                }
            } else {
                let [left, top, w, h] = if let Some(graphic) = graphic {
                    graphic.bounds
                } else {
                    let (_, _, left, top, w, h) = face.strike_metrics(g.id as u32, size, true);
                    [left, top, w, h]
                };
                if w <= 0. || h <= 0. {
                    continue;
                }
                for (kind, point) in [
                    (0, p(left, top)),
                    (1, p(left + w, top)),
                    (1, p(left + w, top + h)),
                    (1, p(left, top + h)),
                    (4, [0.; 2]),
                ] {
                    path.commands.push(Segment {
                        kind,
                        points: [point, [0.; 2], [0.; 2]],
                    });
                }
            }
        }
        let purpose = match op {
            0 => Purpose::Outline,
            2 => Purpose::Bounds,
            3 => Purpose::Pixels,
            _ => return path,
        };
        for run in 0..self.styles.len().max(1) {
            self.decorate(&mut path, run, [x, y], purpose);
        }
        path
    }
}

#[derive(Clone, Copy)]
struct Graphic {
    advance: f32,
    ascent: f32,
    descent: f32,
    alignment: i32,
    offset: f32,
    bounds: [f32; 4],
}

#[derive(Clone)]
struct Style {
    tracking: f32,
    features: i32,
    graphic: Option<Graphic>,
    end: usize,
    strike: Strike,
    size: f32,
    indices: Vec<usize>,
}

fn font_offsets(ascent: f32, descent: f32) -> [f32; 3] {
    [0., (descent * 0.5 - ascent) * 0.5, -ascent]
}

fn styled<T>(
    c: &mut Caller<'_, T>,
    text: GuestArray,
    attrs: GuestArray,
    ends: GuestArray,
    fractional: i32,
) -> Result<Handle> {
    use crate::runtime_cli::archive::object::Payload as _;
    use unicode_bidi::utf16::BidiInfo;
    let text = super::super::http::units(c, &text)?;
    let mut styles = Vec::new();
    let mut previous = 0;
    // Older modules pass font/paint pairs. New modules also carry the
    // guest graphic reference and a snapshot of its virtual measurements.
    let count = ends.len(&*c)?;
    let stride = attrs
        .len(&*c)?
        .checked_div(count)
        .context("empty text runs")?;
    wasmtime::ensure!(
        matches!(stride, 2 | 4 | 5) && attrs.len(&*c)? == count * stride,
        "invalid run attributes"
    );
    let mut direction = None;
    let mut embeddings = vec![0u8; text.len()];
    let mut ratio = 1.;
    for i in 0..count {
        let end = ends.get(&mut *c, i)?.i32().context("run limit")? as usize;
        wasmtime::ensure!(previous < end && end <= text.len(), "invalid text run");
        let font = attrs
            .get(&mut *c, stride * i)?
            .anyref()
            .flatten()
            .context("run font")?
            .as_struct(&*c)?
            .context("font instance")?;
        let size = font.payload_field(&mut *c, 2)?.f32().context("font size")?;
        let field = font.payload_field(&mut *c, 3)?;
        let handle = field.externref().flatten().context("font face")?;
        let face = get::<Arc<Face>, _>(c, handle)?.clone();
        let mut matrix = [1., 0., 0., 1., 0., 0.];
        let mut shift = 0.;
        let mut features = 0;
        let mut tracking = 0.;
        if stride == 5 {
            let options = attrs
                .get(&mut *c, stride * i + 4)?
                .anyref()
                .flatten()
                .context("layout options")?
                .as_array(&*c)?
                .context("layout options array")?;
            let option_count = options.len(&*c)?;
            let mut read = |slot| options.get(&mut *c, slot)?.i32().context("layout option");
            if i == 0 {
                direction = match read(0)? {
                    0 => Some(unicode_bidi::Level::ltr()),
                    1 => Some(unicode_bidi::Level::rtl()),
                    _ => None,
                };
                ratio = f32::from_bits(read(2)? as u32).clamp(0., 1.);
            }
            if option_count >= 4 {
                features = read(3)?;
            }
            if option_count >= 5 {
                tracking = f32::from_bits(read(4)? as u32);
            }
            if option_count >= 18 {
                for (i, v) in matrix.iter_mut().enumerate() {
                    let slot = 5 + 2 * i as u32;
                    *v = f64::from_bits(
                        read(slot)? as u32 as u64 | ((read(slot + 1)? as u64) << 32),
                    );
                }
                if read(17)? != 0 {
                    shift = matrix[5] as f32;
                }
            }
            let level = read(1)?;
            if (-61..=61).contains(&level) {
                embeddings[previous..end].fill(level as u8);
            }
        }
        let graphic = if stride >= 4
            && let Some(data) = attrs.get(&mut *c, stride * i + 3)?.anyref().flatten()
        {
            let values = data.as_array(&*c)?.context("graphic metrics")?;
            let mut read = |n| values.get(&mut *c, n)?.f32().context("graphic metric");
            Some(Graphic {
                advance: read(0)?,
                ascent: read(1)?,
                descent: read(2)?,
                alignment: read(3)? as i32,
                offset: 0.,
                bounds: [read(4)?, read(5)?, read(6)?, read(7)?],
            })
        } else {
            None
        };
        let (strike, size) = Strike {
            face,
            matrix,
            shift,
        }
        .scaled(size);
        styles.push(Style {
            tracking: tracking_delta(tracking, size),
            features,
            graphic,
            end,
            strike,
            size,
            indices: Vec::new(),
        });
        previous = end;
    }
    wasmtime::ensure!(
        previous == text.len() && previous > 0,
        "incomplete text runs"
    );
    // Resolve direction for the paragraph before intersecting visual runs
    // with logical style boundaries. Clusters remain UTF-16 paragraph offsets.
    let mut bidi = BidiInfo::new(&text, direction);
    let base = bidi.paragraphs.first().map_or(0, |p| p.level.number());
    let mut levels: Vec<_> = bidi.levels.iter().map(|level| level.number()).collect();
    if embeddings.iter().any(|&v| v != 0) {
        super::super::string_text::bidi::apply_embeddings(&text, base, &embeddings, &mut levels);
        for (slot, &n) in bidi.levels.iter_mut().zip(&levels) {
            *slot = unicode_bidi::Level::new(n)
                .ok()
                .context("invalid bidi level")?;
        }
    }
    let mut glyphs = Vec::new();
    let mut x = 0.;
    for para in &bidi.paragraphs {
        if para.range.is_empty() {
            continue;
        }
        let (para_levels, ranges) = bidi.visual_runs(para, para.range.clone());
        // Apply L1 resets to caret levels as well as visual shaping.
        for i in para.range.clone() {
            levels[i] = para_levels[i].number();
        }
        for range in ranges {
            let rtl = para_levels[range.start].is_rtl();
            let first = styles.partition_point(|s| s.end <= range.start);
            let last = styles.partition_point(|s| s.end < range.end);
            for n in first..=last {
                let index = if rtl { last - (n - first) } else { n };
                let start = if index == first {
                    range.start
                } else {
                    styles[index - 1].end
                };
                let style = &mut styles[index];
                let end = range.end.min(style.end);
                if let Some(graphic) = style.graphic {
                    for i in start..end {
                        let cluster = if rtl { end - 1 - (i - start) } else { i };
                        style.indices.push(glyphs.len());
                        glyphs.push(Glyph {
                            id: -1,
                            cluster: cluster as i32,
                            x,
                            y: 0.,
                            advance: graphic.advance,
                        });
                        x += graphic.advance;
                    }
                    continue;
                }
                let mut run = style.strike.face.shape(
                    &text[start..end],
                    style.size,
                    rtl,
                    true,
                    style.features,
                );
                let width = position(
                    &mut run,
                    &style.strike,
                    style.size,
                    style.tracking,
                    fractional,
                );
                let [a, b, c, d, dx, dy] = style.strike.matrix;
                let (sx, _) = style.strike.axes();
                for mut glyph in run {
                    glyph.cluster += start as i32;
                    let u = if sx == 0. { 0. } else { (glyph.x / sx) as f64 };
                    let v = glyph.y as f64;
                    glyph.x = x + (a * u + c * v + dx) as f32;
                    glyph.y = (b * u + d * v + dy) as f32;
                    style.indices.push(glyphs.len());
                    glyphs.push(glyph);
                }
                x += width;
            }
        }
    }
    // The first text font establishes the paragraph baselines, even
    // when the paragraph starts with inline graphics.
    let (baseline, offsets) = if let Some(s) = styles.iter().find(|s| s.graphic.is_none()) {
        let [a, d, _] = s.strike.lines(s.size);
        (0, font_offsets(a, d))
    } else {
        let g = styles[0].graphic.context("missing first graphic")?;
        let b = g.alignment.clamp(0, 2) as usize;
        let raw = [0., -g.ascent * 0.5, -g.ascent];
        (b, raw.map(|v| v - raw[b]))
    };
    let mut metrics = [0f32; 3];
    let mut aligned_height = 0f32;
    let mut aligned_leading = 0f32;
    for style in &styles {
        let [a, d, l] = if let Some(g) = style.graphic {
            if g.alignment < 0 {
                aligned_height = aligned_height.max(g.ascent + g.descent);
                aligned_leading = aligned_leading.max(g.ascent + g.descent + 2.);
                continue;
            }
            let dy = offsets[g.alignment.min(2) as usize];
            [g.ascent - dy, g.descent + dy, 2.]
        } else {
            style.strike.lines(style.size)
        };
        metrics[0] = metrics[0].max(a);
        metrics[1] = metrics[1].max(d);
        metrics[2] = metrics[2].max(d + l);
    }
    metrics[1] = metrics[1].max(aligned_height - metrics[0]);
    metrics[2] = metrics[2].max(aligned_leading - metrics[0]) - metrics[1];
    for style in &mut styles {
        if let Some(g) = &mut style.graphic {
            g.offset = match g.alignment {
                -1 => g.ascent - metrics[0],
                -2 => metrics[1] - g.descent,
                _ => offsets[g.alignment.clamp(0, 2) as usize],
            };
            for &i in &style.indices {
                glyphs[i].y = g.offset;
            }
        }
    }
    let mut layout = assemble(
        &text, glyphs, base, levels, fractional, metrics, None, styles,
    );
    layout.justify_ratio = ratio;
    layout.baseline = baseline;
    layout.offsets = offsets;
    ExternRef::new(c, layout)
}

fn assemble(
    text: &[u16],
    mut glyphs: Vec<Glyph>,
    base: u8,
    levels: Vec<u8>,
    fractional: i32,
    [ascent, descent, leading]: [f32; 3],
    plain: Option<(&Strike, f32, f32)>,
    styles: Vec<Style>,
) -> Layout {
    let mut edges = vec![[0.; 2]; text.len()];
    let mut advance = 0.;
    let mut visible = 0.;
    let mut first_visible = None;
    let mut justify_limit = 0;
    let mut seen = vec![false; text.len()];

    let mut spacing: Vec<_> = text.iter().copied().map(Spacing::of).collect();
    for g in &mut glyphs {
        let i = g.cluster as usize;
        if i >= text.len() {
            continue;
        }
        let rtl = levels[i] & 1 != 0;
        if g.id == -1 {
            spacing[i] = Spacing::Fixed;
        }
        let width = g.advance;
        if !seen[i] {
            edges[i][rtl as usize] = advance;
            seen[i] = true;
        }
        // A missing Unicode space can be shaped as a normal space with a
        // synthetic advance. The next glyph follows the shaped position,
        // while Java measures this character using the actual strike.
        let char_width = if spacing[i] == Spacing::Whitespace && text[i] > 0x20 {
            let (strike, size, delta) = plain.unwrap_or_else(|| {
                let style = &styles[styles.partition_point(|s| s.end <= i)];
                (&style.strike, style.size, style.tracking)
            });
            let nominal = strike.face.advance(g.id as u32, size);
            let (sx, _) = strike.axes();
            let advance = strike
                .face
                .advances(size, fractional & 1 != 0)
                .adjust(g.id, nominal);
            strike::project(advance, sx, fractional & 1 != 0) + delta * sx
        } else {
            width
        };
        edges[i][(!rtl) as usize] = advance + char_width;
        advance += width;
        if spacing[i] != Spacing::Whitespace {
            justify_limit = justify_limit.max(i + 1);
        }
        // Visible advance uses Character.isSpaceChar. Justification uses
        // Character.isWhitespace, which excludes nonbreaking spaces.
        if g.id == -1
            || !matches!(
                text[i],
                0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000
            )
        {
            visible = advance;
            first_visible.get_or_insert(edges[i][rtl as usize]);
        }
    }
    if base & 1 != 0 {
        visible = advance - first_visible.unwrap_or(advance);
    }
    for i in 1..text.len() {
        if !seen[i] {
            edges[i] = [edges[i - 1][1]; 2];
        }
    }
    Layout {
        plain_features: 0,
        plain_lines: [0.; 4],
        plain_transform: None,
        styles,
        spacing,
        glyphs,
        justified: false,
        justify_ratio: 1.,
        justify_limit,
        base,
        order: VisualOrder::new(&levels),
        levels,
        edges,
        baseline: 0,
        offsets: font_offsets(ascent, descent),
        metrics: [advance, ascent, descent, leading, visible, 0., 0., 0.],
    }
}

fn plain_layout<T>(
    mut c: Caller<'_, T>,
    h: Handle,
    text: GuestArray,
    size: f32,
    fractional: i32,
    tracking: f32,
) -> Result<Handle> {
    let text = super::super::http::units(&mut c, &text)?;
    let point_size = size;
    let (strike, size) = Strike::load(&c, &h, size)?;
    let face = &strike.face;
    let (mut glyphs, base, levels) = face.layout_with_features(&text, size, fractional);
    let (sx, sy) = strike.axes();
    let delta = tracking_delta(tracking, size);
    position(&mut glyphs, &strike, size, delta, fractional);
    let [up, down, lead] = face.line_metrics(size);
    let mut layout = assemble(
        &text,
        glyphs,
        base,
        levels,
        fractional,
        [
            (up * sy - strike.shift).max(0.),
            (down * sy + strike.shift).max(0.),
            lead * sy,
        ],
        Some((&strike, size, delta)),
        vec![],
    );
    // Keep caret distances on the baseline. Move the ink into user
    // coordinates only after all cluster edges have been calculated.
    if size != point_size || strike.matrix != [1., 0., 0., 1., 0., 0.] {
        let [a, b, c, d, x, y] = strike.matrix;
        for glyph in &mut layout.glyphs {
            let u = if sx == 0. { 0. } else { (glyph.x / sx) as f64 };
            let v = glyph.y as f64;
            glyph.x = (a * u + c * v + x) as f32;
            glyph.y = (b * u + d * v + y) as f32;
        }
        layout.plain_transform = Some((size, strike.matrix));
    }
    layout.plain_features = fractional;
    layout.plain_lines = strike.decorations(size);
    ExternRef::new(&mut c, layout)
}

// Resolve offsets and advances before assembling a paragraph. Both single
// and mixed-font layouts must round at the same stage of shaping.
fn position(glyphs: &mut [Glyph], strike: &Strike, size: f32, delta: f32, fractional: i32) -> f32 {
    let face = &strike.face;
    let (sx, _) = strike.axes();
    let mut advances = face.advances(size, fractional & 1 != 0);
    let mut pen = 0.;
    let mut baseline = 0.;
    for g in glyphs {
        let raw = g.advance;
        g.x = baseline + (g.x - pen) * sx;
        g.advance =
            strike::project(advances.adjust(g.id, raw), sx, fractional & 1 != 0) + delta * sx;
        pen += raw;
        baseline += g.advance;
    }
    baseline
}
