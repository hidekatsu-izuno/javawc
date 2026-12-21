//! Headless font handles and shaped runs owned by the Java objects.
mod affine;
mod gradient;
mod path2d;
mod blit;
mod clip;
mod drawing;
mod engine;
mod hints;
pub(super) use hints::{HintKeys, link_hints};
mod layout;
mod raster;

use super::http::{GuestArray, char_array, string};
use engine::{Face, Glyph};
use javawc::wasm::archive_runtime::{self as abi, Import};
use std::sync::{Arc, OnceLock};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, error::Context};

use crate::runtime_cli::archive::Handle;

fn get<'a, V: 'static, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a V> {
    crate::runtime_cli::archive::host_ref(caller, &handle, "invalid font handle")
}

// Resolve logical names without passing application strings to the filesystem.
fn logical(name: &str, style: i32) -> Option<Arc<Face>> {
    static FACES: [OnceLock<Option<Arc<Face>>>; 12] = [const { OnceLock::new() }; 12];
    let family = match name.to_ascii_lowercase().as_str() {
        "serif" | "dejavu serif" => 1,
        "monospaced" | "dialoginput" | "dejavu sans mono" => 2,
        _ => 0,
    };
    let style = style as usize & 3;
    FACES[family * 4 + style]
        .get_or_init(|| {
            let base = ["DejaVuSans", "DejaVuSerif", "DejaVuSansMono"][family];
            let suffix = if family == 1 {
                ["", "-Bold", "-Italic", "-BoldItalic"]
            } else {
                ["", "-Bold", "-Oblique", "-BoldOblique"]
            };
            [style, style & 1, 0].into_iter().find_map(|s| {
                let path = format!("/usr/share/fonts/truetype/dejavu/{base}{}.ttf", suffix[s]);
                Face::new(std::fs::read(path).ok()?).map(Arc::new)
            })
        })
        .clone()
}

fn unshaped(face: &Face, text: &[u16], size: f32) -> Vec<Glyph> {
    let mut x = 0.;
    let mut result = Vec::with_capacity(text.len());
    for ch in char::decode_utf16(text.iter().copied()) {
        let ch = ch.unwrap_or(char::REPLACEMENT_CHARACTER);
        let id = face.glyph(ch as u32);
        let advance = face.advance(id, size);
        result.push(Glyph {
            id: id as i32,
            cluster: result.len() as i32,
            x,
            y: 0.,
            advance,
        });
        x += advance;
        if ch.len_utf16() == 2 {
            result.push(Glyph {
                id: 0xffff,
                cluster: result.len() as i32,
                x,
                y: 0.,
                advance: 0.,
            });
        }
    }
    result
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    layout::link(linker)?;
    raster::link(linker)?;
    affine::link(linker)?;
    path2d::link(linker)?;
    gradient::link(linker)?;
    blit::link(linker)?;
    clip::link(linker)?;
    linker.func_wrap(
        abi::MODULE,
        Import::FontOpen.name(),
        |mut c: Caller<'_, T>, name: GuestArray, style: i32| {
            let name = string(&mut c, &name)?;
            logical(&name, style)
                .map(|f| ExternRef::new(&mut c, f))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FontLoad.name(),
        |mut c: Caller<'_, T>, input: Handle, format: i32| {
            let bytes = super::structured::take_bytes(&c, &input)?;
            Face::new_with_format(bytes, format)
                .map(|f| ExternRef::new(&mut c, Arc::new(f)))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FontName.name(),
        |mut c: Caller<'_, T>, h: Handle, template: GuestArray| {
            let name = get::<Arc<Face>, _>(&c, &h)?.name();
            char_array(&mut c, &template, name.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FontGlyph.name(),
        |c: Caller<'_, T>, h: Handle, cp: i32| -> Result<i32> {
            let face = get::<Arc<Face>, _>(&c, &h)?;
            Ok(if cp < 0 {
                face.count()
            } else {
                face.glyph(cp as u32) as i32
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FontShape.name(),
        |mut c: Caller<'_, T>,
         h: Handle,
         text: GuestArray,
         start: i32,
         len: i32,
         size: f32,
         mode: i32,
         fractional: i32| {
            let text = super::char_range(&mut c, &text, start, len)?;
            let face = get::<Arc<Face>, _>(&c, &h)?;
            let mut run = if mode < 0 {
                unshaped(face, &text, size)
            } else if mode & 16 != 0 {
                face.shape_legacy(&text, size, mode & 1 != 0)
            } else {
                face.shape(&text, size, mode & 1 != 0, mode & 32 != 0)
            };
            let mut end = 0.;
            let mut adjustment = 0.;
            for g in &mut run {
                if fractional == 0 {
                    g.x += adjustment;
                    adjustment += g.advance.round() - g.advance;
                    g.advance = g.advance.round();
                }
                end += g.advance;
            }
            let run = (run, end);
            ExternRef::new(&mut c, run)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GlyphInfo.name(),
        |c: Caller<'_, T>, h: Handle, index: i32, kind: i32| -> Result<i32> {
            let (run, _) = get::<(Vec<Glyph>, f32), _>(&c, &h)?;
            if kind == 0 {
                return Ok(run.len() as i32);
            }
            let g = run.get(index as usize).context("glyph index")?;
            Ok(if kind == 1 { g.id } else { g.cluster })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GlyphStrikeMetrics.name(),
        |c: Caller<'_, T>, face: Handle, handle: Handle, index: i32, size: f32, fractional: i32| {
            let face = get::<Arc<Face>, _>(&c, &face)?;
            let (run, _) = get::<(Vec<Glyph>, f32), _>(&c, &handle)?;
            let glyph = run.get(index as usize).context("glyph index")?;
            let mut metrics = face.strike_metrics(glyph.id as u32, size, fractional != 0);
            if metrics.4 == 0.0 && metrics.5 == 0.0 {
                // Empty visual bounds are at the origin of the vector.
                metrics.2 = 0.0 - glyph.x;
                metrics.3 = 0.0 - glyph.y;
            }
            Ok::<_, wasmtime::Error>(metrics)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::GlyphPosition.name(),
        |c: Caller<'_, T>, h: Handle, index: i32| -> Result<(f32, f32)> {
            let (run, end) = get::<(Vec<Glyph>, f32), _>(&c, &h)?;
            Ok(if let Some(g) = run.get(index as usize) {
                (g.x, g.y)
            } else {
                (*end, 0.)
            })
        },
    )?;
    Ok(())
}
