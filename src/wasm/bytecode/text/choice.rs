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
    Arrays,
    Get(bool),
    Equal,
    Hash,
    Step(Option<bool>),
    Pattern,
    Render(bool),
    Parse,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ChoiceFormat, "<init>" | "setChoices", "([D[Ljava/lang/String;)V") => Self::Arrays,
        (ChoiceFormat, "getLimits", "()[D") => Self::Get(true),
        (ChoiceFormat, "getFormats", "()[Ljava/lang/Object;") => Self::Get(false),
        (ChoiceFormat, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (ChoiceFormat, "hashCode", "()I") => Self::Hash,
        (ChoiceFormat, "nextDouble" | "previousDouble", "(D)D") => Self::Step(Some(name=="nextDouble")),
        (ChoiceFormat, "nextDouble", "(DZ)D") => Self::Step(None),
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
        if let Self::Step(up) = self {
            use crate::wasm::bytecode::{instant::static_call, language::Class as Language};
            let math = Builtin::Language(Language::Math);
            if up.is_none() {
                code.extend([W::LocalGet(1), W::If(BlockType::Result(ValType::F64))]);
            }
            if up != Some(false) {
                code.extend([
                    W::LocalGet(0),
                    W::Call(static_call(class, math, "nextUp", "(D)D", linker)?),
                ]);
            }
            if up.is_none() {
                code.push(W::Else);
            }
            if up != Some(true) {
                code.extend([
                    W::LocalGet(0),
                    W::Call(static_call(class, math, "nextDown", "(D)D", linker)?),
                ]);
            }
            if up.is_none() {
                code.push(W::End);
            }
            return Ok(vec![]);
        }
        if matches!(self, Self::Arrays) {
            nonnull(1, linker, code);
            nonnull(2, linker, code);
            let limits = linker.classes.load("[D")?;
            let labels = linker.classes.load("[Ljava/lang/String;")?;
            code.extend([
                W::LocalGet(1),
                cast(limits),
                W::ArrayLen,
                W::LocalGet(2),
                cast(labels),
                W::ArrayLen,
                W::I32Ne,
                W::If(BlockType::Empty),
            ]);
            throw_message(
                Builtin::IllegalArgumentException,
                W::Call(concat::word(
                    "Input arrays must be of the same length.",
                    linker,
                )),
                linker,
                code,
            );
            code.extend([
                W::End,
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                cast(limits),
                W::LocalGet(2),
                cast(labels),
                W::I32Const(i32::from(linker.classes.target_release())),
                W::Call(linker.import(Import::ChoiceFromArrays)),
                write(class, PROGRAM),
            ]);
            return Ok(vec![]);
        }
        if let Self::Get(limits) = self {
            let ty = linker
                .classes
                .load(if limits { "[D" } else { "[Ljava/lang/String;" })?;
            read(class, 0, PROGRAM, code);
            code.extend([
                W::LocalTee(1),
                W::RefAsNonNull,
                W::Call(linker.import(Import::ChoiceCount)),
                W::LocalTee(2),
                W::ArrayNewDefault(ty),
                W::LocalSet(3),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(3),
                cast(ty),
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Sub,
                W::LocalTee(2),
                W::LocalGet(1),
                W::RefAsNonNull,
                W::LocalGet(2),
            ]);
            if limits {
                code.push(W::Call(linker.import(Import::ChoiceLimit)));
            } else {
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::ChoiceLabel)),
                    cast(chars),
                    W::StructNew(string),
                ]);
            }
            code.extend([W::ArraySet(ty), W::Br(0), W::End, W::End, W::LocalGet(3)]);
            return Ok(vec![EXTERN, ValType::I32, PAYLOAD]);
        }
        if matches!(self, Self::Hash | Self::Equal) {
            if matches!(self, Self::Equal) {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                read(class, 1, PROGRAM, code);
                code.push(W::RefAsNonNull);
            }
            read(class, 0, PROGRAM, code);
            code.push(W::RefAsNonNull);
            if matches!(self, Self::Equal) {
                code.extend([
                    W::Call(linker.import(Import::ChoiceEqual)),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            } else {
                code.push(W::Call(linker.import(Import::ChoiceHash)));
            }
            return Ok(vec![]);
        }
        if matches!(self, Self::Apply) {
            nonnull(1, linker, code);
            code.extend(standard::text(1, string, chars));
            code.extend([
                W::I32Const(i32::from(linker.classes.target_release())),
                W::Call(linker.import(Import::ChoiceCompileChecked)),
                W::LocalSet(4),
                W::LocalSet(3),
                W::LocalTee(2),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            if linker.classes.target_release() == 8 {
                // Java 8 discards both the numeric cause and the pattern diagnostic.
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
            } else {
                code.extend([
                    W::LocalGet(3),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalSet(3),
                    W::LocalGet(4),
                    W::If(BlockType::Empty),
                ]);
                throw_message(Builtin::NumberFormatException, W::LocalGet(3), linker, code);
                code.push(W::End);
                throw_message(
                    Builtin::IllegalArgumentException,
                    W::LocalGet(3),
                    linker,
                    code,
                );
            }
            code.push(W::End);
            put(class, 0, PROGRAM, W::LocalGet(2), code);
            return Ok(vec![EXTERN, PAYLOAD, ValType::I32]);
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
