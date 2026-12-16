//! Factory-created events use the same snapshots as a cursor. Iterator
//! arguments are consumed once and copied so the caller can reuse its lists.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Factory {
    Abstract,
    Location,
    Attribute(u32),
    Namespace(u32),
    Element(bool, u32, bool),
    Characters(i32),
    Document(u32),
    Simple(i32),
}
impl Factory {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (XmlEventFactory | XmlEventFactoryImpl, "setLocation", "(Ljavax/xml/stream/Location;)V") => if class == XmlEventFactory {Self::Abstract} else {Self::Location},
        (XmlEventFactory | XmlEventFactoryImpl, "createAttribute", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/stream/events/Attribute;") => if class == XmlEventFactory { Self::Abstract } else { Self::Attribute(2) },
        (XmlEventFactory | XmlEventFactoryImpl, "createAttribute", "(Ljavax/xml/namespace/QName;Ljava/lang/String;)Ljavax/xml/stream/events/Attribute;") => if class == XmlEventFactory { Self::Abstract } else { Self::Attribute(0) },
        (XmlEventFactory | XmlEventFactoryImpl, "createAttribute", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/stream/events/Attribute;") => if class == XmlEventFactory { Self::Abstract } else { Self::Attribute(4) },
        (XmlEventFactory | XmlEventFactoryImpl, "createNamespace", "(Ljava/lang/String;)Ljavax/xml/stream/events/Namespace;") => if class == XmlEventFactory { Self::Abstract } else { Self::Namespace(1) },
        (XmlEventFactory | XmlEventFactoryImpl, "createNamespace", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/stream/events/Namespace;") => if class == XmlEventFactory { Self::Abstract } else { Self::Namespace(2) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartElement", "(Ljavax/xml/namespace/QName;Ljava/util/Iterator;Ljava/util/Iterator;)Ljavax/xml/stream/events/StartElement;") => if class == XmlEventFactory { Self::Abstract } else { Self::Element(true,2,false) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartElement", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/stream/events/StartElement;") => if class == XmlEventFactory { Self::Abstract } else { Self::Element(true,0,false) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartElement", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/util/Iterator;Ljava/util/Iterator;)Ljavax/xml/stream/events/StartElement;") => if class == XmlEventFactory { Self::Abstract } else { Self::Element(true,4,false) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartElement", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/util/Iterator;Ljava/util/Iterator;Ljavax/xml/namespace/NamespaceContext;)Ljavax/xml/stream/events/StartElement;") => if class == XmlEventFactory { Self::Abstract } else { Self::Element(true,4,true) },
        (XmlEventFactory | XmlEventFactoryImpl, "createEndElement", "(Ljavax/xml/namespace/QName;Ljava/util/Iterator;)Ljavax/xml/stream/events/EndElement;") => if class == XmlEventFactory { Self::Abstract } else { Self::Element(false,2,false) },
        (XmlEventFactory | XmlEventFactoryImpl, "createEndElement", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/stream/events/EndElement;") => if class == XmlEventFactory { Self::Abstract } else { Self::Element(false,0,false) },
        (XmlEventFactory | XmlEventFactoryImpl, "createEndElement", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/util/Iterator;)Ljavax/xml/stream/events/EndElement;") => if class == XmlEventFactory { Self::Abstract } else { Self::Element(false,4,false) },
        (XmlEventFactory | XmlEventFactoryImpl, "createCharacters", "(Ljava/lang/String;)Ljavax/xml/stream/events/Characters;") => if class == XmlEventFactory { Self::Abstract } else { Self::Characters(0) },
        (XmlEventFactory | XmlEventFactoryImpl, "createSpace", "(Ljava/lang/String;)Ljavax/xml/stream/events/Characters;") => if class == XmlEventFactory { Self::Abstract } else { Self::Characters(0) },
        (XmlEventFactory | XmlEventFactoryImpl, "createCData", "(Ljava/lang/String;)Ljavax/xml/stream/events/Characters;") => if class == XmlEventFactory { Self::Abstract } else { Self::Characters(2) },
        (XmlEventFactory | XmlEventFactoryImpl, "createIgnorableSpace", "(Ljava/lang/String;)Ljavax/xml/stream/events/Characters;") => if class == XmlEventFactory { Self::Abstract } else { Self::Characters(4) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartDocument", "()Ljavax/xml/stream/events/StartDocument;") => if class == XmlEventFactory { Self::Abstract } else { Self::Document(0) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartDocument", "(Ljava/lang/String;)Ljavax/xml/stream/events/StartDocument;") => if class == XmlEventFactory { Self::Abstract } else { Self::Document(1) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartDocument", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/stream/events/StartDocument;") => if class == XmlEventFactory { Self::Abstract } else { Self::Document(2) },
        (XmlEventFactory | XmlEventFactoryImpl, "createStartDocument", "(Ljava/lang/String;Ljava/lang/String;Z)Ljavax/xml/stream/events/StartDocument;") => if class == XmlEventFactory { Self::Abstract } else { Self::Document(3) },
        (XmlEventFactory | XmlEventFactoryImpl, "createComment", "(Ljava/lang/String;)Ljavax/xml/stream/events/Comment;") => if class == XmlEventFactory { Self::Abstract } else { Self::Simple(5) },
        (XmlEventFactory | XmlEventFactoryImpl, "createEndDocument", "()Ljavax/xml/stream/events/EndDocument;") => if class == XmlEventFactory { Self::Abstract } else { Self::Simple(8) },
        (XmlEventFactory | XmlEventFactoryImpl, "createEntityReference", "(Ljava/lang/String;Ljavax/xml/stream/events/EntityDeclaration;)Ljavax/xml/stream/events/EntityReference;") => if class == XmlEventFactory { Self::Abstract } else { Self::Simple(9) },
        (XmlEventFactory | XmlEventFactoryImpl, "createProcessingInstruction", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/stream/events/ProcessingInstruction;") => if class == XmlEventFactory { Self::Abstract } else { Self::Simple(3) },
        (XmlEventFactory | XmlEventFactoryImpl, "createDTD", "(Ljava/lang/String;)Ljavax/xml/stream/events/DTD;") => if class == XmlEventFactory { Self::Abstract } else { Self::Simple(11) },
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (kind, ty) = match self {
            Self::Abstract => unreachable!(),
            Self::Location => {
                set(class, 0, W::LocalGet(1), c);
                return Ok(vec![]);
            }
            Self::Attribute(_) => (10, XmlAttributeImpl),
            Self::Namespace(_) => (13, XmlNamespaceImpl),
            Self::Element(true, ..) => (1, XmlStartElementImpl),
            Self::Element(false, ..) => (2, XmlEndElementImpl),
            Self::Document(_) => (7, XmlStartDocumentImpl),
            Self::Characters(_) => (4, XmlCharactersImpl),
            Self::Simple(n) => (
                n,
                match n {
                    3 => XmlProcessingInstructionImpl,
                    5 => XmlCommentImpl,
                    8 => XmlEndDocumentImpl,
                    9 => XmlEntityReferenceImpl,
                    11 => XmlDTDImpl,
                    _ => unreachable!(),
                },
            ),
        };
        let mut locals = vec![];
        c.push(W::I32Const(kind));
        field(class, 0, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            NO_REF,
            W::I32Const(-1),
            W::I32Const(-1),
            W::I32Const(-1),
            W::StructNew(instance(XmlLocationImpl, l)),
            W::Else,
        ]);
        field(class, 0, 0, c);
        c.push(W::End);
        match self {
            Self::Attribute(n) => {
                match n {
                    0 => c.push(W::LocalGet(1)),
                    2 => c.extend([
                        word("", l),
                        W::LocalGet(1),
                        word("", l),
                        W::StructNew(instance(XmlQualifiedName, l)),
                    ]),
                    _ => name(l, c),
                }
                c.extend([
                    W::LocalGet(n.max(2)),
                    word("CDATA", l),
                    NO_REF,
                    NO_REF,
                    NO_REF,
                    W::I32Const(0),
                ]);
            }
            Self::Namespace(n) => {
                c.push(word("http://www.w3.org/2000/xmlns/", l));
                if n == 1 {
                    c.push(word("", l));
                } else {
                    c.push(W::LocalGet(1));
                    qname::empty_if_null(1, l, c);
                }
                c.extend([
                    word("xmlns", l),
                    W::StructNew(instance(XmlQualifiedName, l)),
                    W::LocalGet(n),
                ]);
                if n == 1 {
                    c.push(word("", l));
                } else {
                    c.push(W::LocalGet(1));
                    qname::empty_if_null(1, l, c);
                }
                c.extend([word("CDATA", l), NO_REF, NO_REF, W::I32Const(0)]);
            }
            Self::Element(start, iter, context) => {
                if iter == 2 {
                    c.push(W::LocalGet(1));
                } else {
                    name(l, c);
                }
                c.extend([NO_REF, NO_REF]);
                let tmp = if iter == 0 {
                    4
                } else {
                    iter + 1 + u32::from(start) + u32::from(context)
                };
                locals.push(PAYLOAD);
                if start {
                    list(class, iter, tmp, l, c)?;
                } else {
                    c.push(NO_REF);
                }
                list(
                    class,
                    if start && iter != 0 { iter + 1 } else { iter },
                    tmp,
                    l,
                    c,
                )?;
                c.extend([
                    if context { W::LocalGet(6) } else { NO_REF },
                    W::I32Const(0),
                ]);
            }
            Self::Document(n) => {
                c.push(NO_REF);
                c.push(if n >= 2 {
                    W::LocalGet(2)
                } else {
                    word("1.0", l)
                });
                if n > 0 {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        word("UTF-8", l),
                        W::Else,
                        W::LocalGet(1),
                        W::End,
                    ]);
                } else {
                    c.push(word("UTF-8", l));
                }
                c.extend([NO_REF, NO_REF, NO_REF]);
                if n == 3 {
                    c.extend([
                        W::LocalGet(3),
                        W::I32Const(1),
                        W::I32Shl,
                        W::I32Const(4),
                        W::I32Or,
                    ]);
                } else {
                    c.push(W::I32Const(2));
                }
                if n == 0 {
                    c.push(W::I32Const(1));
                } else {
                    c.extend([W::LocalGet(1), W::RefIsNull, W::I32Eqz]);
                }
                c.push(W::I32Or);
            }
            Self::Characters(flags) => {
                c.extend([
                    NO_REF,
                    W::LocalGet(1),
                    NO_REF,
                    NO_REF,
                    NO_REF,
                    NO_REF,
                    W::I32Const(flags),
                    W::LocalSet(2),
                    W::Block(BlockType::Empty),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::BrIf(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
                    W::LocalTee(3),
                    W::I32Eqz,
                    W::BrIf(0),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Sub,
                    W::LocalTee(3),
                    W::Call(virtual_call(Builtin::String, "charAt", "(I)C", l)?),
                    W::LocalTee(4),
                    W::I32Const(32),
                    W::I32Eq,
                ]);
                for unit in [9, 10, 13] {
                    c.extend([W::LocalGet(4), W::I32Const(unit), W::I32Eq, W::I32Or]);
                }
                c.extend([
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(3),
                    W::BrIf(0),
                    W::End,
                    W::I32Const(flags | 1),
                    W::LocalSet(2),
                    W::End,
                    W::LocalGet(2),
                ]);
                locals = vec![ValType::I32; 3];
            }
            Self::Simple(n) => {
                c.extend([
                    NO_REF,
                    match n {
                        8 => NO_REF,
                        3 => W::LocalGet(2),
                        _ => W::LocalGet(1),
                    },
                    match n {
                        3 => W::LocalGet(1),
                        9 => W::LocalGet(2),
                        _ => NO_REF,
                    },
                    NO_REF,
                    NO_REF,
                    NO_REF,
                    W::I32Const(0),
                ]);
            }
            _ => unreachable!(),
        }
        c.push(W::StructNew(instance(ty, l)));
        Ok(locals)
    }
}

fn word<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn name<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::LocalGet(2));
    qname::empty_if_null(2, l, c);
    c.extend([W::LocalGet(3), W::LocalGet(1)]);
    qname::empty_if_null(1, l, c);
    c.push(W::StructNew(instance(XmlQualifiedName, l)));
}

fn list<R: Read + Seek>(
    class: u32,
    iter: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = l.builtin_instance(LIST);
    let ctor = l
        .construct(
            class,
            &MethodRef {
                class: LIST.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            list,
            list,
        )?
        .expect("ArrayList constructor");
    c.extend([W::StructNewDefault(list), W::LocalTee(tmp), W::Call(ctor)]);
    if iter != 0 {
        let api = Builtin::Collections(Collection::Iterator);
        c.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(iter),
            W::RefIsNull,
            W::BrIf(0),
            W::Loop(BlockType::Empty),
            W::LocalGet(iter),
            W::Call(virtual_call(api, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(tmp),
            W::LocalGet(iter),
            W::Call(virtual_call(api, "next", "()Ljava/lang/Object;", l)?),
            W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.push(W::LocalGet(tmp));
    Ok(())
}
