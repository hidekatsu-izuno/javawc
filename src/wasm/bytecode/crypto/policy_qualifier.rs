//! The DER encoding and object identifier of an X.509 policy qualifier.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, PUBLIC};
use crate::wasm::bytecode::{
    documents::nonnull, instant::static_call, link::NULL_REF, streams::Class as Stream,
};

use super::{
    Builtin, Class, Import, Linker, PAYLOAD, STRING, cast, cert_path::fail, field, set_field,
};

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 3];
const ENCODED: u32 = 0;
const ID: u32 = 1;
const QUALIFIER: u32 = 2;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Identifier,
    Bytes(u32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::PolicyQualifierInfo, "<init>", "([B)V") => Self::Init,
        (Class::PolicyQualifierInfo, "getPolicyQualifierId", STRING) => Self::Identifier,
        (Class::PolicyQualifierInfo, "getEncoded", "()[B") => Self::Bytes(ENCODED),
        (Class::PolicyQualifierInfo, "getPolicyQualifier", "()[B") => Self::Bytes(QUALIFIER),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC | if matches!(self, Self::Init) { 0 } else { FINAL }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => return construct(class, linker, code),
            Self::Identifier => field(class, ID, 0, code),
            Self::Bytes(slot) => {
                field(class, slot, 0, code);
                code.push(W::LocalSet(1));
                copy(class, 1, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

fn construct<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    nonnull(1, linker, code);
    code.extend([W::LocalGet(0), cast(class)]);
    copy(class, 1, linker, code)?;
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: ENCODED,
    });
    field(class, ENCODED, 0, code);
    code.extend([
        cast(bytes),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::CertificatePolicyQualifier)),
        W::LocalSet(3),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    fail(
        Builtin::IOException,
        "Invalid encoding for PolicyQualifierInfo",
        linker,
        code,
    );
    code.push(W::End);
    set_field(
        class,
        ID,
        [
            W::LocalGet(2),
            cast(chars),
            W::StructNew(linker.runtime_string()),
        ],
        code,
    );
    set_field(class, QUALIFIER, [W::LocalGet(3)], code);
    Ok(vec![PAYLOAD; 2])
}

fn copy<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[B")?;
    let clone = static_call(
        class,
        Builtin::Streams(Stream::Arrays),
        "copyOf",
        "([BI)[B",
        linker,
    )?;
    code.extend([
        W::LocalGet(bytes),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(bytes),
        W::LocalGet(bytes),
        cast(array),
        W::ArrayLen,
        W::Call(clone),
        W::End,
    ]);
    Ok(())
}
