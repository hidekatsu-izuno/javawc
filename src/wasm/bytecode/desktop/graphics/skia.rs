//! Rasterize paths outside the WasmGC heap. Apply the existing color-model,
//! clipping and source-over rules to horizontal runs of constant coverage.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        documents::{cast, field, nonnull, throw},
        standard,
    },
};
use wasm_encoder::RefType;

pub(super) fn font<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    get(class, FONT, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        literal("Dialog", linker),
        W::I32Const(0),
        W::F32Const(12f32.into()),
        literal("Dialog", linker),
    ]);
    code.extend(standard::backing(
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    code.extend([
        W::I32Const(0),
        W::Call(linker.import(Import::FontOpen)),
        W::StructNew(linker.builtin_instance(Builtin::Desktop(Font))),
        W::StructSet {
            struct_type_index: class,
            field_index: FONT,
        },
        W::End,
    ]);
    get(class, FONT, code);
    Ok(())
}

pub(super) fn draw<R: Read + Seek>(
    class: u32,
    method: Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let blit = matches!(method, Method::Blit(_));
    let target = match method {
        Method::Path(_) => 2,
        Method::Curve(_) | Method::Blit(true) => 7,
        Method::Blit(false)
        | Method::Oval(_)
        | Method::Fill(_)
        | Method::Line
        | Method::Outline => 5,
        _ => 4,
    };
    let face = target + 1;
    let mask = target + 2;
    let [rgb, start, x, y, len, alpha] = [3, 4, 5, 6, 7, 8].map(|o| target + o);
    let image = linker.classes.load_builtin(Builtin::Desktop(BufferedImage));
    let draw = static_call(
        class,
        image::GRAPHICS_OPERATIONS,
        image::DRAW_RECTANGLE,
        image::RECTANGLE_ARGS,
        linker,
    )?;
    let color = virtual_call(color::CLASS, "getRGB", "()I", linker)?;
    get(class, TARGET, code);
    code.extend([W::LocalTee(target), W::RefIsNull, W::If(BlockType::Empty)]);
    if blit {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    field(image, 0, target, code);
    field(image, 1, target, code);
    get(class, RASTER_TRANSFORM, code);
    get(class, OPTIONS, code);
    match method {
        Method::Path(fill) => {
            nonnull(1, linker, code);
            let path = linker.classes.load_builtin(Builtin::Desktop(ClipShape));
            let rect = linker.classes.load_builtin(rectangle::OWNER);
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(rect)),
                W::If(BlockType::Empty),
            ]);

            code.push(W::LocalGet(0));
            for i in 0..4 {
                rectangle::get(rect, 1, i, code)
            }
            code.extend([
                W::Call(virtual_call(
                    GRAPHICS,
                    if fill { "fillRect" } else { "drawRect" },
                    "(IIII)V",
                    linker,
                )?),
                W::Return,
                W::End,
            ]);
            clip::path_handle(path, linker, code)?;
            get(class, TRANSLATE_X, code);
            get(class, TRANSLATE_Y, code);
            code.extend([
                W::I32Const(i32::from(fill)),
                W::Call(linker.import(Import::GraphicsPath)),
            ]);
        }
        Method::Blit(scale) => {
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
            ]);
            // Loading the type for a test must not mark it allocated. Keep
            // URL decoding unreachable in programs that only draw rasters.
            use crate::wasm::bytecode::renderable::{Class as Renderable, url_image};
            let volatile = linker.classes.load_builtin(Builtin::Desktop(VolatileImage));
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(volatile)),
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::Desktop(VolatileImage), "getSnapshot", "()Ljava/awt/image/BufferedImage;", linker)?),
                W::LocalSet(1),
                W::End,
            ]);
            let toolkit = linker
                .classes
                .load_builtin(Builtin::Renderable(Renderable::ToolkitImage));
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(toolkit)),
                W::If(BlockType::Empty),
            ]);
            code.push(W::LocalGet(1));
            code.extend([
                W::Call(virtual_call(
                    Builtin::Renderable(Renderable::ToolkitImage),
                    "decode",
                    url_image::DECODE,
                    linker,
                )?),
                W::LocalSet(1),
                W::End,
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(image)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            get(class, RASTER_TRANSFORM, code);
            code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
            shared_blit(class, image, target, scale, draw, linker, code)?;
            code.push(W::End);
            code.extend([W::LocalGet(1), W::I32Const(0), W::I32Const(0)]);
            field(image, 0, 1, code);
            field(image, 1, 1, code);
            code.extend([
                W::RefNull(super::super::super::link::NULL_REF),
                W::I32Const(0),
            ]);
            field(image, 0, 1, code);
            code.extend([
                W::Call(virtual_call(
                    Builtin::Desktop(BufferedImage),
                    "getRGB",
                    "(IIII[III)[I",
                    linker,
                )?),
                cast(linker.classes.load("[I")?),
            ]);
            field(image, 0, 1, code);
            field(image, 1, 1, code);
            for (local, t) in [(2, TRANSLATE_X), (3, TRANSLATE_Y)] {
                code.push(W::LocalGet(local));
                get(class, t, code);
                code.push(W::I32Add);
            }
            if scale {
                code.extend([W::LocalGet(4), W::LocalGet(5)]);
            } else {
                field(image, 0, 1, code);
                field(image, 1, 1, code);
            }
            code.push(W::Call(linker.import(Import::GraphicsImage)));
        }
        Method::Polygon(kind) => {
            let ints = linker.classes.load("[I")?;
            code.extend([
                W::LocalGet(3),
                W::I32Const(0),
                W::I32LeS,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
                W::I32Const(kind),
            ]);
            for i in 1..=2 {
                nonnull(i, linker, code);
                code.extend([
                    W::LocalGet(i),
                    cast(ints),
                    W::ArrayLen,
                    W::LocalGet(3),
                    W::I32LtU,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
                code.extend([W::End, W::LocalGet(i), cast(ints)]);
            }
            code.push(W::LocalGet(3));
            get(class, TRANSLATE_X, code);
            get(class, TRANSLATE_Y, code);
            code.push(W::Call(linker.import(Import::GraphicsPolygon)));
        }
        Method::Curve(op) => {
            code.push(W::I32Const(op));
            for (local, t) in [(1, TRANSLATE_X), (2, TRANSLATE_Y)] {
                code.push(W::LocalGet(local));
                get(class, t, code);
                code.push(W::I32Add);
            }
            code.extend([
                W::LocalGet(3),
                W::LocalGet(4),
                W::LocalGet(5),
                W::LocalGet(6),
                W::Call(linker.import(Import::GraphicsCurve)),
            ]);
        }
        Method::Fill(_) | Method::Line | Method::Outline => {
            code.push(W::I32Const(match method {
                Method::Fill(_) => 0,
                Method::Line => 1,
                _ => 2,
            }));
            for i in 1..=4 {
                code.push(W::LocalGet(i));
                if i <= 2 || matches!(method, Method::Line) {
                    get(class, if i % 2 == 1 { TRANSLATE_X } else { TRANSLATE_Y }, code);
                    code.push(W::I32Add);
                }
            }
            code.push(W::Call(linker.import(Import::GraphicsShape)));
        }
        Method::Oval(fill) => {
            code.push(W::I32Const(if fill { 3 } else { 4 }));
            for (local, t) in [(1, TRANSLATE_X), (2, TRANSLATE_Y)] {
                code.push(W::LocalGet(local));
                get(class, t, code);
                code.push(W::I32Add);
            }
            code.extend([
                W::LocalGet(3),
                W::LocalGet(4),
                W::Call(linker.import(Import::GraphicsShape)),
            ]);
        }
        Method::Text(vector, integer) => {
            nonnull(1, linker, code);
            let run = linker.classes.load_builtin(Builtin::Desktop(GlyphRun));
            if vector {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(run)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::UnsupportedOperationException, linker, code);
                code.push(W::End);
                field(run, 0, 1, code);
            } else {
                font(class, linker, code)?;
            }
            code.push(W::LocalSet(face));
            let ty = linker.classes.load_builtin(Builtin::Desktop(Font));
            field(ty, 3, face, code);
            code.extend([W::LocalTee(mask), W::RefIsNull, W::If(BlockType::Empty)]);
            throw(Builtin::Desktop(AwtError), linker, code);
            code.extend([W::End, W::LocalGet(mask), W::RefAsNonNull]);
            field(ty, 2, face, code);
            if vector {
                field(run, 2, 1, code);
                code.push(W::RefNull(RefType::ARRAYREF.heap_type));
            } else {
                code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                code.extend(standard::text(
                    1,
                    linker.runtime_string(),
                    linker.classes.load("[C")?,
                ));
            }
            for (local, t) in [(2, TRANSLATE_X), (3, TRANSLATE_Y)] {
                code.push(W::LocalGet(local));
                if integer {
                    code.push(W::F32ConvertI32S);
                }
                get(class, t, code);
                code.extend([W::F32ConvertI32S, W::F32Add]);
            }
            code.push(W::Call(linker.import(Import::GraphicsGlyphs)));
        }
        _ => unreachable!(),
    }
    code.extend([W::LocalTee(mask), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::OutOfMemoryError, linker, code);
    code.push(W::End);
    if blit {
        code.extend([W::I32Const(255), W::LocalSet(alpha)]);
    } else {
        if matches!(method, Method::Fill(true)) {
            get(class, BACKGROUND, code);
            code.extend([
                W::LocalTee(face),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            get(class, FOREGROUND, code);
            code.extend([W::Else, W::LocalGet(face), W::End]);
        } else {
            get(class, FOREGROUND, code);
        }
        code.extend([W::Call(color), W::LocalSet(rgb)]);
    }
    let patterned = !blit && !matches!(method, Method::Fill(true));
    let paint = patterned
        .then(|| pattern::Pattern::begin(class, method, target, linker, code))
        .transpose()?;
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(mask),
        W::RefAsNonNull,
        W::LocalGet(start),
        W::Call(linker.import(if blit {
            Import::GraphicsImageSpan
        } else {
            Import::GraphicsSpan
        })),
        W::LocalSet(start),
        W::LocalSet(if blit { rgb } else { alpha }),
        W::LocalSet(len),
        W::LocalSet(y),
        W::LocalSet(x),
        W::LocalGet(len),
        W::If(BlockType::Empty),
    ]);
    if let Some(paint) = &paint {
        paint.begin_span(x, y, len, rgb, linker, code)?;
    }
    code.extend([
        W::LocalGet(target),
        W::LocalGet(x),
        W::LocalGet(y),
        W::LocalGet(len),
        W::I32Const(1),
        W::LocalGet(rgb),
        W::I32Const(0xffffff),
        W::I32And,
        W::LocalGet(rgb),
        W::I32Const(24),
        W::I32ShrU,
        W::LocalGet(alpha),
        W::I32Mul,
        W::I32Const(127),
        W::I32Add,
        W::I32Const(255),
        W::I32DivU,
        W::I32Const(24),
        W::I32Shl,
        W::I32Or,
        W::I32Const(if blit { image::BLIT } else { i32::from(matches!(method, Method::Fill(true))) }),
    ]);
    get(class, CLIP, code);
    code.push(W::Call(draw));
    if let Some(paint) = &paint {
        paint.end_span(x, code);
    }
    code.extend([W::Br(1), W::End, W::End]);
    if let Some(paint) = paint {
        paint.dispose(linker, code)?;
    }
    if blit {
        code.push(W::I32Const(1));
    }
    let mut locals = vec![PAYLOAD, PAYLOAD, ValType::Ref(RefType::EXTERNREF)];
    locals.extend([ValType::I32; 6]);
    if patterned {
        locals.extend(pattern::Pattern::LOCALS);
    }
    Ok(locals)
}

// Java2D's unscaled loops observe writes to the same backing array. For
// packed ARGB the source is read per pixel. Opaque copies read a row at a
// time, whereas byte ABGR uses a separate conversion buffer.
fn shared_blit<R: Read + Seek>(
    class: u32,
    image: u32,
    target: u32,
    scaled: bool,
    draw: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let row = target + 1;
    let [kind, live, x, y, width, height] = [3, 4, 5, 6, 7, 8].map(|i| target + i);
    let src = Builtin::Desktop(BufferedImage);
    let ints = linker.classes.load("[I")?;
    let pixel = virtual_call(src, "getRGB", "(II)I", linker)?;
    let read = virtual_call(src, "getRGB", "(IIII[III)[I", linker)?;
    field(image, 3, 1, code);
    field(image, 3, target, code);
    code.push(W::RefEq);
    if scaled {
        for (i, local) in [(0, 4), (1, 5)] {
            field(image, i, 1, code);
            code.extend([W::LocalGet(local), W::I32Eq, W::I32And]);
        }
    }
    field(image, 2, 1, code);
    code.extend([
        W::LocalTee(kind),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(5),
        W::I32LtU,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(kind),
        W::I32Const(2),
        W::I32Sub,
        W::I32Const(2),
        W::I32LtU,
        W::LocalSet(live),
    ]);
    field(image, 0, 1, code);
    code.push(W::LocalSet(width));
    field(image, 1, 1, code);
    code.extend([
        W::LocalSet(height),
        W::Loop(BlockType::Empty),
        W::LocalGet(live),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(y),
        W::LocalGet(width),
        W::I32Const(1),
        W::LocalGet(row),
        W::I32Const(0),
        W::LocalGet(width),
        W::Call(read),
        W::LocalSet(row),
        W::End,
        W::I32Const(0),
        W::LocalSet(x),
        W::Loop(BlockType::Empty),
        W::LocalGet(target),
    ]);
    for (axis, offset, translation) in [(2, x, TRANSLATE_X), (3, y, TRANSLATE_Y)] {
        get(class, translation, code);
        code.extend([W::LocalGet(axis), W::I32Add, W::LocalGet(offset), W::I32Add]);
    }
    code.extend([
        W::I32Const(1),
        W::I32Const(1),
        W::LocalGet(live),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(1),
        W::LocalGet(x),
        W::LocalGet(y),
        W::Call(pixel),
        W::Else,
        W::LocalGet(row),
        cast(ints),
        W::LocalGet(x),
        W::ArrayGet(ints),
        W::End,
        W::I32Const(0),
    ]);
    get(class, CLIP, code);
    code.push(W::Call(draw));
    for (offset, limit) in [(x, width), (y, height)] {
        code.extend([
            W::LocalGet(offset),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(offset),
            W::LocalGet(limit),
            W::I32LtS,
            W::BrIf(0),
            W::End,
        ]);
    }
    code.extend([W::I32Const(1), W::Return, W::End]);
    Ok(())
}
