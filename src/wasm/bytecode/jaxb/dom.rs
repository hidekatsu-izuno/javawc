//! JAXB's DOM bridge delegates document allocation to the supplied builder.
use super::{Class, Class::*, Op};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections,
        documents::{Class as D, nonnull, nonnull_with, virtual_call},
        exceptions::{self, Builtin},
        link::Linker,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const HANDLER: Builtin = Builtin::Jaxb(W3CDomHandler);
const RESULT: Builtin = Builtin::Document(D::DomResult);
const NODE_CTOR: &str = "(Lorg/w3c/dom/Node;)V";
const BUILDER: &str = "(Ljavax/xml/parsers/DocumentBuilder;)V";
const CREATE: &str =
    "(Ljakarta/xml/bind/ValidationEventHandler;)Ljavax/xml/transform/dom/DOMResult;";
const ELEMENT: &str = "(Ljavax/xml/transform/dom/DOMResult;)Lorg/w3c/dom/Element;";
const MARSHAL: &str =
    "(Lorg/w3c/dom/Element;Ljakarta/xml/bind/ValidationEventHandler;)Ljavax/xml/transform/Source;";
const CREATE_BRIDGE: &str =
    "(Ljakarta/xml/bind/ValidationEventHandler;)Ljavax/xml/transform/Result;";
const ELEMENT_BRIDGE: &str = "(Ljavax/xml/transform/Result;)Ljava/lang/Object;";
const MARSHAL_BRIDGE: &str =
    "(Ljava/lang/Object;Ljakarta/xml/bind/ValidationEventHandler;)Ljavax/xml/transform/Source;";
runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (DomHandler,"createUnmarshaller",CREATE_BRIDGE)=>Op::Abstract,
    (DomHandler,"getElement",ELEMENT_BRIDGE)=>Op::Abstract,
    (DomHandler,"marshal",MARSHAL_BRIDGE)=>Op::Abstract,
    (W3CDomHandler,"<init>","()V")=>Op::Noop,
    (W3CDomHandler,"<init>"|"setBuilder",BUILDER)=>Op::Dom,
    (W3CDomHandler,"getBuilder","()Ljavax/xml/parsers/DocumentBuilder;")=>Op::Dom,
    (W3CDomHandler,"createUnmarshaller",CREATE | CREATE_BRIDGE)=>Op::Dom,
    (W3CDomHandler,"getElement",ELEMENT | ELEMENT_BRIDGE)=>Op::Dom,
    (W3CDomHandler,"marshal",MARSHAL | MARSHAL_BRIDGE)=>Op::Dom,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let get = || {
        [
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(class)),
            W::StructGet {
                struct_type_index: class,
                field_index: 0,
            },
        ]
    };
    let desc = method.descriptor.as_str();
    match desc {
        CREATE_BRIDGE | ELEMENT_BRIDGE | MARSHAL_BRIDGE => {
            c.extend([W::LocalGet(0), W::LocalGet(1)]);
            let typed = match desc {
                CREATE_BRIDGE => CREATE,
                ELEMENT_BRIDGE => {
                    let result = l.classes.load_builtin(RESULT);
                    l.checked_cast(result, 1, c);
                    ELEMENT
                }
                _ => {
                    let element = l.classes.load_builtin(Builtin::Document(D::Element));
                    l.checked_cast(element, 1, c);
                    c.push(W::LocalGet(2));
                    MARSHAL
                }
            };
            c.push(W::Call(virtual_call(HANDLER, &method.name, typed, l)?));
        }
        BUILDER => {
            if method.name == "<init>" {
                nonnull_with(1, Builtin::IllegalArgumentException, l, c);
            }
            c.extend([
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(class)),
                W::LocalGet(1),
                W::StructSet {
                    struct_type_index: class,
                    field_index: 0,
                },
            ]);
        }
        CREATE => {
            let (result, empty) = collections::constructor(class, RESULT, "()V", l)?;
            let (_, with_node) = collections::constructor(class, RESULT, NODE_CTOR, l)?;
            c.extend([W::StructNewDefault(result), W::LocalSet(1)]);
            c.extend(get());
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Call(empty),
                W::Else,
                W::LocalGet(1),
            ]);
            c.extend(get());
            c.extend([
                W::Call(virtual_call(
                    Builtin::Document(D::Builder),
                    "newDocument",
                    "()Lorg/w3c/dom/Document;",
                    l,
                )?),
                W::Call(with_node),
                W::End,
                W::LocalGet(1),
            ]);
        }
        MARSHAL => {
            let (source, init) =
                collections::constructor(class, Builtin::Document(D::DomSource), NODE_CTOR, l)?;
            c.extend([
                W::StructNewDefault(source),
                W::LocalTee(2),
                W::LocalGet(1),
                W::Call(init),
                W::LocalGet(2),
            ]);
        }
        ELEMENT => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(RESULT, "getNode", "()Lorg/w3c/dom/Node;", l)?),
                W::LocalSet(1),
            ]);
            nonnull(1, l, c);
            for ty in [D::Document, D::Element, D::DocumentFragment] {
                let target = l.classes.load_builtin(Builtin::Document(ty));
                c.push(W::LocalGet(1));
                l.type_test(target, c);
                c.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
                if ty == D::Document {
                    c.push(W::Call(virtual_call(
                        Builtin::Document(ty),
                        "getDocumentElement",
                        "()Lorg/w3c/dom/Element;",
                        l,
                    )?));
                } else if ty == D::DocumentFragment {
                    c.extend([
                        W::Call(virtual_call(
                            Builtin::Document(D::Node),
                            "getChildNodes",
                            "()Lorg/w3c/dom/NodeList;",
                            l,
                        )?),
                        W::I32Const(0),
                        W::Call(virtual_call(
                            Builtin::Document(D::NodeList),
                            "item",
                            "(I)Lorg/w3c/dom/Node;",
                            l,
                        )?),
                    ]);
                    let element = l.classes.load_builtin(Builtin::Document(D::Element));
                    l.checked_cast(element, 1, c);
                }
                c.extend([W::Return, W::End]);
            }
            exceptions::throw_new_with_detail(
                l.exception(Builtin::IllegalStateException),
                [W::LocalGet(1), W::Call(l.object_to_string()?)],
                c,
            );
        }
        _ => c.extend(get()),
    }
    Ok(vec![])
}
