//! Immutable results for TextLayout. Level indices address UTF-16 units.
use super::*;

struct Layout {
    base: u8,
    levels: Vec<u8>,
    metrics: [f32; 8],
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::FontLineMetrics.name(),
        |mut c: Caller<'_, T>, h: Handle, size: f32| {
            let face = get::<Arc<Face>, _>(&c, &h)?;
            let [ascent, descent, leading] = face.line_metrics(size);
            let [strike, strike_size, underline, underline_size] = face.decorations(size);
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
                    base: 0,
                    levels: Vec::new(),
                    metrics,
                },
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextLayout.name(),
        |mut c: Caller<'_, T>, h: Handle, text: GuestArray, size: f32, fractional: i32| {
            let text = super::super::http::units(&mut c, &text)?;
            let face = get::<Arc<Face>, _>(&c, &h)?;
            let (glyphs, base, levels) = face.layout(&text, size);
            let advance = glyphs
                .iter()
                .map(|g| {
                    if fractional == 0 {
                        g.advance.round()
                    } else {
                        g.advance
                    }
                })
                .sum();
            let [ascent, descent, leading] = face.line_metrics(size);
            ExternRef::new(
                &mut c,
                Layout {
                    base,
                    levels,
                    metrics: [advance, ascent, descent, leading, 0., 0., 0., 0.],
                },
            )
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
            Ok(l.metrics[index as usize])
        },
    )?;
    Ok(())
}
