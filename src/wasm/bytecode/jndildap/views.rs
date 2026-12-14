//! LDAP collection and directory bridges.
use super::*;
use crate::wasm::bytecode::{instant::static_call, jndidir::Class as Dir};
const BASIC: Builtin = Builtin::JndiDir(Dir::BasicAttributes);
const ATTR: Builtin = Builtin::JndiDir(Dir::Attribute);
const ATTRIBUTES: Builtin = Builtin::JndiDir(Dir::Attributes);
const ITEMS: Builtin = Builtin::Naming(naming::Class::NamingEnumeration);
const ITEMS_LIST: Builtin = Builtin::Collections(collections::Class::List);
pub(super) fn emit<T: Read + Seek>(
    Method(_, n, d): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let constructing = n == "<init>";
    let attrs = d == ATTRS || n == "toAttributes";
    let base = if attrs { R } else { DN };
    let mut locals = if constructing {
        vec![ValType::I32]
    } else {
        vec![PAYLOAD, ValType::I32]
    };
    if constructing {
        nonnull(1, l, c);
        let ctor = crate::java::classfile::MethodRef {
            class: base.name().into(),
            name: "<init>".into(),
            descriptor: "(Ljava/lang/String;)V".into(),
        };
        let init = l
            .construct(class, &ctor, class, class)?
            .expect("LDAP name constructor");
        c.extend([W::LocalGet(0), W::Call(word("", l)), W::Call(init)]);
        if attrs {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    ATTRIBUTES,
                    "getAll",
                    "()Ljavax/naming/NamingEnumeration;",
                    l,
                )?),
                W::LocalSet(1),
            ]);
        }
    } else {
        let (ty, init) = collections::constructor(
            class,
            if attrs { BASIC } else { VECTOR },
            if attrs { "(Z)V" } else { "()V" },
            l,
        )?;
        c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
        if attrs {
            c.push(W::I32Const(1))
        }
        c.push(W::Call(init))
    }
    c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    if constructing && attrs {
        locals.extend([HANDLE, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD]);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(ITEMS, "hasMore", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(1),
            W::Call(virtual_call(ITEMS, "next", "()Ljava/lang/Object;", l)?),
            W::LocalTee(6),
            W::Call(virtual_call(ATTR, "getID", "()Ljava/lang/String;", l)?),
            W::LocalSet(7),
            W::LocalGet(6),
            W::Call(virtual_call(ATTR, "get", "()Ljava/lang/Object;", l)?),
            W::LocalSet(6),
        ]);
        field(class, 0, 0, c);
        c.extend([
            W::RefNull(HeapType::EXTERN),
            W::I32Const(121),
            W::I32Const(0),
        ]);
        invoke(Some(7), Some(6), 3, l, c)?;
        c.extend([W::LocalGet(0), cast(class), W::LocalGet(3), put(class)]);
    } else {
        c.extend([
            W::LocalGet(2),
            W::LocalGet(u32::from(constructing)),
            W::Call(virtual_call(
                if constructing { ITEMS_LIST } else { base },
                "size",
                "()I",
                l,
            )?),
            W::I32GeS,
            W::BrIf(1),
        ]);
        if attrs {
            locals.extend([HANDLE, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD]);
            c.push(W::LocalGet(1));
            for op in [116, 117] {
                field(class, 0, 0, c);
                c.extend([
                    W::RefNull(HeapType::EXTERN),
                    W::I32Const(op),
                    W::LocalGet(2),
                ]);
                invoke(None, None, 3, l, c)?;
                output(4, 5, op == 117, l, c)?;
            }
            c.extend([
                W::LocalTee(6),
                W::Call(virtual_call(
                    BASIC,
                    "put",
                    "(Ljava/lang/String;Ljava/lang/Object;)Ljavax/naming/directory/Attribute;",
                    l,
                )?),
                W::LocalTee(7),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(7),
                W::LocalGet(6),
                W::Call(virtual_call(ATTR, "add", "(Ljava/lang/Object;)Z", l)?),
                W::Drop,
                W::LocalGet(1),
                W::LocalGet(7),
                W::Call(virtual_call(
                    BASIC,
                    "put",
                    "(Ljavax/naming/directory/Attribute;)Ljavax/naming/directory/Attribute;",
                    l,
                )?),
                W::Drop,
                W::End,
            ]);
        } else if constructing {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(ITEMS_LIST, "get", "(I)Ljava/lang/Object;", l)?),
                W::Call(virtual_call(DN, "add", SET_RDN, l)?),
                W::Drop,
            ]);
        } else {
            let (method, desc) = if n == "getRdns" {
                ("getRdn", GET_RDN)
            } else {
                ("get", GET)
            };
            c.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                W::LocalGet(2),
                W::Call(virtual_call(DN, method, desc, l)?),
                W::Call(virtual_call(
                    VECTOR,
                    "addElement",
                    "(Ljava/lang/Object;)V",
                    l,
                )?),
            ]);
        }
    }
    c.extend([
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if constructing {
        if attrs {
            c.extend([W::LocalGet(2), W::I32Eqz, W::If(BlockType::Empty)]);
            throw(INVALID, l, c);
            c.push(W::End)
        }
    } else {
        c.push(W::LocalGet(1));
        if n == "getAll" {
            c.push(W::Call(virtual_call(VECTOR, "elements", ENUMERATION, l)?))
        } else if !attrs {
            c.push(W::Call(static_call(
                class,
                Builtin::Collections(collections::Class::Collections),
                "unmodifiableList",
                "(Ljava/util/List;)Ljava/util/List;",
                l,
            )?))
        }
    }
    Ok(locals)
}
