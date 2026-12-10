//! Comparator tie-breaking and nullable ordering.

use super::*;

const CHAIN: Builtin = Builtin::Language(LanguageClass::ChainedComparator);
const NULLABLE: Builtin = Builtin::Language(LanguageClass::NullComparator);
const COMPOSE: &str = "(Ljava/util/Comparator;)Ljava/util/Comparator;";
const COMPARE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)I";
const REVERSE: &str = "()Ljava/util/Comparator;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Then,
    ThenKey(Key, bool),
    CompareChain,
    NullsFirst(bool),
    CompareNullable,
    ThenNullable,
    ReverseNullable,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] builtin, name, descriptor => Self;
        (COMPARATOR_TYPE, "thenComparing", COMPOSE) => Self::Then,
        (COMPARATOR_TYPE, "thenComparing", "(Ljava/util/function/Function;)Ljava/util/Comparator;") => Self::ThenKey(Key::Reference, false),
        (COMPARATOR_TYPE, "thenComparing", "(Ljava/util/function/Function;Ljava/util/Comparator;)Ljava/util/Comparator;") => Self::ThenKey(Key::Reference, true),
        (COMPARATOR_TYPE, "thenComparingInt", "(Ljava/util/function/ToIntFunction;)Ljava/util/Comparator;") => Self::ThenKey(Key::Int, false),
        (COMPARATOR_TYPE, "thenComparingLong", "(Ljava/util/function/ToLongFunction;)Ljava/util/Comparator;") => Self::ThenKey(Key::Long, false),
        (COMPARATOR_TYPE, "thenComparingDouble", "(Ljava/util/function/ToDoubleFunction;)Ljava/util/Comparator;") => Self::ThenKey(Key::Double, false),
        (COMPARATOR_TYPE, "nullsFirst" | "nullsLast", COMPOSE) => Self::NullsFirst(name == "nullsFirst"),
        (CHAIN, "compare", COMPARE) => Self::CompareChain,
        (NULLABLE, "compare", COMPARE) => Self::CompareNullable,
        (NULLABLE, "thenComparing", COMPOSE) => Self::ThenNullable,
        (NULLABLE, "reversed", REVERSE) => Self::ReverseNullable,
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::NullsFirst(_)) {
            STATIC
        } else {
            0
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Then => {
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::StructNew(linker.builtin_instance(CHAIN)),
                ]);
            }
            Self::ThenKey(key, custom) => {
                code.push(W::LocalGet(0));
                super::factory(key, custom, 1, linker, code);
                code.push(W::Call(virtual_call(
                    COMPARATOR_TYPE,
                    "thenComparing",
                    COMPOSE,
                    linker,
                )?));
            }
            Self::CompareChain => {
                let class = linker.classes.load_builtin(CHAIN);
                let compare = virtual_call(COMPARATOR_TYPE, "compare", COMPARE, linker)?;
                code.extend(field(class, 0));
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(compare),
                    W::LocalTee(3),
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::Return,
                    W::End,
                ]);
                code.extend(field(class, 1));
                code.extend([W::LocalGet(1), W::LocalGet(2), W::Call(compare)]);
                return Ok(vec![ValType::I32]);
            }
            Self::NullsFirst(first) => {
                code.extend([
                    W::I32Const(i32::from(first)),
                    W::LocalGet(0),
                    W::StructNew(linker.builtin_instance(NULLABLE)),
                ]);
            }
            Self::CompareNullable => return compare_nullable(linker, code),
            Self::ThenNullable | Self::ReverseNullable => {
                let class = linker.classes.load_builtin(NULLABLE);
                let reverse = matches!(self, Self::ReverseNullable);
                if !reverse {
                    nonnull(1, linker, code);
                }
                code.extend(field(class, 0));
                if reverse {
                    code.push(W::I32Eqz);
                }
                let real = if reverse { 1 } else { 2 };
                code.extend(field(class, 1));
                code.extend([
                    W::LocalTee(real),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    if reverse {
                        W::RefNull(NULL_REF)
                    } else {
                        W::LocalGet(1)
                    },
                    W::Else,
                    W::LocalGet(real),
                ]);
                if !reverse {
                    code.push(W::LocalGet(1));
                }
                code.extend([
                    W::Call(if reverse {
                        virtual_call(COMPARATOR_TYPE, "reversed", REVERSE, linker)?
                    } else {
                        virtual_call(COMPARATOR_TYPE, "thenComparing", COMPOSE, linker)?
                    }),
                    W::End,
                    W::StructNew(class),
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

fn compare_nullable<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(NULLABLE);
    let compare = virtual_call(COMPARATOR_TYPE, "compare", COMPARE, linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::I32Const(-1),
        W::I32Const(1),
    ]);
    code.extend(field(class, 0));
    code.extend([
        W::Select,
        W::Return,
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::I32Const(-1),
    ]);
    code.extend(field(class, 0));
    code.extend([W::Select, W::Return, W::End]);
    code.extend(field(class, 1));
    code.extend([
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(3),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(compare),
    ]);
    Ok(vec![PAYLOAD])
}
