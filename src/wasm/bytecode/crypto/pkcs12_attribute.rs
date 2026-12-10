//! Java PKCS #12 attribute objects backed by encoded DER.

use super::*;
use crate::wasm::bytecode::{
    arrays::Helper as ArrayHelper, exceptions, instant::static_call, streams,
};

const NAME: u32 = 0;
const VALUE: u32 = 1;
const ENCODED: u32 = 2;
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);

#[derive(Clone, Copy)]
pub(super) enum Method {
    FromText,
    FromBytes,
    Get(u32),
    Bytes,
    Equal,
    Hash,
    Describe,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Pkcs12Attribute, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::FromText,
        (Pkcs12Attribute, "<init>", "([B)V") => Self::FromBytes,
        (Pkcs12Attribute, "getName", STRING) => Self::Get(NAME),
        (Pkcs12Attribute, "getValue", STRING) => Self::Get(VALUE),
        (Pkcs12Attribute, "getEncoded", "()[B") => Self::Bytes,
        (Pkcs12Attribute, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (Pkcs12Attribute, "hashCode", "()I") => Self::Hash,
        (Pkcs12Attribute, "toString", STRING) => Self::Describe,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::FromText => return from_text(class, linker, code),
            Self::FromBytes => return from_bytes(class, linker, code),
            Self::Get(field_index) => field(class, field_index, 0, code),
            Self::Bytes => {
                field(class, ENCODED, 0, code);
                code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
            }
            Self::Equal => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, ENCODED, 0, code);
                field(class, ENCODED, 1, code);
                code.push(W::Call(static_call(
                    class, ARRAYS, "equals", "([B[B)Z", linker,
                )?));
            }
            Self::Hash => {
                if linker.classes.target_release() == 8 {
                    // The Java 8 hash cache returns its uninitialized sentinel.
                    code.push(W::I32Const(-1));
                } else {
                    field(class, ENCODED, 0, code);
                    code.push(W::Call(static_call(
                        class, ARRAYS, "hashCode", "([B)I", linker,
                    )?));
                }
            }
            Self::Describe => {
                field(class, NAME, 0, code);
                code.push(literal("=", linker));
                field(class, VALUE, 0, code);
                code.push(W::Call(linker.concatenate_strings(3)));
            }
        }
        Ok(Vec::new())
    }
}

fn from_text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    text(1, linker, code)?;
    text(2, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[B")?),
        W::Call(linker.import(Import::Pkcs12AttributeEncode)),
        W::LocalTee(3),
        W::RefIsNull,
    ]);
    reject("Incorrect format: name", Builtin::IOException, linker, code);
    set_field(class, NAME, [W::LocalGet(1)], code);
    set_field(class, VALUE, [W::LocalGet(2)], code);
    set_field(class, ENCODED, [W::LocalGet(3)], code);
    Ok(vec![PAYLOAD])
}

fn from_bytes<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::Pkcs12AttributeDecode)),
        W::LocalSet(3),
        W::LocalSet(2),
        W::LocalTee(4),
        W::I32Const(jca::ATTRIBUTE_TRUNCATED),
        W::I32Eq,
    ]);
    reject(
        "Incorrect format: encoded",
        Builtin::EOFException,
        linker,
        code,
    );
    code.push(W::LocalGet(4));
    reject(
        "Incorrect format: encoded",
        Builtin::IOException,
        linker,
        code,
    );
    set_field(class, NAME, [W::LocalGet(2), W::StructNew(string)], code);
    set_field(class, VALUE, [W::LocalGet(3), W::StructNew(string)], code);
    let clone = linker.array_helper(ArrayHelper::Clone);
    set_field(class, ENCODED, [W::LocalGet(1), W::Call(clone)], code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn reject<R: Read + Seek>(
    message: &str,
    cause: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let cause = linker.exception(cause);
    let error = linker.exception(Builtin::IllegalArgumentException);
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::new_throwable(
        error,
        W::StructNewDefault(cause),
        literal(message, linker),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);
}
