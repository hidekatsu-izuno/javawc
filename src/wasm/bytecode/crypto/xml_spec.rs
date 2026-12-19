//! JSR 105 value objects. Copy through checked collections before freezing
//! so raw Java lists and maps retain the API's runtime element checks.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    instant::static_call,
};
use W::{Call, LocalGet as Get, LocalTee as Tee};

const COLLECTIONS: Builtin = Builtin::Collections(C::Collections);
const LIST: Builtin = Builtin::Collections(C::List);
const MAP: Builtin = Builtin::Collections(C::Map);
const WITH_MAP: &str = "(Ljava/lang/String;Ljava/util/Map;)V";
const TYPE_MAP: &str =
    "(Ljava/lang/String;Ljavax/xml/crypto/dsig/spec/XPathType$Filter;Ljava/util/Map;)V";
use crate::wasm::bytecode::Code;

#[derive(Clone, Copy)]
pub(super) enum Op {
    Single,
    GetField(u32),
    List(bool),
    XPath(bool),
}
impl Op {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (XmlHMAC,"<init>","(I)V")=>Self::Single,
    (XmlHMAC,"getOutputLength","()I")=>Self::GetField(0),
    (XmlRSAPSS,"<init>","(Ljava/security/spec/PSSParameterSpec;)V")=>Self::Single,
    (XmlRSAPSS,"getPSSParameterSpec","()Ljava/security/spec/PSSParameterSpec;")=>Self::GetField(0),
    (XmlXSLT,"<init>","(Ljavax/xml/crypto/XMLStructure;)V")=>Self::Single,
    (XmlXSLT,"getStylesheet","()Ljavax/xml/crypto/XMLStructure;")=>Self::GetField(0),
    (XmlExcC14N,"<init>","()V")=>Self::List(false),
    (XmlExcC14N|XmlXPath2,"<init>","(Ljava/util/List;)V")=>Self::List(true),
    (XmlExcC14N,"getPrefixList","()Ljava/util/List;")=>Self::GetField(0),
    (XmlXPath2,"getXPathList","()Ljava/util/List;")=>Self::GetField(0),
    (XmlXPathFilter,"toString","()Ljava/lang/String;")=>Self::GetField(0),
    (XmlXPathType,"<init>","(Ljava/lang/String;Ljavax/xml/crypto/dsig/spec/XPathType$Filter;)V"|TYPE_MAP)=>Self::XPath(descriptor==TYPE_MAP),
    (XmlXPath1,"<init>","(Ljava/lang/String;)V"|WITH_MAP)=>Self::XPath(descriptor==WITH_MAP),
    (XmlXPathType,"getExpression","()Ljava/lang/String;")=>Self::GetField(0),
    (XmlXPathType,"getFilter","()Ljavax/xml/crypto/dsig/spec/XPathType$Filter;")=>Self::GetField(1),
    (XmlXPath1,"getXPath","()Ljava/lang/String;")=>Self::GetField(0),
    (XmlXPath1|XmlXPathType,"getNamespaceMap","()Ljava/util/Map;")=>Self::GetField(if class==XmlXPathType{2}else{1}),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Single => {
                if owner != XmlHMAC {
                    nonnull(1, l, c);
                }
                set_field(class, 0, [Get(1)], c);
            }
            Self::GetField(i) => field(class, i, 0, c),
            Self::List(false) => set_field(
                class,
                0,
                [Call(static_call(
                    class,
                    COLLECTIONS,
                    "emptyList",
                    "()Ljava/util/List;",
                    l,
                )?)],
                c,
            ),
            Self::List(true) => {
                let xpath = owner == XmlXPath2;
                require(1, if xpath { "xPathList" } else { "prefixList" }, l, c);
                let (list, init) =
                    collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
                let element = l.classes.load_builtin(if xpath {
                    Builtin::Crypto(XmlXPathType)
                } else {
                    Builtin::String
                });
                c.extend([
                    W::StructNewDefault(list),
                    Tee(2),
                    Call(init),
                    Get(2),
                    Call(l.class_mirror(element).1),
                    Call(static_call(
                        class,
                        COLLECTIONS,
                        "checkedList",
                        "(Ljava/util/List;Ljava/lang/Class;)Ljava/util/List;",
                        l,
                    )?),
                    Tee(2),
                    Get(1),
                    Call(virtual_call(
                        LIST,
                        "addAll",
                        "(Ljava/util/Collection;)Z",
                        l,
                    )?),
                    W::Drop,
                ]);
                if xpath {
                    c.extend([
                        Get(2),
                        Call(virtual_call(LIST, "isEmpty", "()Z", l)?),
                        W::If(BlockType::Empty),
                    ]);
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::IllegalArgumentException),
                        literal("xPathList cannot be empty", l),
                        c,
                    );
                    c.push(W::End);
                }
                set_field(
                    class,
                    0,
                    [
                        Get(2),
                        Call(static_call(
                            class,
                            COLLECTIONS,
                            "unmodifiableList",
                            "(Ljava/util/List;)Ljava/util/List;",
                            l,
                        )?),
                    ],
                    c,
                );
                return Ok(vec![PAYLOAD]);
            }
            Self::XPath(has_map) => {
                let map = if owner == XmlXPathType {
                    require(1, "expression", l, c);
                    require(2, "filter", l, c);
                    set_field(class, 1, [Get(2)], c);
                    3
                } else {
                    nonnull(1, l, c);
                    2
                };
                set_field(class, 0, [Get(1)], c);
                if has_map {
                    if owner == XmlXPathType {
                        require(map, "namespaceMap", l, c);
                    } else {
                        nonnull(map, l, c);
                    }
                    let slot = map + 1;
                    let (ty, init) = collections::constructor(
                        class,
                        Builtin::Collections(C::HashMap),
                        "()V",
                        l,
                    )?;
                    let string = l.classes.load_builtin(Builtin::String);
                    let mirror = l.class_mirror(string).1;
                    c.extend([
                        W::StructNewDefault(ty),
                        Tee(slot),
                        Call(init),
                        Get(slot),
                        Call(mirror),
                        Call(mirror),
                        Call(static_call(
                            class,
                            COLLECTIONS,
                            "checkedMap",
                            "(Ljava/util/Map;Ljava/lang/Class;Ljava/lang/Class;)Ljava/util/Map;",
                            l,
                        )?),
                        Tee(slot),
                        Get(map),
                        Call(virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", l)?),
                    ]);
                    set_field(
                        class,
                        map - 1,
                        [
                            Get(slot),
                            Call(static_call(
                                class,
                                COLLECTIONS,
                                "unmodifiableMap",
                                "(Ljava/util/Map;)Ljava/util/Map;",
                                l,
                            )?),
                        ],
                        c,
                    );
                    return Ok(vec![PAYLOAD]);
                }
                set_field(
                    class,
                    map - 1,
                    [Call(static_call(
                        class,
                        COLLECTIONS,
                        "emptyMap",
                        "()Ljava/util/Map;",
                        l,
                    )?)],
                    c,
                );
            }
        }
        Ok(vec![])
    }
}

fn require<R: Read + Seek>(slot: u32, arg: &str, l: &mut Linker<R>, c: &mut Code) {
    c.extend([Get(slot), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::NullPointerException),
        literal(&format!("{arg} cannot be null"), l),
        c,
    );
    c.push(W::End);
}

// Parameterized method objects may be inspected independently of signing.
// Actual signing must not silently discard their parameters.
pub(super) fn check_algorithm<R: Read + Seek>(kind: i32, l: &mut Linker<R>, c: &mut Code) {
    use crate::wasm::archive_runtime::xml_signature as ds;
    let supported: &[(Class, &[&str])] = match kind {
        ds::SIGNATURE_ALGORITHM => &[
            (
                XmlHMAC,
                &[
                    "http://www.w3.org/2000/09/xmldsig#hmac-sha1",
                    "http://www.w3.org/2001/04/xmldsig-more#hmac-sha256",
                    "http://www.w3.org/2001/04/xmldsig-more#hmac-sha384",
                    "http://www.w3.org/2001/04/xmldsig-more#hmac-sha512",
                ],
            ),
            (
                XmlRSAPSS,
                &["http://www.w3.org/2007/05/xmldsig-more#rsa-pss"],
            ),
        ],
        ds::TRANSFORM_ALGORITHM => &[
            (XmlXPath1, &["http://www.w3.org/TR/1999/REC-xpath-19991116"]),
            (XmlXPath2, &["http://www.w3.org/2002/06/xmldsig-filter2"]),
            (XmlXSLT, &["http://www.w3.org/TR/1999/REC-xslt-19991116"]),
            (
                XmlExcC14N,
                &[
                    "http://www.w3.org/2001/10/xml-exc-c14n#",
                    "http://www.w3.org/2001/10/xml-exc-c14n#WithComments",
                ],
            ),
        ],
        _ => &[(
            XmlExcC14N,
            &[
                "http://www.w3.org/2001/10/xml-exc-c14n#",
                "http://www.w3.org/2001/10/xml-exc-c14n#WithComments",
            ],
        )],
    };
    c.push(W::I32Const(0));
    for &(spec, uris) in supported {
        if spec == XmlRSAPSS && l.classes.target_release() < 17 {
            continue;
        }
        let ty = l.classes.load_builtin(Builtin::Crypto(spec));
        c.extend([
            Get(2),
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::I32Const(0),
        ]);
        for uri in uris {
            c.extend([Get(1), literal(uri, l), Call(l.string_equals()), W::I32Or]);
        }
        c.extend([W::I32And, W::I32Or]);
    }
    c.push(W::I32Eqz);
    fail_if(Builtin::Crypto(InvalidParameters), l, c);
}
