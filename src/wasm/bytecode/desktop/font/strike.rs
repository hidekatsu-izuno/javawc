//! Physical glyph measurements on the built-in horizontal glyph vector.
use super::*;
use crate::wasm::bytecode::link::NULL_REF;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    metrics: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let info = linker.import(Import::GlyphInfo);
    code.push(W::LocalGet(1));
    handle(class, 2, code);
    code.extend([
        W::I32Const(0),
        W::I32Const(0),
        W::Call(info),
        W::I32GeU,
        W::If(BlockType::Empty),
        literal("ix = ", linker),
        W::LocalGet(1),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(2),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IndexOutOfBoundsException),
        W::LocalGet(2),
        code,
    );
    code.push(W::End);
    if metrics {
        let font = linker.classes.load_builtin(Builtin::Desktop(Font));
        let context = linker
            .classes
            .load_builtin(Builtin::Desktop(FontRenderContext));
        field(class, 0, 0, code);
        code.extend([W::LocalSet(2), W::I32Const(1)]);
        field(font, 3, 2, code);
        code.push(W::RefAsNonNull);
        handle(class, 2, code);
        code.push(W::LocalGet(1));
        field(font, 2, 2, code);
        field(class, 1, 0, code);
        code.push(W::LocalSet(2));
        field(context, 1, 2, code);
        code.extend([
            W::Call(linker.import(Import::GlyphStrikeMetrics)),
            W::I32Const(0),
            W::StructNew(linker.builtin_instance(Builtin::Desktop(GlyphMetrics))),
        ]);
    } else {
        // StandardGlyphVector returns no justification data after checking ix.
        code.push(W::RefNull(NULL_REF));
    }
    Ok(vec![PAYLOAD])
}
