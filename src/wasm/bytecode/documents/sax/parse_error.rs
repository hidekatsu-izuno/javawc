//! Java SAX exception construction and access to the captured locator.

use super::*;

const CAUSE: &str = "()Ljava/lang/Throwable;";
pub(super) const LEGACY_CAUSE: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
pub(super) const LOCATION: u32 = LEGACY_CAUSE + 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Method {
    InitCause(bool),
    InitParse { locator: bool, cause: bool },
    Cause,
    Embedded,
    Message,
    Display(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (SaxError, "<init>", "(Ljava/lang/Exception;)V") => Self::InitCause(false),
        (SaxError, "<init>", "(Ljava/lang/String;Ljava/lang/Exception;)V") => Self::InitCause(true),
        (SaxParsingError, "<init>", "(Ljava/lang/String;Lorg/xml/sax/Locator;)V") => Self::InitParse { locator: true, cause: false },
        (SaxParsingError, "<init>", "(Ljava/lang/String;Lorg/xml/sax/Locator;Ljava/lang/Exception;)V") => Self::InitParse { locator: true, cause: true },
        (SaxParsingError, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;II)V") => Self::InitParse { locator: false, cause: false },
        (SaxParsingError, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;IILjava/lang/Exception;)V") => Self::InitParse { locator: false, cause: true },
        (SaxError, "getMessage", STRING) => Self::Message,
        (SaxError, "getCause", CAUSE) => Self::Cause,
        (SaxError, "getException", "()Ljava/lang/Exception;") => Self::Embedded,
        (SaxError, "toString", STRING) => Self::Display(false),
        (SaxParsingError, "toString", STRING) => Self::Display(true),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::InitCause(message) => {
                let cause = if message { 2 } else { 1 };
                if linker.classes.target_release() == 8 {
                    code.push(W::LocalGet(0));
                    let descriptor = if message {
                        code.push(W::LocalGet(1));
                        "(Ljava/lang/String;)V"
                    } else {
                        "()V"
                    };
                    code.push(W::Call(constructor(
                        class,
                        Builtin::Exception,
                        descriptor,
                        linker,
                    )?));
                    write(class, 0, LEGACY_CAUSE, W::LocalGet(cause), code);
                } else {
                    code.push(W::LocalGet(0));
                    if message {
                        code.push(W::LocalGet(1));
                    }
                    code.extend([
                        W::LocalGet(cause),
                        W::Call(constructor(
                            class,
                            Builtin::Exception,
                            if message {
                                "(Ljava/lang/String;Ljava/lang/Throwable;)V"
                            } else {
                                "(Ljava/lang/Throwable;)V"
                            },
                            linker,
                        )?),
                    ]);
                }
            }
            Self::InitParse { locator, cause } => {
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                let descriptor = if cause {
                    code.push(W::LocalGet(if locator { 3 } else { 6 }));
                    "(Ljava/lang/String;Ljava/lang/Exception;)V"
                } else {
                    "(Ljava/lang/String;)V"
                };
                code.push(W::Call(constructor(
                    class,
                    Builtin::Document(SaxError),
                    descriptor,
                    linker,
                )?));
                if locator {
                    code.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    for (slot, (name, descriptor)) in [
                        ("getPublicId", STRING),
                        ("getSystemId", STRING),
                        ("getLineNumber", "()I"),
                        ("getColumnNumber", "()I"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        code.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(2),
                            W::Call(call(SaxLocator, name, descriptor, linker)?),
                        ]);
                        set_location(class, slot as u32, code);
                    }
                    code.push(W::End);
                } else {
                    for slot in 0..4 {
                        code.extend([W::LocalGet(0), cast(class), W::LocalGet(slot + 2)]);
                        set_location(class, slot, code);
                    }
                }
            }
            Self::Cause | Self::Embedded => {
                read_cause(class, linker, code);
                if matches!(self, Self::Embedded) && linker.classes.target_release() > 8 {
                    let exception = linker.classes.load_builtin(Builtin::Exception);
                    code.push(W::LocalTee(1));
                    linker.type_test(exception, code);
                    code.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(1),
                        W::Else,
                        NO_REF,
                        W::End,
                    ]);
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Message => {
                field(class, exceptions::DETAIL_FIELD, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                read_cause(class, linker, code);
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Throwable,
                        "getMessage",
                        STRING,
                        linker,
                    )?),
                    W::LocalSet(1),
                    W::End,
                    W::End,
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Display(parse) => return display(class, parse, linker, code),
        }
        Ok(Vec::new())
    }
}

fn constructor<R: Read + Seek>(
    from: u32,
    parent: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: parent.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let parent = linker.classes.load_builtin(parent);
    linker
        .construct(from, &target, parent, from)?
        .ok_or_else(|| anyhow::anyhow!("missing SAX exception constructor"))
}

fn set_location(class: u32, slot: u32, code: &mut Vec<W<'static>>) {
    if slot >= 2 {
        // A default integer field represents the SAX unknown-position value, -1.
        code.extend([W::I32Const(1), W::I32Add]);
    }
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: LOCATION + slot,
    });
}

fn read_cause<R: Read + Seek>(class: u32, linker: &Linker<R>, code: &mut Vec<W<'static>>) {
    let slot = if linker.classes.target_release() == 8 {
        LEGACY_CAUSE
    } else {
        exceptions::CAUSE_FIELD
    };
    field(class, slot, 0, code);
}

fn display<R: Read + Seek>(
    class: u32,
    parse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !parse {
        let target = MethodRef {
            class: Builtin::Exception.name().into(),
            name: "toString".into(),
            descriptor: STRING.into(),
        };
        let inherited = linker.special_call(class, &target, false)?.0;
        code.extend([W::LocalGet(0), W::Call(inherited), W::LocalSet(1)]);
        read_cause(class, linker, code);
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            W::Else,
            W::LocalGet(1),
            W::Call(concat::word("\n", linker)),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Throwable,
                "toString",
                STRING,
                linker,
            )?),
            W::Call(linker.concatenate_strings(3)),
            W::End,
        ]);
        return Ok(vec![PAYLOAD; 2]);
    }

    let integer_text = linker.call(
        class,
        &MethodRef {
            class: "java/lang/Integer".into(),
            name: "toString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", STRING, linker)?),
        W::LocalSet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getLocalizedMessage",
            STRING,
            linker,
        )?),
        W::LocalSet(3),
    ]);
    for (slot, label) in ["publicId: ", "; systemId: "].into_iter().enumerate() {
        field(class, LOCATION + slot as u32, 0, code);
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        append(label, linker, code, W::LocalGet(2));
        code.push(W::End);
    }
    for (slot, label) in [(2, "; lineNumber: "), (3, "; columnNumber: ")] {
        field(class, LOCATION + slot, 0, code);
        code.extend([
            W::LocalTee(4),
            W::If(BlockType::Empty),
            W::LocalGet(4),
            W::I32Const(1),
            W::I32Sub,
            W::Call(integer_text),
            W::LocalSet(2),
        ]);
        append(label, linker, code, W::LocalGet(2));
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    append("; ", linker, code, W::LocalGet(3));
    code.extend([W::End, W::LocalGet(1)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn append<R: Read + Seek>(
    label: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    value: W<'static>,
) {
    code.extend([
        W::LocalGet(1),
        W::Call(concat::word(label, linker)),
        value,
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(1),
    ]);
}

pub(super) fn throw_message(class: u32, message: W<'static>, code: &mut Vec<W<'static>>) {
    let fields = exceptions::new_throwable(class, NO_REF, message, false);
    code.extend(fields[..5].iter().cloned());
    code.extend([NO_REF, W::StructNew(class), W::Throw(exceptions::TAG)]);
}
