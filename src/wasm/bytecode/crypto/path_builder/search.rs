//! Assemble Java certificate candidates and validate the discovered path.

mod inputs;
mod result;

use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        collections::{self, Class as Collection},
        exceptions,
        link::NULL_REF,
    },
};
use wasm_encoder::HeapType;

use super::super::{
    EXTERN, cast, instance,
    key_selection::{ChainLocals, prepare_chain},
};

const BUILDER_PARAMS: Builtin = Builtin::Crypto(Class::PkixBuilderParameters);
const PARAMS: Builtin = Builtin::Crypto(Class::PkixParameters);
const SELECTOR: Builtin = Builtin::Crypto(Class::X509CertSelector);
const STORE: Builtin = Builtin::Crypto(Class::CertStore);
const ANCHOR: Builtin = Builtin::Crypto(Class::TrustAnchor);
const LIST: Builtin = Builtin::Collections(Collection::List);
const SET: Builtin = Builtin::Collections(Collection::Set);
const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
const COLLECTION: Builtin = Builtin::Collections(Collection::Collection);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const CERT_ARRAY: &str = "[Ljava/security/cert/X509Certificate;";
const LIST_DESC: &str = "()Ljava/util/List;";
const ITERATE: &str = "()Ljava/util/Iterator;";
const SELECT: &str = "(Ljava/security/cert/CertSelector;)Ljava/util/Collection;";
const HAS_NEXT: &str = "()Z";
const GET_OBJECT: &str = "()Ljava/lang/Object;";
const CERT: &str = "()Ljava/security/cert/X509Certificate;";
const ADD: &str = "(Ljava/lang/Object;)Z";

const PARAMETER_ERROR: Builtin = Builtin::Crypto(Class::InvalidParameters);
const ANCHOR_ARRAY: &str = "[Ljava/security/cert/TrustAnchor;";
const TO_ARRAY: &str = "([Ljava/lang/Object;)[Ljava/lang/Object;";

const PARAMETERS: u32 = 1;
const CRITERIA: u32 = 2;
const TARGET_LIST: u32 = 3;
const CANDIDATE_LIST: u32 = 4;
const ANCHOR_LIST: u32 = 5;
const ANCHOR_CERT_LIST: u32 = 6;
const STORE_ITERATOR: u32 = 7;
const VALUE_ITERATOR: u32 = 8;
const ELEMENT: u32 = 9;
const PINNED: u32 = 10;
const TARGETS: u32 = 11;
const CANDIDATES: u32 = 12;
const ANCHORS: u32 = 13;
const ANCHOR_CERTS: u32 = 14;
const NATIVE_TARGETS: u32 = 15;
const NATIVE_CANDIDATES: u32 = 16;
const NATIVE_ANCHORS: u32 = 17;
const PREPARED: u32 = 18;
const COUNT: u32 = 19;
const INDEX: u32 = 20;
const CERTIFICATE: u32 = 21;
const HANDLE: u32 = 22;
const TARGET_INDEX: u32 = 23;
const POSITION: u32 = 24;
const INDICES: u32 = 25;
const VALIDATION_PARAMETERS: u32 = 26;
const PATH_VALUE: u32 = 27;
const VALIDATED: u32 = 28;
const CHOSEN_ANCHOR: u32 = 29;
const FAILURE: u32 = 30;
const TIME: u32 = 31;
const DEPTH: u32 = 32;
const PATH_CERTIFICATES: u32 = 33;
const SUBJECT: u32 = 34;

struct Arrays {
    certificates: u32,
    anchors: u32,
    indexes: u32,
}

pub(super) fn emit<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let parameter_type = linker.classes.load_builtin(BUILDER_PARAMS);
    code.extend([
        W::LocalGet(PARAMETERS),
        W::RefTestNonNull(HeapType::Concrete(parameter_type)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        PARAMETER_ERROR,
        "inappropriate params, must be an instance of PKIXBuilderParameters",
        linker,
        code,
    );
    code.push(W::End);

    let arrays = Arrays {
        certificates: linker.classes.load(CERT_ARRAY)?,
        anchors: linker.classes.load(ANCHOR_ARRAY)?,
        indexes: linker.classes.load("[I")?,
    };
    inputs::collect(caller, &arrays, linker, code)?;
    for (source, target) in [
        (TARGETS, NATIVE_TARGETS),
        (CANDIDATES, NATIVE_CANDIDATES),
        (ANCHOR_CERTS, NATIVE_ANCHORS),
    ] {
        prepare_chain(
            ChainLocals {
                source,
                prepared: PREPARED,
                count: COUNT,
                index: INDEX,
                certificate: CERTIFICATE,
                handle: HANDLE,
            },
            linker,
            code,
        )?;
        code.push(W::LocalSet(target));
    }
    let maximum_depth = virtual_call(BUILDER_PARAMS, "getMaxPathLength", "()I", linker)?;
    let date = virtual_call(PARAMS, "getDate", "()Ljava/util/Date;", linker)?;
    let millis = virtual_call(Builtin::Date, "getTime", "()J", linker)?;
    code.extend([
        W::LocalGet(PARAMETERS),
        W::Call(maximum_depth),
        W::LocalSet(DEPTH),
        W::LocalGet(PARAMETERS),
        W::Call(date),
        W::LocalTee(ELEMENT),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::MIN),
        W::Else,
        W::LocalGet(ELEMENT),
        W::Call(millis),
        W::End,
        W::LocalSet(TIME),
    ]);
    let search = linker.import(Import::CertificatePathNext);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TARGET_INDEX),
        W::LocalGet(TARGETS),
        cast(arrays.certificates),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(NATIVE_TARGETS),
        cast(arrays.certificates),
        W::LocalGet(NATIVE_CANDIDATES),
        cast(arrays.certificates),
        W::LocalGet(NATIVE_ANCHORS),
        cast(arrays.certificates),
        W::LocalGet(TARGET_INDEX),
        W::LocalGet(DEPTH),
        W::LocalGet(TIME),
        W::I32Const(0),
        W::ArrayNewDefault(arrays.indexes),
    ]);
    let spi = instance(Class::PkixBuilderSpi, linker);
    field(spi, 0, 0, code);
    code.extend([
        W::Call(search),
        W::LocalTee(INDICES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    result::try_path(caller, &arrays, linker, code)?;
    // A Java validator can reject an OpenSSL candidate. A JSSE search
    // retains its cursor, so ask for the next path for this same target.
    field(spi, 0, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::BrIf(1)]);
    code.extend([
        W::End,
        W::LocalGet(TARGET_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(TARGET_INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    fail(
        Builtin::Crypto(Class::SunCertPathBuilderError),
        "unable to find valid certification path to requested target",
        linker,
        code,
    );
    let mut locals = vec![PAYLOAD; (SUBJECT - PARAMETERS) as usize];
    for index in [COUNT, INDEX, TARGET_INDEX, POSITION, DEPTH] {
        locals[(index - 2) as usize] = ValType::I32;
    }
    locals[(HANDLE - 2) as usize] = EXTERN;
    locals[(TIME - 2) as usize] = ValType::I64;
    Ok(locals)
}
