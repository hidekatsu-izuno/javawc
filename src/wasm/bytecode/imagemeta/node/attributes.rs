use super::*;
const FIND_ATTR: &str = "(Ljava/lang/String;)Lorg/w3c/dom/Attr;";
const SET_ATTR: &str = "(Lorg/w3c/dom/Attr;)Lorg/w3c/dom/Attr;";
const DOM_ATTR: Builtin = Builtin::Document(documents::Class::Attr);

pub(super) fn emit<T: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(owner, name, _, _) = m;
    let ns = name.ends_with("NS");
    let key = if ns { 2 } else { 1 };
    let n = name.trim_end_matches("NS");
    let ty = l.builtin_instance(B(Attr));
    let slot = if owner == Attributes { 0 } else { ATTRS };
    match n {
        "getAttributeNode" | "getNamedItem" => {
            let i = key + 1;
            c.extend([W::Block(E), W::Loop(E), W::LocalGet(i)]);
            get(class, slot, c);
            c.extend([call(LIST, "size", SIZE, l)?, W::I32GeU, W::BrIf(1)]);
            get(class, slot, c);
            c.extend([
                W::LocalGet(i),
                call(LIST, "get", GET, l)?,
                W::LocalTee(i + 1),
                cast(ty),
                W::StructGet {
                    struct_type_index: ty,
                    field_index: NAME,
                },
                W::LocalGet(key),
                W::Call(l.string_equals()),
                W::If(E),
                W::LocalGet(i + 1),
                W::Return,
                W::End,
            ]);
            next(i, c);
            c.push(NIL);
            return Ok(vec![I, R]);
        }
        "getAttribute" | "hasAttribute" => {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(key),
                call(B(Node), "getAttributeNode", FIND_ATTR, l)?,
            ]);
            if n == "hasAttribute" {
                c.extend([W::RefIsNull, W::I32Eqz])
            } else {
                c.extend([
                    W::LocalTee(key),
                    W::RefIsNull,
                    W::If(BR),
                    lit("", l),
                    W::Else,
                    W::LocalGet(key),
                    call(DOM_ATTR, "getValue", TEXT, l)?,
                    W::End,
                ])
            }
        }
        "removeAttribute" | "removeAttributeNode" => {
            c.extend([W::LocalGet(0), W::LocalGet(key)]);
            if n == "removeAttributeNode" {
                c.push(call(DOM_ATTR, "getName", TEXT, l)?)
            }
            c.extend([
                call(B(Node), "getAttributeNode", FIND_ATTR, l)?,
                W::LocalTee(key),
                W::RefIsNull,
                W::If(E),
            ]);
            dom(8, "No such attribute!", l, c);
            c.push(W::End);
            get(class, ATTRS, c);
            c.extend([
                W::LocalGet(key),
                call(LIST, "remove", ADD, l)?,
                W::Drop,
                W::LocalGet(key),
                cast(ty),
                NIL,
                write(ty, OWNER),
            ]);
            if n == "removeAttributeNode" {
                c.push(W::LocalGet(1))
            }
        }
        "setAttribute" => {
            nonnull(key, l, c);
            let temp = key + 2;
            c.extend([
                W::Block(E),
                W::Loop(E),
                W::LocalGet(temp),
                W::LocalGet(key),
                call(Builtin::String, "length", SIZE, l)?,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(key),
                W::LocalGet(temp),
                call(Builtin::String, "charAt", "(I)C", l)?,
                W::I32Const(0xfffe),
                W::I32GeU,
                W::If(E),
            ]);
            dom(5, "Attribute name is illegal!", l, c);
            c.push(W::End);
            next(temp, c);
            create(class, LIST, temp + 1, l, c)?;
            create(class, LIST, temp + 2, l, c)?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(key),
                W::LocalGet(key + 1),
                NIL,
                NIL,
                W::LocalGet(temp + 1),
                W::LocalGet(temp + 2),
                NIL,
                W::StructNew(ty),
                call(B(Node), "setAttributeNode", SET_ATTR, l)?,
                W::Drop,
            ]);
            return Ok(vec![I, R, R]);
        }
        "setAttributeNode" => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                call(DOM_ATTR, "getOwnerElement", "()Lorg/w3c/dom/Element;", l)?,
                W::LocalTee(2),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(2),
                W::LocalGet(0),
                W::RefEq,
                W::If(E),
                NIL,
                W::Return,
                W::End,
            ]);
            dom(10, "Attribute is already in use", l, c);
            c.extend([
                W::End,
                W::LocalGet(1),
                call(DOM_ATTR, "getName", TEXT, l)?,
                W::LocalSet(2),
                W::LocalGet(0),
                W::LocalGet(2),
                call(B(Node), "getAttributeNode", FIND_ATTR, l)?,
                W::LocalSet(3),
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(ty)),
                W::If(E),
                W::LocalGet(3),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(0),
                W::LocalGet(3),
                call(B(Node), "removeAttributeNode", SET_ATTR, l)?,
                W::Drop,
                W::End,
                W::LocalGet(1),
                cast(ty),
                W::LocalGet(0),
                write(ty, OWNER),
            ]);
            get(class, ATTRS, c);
            c.extend([
                W::LocalGet(1),
                call(LIST, "add", ADD, l)?,
                W::Drop,
                W::Else,
                W::LocalGet(0),
                W::LocalGet(2),
                W::LocalGet(1),
                call(DOM_ATTR, "getValue", TEXT, l)?,
                call(
                    B(Node),
                    "setAttribute",
                    "(Ljava/lang/String;Ljava/lang/String;)V",
                    l,
                )?,
                W::End,
                W::LocalGet(3),
            ]);
            return Ok(vec![R, R]);
        }
        _ => dom(7, "This NamedNodeMap is read-only!", l, c),
    }
    Ok(vec![])
}
