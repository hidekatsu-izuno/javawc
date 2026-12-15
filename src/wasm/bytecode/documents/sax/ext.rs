//! SAX2 extension attributes and document locator metadata.
use super::*;
use crate::wasm::bytecode::instant::static_call;

const COPY: &str = "(Lorg/xml/sax/Attributes;)V";
const ADD: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const INDEX: &str = "(I)Z";
const NAME: &str = "(Ljava/lang/String;)Z";
const EXPANDED: &str = "(Ljava/lang/String;Ljava/lang/String;)Z";
const FLAGS: u32 = 2;
const DECLARED: i32 = 1;
const SPECIFIED: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Method {
    Init(bool),
    Get(u32),
    Set(u32),
    Flag(i32, u32, bool),
    Copy,
    Add,
    Remove,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (SaxLocator2Impl | SaxAttributes2Impl, "<init>", "()V") => Self::Init(false),
        (SaxLocator2Impl, "<init>", SET_LOCATOR) => Self::Init(true),
        (SaxLocator2 | SaxLocator2Impl | SaxLocatorImpl, "getXMLVersion", STRING) => Self::Get(4),
        (SaxLocator2 | SaxLocator2Impl | SaxLocatorImpl, "getEncoding", STRING) => Self::Get(5),
        (SaxLocator2Impl, "setXMLVersion", "(Ljava/lang/String;)V") => Self::Set(4),
        (SaxLocator2Impl, "setEncoding", "(Ljava/lang/String;)V") => Self::Set(5),
        (SaxAttributes2Impl, "<init>", COPY) => Self::Init(true),
        (SaxAttributes2Impl, "setAttributes", COPY) => Self::Copy,
        (SaxAttributes2Impl, "addAttribute", ADD) => Self::Add,
        (SaxAttributes2Impl, "removeAttribute", "(I)V") => Self::Remove,
        (SaxAttributes2Impl, "setDeclared" | "setSpecified", "(IZ)V") =>
            Self::Flag(if name == "setDeclared" { DECLARED } else { SPECIFIED }, 0, true),
        (SaxAttributes2 | SaxAttributes2Impl | SaxAttributesImpl, "isDeclared" | "isSpecified", INDEX | NAME | EXPANDED) =>
            Self::Flag(if name == "isDeclared" { DECLARED } else { SPECIFIED }, match descriptor { INDEX => 0, NAME => 1, _ => 2 }, false),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(copy) => {
                let locator = owner == SaxLocator2Impl;
                let parent = if locator {
                    SaxHelperLocator
                } else {
                    SaxHelperAttributes
                };
                let descriptor = if !copy {
                    "()V"
                } else if locator {
                    SET_LOCATOR
                } else {
                    COPY
                };
                let target = MethodRef {
                    class: parent.name().into(),
                    name: "<init>".into(),
                    descriptor: descriptor.into(),
                };
                let base = l.classes.load_builtin(Builtin::Document(parent));
                c.push(W::LocalGet(0));
                if copy {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(
                    l.construct(class, &target, base, class)?
                        .ok_or_else(|| anyhow::anyhow!("missing SAX helper constructor"))?,
                ));
                if copy && locator {
                    let ty = l.classes.load_builtin(Builtin::Document(SaxLocator2));
                    c.push(W::LocalGet(1));
                    l.type_test(ty, c);
                    c.push(W::If(BlockType::Empty));
                    for (slot, name) in [(4, "getXMLVersion"), (5, "getEncoding")] {
                        c.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(1),
                            W::Call(call(SaxLocator2, name, STRING, l)?),
                            put(class, slot),
                        ]);
                    }
                    c.push(W::End);
                }
            }
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Set(slot) => write(class, 0, slot, W::LocalGet(1), c),
            Self::Flag(mask, arity, set) => {
                let index = if arity == 0 { 1 } else { arity + 1 };
                let scratch = if arity == 0 {
                    if set { 3 } else { 2 }
                } else {
                    index + 1
                };
                if arity == 0 {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(0),
                        W::Call(call(SaxAttributes, "getLength", "()I", l)?),
                        W::I32GeU,
                    ]);
                } else {
                    c.extend([W::LocalGet(0), W::LocalGet(1)]);
                    if arity == 2 {
                        c.push(W::LocalGet(2));
                    }
                    let sig = if arity == 2 {
                        "(Ljava/lang/String;Ljava/lang/String;)I"
                    } else {
                        "(Ljava/lang/String;)I"
                    };
                    c.extend([
                        W::Call(call(SaxAttributes, "getIndex", sig, l)?),
                        W::LocalTee(index),
                        W::I32Const(0),
                        W::I32LtS,
                    ]);
                }
                c.push(W::If(BlockType::Empty));
                let error = match arity {
                    0 => {
                        c.extend([
                            W::Call(concat::word("No attribute at index: ", l)),
                            W::LocalGet(1),
                            W::Call(static_call(
                                class,
                                Builtin::String,
                                "valueOf",
                                "(I)Ljava/lang/String;",
                                l,
                            )?),
                            W::Call(l.concatenate_strings(2)),
                        ]);
                        Builtin::ArrayIndexOutOfBoundsException
                    }
                    1 => {
                        c.extend([
                            W::Call(concat::word("No such attribute: ", l)),
                            W::LocalGet(1),
                            W::Call(l.concatenate_strings(2)),
                        ]);
                        Builtin::IllegalArgumentException
                    }
                    _ => {
                        c.extend([
                            W::Call(concat::word("No such attribute: local=", l)),
                            W::LocalGet(2),
                            W::Call(concat::word(", namespace=", l)),
                            W::LocalGet(1),
                            W::Call(l.concatenate_strings(4)),
                        ]);
                        Builtin::IllegalArgumentException
                    }
                };
                c.push(W::LocalSet(scratch));
                exceptions::throw_new_with_message(l.exception(error), W::LocalGet(scratch), c);
                c.push(W::End);
                if owner == SaxAttributesImpl {
                    let array = l.classes.load("[Ljava/lang/Object;")?;
                    field(class, 0, 0, c);
                    c.extend([
                        cast(array),
                        W::ArrayLen,
                        W::I32Const(3),
                        W::I32And,
                        W::I32Eqz,
                        W::If(BlockType::Result(ValType::I32)),
                    ]);
                    field(class, 0, 0, c);
                    c.push(cast(array));
                    field(class, 0, 0, c);
                    c.extend([
                        cast(array),
                        W::ArrayLen,
                        W::I32Const(1),
                        W::I32Sub,
                        W::ArrayGet(array),
                        W::LocalGet(index),
                        W::Call(virtual_call(Builtin::String, "charAt", "(I)C", l)?),
                        W::I32Const(mask),
                        W::I32And,
                        W::I32Eqz,
                        W::I32Eqz,
                        W::Else,
                        W::I32Const(i32::from(mask == SPECIFIED)),
                        W::End,
                    ]);
                } else {
                    let a = l.classes.load("[I")?;
                    if set {
                        flags(class, a, index, c);
                    }
                    flags(class, a, index, c);
                    c.push(W::ArrayGet(a));
                    if set {
                        c.extend([
                            W::I32Const(!mask),
                            W::I32And,
                            W::LocalGet(2),
                            W::I32Const(mask),
                            W::I32Mul,
                            W::I32Or,
                            W::ArraySet(a),
                        ]);
                    } else {
                        c.extend([W::I32Const(mask), W::I32And, W::I32Eqz, W::I32Eqz]);
                    }
                }
                return Ok(if arity == 0 {
                    vec![PAYLOAD]
                } else {
                    vec![ValType::I32, PAYLOAD]
                });
            }
            Self::Copy | Self::Add | Self::Remove => return self.mutate(class, l, c),
        }
        Ok(Vec::new())
    }

    fn mutate<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (name, descriptor, argc) = match self {
            Self::Copy => ("setAttributes", COPY, 1),
            Self::Add => ("addAttribute", ADD, 5),
            Self::Remove => ("removeAttribute", "(I)V", 1),
            _ => unreachable!(),
        };
        let a = l.classes.load("[I")?;
        let len = argc + 1;
        let index = len + 1;
        let target = MethodRef {
            class: SaxHelperAttributes.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        };
        for i in 0..=argc {
            c.push(W::LocalGet(i));
        }
        c.push(W::Call(l.special_call(class, &target, false)?.0));
        c.extend([
            W::LocalGet(0),
            W::Call(call(SaxAttributes, "getLength", "()I", l)?),
            W::LocalSet(len),
        ]);
        let copy = W::ArrayCopy {
            array_type_index_dst: a,
            array_type_index_src: a,
        };
        match self {
            Self::Copy => {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(len),
                    W::ArrayNewDefault(a),
                    put(class, FLAGS),
                ]);
                let ty = l.classes.load_builtin(Builtin::Document(SaxAttributes2));
                c.push(W::LocalGet(1));
                l.type_test(ty, c);
                c.extend([
                    W::LocalSet(4),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(index),
                    W::LocalGet(len),
                    W::I32GeU,
                    W::BrIf(1),
                ]);
                flags(class, a, index, c);
                c.extend([
                    W::LocalGet(4),
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(1),
                    W::LocalGet(index),
                    W::Call(call(SaxAttributes2, "isDeclared", INDEX, l)?),
                    W::LocalGet(1),
                    W::LocalGet(index),
                    W::Call(call(SaxAttributes2, "isSpecified", INDEX, l)?),
                    W::I32Const(SPECIFIED),
                    W::I32Mul,
                    W::I32Or,
                    W::Else,
                    W::Call(concat::word("CDATA", l)),
                    W::LocalGet(1),
                    W::LocalGet(index),
                    W::Call(call(SaxAttributes, "getType", "(I)Ljava/lang/String;", l)?),
                    W::Call(l.string_equals()),
                    W::I32Eqz,
                    W::I32Const(SPECIFIED),
                    W::I32Or,
                    W::End,
                    W::ArraySet(a),
                    W::LocalGet(index),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(index),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                return Ok(vec![ValType::I32; 3]);
            }
            Self::Add => {
                // Reuse spare slots after clear/remove. Grow geometrically for repeated adds.
                field(class, FLAGS, 0, c);
                c.extend([
                    W::LocalTee(8),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                    W::LocalGet(8),
                    cast(a),
                    W::ArrayLen,
                    W::LocalGet(len),
                    W::I32LtU,
                    W::End,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(len),
                    W::I32Const(2),
                    W::I32Mul,
                    W::ArrayNewDefault(a),
                    put(class, FLAGS),
                    W::LocalGet(8),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                field(class, FLAGS, 0, c);
                c.extend([
                    cast(a),
                    W::I32Const(0),
                    W::LocalGet(8),
                    cast(a),
                    W::I32Const(0),
                    W::LocalGet(8),
                    cast(a),
                    W::ArrayLen,
                    copy,
                    W::End,
                    W::End,
                    W::LocalGet(len),
                    W::I32Const(1),
                    W::I32Sub,
                    W::LocalSet(index),
                ]);
                flags(class, a, index, c);
                c.extend([
                    W::Call(concat::word("CDATA", l)),
                    W::LocalGet(4),
                    W::Call(l.string_equals()),
                    W::I32Eqz,
                    W::I32Const(SPECIFIED),
                    W::I32Or,
                    W::ArraySet(a),
                ]);
                return Ok(vec![ValType::I32, ValType::I32, PAYLOAD]);
            }
            Self::Remove => {
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(len),
                    W::I32LtU,
                    W::If(BlockType::Empty),
                ]);
                flags(class, a, 1, c);
                flags(class, a, 1, c);
                c.extend([
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalGet(len),
                    W::LocalGet(1),
                    W::I32Sub,
                    copy,
                    W::End,
                ]);
            }
            _ => unreachable!(),
        }
        Ok(vec![ValType::I32])
    }
}
fn flags(class: u32, a: u32, index: u32, c: &mut Vec<W<'static>>) {
    field(class, FLAGS, 0, c);
    c.extend([cast(a), W::LocalGet(index)]);
}

fn put(class: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: slot,
    }
}
