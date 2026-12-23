//! Java collation objects and their calls into the archive runtime.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{
    ABSTRACT, BRIDGE, FINAL, MethodRef, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED, SYNTHETIC,
};
use crate::wasm::archive_runtime::{Import, collation_cursor as op};

use super::{
    Builtin, Class, Linker, NULL_REF, PAYLOAD, cast, concat, exceptions, nonnull, put, read,
    standard, virtual_call,
};
use Class::{
    CollationElementIterator, CollationKey, Collator, RuleBasedCollationKey, RuleBasedCollator,
};

const TABLE: u32 = 0;
const STRENGTH: u32 = 1;
const DECOMPOSITION: u32 = 2;
const CUSTOM: u32 = 3;
const RULES: u32 = 4;
const SOURCE: u32 = 0;
const KEY: u32 = 1;
const LOCALE: Builtin = Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale);
const COMPARE: &str = "(Ljava/lang/String;Ljava/lang/String;)I";
const OBJECT_COMPARE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)I";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const KEY_COMPARE: &str = "(Ljava/text/CollationKey;)I";

pub(super) const COLLATOR_FIELDS: &[ValType] = &[ValType::I32; 3];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Init,
    Compile,
    KeyInit,
    Factory(bool),
    Available,
    Configuration(u32, bool),
    Compare,
    CompareObjects,
    EqualStrings,
    Equal(bool),
    Clone,
    Rules,
    Hash,
    CreateKey,
    KeySource,
    KeyCompare,
    KeyBridge,
    KeyEquals,
    KeyHash,
    KeyBytes,
    Cursor(bool, bool),
    Move(i32),
    Component(i32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (RuleBasedCollator, "<init>", "(Ljava/lang/String;)V") => Self::Compile,
        (Collator, "<init>", "()V") => Self::Init,
        (Collator, "getInstance", "()Ljava/text/Collator;") => Self::Factory(false),
        (Collator, "getInstance", "(Ljava/util/Locale;)Ljava/text/Collator;") => Self::Factory(true),
        (Collator, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Available,
        (Collator, "getStrength", "()I") => Self::Configuration(STRENGTH, false),
        (Collator, "setStrength", "(I)V") => Self::Configuration(STRENGTH, true),
        (Collator, "getDecomposition", "()I") => Self::Configuration(DECOMPOSITION, false),
        (Collator, "setDecomposition", "(I)V") => Self::Configuration(DECOMPOSITION, true),
        (Collator, "compare", COMPARE) => Self::Abstract,
        (Collator, "compare", OBJECT_COMPARE) => Self::CompareObjects,
        (Collator, "getCollationKey", "(Ljava/lang/String;)Ljava/text/CollationKey;") => Self::Abstract,
        (Collator, "equals", "(Ljava/lang/String;Ljava/lang/String;)Z") => Self::EqualStrings,
        (Collator | RuleBasedCollator, "equals", EQUALS) => Self::Equal(class == RuleBasedCollator),
        (Collator | RuleBasedCollator, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Collator, "hashCode", "()I") => Self::Abstract,
        (RuleBasedCollator, "compare", COMPARE) => Self::Compare,
        (RuleBasedCollator, "getRules", "()Ljava/lang/String;") => Self::Rules,
        (RuleBasedCollator, "hashCode", "()I") => Self::Hash,
        (RuleBasedCollator, "getCollationKey", "(Ljava/lang/String;)Ljava/text/CollationKey;") => Self::CreateKey,
        (RuleBasedCollator, "getCollationElementIterator", "(Ljava/lang/String;)Ljava/text/CollationElementIterator;") => Self::Cursor(true,false),
        (RuleBasedCollator, "getCollationElementIterator", "(Ljava/text/CharacterIterator;)Ljava/text/CollationElementIterator;") => Self::Cursor(true,true),
        (CollationElementIterator, "setText", "(Ljava/lang/String;)V") => Self::Cursor(false,false),
        (CollationElementIterator, "setText", "(Ljava/text/CharacterIterator;)V") => Self::Cursor(false,true),
        (CollationElementIterator, "next", "()I") => Self::Move(op::NEXT),
        (CollationElementIterator, "previous", "()I") => Self::Move(op::PREVIOUS),
        (CollationElementIterator, "reset", "()V") => Self::Move(op::RESET),
        (CollationElementIterator, "setOffset", "(I)V") => Self::Move(op::SET),
        (CollationElementIterator, "getOffset", "()I") => Self::Move(op::GET),
        (CollationElementIterator, "getMaxExpansion", "(I)I") => Self::Move(op::MAX),
        (CollationElementIterator, "primaryOrder", "(I)I") => Self::Component(16),
        (CollationElementIterator, "secondaryOrder", "(I)S") => Self::Component(8),
        (CollationElementIterator, "tertiaryOrder", "(I)S") => Self::Component(0),
        (CollationKey, "<init>", "(Ljava/lang/String;)V") => Self::KeyInit,
        (CollationKey, "getSourceString", "()Ljava/lang/String;") => Self::KeySource,
        (CollationKey, "compareTo", KEY_COMPARE) => Self::Abstract,
        (CollationKey, "compareTo", "(Ljava/lang/Object;)I") => Self::KeyBridge,
        (CollationKey, "toByteArray", "()[B") => Self::Abstract,
        (RuleBasedCollationKey, "compareTo", KEY_COMPARE) => Self::KeyCompare,
        (RuleBasedCollationKey, "equals", EQUALS) => Self::KeyEquals,
        (RuleBasedCollationKey, "hashCode", "()I") => Self::KeyHash,
        (RuleBasedCollationKey, "toByteArray", "()[B") => Self::KeyBytes,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Init | Self::KeyInit => PROTECTED,
            Self::Factory(true) => PUBLIC | STATIC,
            Self::Component(_) => PUBLIC | STATIC | FINAL,
            Self::Factory(false) | Self::Available => PUBLIC | STATIC | SYNCHRONIZED,
            Self::Compare | Self::CreateKey | Self::Configuration(_, _) => PUBLIC | SYNCHRONIZED,
            Self::KeyBridge => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let collator = linker.classes.load_builtin(Collator.builtin());
        let release = W::I32Const(i32::from(linker.classes.target_release()));
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Component(shift) => {
                code.extend([W::LocalGet(0), W::I32Const(shift), W::I32ShrU]);
                if shift != 16 {
                    code.extend([W::I32Const(255), W::I32And]);
                }
            }
            Self::Move(operation) => {
                read(class, 0, 1, code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(operation),
                    if matches!(operation, op::SET | op::MAX) {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(0)
                    },
                ]);
                for field in [STRENGTH, DECOMPOSITION] {
                    read(class, 0, 0, code);
                    code.extend([
                        cast(collator),
                        W::StructGet {
                            struct_type_index: collator,
                            field_index: field,
                        },
                    ]);
                }
                code.push(W::Call(linker.import(Import::CollationMove)));
                if operation == op::SET {
                    code.push(W::If(BlockType::Empty));
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalArgumentException),
                    ));
                    code.push(W::End);
                } else if operation == op::RESET {
                    code.push(W::Drop);
                }
                // NormalizerBase clones the source passed to its constructor.
                // A subsequent setText(CharacterIterator) uses the original
                // iterator and moves its index as input is consumed.
                if matches!(operation, op::NEXT | op::PREVIOUS | op::RESET | op::SET) {
                    read(class, 0, 2, code);
                    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    read(class, 0, 2, code);
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(
                            CollationElementIterator.builtin(),
                            "getOffset",
                            "()I",
                            linker,
                        )?),
                        W::Call(virtual_call(
                            Class::CharacterIterator.builtin(),
                            "setIndex",
                            "(I)C",
                            linker,
                        )?),
                        W::Drop,
                        W::End,
                    ]);
                }
            }
            Self::Cursor(create, iterator) => {
                return cursor(class, collator, create, iterator, linker, code);
            }
            Self::Compile => {
                nonnull(1, linker, code);
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                let failure = linker.builtin_instance(Class::ParseException.builtin());
                let init = super::constructor(
                    class,
                    Class::ParseException.builtin(),
                    failure,
                    "(Ljava/lang/String;I)V",
                    linker,
                )?;
                code.extend(standard::text(1, string, chars));
                code.extend([
                    release,
                    W::Call(linker.import(Import::CollatorCompile)),
                    W::LocalSet(4),
                    W::LocalSet(3),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(failure),
                    W::LocalTee(5),
                    W::LocalGet(3),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalGet(4),
                    W::Call(init),
                    W::LocalGet(5),
                    W::Throw(super::TAG),
                    W::End,
                ]);
                put(class, 0, CUSTOM, W::LocalGet(2), code);
                put(class, 0, RULES, W::LocalGet(1), code);
                put(class, 0, STRENGTH, W::I32Const(2), code);
                put(class, 0, DECOMPOSITION, W::I32Const(1), code);
                return Ok(vec![super::EXTERN, PAYLOAD, ValType::I32, PAYLOAD]);
            }
            Self::Init => {
                put(class, 0, STRENGTH, W::I32Const(2), code);
                put(class, 0, DECOMPOSITION, W::I32Const(1), code);
            }
            Self::Factory(local) => {
                let implementation = linker.builtin_instance(RuleBasedCollator.builtin());
                let locale = linker.classes.load_builtin(LOCALE);
                if local {
                    nonnull(0, linker, code);
                    code.push(W::LocalGet(0));
                } else {
                    let default = linker.call(
                        class,
                        &MethodRef {
                            class: LOCALE.name().into(),
                            name: "getDefault".into(),
                            descriptor: "()Ljava/util/Locale;".into(),
                        },
                        false,
                    )?;
                    code.push(W::Call(default));
                }
                code.extend([
                    cast(locale),
                    release,
                    W::Call(linker.import(Import::CollatorProfile)),
                    W::RefNull(wasm_encoder::HeapType::EXTERN),
                    W::RefNull(NULL_REF),
                    W::StructNew(implementation),
                ]);
            }
            Self::Available => {
                return super::spi::available(Some(Class::CollatorProvider), linker, code);
            }
            Self::Configuration(field, false) => read(collator, 0, field, code),
            Self::Configuration(field, true) => {
                let (max, message) = if field == STRENGTH {
                    (3, "Incorrect comparison level.")
                } else {
                    (2, "Wrong decomposition mode.")
                };
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(max),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::Call(concat::word(message, linker)),
                    code,
                );
                code.push(W::End);
                put(collator, 0, field, W::LocalGet(1), code);
            }
            Self::Compare => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                for index in [1, 2] {
                    nonnull(index, linker, code);
                    code.extend(standard::text(index, string, chars));
                }
                for field in [TABLE, STRENGTH, DECOMPOSITION] {
                    read(collator, 0, field, code);
                }
                code.push(release);
                read(class, 0, CUSTOM, code);
                code.push(W::Call(linker.import(Import::CollatorCompareWithRules)));
            }
            Self::CompareObjects | Self::EqualStrings => {
                let target = virtual_call(Collator.builtin(), "compare", COMPARE, linker)?;
                code.push(W::LocalGet(0));
                for index in [1, 2] {
                    code.push(W::LocalGet(index));
                    if matches!(self, Self::CompareObjects) {
                        let string = linker.runtime_string();
                        linker.checked_cast(string, 3, code);
                    }
                }
                code.push(W::Call(target));
                if matches!(self, Self::EqualStrings) {
                    code.push(W::I32Eqz);
                } else {
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Equal(rules) => {
                exact_class(linker, code)?;
                for field in [STRENGTH, DECOMPOSITION] {
                    read(collator, 0, field, code);
                    read(collator, 1, field, code);
                    code.extend([
                        W::I32Ne,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                if rules {
                    let getter = virtual_call(
                        RuleBasedCollator.builtin(),
                        "getRules",
                        super::STRING,
                        linker,
                    )?;
                    code.extend([
                        W::LocalGet(0),
                        W::Call(getter),
                        W::LocalGet(1),
                        W::Call(getter),
                        W::Call(linker.string_equals()),
                    ]);
                } else {
                    code.push(W::I32Const(1));
                }
            }
            Self::Clone => {
                // Object.clone preserves the Java subclass and copies its fields.
                let (clone, _) = linker.special_call(
                    class,
                    &MethodRef {
                        class: Builtin::Object.name().into(),
                        name: "clone".into(),
                        descriptor: "()Ljava/lang/Object;".into(),
                    },
                    false,
                )?;
                code.extend([W::LocalGet(0), W::Call(clone)]);
            }
            Self::Rules => {
                read(class, 0, RULES, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                read(class, 0, RULES, code);
                code.extend([W::Return, W::End]);
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
                read(collator, 0, TABLE, code);
                code.extend([
                    release,
                    W::Call(linker.import(Import::CollatorRules)),
                    cast(chars),
                    W::StructNew(string),
                ]);
            }
            Self::Hash => {
                read(class, 0, RULES, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                read(class, 0, RULES, code);
                code.extend([
                    W::Call(virtual_call(Builtin::String, "hashCode", "()I", linker)?),
                    W::Return,
                    W::End,
                ]);
                read(collator, 0, TABLE, code);
                code.extend([release, W::Call(linker.import(Import::CollatorHash))]);
            }
            Self::KeyInit => {
                nonnull(1, linker, code);
                put(class, 0, SOURCE, W::LocalGet(1), code);
            }
            Self::KeySource => read(class, 0, SOURCE, code),
            Self::CreateKey => {
                let key = linker.builtin_instance(RuleBasedCollationKey.builtin());
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                code.extend(standard::text(1, string, chars));
                for field in [TABLE, STRENGTH, DECOMPOSITION] {
                    read(collator, 0, field, code);
                }
                code.push(release);
                read(class, 0, CUSTOM, code);
                code.extend([
                    W::Call(linker.import(Import::CollationKeyWithRules)),
                    cast(chars),
                    W::StructNew(string),
                    W::StructNew(key),
                ]);
            }
            Self::KeyCompare => {
                let compare = virtual_call(
                    Builtin::String,
                    "compareTo",
                    "(Ljava/lang/String;)I",
                    linker,
                )?;
                code.push(W::LocalGet(1));
                linker.checked_cast(class, 2, code);
                code.push(W::Drop);
                nonnull(1, linker, code);
                read(class, 0, KEY, code);
                read(class, 1, KEY, code);
                code.extend([
                    W::Call(compare),
                    W::LocalTee(3),
                    W::I32Const(0),
                    W::I32GtS,
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::I32LtS,
                    W::I32Sub,
                ]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::KeyBridge => {
                let compare =
                    virtual_call(CollationKey.builtin(), "compareTo", KEY_COMPARE, linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                linker.checked_cast(class, 2, code);
                code.push(W::Call(compare));
                return Ok(vec![PAYLOAD]);
            }
            Self::KeyEquals => {
                exact_class(linker, code)?;
                let equals = virtual_call(Builtin::String, "equals", EQUALS, linker)?;
                read(class, 0, KEY, code);
                read(class, 1, KEY, code);
                code.push(W::Call(equals));
            }
            Self::KeyHash => {
                let hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
                read(class, 0, KEY, code);
                code.push(W::Call(hash));
            }
            Self::KeyBytes => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                let bytes = linker.classes.load("[B")?;
                read(class, 0, KEY, code);
                code.extend([
                    cast(string),
                    W::StructGet {
                        struct_type_index: string,
                        field_index: 0,
                    },
                    cast(chars),
                    W::I32Const(0),
                    W::ArrayNewDefault(bytes),
                    W::Call(linker.import(Import::CollationKeyBytes)),
                    cast(bytes),
                ]);
            }
        }
        Ok(Vec::new())
    }
}

pub(super) fn exact_class<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(get_class),
        W::LocalGet(1),
        W::Call(get_class),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    Ok(())
}

// Cursor field zero retains the owner so changes to strength and
// decomposition are visible on the next step.
fn cursor<R: Read + Seek>(
    class: u32,
    collator: u32,
    create: bool,
    iterator: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let chars = linker.classes.load("[C")?;
    let mut locals = vec![PAYLOAD];
    if create {
        code.extend([W::LocalGet(0), W::LocalTee(2)]);
    } else {
        read(class, 0, 0, code);
        code.extend([W::LocalSet(2), W::LocalGet(0), cast(class)]);
    }
    if iterator {
        let ci = Class::CharacterIterator.builtin();
        let start = virtual_call(ci, "getBeginIndex", "()I", linker)?;
        let end = virtual_call(ci, "getEndIndex", "()I", linker)?;
        let index = virtual_call(ci, "getIndex", "()I", linker)?;
        let set = virtual_call(ci, "setIndex", "(I)C", linker)?;
        // Save and restore the caller's index. U+FFFF can be a data unit.
        locals.extend([
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ]);
        code.extend([
            W::LocalGet(1),
            W::Call(index),
            W::LocalSet(3),
            W::LocalGet(1),
            W::Call(start),
            W::LocalSet(4),
            W::LocalGet(1),
            W::Call(end),
            W::LocalGet(4),
            W::I32Sub,
            W::LocalTee(5),
            W::ArrayNewDefault(chars),
            W::LocalSet(7),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(6),
            W::LocalGet(5),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(7),
            cast(chars),
            W::LocalGet(6),
            W::LocalGet(1),
            W::LocalGet(4),
            W::LocalGet(6),
            W::I32Add,
            W::Call(set),
            W::ArraySet(chars),
            W::LocalGet(6),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(6),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(set),
            W::Drop,
            W::LocalGet(7),
            cast(chars),
            W::LocalGet(4),
        ]);
    } else {
        code.extend(standard::text(1, linker.runtime_string(), chars));
        code.push(W::I32Const(0));
    }
    read(collator, 2, TABLE, code);
    read(collator, 2, DECOMPOSITION, code);
    code.push(W::I32Const(i32::from(linker.classes.target_release())));
    read(
        linker.classes.load_builtin(RuleBasedCollator.builtin()),
        2,
        CUSTOM,
        code,
    );
    code.push(W::Call(linker.import(Import::CollationCursorWithRules)));
    if create {
        code.push(W::RefNull(NULL_REF));
        code.push(W::StructNew(
            linker.builtin_instance(CollationElementIterator.builtin()),
        ));
    } else {
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: 1,
        });
        put(
            class,
            0,
            2,
            if iterator {
                W::LocalGet(1)
            } else {
                W::RefNull(NULL_REF)
            },
            code,
        );
    }
    Ok(locals)
}
