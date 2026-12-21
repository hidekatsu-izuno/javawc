//! X.509 revocation lists and Java selection criteria.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    instant::static_call,
    link::NULL_REF,
    streams,
};
use W::*;
const E: BlockType = BlockType::Empty;
const CRL: Builtin = Builtin::Crypto(X509Crl);
const ENTRY: Builtin = Builtin::Crypto(CrlEntry);
const X509: Builtin = Builtin::Crypto(X509Certificate);
const DN: Builtin = Builtin::Crypto(X500Principal);
const BIG: Builtin = Builtin::Crypto(BigInteger);
const COL: Builtin = Builtin::Collections(C::Collection);
const SET: Builtin = Builtin::Collections(C::HashSet);
const DATE: &str = "()Ljava/util/Date;";
const ISSUER: &str = "()Ljavax/security/auth/x500/X500Principal;";
const SINGLE: &str = "(Ljava/math/BigInteger;)Ljava/security/cert/X509CRLEntry;";
const NUMBER: &str = "()Ljava/math/BigInteger;";
const EXT: &str = "(Ljava/lang/String;)[B";
const MANY: &str = "()Ljava/util/Collection;";
const ENCODED: &str = "()[B";
const VERIFY: &str = "(Ljava/security/PublicKey;)V";
const NAMED: &str = "(Ljava/security/PublicKey;Ljava/lang/String;)V";
const PROVIDER: &str = "(Ljava/security/PublicKey;Ljava/security/Provider;)V";
type Code = Vec<W<'static>>;
#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Empty,
    Get(u32),
    Set(u32),
    DateValue(bool),
    Names(bool),
    Add(u8),
    SetNames(bool),
    Match,
    Copy,
    Describe,
    Summary(bool),
    Number(bool),
    Date(i32),
    Binary(i32),
    Algorithm(bool),
    Verify(u8),
    Issuer,
    ByCert,
    Entries(bool),
    Extension(bool),
    Oids(i32),
    Serial,
    Null,
    Reason,
    Equal(bool, bool),
}
impl Method {
    runtime_methods! {
     [pub(super) fn] class,name,descriptor=>Self;
     (X509CrlSelector|CrlEntry,"<init>","()V")=>Self::Empty,
     (X509CrlSelector,"getMinCRL"|"getMaxCRL",NUMBER)=>Self::Get(if name=="getMinCRL"{2}else{3}),
     (X509CrlSelector,"setMinCRLNumber"|"setMaxCRLNumber","(Ljava/math/BigInteger;)V")=>Self::Set(if name=="setMinCRLNumber"{2}else{3}),
     (X509CrlSelector,"getCertificateChecking","()Ljava/security/cert/X509Certificate;")=>Self::Get(5),
     (X509CrlSelector,"setCertificateChecking","(Ljava/security/cert/X509Certificate;)V")=>Self::Set(5),
     (X509CrlSelector,"getDateAndTime",DATE)=>Self::DateValue(false),
     (X509CrlSelector,"setDateAndTime","(Ljava/util/Date;)V")=>Self::DateValue(true),
     (X509CrlSelector,"setIssuers"|"setIssuerNames","(Ljava/util/Collection;)V")=>Self::SetNames(name=="setIssuers"),
     (X509CrlSelector,"addIssuer","(Ljavax/security/auth/x500/X500Principal;)V")=>Self::Add(0),
     (X509CrlSelector,"addIssuerName","(Ljava/lang/String;)V"|"([B)V")=>Self::Add(if descriptor=="([B)V"{2}else{1}),
     (X509CrlSelector,"getIssuers"|"getIssuerNames",MANY)=>Self::Names(name=="getIssuers"),
     (X509CrlSelector,"clone","()Ljava/lang/Object;")=>Self::Copy,
     (X509CrlSelector,"toString",STRING)=>Self::Describe,
     (X509CrlSelector,"match","(Ljava/security/cert/CRL;)Z")=>Self::Match,
     (X509Crl|CrlEntry,"equals","(Ljava/lang/Object;)Z")=>Self::Equal(class==CrlEntry,false),
     (X509Crl|CrlEntry,"hashCode","()I")=>Self::Equal(class==CrlEntry,true),
     (X509Crl,"getIssuerDN","()Ljava/security/Principal;")=>Self::Abstract,
     (X509CrlImpl,"getIssuerDN","()Ljava/security/Principal;")=>Self::Issuer,
     (X509Crl,"getVersion","()I")=>Self::Abstract,
     (X509CrlImpl,"getVersion","()I")=>Self::Number(false),
     (X509Crl,"getThisUpdate"|"getNextUpdate",DATE)=>Self::Abstract,
     (X509CrlImpl,"getThisUpdate"|"getNextUpdate",DATE)=>Self::Date(i32::from(name=="getNextUpdate")),
     (X509Crl,"getSignature"|"getTBSCertList"|"getSigAlgParams",ENCODED)=>Self::Abstract,
     (X509CrlImpl,"getSignature"|"getTBSCertList"|"getSigAlgParams",ENCODED)=>Self::Binary(match name{"getSignature"=>1,"getTBSCertList"=>0,_=>2}),
     (X509Crl,"getSigAlgName"|"getSigAlgOID",STRING)=>Self::Abstract,
     (X509CrlImpl,"getSigAlgName"|"getSigAlgOID",STRING)=>Self::Algorithm(name=="getSigAlgOID"),
     (X509Crl,"verify",VERIFY|NAMED)=>Self::Abstract,
     (X509CrlImpl,"verify",VERIFY|NAMED)=>Self::Verify(if descriptor==VERIFY{0}else{1}),
     (X509Crl,"verify",PROVIDER)=>Self::Verify(2),
     (X509Crl,"getRevokedCertificates","()Ljava/util/Set;")=>Self::Abstract,
     (X509Crl,"getRevokedCertificate",SINGLE)=>Self::Abstract,
     (X509CrlImpl,"getRevokedCertificates","()Ljava/util/Set;")=>Self::Entries(false),
     (X509CrlImpl,"getRevokedCertificate",SINGLE)=>Self::Entries(true),
     (X509Crl,"getRevokedCertificate","(Ljava/security/cert/X509Certificate;)Ljava/security/cert/X509CRLEntry;")=>Self::ByCert,
     (CrlEntry,"getSerialNumber",NUMBER)=>Self::Abstract,
     (CrlEntryImpl,"getSerialNumber",NUMBER)=>Self::Serial,
     (CrlEntry,"getRevocationDate",DATE)=>Self::Abstract,
     (CrlEntryImpl,"getRevocationDate",DATE)=>Self::Date(2),
     (CrlEntry,"getEncoded",ENCODED)=>Self::Abstract,
     (CrlEntryImpl,"getEncoded",ENCODED)=>Self::Binary(3),
     (CrlEntry,"hasExtensions","()Z")=>Self::Abstract,
     (CrlEntryImpl,"hasExtensions","()Z")=>Self::Number(true),
     (CrlEntry,"getCertificateIssuer",ISSUER)=>Self::Null,
     (CrlEntry,"getRevocationReason","()Ljava/security/cert/CRLReason;")=>Self::Reason,
     (Crl|CrlEntry,"toString",STRING)=>Self::Abstract,
     (X509CrlImpl|CrlEntryImpl,"toString",STRING)=>Self::Summary(class==CrlEntryImpl),
     (X509CrlImpl|CrlEntryImpl,"getExtensionValue",EXT)=>Self::Extension(class==CrlEntryImpl),
     (X509CrlImpl|CrlEntryImpl,"getCriticalExtensionOIDs"|"getNonCriticalExtensionOIDs","()Ljava/util/Set;")=>Self::Oids(i32::from(name=="getCriticalExtensionOIDs")),
     (X509CrlImpl|CrlEntryImpl,"hasUnsupportedCriticalExtension","()Z")=>Self::Oids(3),
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(Unreachable),
            Self::Empty => {}
            Self::Null => c.push(RefNull(NULL_REF)),
            Self::Get(i) => field(id, i, 0, c),
            Self::Set(i) => set_field(id, i, [LocalGet(1)], c),
            Self::DateValue(set) => return super::cert_selector::date(id, 4, set, l, c),
            Self::Number(entry) => {
                native(id, c);
                c.extend([
                    I32Const(if entry { 2 } else { 0 }),
                    Call(l.import(Import::CrlInteger)),
                ]);
            }
            Self::Serial => {
                native(id, c);
                c.extend([
                    Call(l.import(Import::CrlSerial)),
                    StructNew(instance(BigInteger, l)),
                ]);
            }
            Self::Date(mode) => {
                native(id, c);
                c.extend([
                    I32Const(mode),
                    Call(l.import(Import::CrlDate)),
                    LocalTee(1),
                    I64Const(i64::MIN),
                    I64Eq,
                    If(E),
                    RefNull(NULL_REF),
                    Return,
                    End,
                    LocalGet(1),
                    crate::wasm::bytecode::date::EMPTY_PENDING,
                    StructNew(l.builtin_instance(Builtin::Date)),
                ]);
                return Ok(vec![ValType::I64]);
            }
            Self::Binary(mode) => {
                native(id, c);
                c.extend([
                    I32Const(mode),
                    I32Const(0),
                    ArrayNewDefault(l.classes.load("[B")?),
                    Call(l.import(Import::CrlBinary)),
                ]);
            }
            Self::Algorithm(oid) => {
                native(id, c);
                c.extend([
                    I32Const(oid as i32),
                    I32Const(0),
                    ArrayNewDefault(l.classes.load("[C")?),
                    Call(l.import(Import::CrlAlgorithm)),
                    StructNew(l.runtime_string()),
                ]);
            }
            Self::Issuer => c.extend([
                LocalGet(0),
                Call(virtual_call(CRL, "getIssuerX500Principal", ISSUER, l)?),
            ]),
            Self::ByCert => c.extend([
                LocalGet(0),
                Call(virtual_call(CRL, "getIssuerX500Principal", ISSUER, l)?),
                LocalGet(1),
                Call(virtual_call(X509, "getIssuerX500Principal", ISSUER, l)?),
                Call(virtual_call(DN, "equals", "(Ljava/lang/Object;)Z", l)?),
                I32Eqz,
                If(E),
                RefNull(NULL_REF),
                Return,
                End,
                LocalGet(0),
                LocalGet(1),
                Call(virtual_call(X509, "getSerialNumber", NUMBER, l)?),
                Call(virtual_call(CRL, "getRevokedCertificate", SINGLE, l)?),
            ]),
            Self::Extension(entry) => {
                native(id, c);
                c.push(I32Const(entry as i32));
                text(1, l, c)?;
                c.extend([
                    I32Const(0),
                    ArrayNewDefault(l.classes.load("[B")?),
                    Call(l.import(Import::CrlExtension)),
                ]);
            }
            Self::Oids(mode) => return super::alternate_names::oids(id, mode, l, c),
            Self::Match => return matches(id, l, c),
            Self::Entries(single) => return entries(id, single, l, c),
            Self::Verify(mode) => return verify(id, mode, l, c),
            Self::Equal(entry, hash) => return equal(id, entry, hash, l, c),
            Self::Reason => return reason(l, c),
            Self::Describe => return describe(id, l, c),
            Self::Summary(entry) => {
                let (owner, label, property, descriptor, date) = if entry {
                    (
                        ENTRY,
                        "X.509 CRL entry, serial ",
                        "getSerialNumber",
                        NUMBER,
                        "getRevocationDate",
                    )
                } else {
                    (
                        CRL,
                        "X.509 CRL, issuer ",
                        "getIssuerX500Principal",
                        ISSUER,
                        "getThisUpdate",
                    )
                };
                c.extend([
                    literal(label, l),
                    LocalGet(0),
                    Call(virtual_call(owner, property, descriptor, l)?),
                    Call(l.object_to_string()?),
                    literal(if entry { ", revoked " } else { ", updated " }, l),
                    LocalGet(0),
                    Call(virtual_call(owner, date, DATE, l)?),
                    Call(l.object_to_string()?),
                    Call(l.concatenate_strings(4)),
                ]);
            }
            Self::Names(principal) => return names(id, principal, l, c),
            Self::SetNames(principal) => return replace(id, principal, l, c),
            Self::Add(kind) => return add(id, kind, l, c),
            Self::Copy => {
                for i in 0..6 {
                    field(id, i, 0, c);
                }
                c.push(StructNew(instance(X509CrlSelector, l)));
            }
        }
        Ok(vec![])
    }
}
fn reject(c: &mut Code) {
    c.extend([If(E), I32Const(0), Return, End]);
}
fn matches<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    c.extend([
        LocalGet(1),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(CRL))),
        I32Eqz,
    ]);
    reject(c);
    field(id, 0, 0, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(2),
        LocalGet(1),
        Call(virtual_call(CRL, "getIssuerX500Principal", ISSUER, l)?),
        Call(virtual_call(COL, "contains", "(Ljava/lang/Object;)Z", l)?),
        I32Eqz,
    ]);
    reject(c);
    c.push(End);
    for (i, op) in [(2, I32LtS), (3, I32GtS)] {
        field(id, i, 0, c);
        c.extend([
            LocalTee(2),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(3),
            RefIsNull,
            If(E),
            LocalGet(1),
            literal("2.5.29.20", l),
            Call(virtual_call(
                Builtin::Crypto(X509Extension),
                "getExtensionValue",
                EXT,
                l,
            )?),
            LocalTee(3),
            RefIsNull,
        ]);
        reject(c);
        c.extend([
            LocalGet(3),
            cast(l.classes.load("[B")?),
            Call(l.import(Import::CrlNumber)),
            LocalTee(4),
            RefIsNull,
        ]);
        reject(c);
        c.extend([
            LocalGet(4),
            StructNew(instance(BigInteger, l)),
            LocalSet(3),
            End,
            LocalGet(3),
            LocalGet(2),
            Call(virtual_call(
                BIG,
                "compareTo",
                "(Ljava/math/BigInteger;)I",
                l,
            )?),
            I32Const(0),
            op,
        ]);
        reject(c);
        c.push(End);
    }
    field(id, 4, 0, c);
    c.extend([LocalTee(2), RefIsNull, I32Eqz, If(E)]);
    for (a, b) in [("getThisUpdate", "before"), ("getNextUpdate", "after")] {
        c.extend([
            LocalGet(1),
            Call(virtual_call(CRL, a, DATE, l)?),
            LocalTee(3),
            RefIsNull,
        ]);
        reject(c);
        c.extend([
            LocalGet(2),
            LocalGet(3),
            Call(virtual_call(Builtin::Date, b, "(Ljava/util/Date;)Z", l)?),
        ]);
        reject(c);
    }
    c.extend([End, I32Const(1)]);
    Ok(vec![PAYLOAD, PAYLOAD, EXTERN])
}
fn entries<R: Read + Seek>(
    id: u32,
    single: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let start = if single { 2 } else { 1 };
    let (entry, index, len) = (start + 1, start + 2, start + 3);
    native(id, c);
    c.extend([
        I32Const(1),
        Call(l.import(Import::CrlInteger)),
        LocalTee(len),
        I32Eqz,
        If(E),
        RefNull(NULL_REF),
        Return,
        End,
    ]);
    if !single {
        new_set(id, start, l, c)?;
    }
    c.push(Loop(E));
    native(id, c);
    c.extend([
        LocalGet(index),
        Call(l.import(Import::CrlEntryAt)),
        StructNew(instance(CrlEntryImpl, l)),
        LocalSet(entry),
    ]);
    if single {
        c.extend([
            LocalGet(entry),
            Call(virtual_call(ENTRY, "getSerialNumber", NUMBER, l)?),
            LocalGet(1),
            Call(virtual_call(BIG, "equals", "(Ljava/lang/Object;)Z", l)?),
            If(E),
            LocalGet(entry),
            Return,
            End,
        ]);
    } else {
        insert(start, entry, l, c)?;
    }
    c.extend([
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalTee(index),
        LocalGet(len),
        I32LtU,
        BrIf(0),
        End,
        LocalGet(start),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}
fn verify<R: Read + Seek>(
    id: u32,
    mode: u8,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let sig = Builtin::Crypto(Signature);
    let slot = if mode == 0 { 2 } else { 3 };
    c.extend([
        LocalGet(0),
        Call(virtual_call(CRL, "getSigAlgName", STRING, l)?),
    ]);
    let open = Call(static_call(
        id,
        sig,
        "getInstance",
        "(Ljava/lang/String;)Ljava/security/Signature;",
        l,
    )?);
    if mode == 0 {
        c.push(open)
    } else {
        c.extend([
            LocalSet(slot),
            LocalGet(2),
            RefIsNull,
            If(BlockType::Result(PAYLOAD)),
            LocalGet(slot),
            open,
            Else,
            LocalGet(slot),
            LocalGet(2),
            Call(static_call(
                id,
                sig,
                "getInstance",
                if mode == 1 {
                    "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Signature;"
                } else {
                    "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/Signature;"
                },
                l,
            )?),
            End,
        ]);
    }
    c.extend([
        LocalTee(slot),
        LocalGet(1),
        Call(virtual_call(sig, "initVerify", VERIFY, l)?),
        LocalGet(slot),
        LocalGet(0),
        Call(virtual_call(CRL, "getTBSCertList", ENCODED, l)?),
        Call(virtual_call(sig, "update", "([B)V", l)?),
        LocalGet(slot),
        LocalGet(0),
        Call(virtual_call(CRL, "getSignature", ENCODED, l)?),
        Call(virtual_call(sig, "verify", "([B)Z", l)?),
        I32Eqz,
    ]);
    fail_if(Builtin::Crypto(SignatureException), l, c);
    Ok(vec![PAYLOAD])
}
fn equal<R: Read + Seek>(
    id: u32,
    entry: bool,
    hash: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let owner = if entry { ENTRY } else { CRL };
    let encode = Call(virtual_call(owner, "getEncoded", ENCODED, l)?);
    if !hash {
        c.extend([
            LocalGet(0),
            LocalGet(1),
            RefEq,
            If(E),
            I32Const(1),
            Return,
            End,
            LocalGet(1),
            RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(owner))),
            I32Eqz,
        ]);
        reject(c);
    }
    exceptions::open_catch(c);
    c.extend([LocalGet(0), encode.clone()]);
    if hash {
        let bytes = l.classes.load("[B")?;
        c.extend([
            LocalSet(1),
            Block(E),
            Loop(E),
            LocalGet(2),
            I32Const(1),
            I32Add,
            LocalTee(2),
            LocalGet(1),
            cast(bytes),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(3),
            LocalGet(1),
            cast(bytes),
            LocalGet(2),
            ArrayGetS(bytes),
            LocalGet(2),
            I32Mul,
            I32Add,
            LocalSet(3),
            Br(0),
            End,
            End,
            LocalGet(3),
        ]);
    } else {
        c.extend([
            LocalGet(1),
            encode,
            Call(static_call(
                id,
                Builtin::Streams(streams::Class::Arrays),
                "equals",
                "([B[B)Z",
                l,
            )?),
        ]);
    }
    c.push(Return);
    exceptions::close_catch(c);
    let error = if hash { 1 } else { 2 };
    c.extend([
        LocalTee(error),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Crypto(CrlError)))),
        I32Eqz,
        If(E),
        LocalGet(error),
        Throw(exceptions::TAG),
        End,
        I32Const(0),
    ]);
    Ok(if hash {
        vec![PAYLOAD, ValType::I32, ValType::I32]
    } else {
        vec![PAYLOAD]
    })
}
fn reason<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let b = l.classes.load("[B")?;
    let a = l.classes.load("[Ljava/security/cert/CRLReason;")?;
    c.extend([
        LocalGet(0),
        literal("2.5.29.21", l),
        Call(virtual_call(
            Builtin::Crypto(X509Extension),
            "getExtensionValue",
            EXT,
            l,
        )?),
        LocalTee(1),
        RefIsNull,
        If(E),
        RefNull(NULL_REF),
        Return,
        End,
        LocalGet(1),
        cast(b),
        ArrayLen,
        I32Const(5),
        I32Ne,
        If(E),
        RefNull(NULL_REF),
        Return,
        End,
    ]);
    for (i, x) in [4, 3, 10, 1].into_iter().enumerate() {
        c.extend([
            LocalGet(1),
            cast(b),
            I32Const(i as i32),
            ArrayGetU(b),
            I32Const(x),
            I32Ne,
            If(E),
            RefNull(NULL_REF),
            Return,
            End,
        ]);
    }
    c.extend([
        LocalGet(1),
        cast(b),
        I32Const(4),
        ArrayGetU(b),
        LocalTee(2),
        I32Const(super::revoked::REASONS.len() as i32),
        I32GeU,
        If(E),
        I32Const(0),
        LocalSet(2),
        End,
    ]);
    crate::wasm::bytecode::enums::values(Builtin::Crypto(CrlReason), l, c)?;
    c.extend([cast(a), LocalGet(2), ArrayGet(a)]);
    Ok(vec![PAYLOAD, ValType::I32])
}
fn new_set<R: Read + Seek>(id: u32, slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (ty, init) = collections::constructor(id, SET, "()V", l)?;
    c.extend([StructNewDefault(ty), LocalTee(slot), Call(init)]);
    Ok(())
}
fn insert<R: Read + Seek>(slot: u32, value: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(slot),
        LocalGet(value),
        Call(virtual_call(COL, "add", "(Ljava/lang/Object;)Z", l)?),
        Drop,
    ]);
    Ok(())
}
const SELECTOR: Builtin = Builtin::Crypto(X509CrlSelector);
const ITER: Builtin = Builtin::Collections(C::Iterator);
fn walk<R: Read + Seek>(
    source: u32,
    it: u32,
    item: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(source),
        Call(virtual_call(COL, "iterator", "()Ljava/util/Iterator;", l)?),
        LocalSet(it),
        Block(E),
        Loop(E),
        LocalGet(it),
        Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(it),
        Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        LocalSet(item),
    ]);
    Ok(())
}
fn finish(c: &mut Code) {
    c.extend([Br(0), End, End]);
}
fn names<R: Read + Seek>(
    id: u32,
    principal: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    field(id, u32::from(!principal), 0, c);
    c.extend([
        LocalTee(1),
        RefIsNull,
        If(E),
        RefNull(NULL_REF),
        Return,
        End,
    ]);
    if principal {
        c.extend([
            LocalGet(1),
            Call(static_call(
                id,
                Builtin::Collections(C::Collections),
                "unmodifiableCollection",
                "(Ljava/util/Collection;)Ljava/util/Collection;",
                l,
            )?),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    new_set(id, 2, l, c)?;
    walk(1, 3, 4, l, c)?;
    let b = l.classes.load("[B")?;
    c.extend([LocalGet(4), RefTestNonNull(HeapType::Concrete(b)), If(E)]);
    clone_array(b, 4, 5, 6, false, c);
    c.extend([LocalGet(5), LocalSet(4), End]);
    insert(2, 4, l, c)?;
    finish(c);
    c.push(LocalGet(2));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}
fn add<R: Read + Seek>(id: u32, kind: u8, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    if kind == 0 {
        c.extend([
            LocalGet(1),
            LocalSet(2),
            LocalGet(1),
            Call(virtual_call(DN, "getEncoded", ENCODED, l)?),
            LocalSet(3),
        ]);
    } else {
        let (ty, init) = collections::constructor(
            id,
            DN,
            if kind == 1 {
                "(Ljava/lang/String;)V"
            } else {
                "([B)V"
            },
            l,
        )?;
        c.push(Block(E));
        exceptions::open_catch(c);
        c.extend([
            StructNewDefault(ty),
            LocalTee(2),
            LocalGet(1),
            Call(init),
            Br(2),
        ]);
        exceptions::close_catch(c);
        c.extend([
            LocalTee(2),
            RefTestNonNull(HeapType::Concrete(
                l.exception(Builtin::IllegalArgumentException),
            )),
            I32Eqz,
            If(E),
            LocalGet(2),
            Throw(exceptions::TAG),
            End,
        ]);
        throw(Builtin::IOException, l, c);
        c.push(End);
        if kind == 1 {
            c.extend([LocalGet(1), LocalSet(3)]);
        } else {
            clone_array(l.classes.load("[B")?, 1, 3, 5, false, c);
        }
    }
    // Publish a fresh pair of sets on mutation, so clones and prior views keep their contents.
    for i in 0..2 {
        new_set(id, 4, l, c)?;
        field(id, i, 0, c);
        c.extend([RefIsNull, I32Eqz, If(E), LocalGet(4)]);
        field(id, i, 0, c);
        c.extend([
            Call(virtual_call(COL, "addAll", "(Ljava/util/Collection;)Z", l)?),
            Drop,
            End,
        ]);
        insert(4, i + 2, l, c)?;
        set_field(id, i, [LocalGet(4)], c);
    }
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
fn replace<R: Read + Seek>(
    id: u32,
    principal: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    c.extend([
        StructNewDefault(instance(X509CrlSelector, l)),
        LocalSet(2),
        LocalGet(1),
        RefIsNull,
        I32Eqz,
        If(E),
    ]);
    walk(1, 3, 4, l, c)?;
    if principal {
        c.extend([LocalGet(2), LocalGet(4)]);
        let dn = l.classes.load_builtin(DN);
        l.checked_cast(dn, 4, c);
        c.push(Call(virtual_call(
            SELECTOR,
            "addIssuer",
            "(Ljavax/security/auth/x500/X500Principal;)V",
            l,
        )?));
    } else {
        c.extend([
            LocalGet(4),
            RefTestNonNull(HeapType::Concrete(l.runtime_string())),
            If(E),
            LocalGet(2),
            LocalGet(4),
            Call(virtual_call(
                SELECTOR,
                "addIssuerName",
                "(Ljava/lang/String;)V",
                l,
            )?),
            Else,
            LocalGet(4),
            RefTestNonNull(HeapType::Concrete(l.classes.load("[B")?)),
            I32Eqz,
        ]);
        fail_if(Builtin::IOException, l, c);
        c.extend([
            LocalGet(2),
            LocalGet(4),
            Call(virtual_call(SELECTOR, "addIssuerName", "([B)V", l)?),
            End,
        ]);
    }
    finish(c);
    c.push(End);
    for i in 0..2 {
        c.extend([LocalGet(0), cast(id)]);
        field(id, i, 2, c);
        c.push(StructSet {
            struct_type_index: id,
            field_index: i,
        });
    }
    Ok(vec![PAYLOAD; 3])
}
fn describe<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let concat = Call(l.concatenate_strings(4));
    c.extend([literal("X509CRLSelector: [\n", l), LocalSet(1)]);
    field(id, 1, 0, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(1),
        literal("  IssuerNames:\n", l),
        Call(l.concatenate_strings(2)),
        LocalSet(1),
    ]);
    walk(2, 3, 4, l, c)?;
    c.extend([
        LocalGet(1),
        literal("    ", l),
        LocalGet(4),
        Call(l.object_to_string()?),
        literal("\n", l),
        concat.clone(),
        LocalSet(1),
    ]);
    finish(c);
    c.push(End);
    for (i, label) in [
        (2, "  minCRLNumber: "),
        (3, "  maxCRLNumber: "),
        (4, "  dateAndTime: "),
        (5, "  Certificate being checked: "),
    ] {
        field(id, i, 0, c);
        c.extend([
            LocalTee(2),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(1),
            literal(label, l),
            LocalGet(2),
            Call(l.object_to_string()?),
            literal("\n", l),
            concat.clone(),
            LocalSet(1),
            End,
        ]);
    }
    c.extend([LocalGet(1), literal("]", l), Call(l.concatenate_strings(2))]);
    Ok(vec![PAYLOAD; 4])
}
