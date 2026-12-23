//! DOM key-information factory, opaque OpenPGP material and URI references.
use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{http, instant::static_call, security_domain::Class as Security},
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use anyhow::Context;
use crate::wasm::bytecode::Code;
const EMPTY: BlockType = BlockType::Empty;
const PROVIDER: Builtin = Builtin::SecurityDomain(Security::Provider);
const DEREF: &str =
    "(Ljavax/xml/crypto/URIReference;Ljavax/xml/crypto/XMLCryptoContext;)Ljavax/xml/crypto/Data;";
const URI_ERR: Builtin = Builtin::Crypto(XmlUriError);

#[derive(Clone, Copy)]
pub(crate) enum Method {
    Provider(u8),
    Pgp(u32),
    Retrieval(bool),
    External,
    Marshal,
    Here,
    Resolver,
    Dereference,
    Resolve,
    Iterator,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Provider(mode) => return provider(mode, XmlKeyFactoryImpl, l, c),
            Self::Pgp(n) => {
                nonnull(1, l, c);
                if n == 2 {
                    c.push(NONE);
                } else {
                    nullable_bytes(1, l, c)?;
                }
                match n {
                    1 => c.push(NONE),
                    2 => nullable_bytes(1, l, c)?,
                    _ => nullable_bytes(2, l, c)?,
                }
                c.extend([Call(l.import(Import::XmlDsigPgp)), Tee(n + 1), W::RefIsNull]);
                fail_if(ARGUMENT, l, c);
                c.push(Get(n + 1));
                if n != 1 {
                    c.extend([
                        Get(n),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        NONE,
                        W::Else,
                    ]);
                    collections::snapshot_list(l, c, |l, c| list_array(n, false, l, c))?;
                    c.push(W::End);
                } else {
                    c.push(NONE);
                }
                c.push(W::StructNew(instance(XmlPgpImpl, l)));
                return Ok(vec![EXTERN]);
            }
            Self::External => {
                field(class, 1, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                collections::snapshot_list(l, c, |l, c| {
                    array_template("[Ljava/lang/Object;", l, c)
                })?;
                c.push(W::Else);
                field(class, 1, 0, c);
                c.push(W::End);
            }
            Self::Retrieval(full) => {
                nonnull(1, l, c);
                c.extend([
                    Get(1),
                    Call(static_call(
                        class,
                        Builtin::Http(http::Class::Uri),
                        "create",
                        "(Ljava/lang/String;)Ljava/net/URI;",
                        l,
                    )?),
                    W::Drop,
                ]);
                text(1, false, l, c)?;
                if full {
                    text(2, true, l, c)?;
                    list_array(3, true, l, c)?;
                } else {
                    c.extend([NONE, NONE]);
                }
                let tmp = if full { 4 } else { 2 };
                c.extend([
                    Call(l.import(Import::XmlDsigRetrieval)),
                    Tee(tmp),
                    W::RefIsNull,
                ]);
                fail_if(Builtin::ClassCastException, l, c);
                c.extend([Get(tmp), W::StructNew(instance(XmlRetrievalImpl, l))]);
                return Ok(vec![EXTERN]);
            }
            Self::Here => c.push(NONE),
            Self::Resolver => c.push(W::StructNewDefault(instance(XmlDereferencerImpl, l))),
            Self::Marshal => {
                nonnull(1, l, c);
                let dom = instance(XmlDomStructure, l);
                c.extend([
                    Get(1),
                    W::RefTestNonNull(HeapType::Concrete(dom)),
                    W::I32Eqz,
                ]);
                fail_if(Builtin::ClassCastException, l, c);
                field(dom, 0, 1, c);
                c.extend([
                    Set(3),
                    Get(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(EMPTY),
                    Get(2),
                    literal("http://www.w3.org/2000/09/xmldsig#", l),
                    Get(2),
                    Call(virtual_call(
                        Builtin::Crypto(XmlContext),
                        "getDefaultNamespacePrefix",
                        GET_STRING,
                        l,
                    )?),
                    Call(virtual_call(
                        Builtin::Crypto(XmlContext),
                        "getNamespacePrefix",
                        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                        l,
                    )?),
                    Set(4),
                    W::End,
                ]);
                native(class, c);
                node_handle(3, l, c);
                text(4, true, l, c)?;
                c.push(Call(l.import(Import::XmlDsigMarshalKey)));
                fail_if(MARSHAL, l, c);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Dereference => {
                nonnull(1, l, c);
                c.extend([
                    Get(1),
                    Call(virtual_call(
                        Builtin::Crypto(XmlContext),
                        "getURIDereferencer",
                        "()Ljavax/xml/crypto/URIDereferencer;",
                        l,
                    )?),
                    Tee(2),
                    W::RefIsNull,
                    W::If(EMPTY),
                    W::StructNewDefault(instance(XmlDereferencerImpl, l)),
                    Set(2),
                    W::End,
                    Get(2),
                    Get(0),
                    Get(1),
                    Call(virtual_call(
                        Builtin::Crypto(XmlDereferencer),
                        "dereference",
                        DEREF,
                        l,
                    )?),
                    Set(3),
                    Get(0),
                    Call(virtual_call(
                        Builtin::Crypto(XmlRetrieval),
                        "getTransforms",
                        GET_LIST,
                        l,
                    )?),
                    Call(virtual_call(
                        Builtin::Collections(Collection::List),
                        "size",
                        "()I",
                        l,
                    )?),
                ]);
                // No result may be returned without applying the requested transforms.
                fail_if(URI_ERR, l, c);
                c.push(Get(3));
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Resolve => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                c.extend([
                    Get(1),
                    Call(virtual_call(
                        Builtin::Crypto(XmlUriReference),
                        "getURI",
                        GET_STRING,
                        l,
                    )?),
                    Tee(3),
                    W::RefIsNull,
                ]);
                fail_if(URI_ERR, l, c);
                c.extend([
                    Get(3),
                    literal("#", l),
                    Call(virtual_call(
                        Builtin::String,
                        "startsWith",
                        "(Ljava/lang/String;)Z",
                        l,
                    )?),
                    W::I32Eqz,
                    Get(2),
                    W::RefTestNonNull(HeapType::Concrete(instance(XmlDomContext, l))),
                    W::I32Eqz,
                    W::I32Or,
                ]);
                fail_if(URI_ERR, l, c);
                c.extend([
                    Get(2),
                    Get(3),
                    W::I32Const(1),
                    Call(virtual_call(
                        Builtin::String,
                        "substring",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    Call(virtual_call(
                        Builtin::Crypto(XmlDomContext),
                        "getElementById",
                        "(Ljava/lang/String;)Lorg/w3c/dom/Element;",
                        l,
                    )?),
                    Tee(3),
                    W::RefIsNull,
                ]);
                fail_if(URI_ERR, l, c);
                c.extend([
                    Get(3),
                    Call(static_call(
                        class,
                        Builtin::Collections(Collection::Collections),
                        "singletonList",
                        "(Ljava/lang/Object;)Ljava/util/List;",
                        l,
                    )?),
                    W::StructNew(instance(XmlNodeSetImpl, l)),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Iterator => {
                field(class, 0, 0, c);
                c.extend([
                    Call(virtual_call(
                        Builtin::Collections(Collection::List),
                        "iterator",
                        "()Ljava/util/Iterator;",
                        l,
                    )?),
                ]);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn provider<R: Read + Seek>(mode: u8, factory: Class, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    if mode != 0 {
        nonnull(0, l, c);
        nonnull(1, l, c);
        c.push(Get(1));
        if mode == 2 {
            c.push(Call(virtual_call(PROVIDER, "getName", GET_STRING, l)?));
        }
        c.extend([literal("XMLDSig", l), Call(l.string_equals()), W::I32Eqz]);
        fail_if(
            Builtin::Crypto(if mode == 1 { NoProvider } else { NoMechanism }),
            l,
            c,
        );
        c.extend([
            Get(0),
            literal("DOM", l),
            Call(l.string_equals()),
            W::I32Eqz,
        ]);
        fail_if(Builtin::Crypto(NoMechanism), l, c);
        c.push(W::StructNew(instance(factory, l)));
        return Ok(vec![]);
    }
    let cached = l
        .object_constant(
            Builtin::SecurityDomain(Security::Security),
            "xmlDsigProvider",
        )
        .index;
    let owner = instance(XmlDsigProvider, l);
    let base = l.classes.load_builtin(PROVIDER);
    let init = l
        .construct(
            owner,
            &MethodRef {
                class: PROVIDER.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;DLjava/lang/String;)V".into(),
            },
            base,
            owner,
        )?
        .context("XMLDSig provider constructor")?;
    c.extend([
        W::GlobalGet(cached),
        W::RefIsNull,
        W::If(EMPTY),
        W::StructNewDefault(owner),
        Tee(1),
        literal("XMLDSig", l),
        W::F64Const((l.classes.target_release() as f64).into()),
        literal("XML signature provider", l),
        Call(init),
        Get(1),
        W::GlobalSet(cached),
        W::End,
        W::GlobalGet(cached),
    ]);
    Ok(vec![PAYLOAD])
}
