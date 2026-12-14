//! JAXP XML Schema factories and reusable validators over StreamSource.
use super::*;
use streams::{reject, store};
const NONE: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const SAX: Builtin = Builtin::Document(SaxParsingError);
const ARGUMENT: Builtin = Builtin::IllegalArgumentException;
const XSD: &str = "http://www.w3.org/2001/XMLSchema";
const COMPILE: &str = "([Ljavax/xml/transform/Source;)Ljavax/xml/validation/Schema;";
const VALIDATE: &str = "(Ljavax/xml/transform/Source;Ljavax/xml/transform/Result;)V";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Constructor,
    Factory(bool),
    Supported,
    Compile,
    Singleton,
    NewValidator,
    Validate,
    Delegate,
    Handler(bool),
    Reset,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (SchemaFactory | Schema | Validator, "<init>", "()V") => Self::Constructor,
        (SchemaFactory, "newInstance", "(Ljava/lang/String;)Ljavax/xml/validation/SchemaFactory;") => Self::Factory(false),
        (SchemaFactory, "newDefaultInstance", "()Ljavax/xml/validation/SchemaFactory;") => Self::Factory(true),
        (SchemaFactory | SchemaFactoryImpl, "isSchemaLanguageSupported", "(Ljava/lang/String;)Z") => Self::Supported,
        (SchemaFactory, "newSchema", "(Ljavax/xml/transform/Source;)Ljavax/xml/validation/Schema;") => Self::Singleton,
        (SchemaFactory | SchemaFactoryImpl, "newSchema", COMPILE) => Self::Compile,
        (Schema | SchemaImpl, "newValidator", "()Ljavax/xml/validation/Validator;") => Self::NewValidator,
        (Validator, "validate", "(Ljavax/xml/transform/Source;)V") => Self::Delegate,
        (Validator | ValidatorImpl, "validate", VALIDATE) => Self::Validate,
        (Validator | ValidatorImpl, "reset", "()V") => Self::Reset,
        (SchemaFactory | SchemaFactoryImpl | Validator | ValidatorImpl, "setErrorHandler", "(Lorg/xml/sax/ErrorHandler;)V") => Self::Handler(true),
        (SchemaFactory | SchemaFactoryImpl | Validator | ValidatorImpl, "getErrorHandler", "()Lorg/xml/sax/ErrorHandler;") => Self::Handler(false),
    }

    pub(super) fn flags(self, owner: Class) -> u16 {
        match self {
            Self::Constructor => crate::java::classfile::PROTECTED,
            Self::Factory(_) => PUBLIC | STATIC,
            Self::Singleton | Self::Delegate => PUBLIC,
            _ if owner.access() & ABSTRACT != 0 => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if self.flags(owner) & ABSTRACT != 0 {
            code.push(W::Unreachable);
            return Ok(vec![]);
        }
        match self {
            Self::Constructor => {}
            Self::Factory(default) => {
                if !default {
                    nonnull(0, linker, code);
                    code.extend([
                        W::LocalGet(0),
                        literal(XSD, linker),
                        W::Call(linker.string_equals()),
                        W::I32Eqz,
                    ]);
                    reject(ARGUMENT, linker, code);
                }
                code.push(W::StructNewDefault(instance(SchemaFactoryImpl, linker)));
            }
            Self::Supported => {
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    literal("", linker),
                    W::Call(linker.string_equals()),
                ]);
                reject(ARGUMENT, linker, code);
                code.extend([
                    W::LocalGet(1),
                    literal(XSD, linker),
                    W::Call(linker.string_equals()),
                ]);
            }
            Self::Singleton => {
                let array = linker.classes.load("[Ljavax/xml/transform/Source;")?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                    W::Call(virtual_call(
                        Builtin::Document(SchemaFactory),
                        "newSchema",
                        COMPILE,
                        linker,
                    )?),
                ]);
            }
            Self::Compile => {
                nonnull(1, linker, code);
                let array = linker.classes.load("[Ljavax/xml/transform/Source;")?;
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::I32Const(1),
                    W::I32Ne,
                ]);
                reject(Builtin::Document(SaxError), linker, code);
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::I32Const(0),
                    W::ArrayGet(array),
                    W::LocalSet(1),
                ]);
                read(2, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::XmlSchemaCompile)),
                    W::LocalTee(4),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                report(class, true, linker, code)?;
                code.extend([
                    W::End,
                    W::LocalGet(4),
                    W::StructNew(instance(SchemaImpl, linker)),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD, EXTERN, ValType::I32]);
            }
            Self::NewValidator => {
                code.push(NONE);
                field(class, 0, 0, code);
                code.push(W::StructNew(instance(ValidatorImpl, linker)));
            }
            Self::Delegate => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    NONE,
                    W::Call(virtual_call(
                        Builtin::Document(Validator),
                        "validate",
                        VALIDATE,
                        linker,
                    )?),
                ]);
            }
            Self::Validate => {
                nonnull(1, linker, code);
                code.extend([W::LocalGet(2), W::RefIsNull, W::I32Eqz]);
                reject(ARGUMENT, linker, code);
                read(3, linker, code)?;
                field(class, 1, 0, code);
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::XmlSchemaValidate)),
                    W::LocalTee(6),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                report(class, false, linker, code)?;
                code.extend([
                    W::Else,
                    W::LocalGet(6),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                report(class, true, linker, code)?;
                code.extend([W::End, W::End]);
                return Ok(vec![PAYLOAD, PAYLOAD, EXTERN, ValType::I32]);
            }
            Self::Handler(false) => field(class, 0, 0, code),
            Self::Handler(true) | Self::Reset => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    if matches!(self, Self::Reset) {
                        NONE
                    } else {
                        W::LocalGet(1)
                    },
                    store(class, 0),
                ]);
            }
        }
        Ok(vec![])
    }
}

fn literal<R: Read + Seek>(text: &str, linker: &mut Linker<R>) -> W<'static> {
    W::Call(
        linker
            .string_literal(&text.encode_utf16().collect::<Vec<_>>())
            .1,
    )
}

fn read<R: Read + Seek>(
    start: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    let stream = instance(StreamSource, linker);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(stream)),
        W::I32Eqz,
    ]);
    reject(ARGUMENT, linker, code);
    transform::read_source(1, stream, start, start + 1, true, SAX, linker, code)?;
    code.push(W::RefAsNonNull);
    Ok(())
}

fn report<R: Read + Seek>(
    class: u32,
    fatal: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let method = if fatal { "fatalError" } else { "error" };
    let message = if fatal {
        "Cannot parse XML or schema"
    } else {
        "Document violates XML schema"
    };
    let exception = linker.exception(SAX);
    // Source has already been consumed. Keep one exception for callbacks and rethrow.
    code.extend([
        W::StructNewDefault(exception),
        W::LocalTee(1),
        cast(exception),
        literal(message, linker),
        store(exception, exceptions::DETAIL_FIELD),
    ]);
    field(class, 0, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Document(SaxErrorHandler),
            method,
            "(Lorg/xml/sax/SAXParseException;)V",
            linker,
        )?),
    ]);
    if fatal {
        code.extend([W::LocalGet(1), W::Throw(exceptions::TAG)]);
    }
    Ok(())
}
