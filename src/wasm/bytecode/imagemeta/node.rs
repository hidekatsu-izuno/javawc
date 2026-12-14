use super::*;
mod attributes;
const NAME: u32 = 0;
const VALUE: u32 = 1;
const USER: u32 = 2;
const PARENT: u32 = 3;
const CHILDREN: u32 = 4;
const ATTRS: u32 = 5;
const OWNER: u32 = 6;
const ITEM: &str = "(I)Lorg/w3c/dom/Node;";
const CHILD: &str = "(Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;";
const FIND: &str = "(Ljava/lang/String;)Lorg/w3c/dom/NodeList;";
const INDEX: &str = "(Ljava/lang/Object;)I";
fn dom<T: Read + Seek>(id: i32, msg: &str, l: &mut Linker<T>, c: &mut Code) {
    let ex = l.exception(Builtin::Document(documents::Class::DomException));
    c.extend([
        NIL,
        NIL,
        lit(msg, l),
        W::I32Const(0),
        NIL,
        W::I32Const(id),
        W::StructNew(ex),
        W::Throw(exceptions::TAG),
    ])
}
pub(super) fn emit<T: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(owner, name, desc, _) = m;
    let children = if owner == Node { CHILDREN } else { 0 };
    match name {
        "<init>" => {
            let tmp = if desc == "()V" {
                1
            } else {
                set(class, NAME, W::LocalGet(1), c);
                2
            };
            for slot in [CHILDREN, ATTRS] {
                create(class, LIST, tmp, l, c)?;
                set(class, slot, W::LocalGet(tmp), c)
            }
            return Ok(vec![R]);
        }
        "getNodeName" | "getTagName" | "getLocalName" | "getName" => get(class, NAME, c),
        "getNodeValue" | "getValue" => get(class, VALUE, c),
        "setNodeValue" | "setValue" => set(class, VALUE, W::LocalGet(1), c),
        "getUserObject" => get(class, USER, c),
        "setUserObject" => set(class, USER, W::LocalGet(1), c),
        "getNodeType" => c.push(W::I32Const(if owner == Attr { 2 } else { 1 })),
        "getSpecified" => c.push(W::I32Const(1)),
        "getOwnerElement" => get(class, OWNER, c),
        "getParentNode" => get(class, PARENT, c),
        "getChildNodes" => c.push(W::LocalGet(0)),
        "getOwnerDocument" | "getNamespaceURI" | "getPrefix" => c.push(NIL),
        "isSupported" => c.push(W::I32Const(0)),
        "normalize" | "setPrefix" => {}
        "getLength" | "hasChildNodes" | "hasAttributes" => {
            get(
                class,
                if name == "hasAttributes" {
                    ATTRS
                } else {
                    children
                },
                c,
            );
            c.push(call(LIST, "size", SIZE, l)?);
            if name != "getLength" {
                c.extend([W::I32Eqz, W::I32Eqz])
            }
        }
        "item" => {
            c.push(W::LocalGet(1));
            get(class, children, c);
            c.extend([
                call(LIST, "size", SIZE, l)?,
                W::I32GeU,
                W::If(BR),
                NIL,
                W::Else,
            ]);
            get(class, children, c);
            c.extend([W::LocalGet(1), call(LIST, "get", GET, l)?, W::End])
        }
        "getFirstChild" | "getLastChild" => {
            c.push(W::LocalGet(0));
            if name == "getFirstChild" {
                c.push(W::I32Const(0))
            } else {
                get(class, CHILDREN, c);
                c.extend([call(LIST, "size", SIZE, l)?, W::I32Const(1), W::I32Sub])
            }
            c.push(call(B(Node), "item", ITEM, l)?)
        }
        "getPreviousSibling" | "getNextSibling" => {
            get(class, PARENT, c);
            c.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BR),
                NIL,
                W::Else,
                W::LocalGet(1),
            ]);
            field(class, CHILDREN, 1, c);
            c.extend([
                W::LocalGet(0),
                call(LIST, "indexOf", INDEX, l)?,
                W::I32Const(if name == "getNextSibling" { 1 } else { -1 }),
                W::I32Add,
                call(B(Node), "item", ITEM, l)?,
                W::End,
            ]);
            return Ok(vec![R]);
        }
        "appendChild" => c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            NIL,
            call(
                B(Node),
                "insertBefore",
                "(Lorg/w3c/dom/Node;Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;",
                l,
            )?,
        ]),
        "insertBefore" | "replaceChild" | "removeChild" => return mutate(name, class, l, c),
        "cloneNode" | "getElementsByTagName" => return walk(name, class, l, c),
        "getElementsByTagNameNS" => c.extend([
            W::LocalGet(0),
            W::LocalGet(2),
            call(B(Node), "getElementsByTagName", FIND, l)?,
        ]),
        "getAttributes" => {
            get(class, ATTRS, c);
            c.push(W::StructNew(l.builtin_instance(B(Attributes))))
        }
        "getAttribute"
        | "getAttributeNS"
        | "getAttributeNode"
        | "getAttributeNodeNS"
        | "setAttribute"
        | "setAttributeNS"
        | "setAttributeNode"
        | "setAttributeNodeNS"
        | "removeAttributeNode"
        | "removeAttribute"
        | "removeAttributeNS"
        | "hasAttribute"
        | "hasAttributeNS" => return attributes::emit(m, class, l, c),
        _ if owner == Attributes => return attributes::emit(m, class, l, c),
        _ => dom(9, "Method not supported", l, c),
    }
    Ok(vec![])
}
fn mutate<T: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let remove = name == "removeChild";
    let insert = name == "insertBefore";
    let old = if remove { 1 } else { 2 };
    let index = old + 1;
    for i in 1..=old {
        c.extend([
            W::LocalGet(i),
            W::RefTestNullable(HeapType::Concrete(class)),
            W::I32Eqz,
            W::If(E),
        ]);
        dom(4, "Node not an IIOMetadataNode!", l, c);
        c.push(W::End);
        if i == 1 || !insert {
            c.extend([W::LocalGet(i), W::RefIsNull]);
            check(
                if i == old {
                    "oldChild == null!"
                } else {
                    "newChild == null!"
                },
                l,
                c,
            )
        }
    }
    c.extend([W::LocalGet(old), W::RefIsNull, W::If(BlockType::Result(I))]);
    get(class, CHILDREN, c);
    c.extend([call(LIST, "size", SIZE, l)?, W::Else]);
    get(class, CHILDREN, c);
    c.extend([
        W::LocalGet(old),
        call(LIST, "indexOf", INDEX, l)?,
        W::End,
        W::LocalTee(index),
        W::I32Const(0),
        W::I32LtS,
        W::If(E),
    ]);
    dom(8, "No such child!", l, c);
    c.push(W::End);
    if !insert {
        get(class, CHILDREN, c);
        c.extend([
            W::LocalGet(index),
            call(LIST, "remove", GET, l)?,
            W::Drop,
            W::LocalGet(old),
            cast(class),
            NIL,
            write(class, PARENT),
        ])
    }
    if !remove {
        get(class, CHILDREN, c);
        c.extend([
            W::LocalGet(index),
            W::LocalGet(1),
            call(LIST, "add", "(ILjava/lang/Object;)V", l)?,
            W::LocalGet(1),
            cast(class),
            W::LocalGet(0),
            write(class, PARENT),
        ])
    }
    c.push(W::LocalGet(if insert { 1 } else { old }));
    Ok(vec![I])
}
fn walk<T: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let clone = name == "cloneNode";
    let list = l.builtin_instance(B(NodeList));
    if clone {
        let (ty, init) = collections::constructor(class, B(Node), "(Ljava/lang/String;)V", l)?;
        c.extend([W::StructNewDefault(ty), W::LocalTee(2)]);
        get(class, NAME, c);
        c.extend([W::Call(init), W::LocalGet(2), cast(class)]);
        get(class, USER, c);
        c.extend([
            write(class, USER),
            W::LocalGet(1),
            W::I32Eqz,
            W::If(E),
            W::LocalGet(2),
            W::Return,
            W::End,
        ])
    } else {
        create(class, LIST, 2, l, c)?;
        c.extend([
            W::LocalGet(1),
            lit("*", l),
            W::Call(l.string_equals()),
            W::LocalGet(1),
        ]);
        get(class, NAME, c);
        c.extend([
            W::Call(l.string_equals()),
            W::I32Or,
            W::If(E),
            W::LocalGet(2),
            W::LocalGet(0),
            call(LIST, "add", ADD, l)?,
            W::Drop,
            W::End,
        ])
    }
    c.extend([W::Block(E), W::Loop(E), W::LocalGet(3)]);
    get(class, CHILDREN, c);
    c.extend([
        call(LIST, "size", SIZE, l)?,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
    ]);
    get(class, CHILDREN, c);
    c.extend([W::LocalGet(3), call(LIST, "get", GET, l)?, W::LocalGet(1)]);
    if clone {
        c.extend([
            call(B(Node), "cloneNode", "(Z)Lorg/w3c/dom/Node;", l)?,
            call(B(Node), "appendChild", CHILD, l)?,
        ])
    } else {
        c.extend([
            call(B(Node), name, FIND, l)?,
            cast(list),
            W::StructGet {
                struct_type_index: list,
                field_index: 0,
            },
            call(LIST, "addAll", "(Ljava/util/Collection;)Z", l)?,
        ])
    }
    c.push(W::Drop);
    next(3, c);
    c.push(W::LocalGet(2));
    if !clone {
        c.push(W::StructNew(list))
    }
    Ok(vec![R, I])
}
