//! Normalizer uses the host ICU data, keeping Java's UTF-16 representation.
use super::*;

pub(super) fn normalize<R: Read + Seek>(
    test: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_to_string()?),
        W::LocalSet(0),
    ]);
    nonnull(1, linker, code);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(standard::text(0, string, chars));
    read(
        linker.classes.load_builtin(NormalizerForm.builtin()),
        1,
        1,
        code,
    );
    code.extend([
        W::I32Const(i32::from(test)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::NormalizeString)),
    ]);
    if test {
        code.push(W::RefIsNull);
        return Ok(vec![]);
    }
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::LocalGet(2),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn annotation_text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read(class, 0, 0, code);
    code.extend([
        W::LocalSet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", STRING, linker)?),
        W::Call(concat::word("[value=", linker)),
    ]);
    concat::object_string(1, linker, code)?;
    code.extend([
        W::Call(concat::word("]", linker)),
        W::Call(linker.concatenate_strings(4)),
    ]);
    Ok(vec![PAYLOAD])
}
