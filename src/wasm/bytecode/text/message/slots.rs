//! Keep formatter identity in guest memory. A null value in the first half
//! uses the compiled pattern unless the corresponding setter flag is present.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Get(bool),
    One(bool),
    Many(bool),
}

pub(in crate::wasm::bytecode::text) fn marker(
    array: u32,
    table: u32,
    step: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(table),
        cast(array),
        W::LocalGet(step),
        W::LocalGet(table),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32ShrU,
        W::I32Add,
        W::ArrayGet(array),
    ]);
}

impl Method {
    pub(in crate::wasm::bytecode::text) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (first, by_argument) = match self {
            Self::Get(by) => (1, by),
            Self::One(by) => (3, by),
            Self::Many(by) => (2, by),
        };
        let [
            table,
            output,
            value,
            handle,
            steps,
            count,
            nargs,
            step,
            ordinal,
            index,
            key,
            locale,
            kind,
            compiled,
            raw,
        ] = std::array::from_fn(|i| first + i as u32);
        let objects = linker.classes.load("[Ljava/lang/Object;")?;
        let array = linker.classes.reference_array().unwrap();
        read(class, 0, PROGRAM, code);
        code.extend([
            W::LocalTee(handle),
            W::RefAsNonNull,
            W::Call(linker.import(Import::MessageCounts)),
            W::LocalSet(key),
            W::LocalSet(nargs),
            W::LocalSet(count),
            W::LocalSet(steps),
        ]);
        if matches!(self, Self::One(false)) {
            code.extend([
                W::LocalGet(1),
                W::LocalGet(key),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            ));
            code.push(W::End);
        }
        if matches!(self, Self::Many(_)) {
            nonnull(1, linker, code);
        }
        read(class, 0, TABLE, code);
        code.extend([
            W::LocalTee(table),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(steps),
            W::I32Const(2),
            W::I32Mul,
            W::ArrayNewDefault(objects),
            W::LocalSet(table),
        ]);
        put(class, 0, TABLE, W::LocalGet(table), code);
        code.push(W::End);
        if matches!(self, Self::Get(_)) {
            let formats = linker.classes.load("[Ljava/text/Format;")?;
            code.extend([
                W::LocalGet(if by_argument { nargs } else { count }),
                W::ArrayNewDefault(formats),
                W::LocalSet(output),
            ]);
            read(class, 0, PATTERN_LOCALE, code);
            code.push(W::LocalSet(locale));
        }
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(step),
            W::LocalGet(steps),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(handle),
            W::RefAsNonNull,
            W::LocalGet(step),
            W::Call(linker.import(Import::MessageSlot)),
            W::LocalTee(index),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
            W::LocalGet(if by_argument { index } else { ordinal }),
            W::LocalSet(key),
        ]);
        if matches!(self, Self::Get(_)) {
            code.extend([
                W::LocalGet(table),
                cast(array),
                W::LocalGet(step),
                W::ArrayGet(array),
                W::LocalTee(value),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            marker(array, table, step, code);
            code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
            let chars = linker.classes.load("[C")?;
            let loc = linker
                .classes
                .load_builtin(Builtin::Collections(Collection::Locale));
            code.extend([
                W::LocalGet(handle),
                W::RefAsNonNull,
                W::LocalGet(step),
                W::I32Const(0),
                W::ArrayNewDefault(chars),
                W::LocalGet(locale),
                W::RefCastNullable(HeapType::Concrete(loc)),
                W::I32Const(i32::from(linker.classes.target_release())),
                W::Call(linker.import(Import::MessageDefault)),
                W::LocalSet(raw),
                W::LocalSet(compiled),
                W::LocalSet(kind),
                W::LocalGet(compiled),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            code.extend([
                W::LocalGet(kind),
                W::I32Const(3),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalGet(compiled),
                W::StructNew(linker.builtin_instance(ChoiceFormat.builtin())),
                W::LocalSet(value),
                W::Else,
            ]);
            let compact = linker.classes.target_release() >= 25;
            if compact {
                for (tag, ty) in [(4, ListFormat), (5, ClassicFormat)] {
                    code.extend([
                        W::LocalGet(kind),
                        W::I32Const(tag),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::LocalGet(compiled),
                        W::LocalGet(locale),
                        W::LocalGet(locale),
                        W::RefNull(NULL_REF),
                        W::StructNew(linker.builtin_instance(MessageFormat.builtin())),
                        W::LocalGet(compiled),
                        W::StructNew(linker.builtin_instance(ty.builtin())),
                        W::LocalSet(value),
                        W::Else,
                    ]);
                }
                code.extend([
                    W::LocalGet(kind),
                    W::I32Const(2),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                new_number(
                    CompactNumberFormat,
                    kind,
                    compiled,
                    locale,
                    value,
                    linker,
                    code,
                );
                code.push(W::Else);
            }
            new_number(DecimalFormat, kind, compiled, locale, value, linker, code);
            if compact {
                code.extend([W::End, W::End, W::End]);
            }
            code.push(W::End);
            let date = linker.builtin_instance(SimpleDateFormat.builtin());
            use crate::wasm::bytecode::{calendar, instant::static_call, legacy_time_zone};
            let factory = static_call(
                class,
                Builtin::Calendar(calendar::Class::Calendar),
                "getInstance",
                "(Ljava/util/TimeZone;Ljava/util/Locale;)Ljava/util/Calendar;",
                linker,
            )?;
            let zone = linker.builtin_instance(legacy_time_zone::Class::Info.builtin());
            code.extend([
                W::Else,
                W::LocalGet(raw),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(handle),
                W::RefAsNonNull,
                W::LocalGet(step),
                W::LocalGet(raw),
                cast(chars),
                W::Call(linker.import(Import::MessageDateState)),
                W::LocalSet(compiled),
                cast(chars),
                W::StructNew(linker.runtime_string()),
                W::LocalGet(compiled),
                W::StructNew(zone),
                W::LocalSet(value),
                W::LocalSet(compiled),
                W::LocalGet(value),
                W::LocalGet(locale),
                W::Call(factory),
            ]);
            date_format::defaults(class, Some(locale), true, linker, code)?;
            code.extend([
                W::LocalGet(compiled),
                W::LocalGet(raw),
                cast(chars),
                W::StructNew(linker.runtime_string()),
                W::I64Const(0),
                W::I32Const(i32::MIN),
            ]);
            date_format::defaults(class, Some(locale), false, linker, code)?;
            code.extend([
                W::LocalGet(locale),
                W::StructNew(date),
                W::LocalSet(value),
                W::End,
                W::End,
                W::LocalGet(table),
                cast(array),
                W::LocalGet(step),
                W::LocalGet(value),
                W::ArraySet(array),
                W::End,
                W::End,
                W::LocalGet(output),
                cast(array),
                W::LocalGet(key),
                W::LocalGet(value),
                W::ArraySet(array),
            ]);
        } else {
            code.push(W::LocalGet(key));
            if matches!(self, Self::One(_)) {
                code.extend([
                    W::LocalGet(1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                ]);
            } else {
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::I32LtU,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    cast(array),
                    W::LocalGet(key),
                    W::ArrayGet(array),
                ]);
            }
            code.extend([
                W::LocalSet(value),
                W::LocalGet(table),
                cast(array),
                W::LocalGet(step),
                W::LocalGet(value),
                W::ArraySet(array),
                W::LocalGet(table),
                cast(array),
                W::LocalGet(step),
                W::LocalGet(steps),
                W::I32Add,
                W::Call(concat::word("set", linker)),
                W::ArraySet(array),
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(ordinal),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(ordinal),
            W::End,
            W::LocalGet(step),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(step),
            W::Br(0),
            W::End,
            W::End,
        ]);
        if matches!(self, Self::Get(_)) {
            code.push(W::LocalGet(output));
        }
        use ValType::I32;
        Ok(vec![
            PAYLOAD, PAYLOAD, PAYLOAD, EXTERN, I32, I32, I32, I32, I32, I32, I32, PAYLOAD, I32,
            EXTERN, PAYLOAD,
        ])
    }
}

fn new_number<R: Read + Seek>(
    ty: Class,
    kind: u32,
    compiled: u32,
    locale: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(kind),
        W::I32Const(1),
        W::I32Eq,
        W::LocalGet(compiled),
    ]);
    decimal_symbols::initialize(Some(locale), linker, code);
    code.extend([
        W::I32Const(0),
        W::StructNew(linker.builtin_instance(ty.builtin())),
        W::LocalSet(value),
    ]);
}

pub(in crate::wasm::bytecode::text) fn clone_table<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COPY: u32 = 1;
    const SOURCE: u32 = 2;
    const TARGET: u32 = 3;
    const STEP: u32 = 4;
    const VALUE: u32 = 5;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker.classes.reference_array().unwrap();
    let clone = virtual_call(Format.builtin(), "clone", "()Ljava/lang/Object;", linker)?;
    code.push(W::LocalSet(COPY));
    read(class, 0, TABLE, code);
    code.extend([
        W::LocalTee(SOURCE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SOURCE),
        cast(array),
        W::ArrayLen,
        W::ArrayNewDefault(objects),
        W::LocalTee(TARGET),
        cast(array),
        W::I32Const(0),
        W::LocalGet(SOURCE),
        cast(array),
        W::I32Const(0),
        W::LocalGet(SOURCE),
        cast(array),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STEP),
        W::LocalGet(SOURCE),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32ShrU,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SOURCE),
        cast(array),
        W::LocalGet(STEP),
        W::ArrayGet(array),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET),
        cast(array),
        W::LocalGet(STEP),
        W::LocalGet(VALUE),
        W::Call(clone),
        W::ArraySet(array),
        W::End,
        W::LocalGet(STEP),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(STEP),
        W::Br(0),
        W::End,
        W::End,
    ]);
    put(class, COPY, TABLE, W::LocalGet(TARGET), code);
    code.extend([W::End, W::LocalGet(COPY)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

// Delegate to a one-element program so that the adapters use the same Java
// callbacks and temporal field extraction as a directly formatted pattern.
pub(in crate::wasm::bytecode::text) fn adapter<R: Read + Seek>(
    class: u32,
    parse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker.classes.reference_array().unwrap();
    nonnull(1, linker, code);
    read(class, 0, 0, code);
    code.push(W::LocalGet(1));
    if parse {
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                MessageFormat.builtin(),
                "parse",
                PARSE_ARRAY,
                linker,
            )?),
            W::LocalTee(3),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(3),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::End,
        ]);
        Ok(vec![PAYLOAD])
    } else {
        code.extend([
            W::ArrayNewFixed {
                array_type_index: objects,
                array_size: 1,
            },
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(virtual_call(
                MessageFormat.builtin(),
                "format",
                NICE_FORMAT,
                linker,
            )?),
        ]);
        Ok(Vec::new())
    }
}
