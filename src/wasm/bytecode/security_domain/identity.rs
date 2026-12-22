//! Legacy java.security identities and the original Certificate interface.
use super::{Class, Class::*, permission::store};
use crate::java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::{object_string, word},
    crypto::Class as Crypto,
    documents::{cast, field, nonnull, throw, virtual_call, virtual_call_from},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const NAME: u32 = 0;
const SCOPE: u32 = 1;
const INFO: u32 = 2;
const KEY: u32 = 3;
const CERTS: u32 = 4;
const PRIVATE: u32 = 5;
const E: BlockType = BlockType::Empty;
const REF: BlockType = BlockType::Result(PAYLOAD);
const TEXT: &str = "()Ljava/lang/String;";
const GET_KEY: &str = "()Ljava/security/PublicKey;";
const SET_KEY: &str = "(Ljava/security/PublicKey;)V";
const GET_PRIVATE: &str = "()Ljava/security/PrivateKey;";
const IDENT: &str = "(Ljava/lang/String;)Ljava/security/Identity;";
const ADD: &str = "(Ljava/security/Identity;)V";
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const STRING: Builtin = Builtin::String;
const PRINCIPAL: &str = "()Ljava/security/Principal;";
type Code = Vec<W<'static>>;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Init(u8),
    Get(u32),
    SetKey,
    SetInfo,
    SetPair,
    Add,
    Remove,
    Certificates,
    Equals,
    IdentityEquals,
    Hash,
    Text(Class),
    Details,
    GetScope,
    SetScope,
    Find,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (LegacyCertificate,"getGuarantor"|"getPrincipal",PRINCIPAL)=>Self::Abstract,
        (LegacyCertificate,"getPublicKey",GET_KEY)=>Self::Abstract,
        (LegacyCertificate,"getFormat",TEXT)=>Self::Abstract,
        (LegacyCertificate,"encode","(Ljava/io/OutputStream;)V")=>Self::Abstract,
        (LegacyCertificate,"decode","(Ljava/io/InputStream;)V")=>Self::Abstract,
        (LegacyCertificate,"toString","(Z)Ljava/lang/String;")=>Self::Abstract,
        (Identity|IdentityScope|Signer,"<init>","()V")=>Self::Init(0),
        (Identity|IdentityScope|Signer,"<init>","(Ljava/lang/String;)V")=>Self::Init(1),
        (Identity|IdentityScope|Signer,"<init>","(Ljava/lang/String;Ljava/security/IdentityScope;)V")=>Self::Init(2),
        (Identity,"getName",TEXT)=>Self::Get(NAME),
        (Identity,"getScope","()Ljava/security/IdentityScope;")=>Self::Get(SCOPE),
        (Identity,"getInfo",TEXT)=>Self::Get(INFO),
        (Identity,"setInfo","(Ljava/lang/String;)V")=>Self::SetInfo,
        (Identity,"getPublicKey",GET_KEY)=>Self::Get(KEY),
        (Identity,"setPublicKey",SET_KEY)=>Self::SetKey,
        (Identity,"addCertificate","(Ljava/security/Certificate;)V")=>Self::Add,
        (Identity,"removeCertificate","(Ljava/security/Certificate;)V")=>Self::Remove,
        (Identity,"certificates","()[Ljava/security/Certificate;")=>Self::Certificates,
        (Identity,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
        (Identity,"identityEquals","(Ljava/security/Identity;)Z")=>Self::IdentityEquals,
        (Identity,"hashCode","()I")=>Self::Hash,
        (Identity,"toString",TEXT)=>Self::Text(Identity),
        (IdentityScope,"toString",TEXT)=>Self::Text(IdentityScope),
        (Signer,"toString",TEXT)=>Self::Text(Signer),
        (Identity,"toString","(Z)Ljava/lang/String;")=>Self::Details,
        (Signer,"getPrivateKey",GET_PRIVATE)=>Self::Get(PRIVATE),
        (Signer,"setKeyPair","(Ljava/security/KeyPair;)V")=>Self::SetPair,
        (IdentityScope,"getSystemScope","()Ljava/security/IdentityScope;")=>Self::GetScope,
        (IdentityScope,"setSystemScope","(Ljava/security/IdentityScope;)V")=>Self::SetScope,
        (IdentityScope,"size","()I")=>Self::Abstract,
        (IdentityScope,"getIdentity",IDENT|"(Ljava/security/PublicKey;)Ljava/security/Identity;")=>Self::Abstract,
        (IdentityScope,"getIdentity","(Ljava/security/Principal;)Ljava/security/Identity;")=>Self::Find,
        (IdentityScope,"addIdentity"|"removeIdentity",ADD)=>Self::Abstract,
        (IdentityScope,"identities","()Ljava/util/Enumeration;")=>Self::Abstract,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Init(0) | Self::IdentityEquals => PROTECTED,
            Self::Get(NAME | SCOPE) | Self::Equals | Self::SetPair => PUBLIC | FINAL,
            Self::GetScope => PUBLIC | STATIC,
            Self::SetScope => PROTECTED | STATIC,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let id = l.classes.load_builtin(Identity.builtin());
        let scope = IdentityScope.builtin();
        let key = Builtin::Crypto(Crypto::Key);
        match self {
            Self::Abstract => c.push(Unreachable),
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Init(args) => {
                store(
                    id,
                    NAME,
                    0,
                    if args == 0 {
                        Call(word("restoring...", l))
                    } else {
                        LocalGet(1)
                    },
                    c,
                );
                store(
                    id,
                    INFO,
                    0,
                    Call(word("No further information available.", l)),
                    c,
                );
                if args == 2 {
                    c.extend([
                        LocalGet(2),
                        RefIsNull,
                        I32Eqz,
                        If(E),
                        LocalGet(2),
                        LocalGet(0),
                        Call(virtual_call(scope, "addIdentity", ADD, l)?),
                        End,
                    ]);
                    store(id, SCOPE, 0, LocalGet(2), c);
                }
            }
            Self::GetScope => c.push(GlobalGet(l.identity_scope_slot(class))),
            Self::SetScope => c.extend([LocalGet(0), GlobalSet(l.identity_scope_slot(class))]),
            Self::Find => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(
                        Builtin::Crypto(Crypto::Principal),
                        "getName",
                        TEXT,
                        l,
                    )?),
                    Call(virtual_call(scope, "getIdentity", IDENT, l)?),
                ]);
            }
            Self::SetInfo => store(id, INFO, 0, LocalGet(1), c),
            Self::SetPair => {
                nonnull(1, l, c);
                let pair = Builtin::Crypto(Crypto::KeyPair);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(pair, "getPublic", GET_KEY, l)?),
                    LocalTee(2),
                    RefIsNull,
                    LocalGet(1),
                    Call(virtual_call(pair, "getPrivate", GET_PRIVATE, l)?),
                    LocalTee(3),
                    RefIsNull,
                    I32Or,
                    If(E),
                ]);
                throw(Builtin::Crypto(Crypto::InvalidParameter), l, c);
                c.extend([
                    End,
                    LocalGet(0),
                    LocalGet(2),
                    Call(virtual_call(
                        Identity.builtin(),
                        "setPublicKey",
                        SET_KEY,
                        l,
                    )?),
                ]);
                store(class, PRIVATE, 0, LocalGet(3), c);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Add | Self::SetKey => {
                let (list, init) = collections::constructor(class, LIST, "()V", l)?;
                if matches!(self, Self::Add) {
                    field(id, CERTS, 0, c);
                    c.extend([RefIsNull, If(E)]);
                } else {
                    store(id, KEY, 0, LocalGet(1), c);
                }
                store(id, CERTS, 0, StructNewDefault(list), c);
                field(id, CERTS, 0, c);
                c.push(Call(init));
                if matches!(self, Self::SetKey) {
                    return Ok(vec![]);
                }
                c.push(End);
                nonnull(1, l, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        LegacyCertificate.builtin(),
                        "getPublicKey",
                        GET_KEY,
                        l,
                    )?),
                    LocalSet(2),
                ]);
                field(id, KEY, 0, c);
                c.extend([LocalTee(3), RefIsNull, If(E)]);
                store(id, KEY, 0, LocalGet(2), c);
                c.push(Else);
                nonnull(2, l, c);
                let format = virtual_call(key, "getFormat", TEXT, l)?;
                let encoded = virtual_call(key, "getEncoded", "()[B", l)?;
                c.extend([
                    LocalGet(3),
                    Call(format),
                    LocalTee(4),
                    RefIsNull,
                    LocalGet(2),
                    Call(format),
                    LocalTee(5),
                    RefIsNull,
                    I32Xor,
                    LocalGet(4),
                    RefIsNull,
                    I32Eqz,
                    If(BlockType::Result(ValType::I32)),
                    LocalGet(4),
                    LocalGet(5),
                    Call(virtual_call(
                        STRING,
                        "equalsIgnoreCase",
                        "(Ljava/lang/String;)Z",
                        l,
                    )?),
                    I32Eqz,
                    Else,
                    I32Const(0),
                    End,
                    I32Or,
                    I32Eqz,
                    If(BlockType::Result(ValType::I32)),
                    LocalGet(3),
                    Call(encoded),
                    LocalGet(2),
                    Call(encoded),
                    Call(static_call(
                        class,
                        Builtin::Objects,
                        "deepEquals",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                        l,
                    )?),
                    I32Eqz,
                    Else,
                    I32Const(1),
                    End,
                    If(E),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::Crypto(Crypto::KeyManagement)),
                    Call(word("public key different from cert public key", l)),
                    c,
                );
                c.extend([End, End]);
                field(id, CERTS, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
                    Drop,
                ]);
                return Ok(vec![PAYLOAD; 4]);
            }
            Self::Remove => {
                field(id, CERTS, 0, c);
                c.extend([RefIsNull, I32Eqz, If(E)]);
                field(id, CERTS, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(LIST, "remove", "(Ljava/lang/Object;)Z", l)?),
                    Drop,
                    End,
                ]);
            }
            Self::Certificates => {
                let a = l.classes.load("[Ljava/security/Certificate;")?;
                field(id, CERTS, 0, c);
                c.extend([RefIsNull, If(REF), I32Const(0), ArrayNewDefault(a), Else]);
                field(id, CERTS, 0, c);
                c.extend([
                    I32Const(0),
                    ArrayNewDefault(a),
                    Call(virtual_call(
                        LIST,
                        "toArray",
                        "([Ljava/lang/Object;)[Ljava/lang/Object;",
                        l,
                    )?),
                    End,
                ]);
            }
            Self::Hash => {
                field(id, NAME, 0, c);
                c.push(Call(virtual_call(STRING, "hashCode", "()I", l)?));
            }
            Self::Equals => {
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    RefEq,
                    If(E),
                    I32Const(1),
                    Return,
                    End,
                    LocalGet(1),
                ]);
                l.type_test(id, c);
                c.extend([I32Eqz, If(E), I32Const(0), Return, End]);
                for i in [0, 1] {
                    name(id, i, true, l, c);
                }
                c.extend([
                    Call(l.string_equals()),
                    If(E),
                    I32Const(1),
                    Return,
                    End,
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call_from(
                        id,
                        Identity.builtin(),
                        "identityEquals",
                        "(Ljava/security/Identity;)Z",
                        l,
                    )?),
                ]);
            }
            Self::IdentityEquals => {
                nonnull(1, l, c);
                for i in [0, 1] {
                    field(id, NAME, i, c);
                }
                c.extend([
                    Call(virtual_call(
                        STRING,
                        "equalsIgnoreCase",
                        "(Ljava/lang/String;)Z",
                        l,
                    )?),
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for i in [0, 1] {
                    field(id, KEY, i, c);
                }
                c.push(Call(static_call(
                    class,
                    Builtin::Objects,
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                    l,
                )?));
            }
            Self::Text(kind) => {
                if kind == Signer {
                    c.push(Call(word("[Signer]", l)));
                }
                name(id, 0, false, l, c);
                if kind == Signer {
                    c.push(Call(l.concatenate_strings(2)));
                }
                if kind == IdentityScope {
                    c.extend([
                        Call(word("[", l)),
                        LocalGet(0),
                        Call(virtual_call(scope, "size", "()I", l)?),
                        Call(static_call(
                            class,
                            STRING,
                            "valueOf",
                            "(I)Ljava/lang/String;",
                            l,
                        )?),
                        Call(word("]", l)),
                        Call(l.concatenate_strings(4)),
                    ]);
                }
            }
            Self::Details => return details(id, l, c),
        }
        Ok(vec![])
    }
}
fn name<R: Read + Seek>(id: u32, i: u32, full: bool, l: &mut Linker<R>, c: &mut Code) {
    field(id, SCOPE, i, c);
    c.extend([RefIsNull, If(REF)]);
    field(id, NAME, i, c);
    c.push(Else);
    field(id, NAME, i, c);
    c.push(Call(word(if full { "." } else { "[" }, l)));
    field(id, SCOPE, i, c);
    c.extend([
        cast(id),
        StructGet {
            struct_type_index: id,
            field_index: NAME,
        },
    ]);
    if !full {
        c.push(Call(word("]", l)));
    }
    c.extend([Call(l.concatenate_strings(if full { 3 } else { 4 })), End]);
}
fn details<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let signer = l.classes.load_builtin(Signer.builtin());
    c.extend([
        LocalGet(0),
        Call(virtual_call(Identity.builtin(), "toString", TEXT, l)?),
        LocalSet(2),
        LocalGet(1),
        I32Eqz,
        If(E),
        LocalGet(2),
        Return,
        End,
        LocalGet(2),
        Call(word("\n", l)),
        LocalGet(0),
    ]);
    l.type_test(signer, c);
    c.extend([
        If(REF),
        LocalGet(0),
        Call(virtual_call(
            Identity.builtin(),
            "getPublicKey",
            GET_KEY,
            l,
        )?),
        RefIsNull,
    ]);
    field(signer, PRIVATE, 0, c);
    c.extend([
        RefIsNull,
        I32Or,
        If(REF),
        Call(word("\tno keys", l)),
        Else,
        Call(word("\tpublic and private keys initialized", l)),
        End,
        Else,
    ]);
    field(id, KEY, 0, c);
    c.extend([
        RefIsNull,
        If(REF),
        Call(word("\tno public key", l)),
        Else,
        Call(word("\tpublic key initialized", l)),
        End,
        End,
        Call(word("\n", l)),
    ]);
    field(id, CERTS, 0, c);
    c.extend([
        LocalTee(3),
        RefIsNull,
        If(REF),
        Call(word("\tno certificates", l)),
        Else,
        Call(word("\tcertificates: \n", l)),
        End,
        Call(l.concatenate_strings(5)),
        LocalSet(2),
        LocalGet(3),
        RefIsNull,
        I32Eqz,
        If(E),
        Block(E),
        Loop(E),
        LocalGet(4),
        LocalGet(3),
        Call(virtual_call(LIST, "size", "()I", l)?),
        I32GeU,
        BrIf(1),
        LocalGet(3),
        LocalGet(4),
        Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        LocalSet(5),
        LocalGet(2),
        Call(word("\tcertificate ", l)),
        LocalGet(4),
        I32Const(1),
        I32Add,
        LocalTee(4),
        Call(static_call(
            id,
            STRING,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?),
    ]);
    for (label, method) in [
        ("\tfor  : ", "getPrincipal"),
        ("\n\t\t\tfrom : ", "getGuarantor"),
    ] {
        c.extend([
            Call(word(label, l)),
            LocalGet(5),
            Call(virtual_call(
                LegacyCertificate.builtin(),
                method,
                PRINCIPAL,
                l,
            )?),
            LocalSet(6),
        ]);
        object_string(6, l, c)?;
    }
    c.extend([
        Call(word("\n", l)),
        Call(l.concatenate_strings(8)),
        LocalSet(2),
        Br(0),
        End,
        End,
        End,
        LocalGet(2),
        Call(word("\n\t", l)),
    ]);
    field(id, INFO, 0, c);
    c.extend([
        LocalTee(3),
        RefIsNull,
        If(REF),
        Call(word("no additional information available.", l)),
        Else,
        LocalGet(3),
        End,
        Call(l.concatenate_strings(3)),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
