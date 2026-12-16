//! java.text.ChoiceFormat shares the pattern engine with MessageFormat.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;
const PROGRAM: u32 = 1;
const LONG_BUFFER: &str =
    "(JLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";
const DOUBLE_BUFFER: &str =
    "(DLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Apply,
    Pattern,
    Render(bool),
    Parse,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ChoiceFormat, "<init>" | "applyPattern", "(Ljava/lang/String;)V") => Self::Apply,
        (ChoiceFormat, "toPattern", STRING) => Self::Pattern,
        (ChoiceFormat, "format", LONG_BUFFER | DOUBLE_BUFFER) => Self::Render(descriptor==LONG_BUFFER),
        (ChoiceFormat, "parse", "(Ljava/lang/String;Ljava/text/ParsePosition;)Ljava/lang/Number;") => Self::Parse,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let chars = linker.classes.load("[C")?;
        let string = linker.runtime_string();
        if matches!(self, Self::Apply) {
            nonnull(1, linker, code);
            code.extend(standard::text(1, string, chars));
            code.extend([
                W::I32Const(i32::from(linker.classes.target_release())),
                W::Call(linker.import(Import::ChoiceCompile)),
                W::LocalSet(3),
                W::LocalTee(2),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(3),
                cast(chars),
                W::StructNew(string),
                W::LocalSet(3),
            ]);
            throw_message(
                Builtin::IllegalArgumentException,
                W::LocalGet(3),
                linker,
                code,
            );
            code.push(W::End);
            put(class, 0, PROGRAM, W::LocalGet(2), code);
            return Ok(vec![EXTERN, PAYLOAD]);
        }
        if matches!(self, Self::Parse) {
            nonnull(1, linker, code);
            nonnull(2, linker, code);
            let position = linker.classes.load_builtin(ParsePosition.builtin());
            read(class, 0, PROGRAM, code);
            code.push(W::RefAsNonNull);
            code.extend(standard::text(1, string, chars));
            read(position, 2, 0, code);
            code.extend([
                W::Call(linker.import(Import::ChoiceParse)),
                W::LocalSet(3),
                W::StructNew(linker.builtin_instance(Builtin::Wrapper(Primitive::Double))),
                W::LocalSet(4),
            ]);
            read(position, 2, 0, code);
            code.extend([W::LocalGet(3), W::I32Eq, W::If(BlockType::Empty)]);
            put(position, 2, 1, W::LocalGet(3), code);
            code.push(W::Else);
            put(position, 2, 0, W::LocalGet(3), code);
            code.extend([W::End, W::LocalGet(4)]);
            return Ok(vec![ValType::I32, PAYLOAD]);
        }
        read(class, 0, PROGRAM, code);
        code.extend([W::RefAsNonNull, W::I32Const(0), W::ArrayNewDefault(chars)]);
        if let Self::Render(long) = self {
            code.push(W::LocalGet(1));
            if long {
                code.push(W::F64ConvertI64S);
            }
            code.extend([
                W::Call(linker.import(Import::ChoiceRender)),
                W::LocalTee(4),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            ));
            code.push(W::End);
            nonnull(2, linker, code);
            code.extend([
                W::LocalGet(2),
                W::LocalGet(4),
                W::Call(virtual_call(
                    Builtin::StringBuffer,
                    "append",
                    "([C)Ljava/lang/StringBuffer;",
                    linker,
                )?),
            ]);
            Ok(vec![PAYLOAD])
        } else {
            code.extend([
                W::Call(linker.import(Import::ChoicePattern)),
                cast(chars),
                W::StructNew(string),
            ]);
            Ok(Vec::new())
        }
    }
}
