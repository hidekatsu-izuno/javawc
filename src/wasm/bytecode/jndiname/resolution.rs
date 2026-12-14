//! ResolveResult clones incoming names. A LinkRef instead snapshots the link
//! as a StringRefAddr and validates that the address remains present on read.
use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::exceptions};
const SET_NAME: &str = "(Ljavax/naming/Name;)V";
const SET_TEXT: &str = "(Ljava/lang/String;)V";
const GET_OBJECT: &str = "()Ljava/lang/Object;";
const GET_STRING: &str = "()Ljava/lang/String;";
const NAME: Builtin = Builtin::Naming(naming::Class::Name);
const REFERENCE: Builtin = Builtin::Naming(naming::Class::Reference);
const ADDRESS: Builtin = Builtin::Naming(naming::Class::StringRefAddr);
const COMPOSITE: Builtin = Builtin::JndiName(CompositeName);
const RESOLVE: Builtin = Builtin::JndiName(ResolveResult);
pub(super) const LINK: &[(&str, &str)] = &[
    ("<init>", SET_NAME),
    ("<init>", SET_TEXT),
    ("getLinkName", GET_STRING),
];
pub(super) const RESULT: &[(&str, &str)] = &[
    ("<init>", "()V"),
    ("<init>", "(Ljava/lang/Object;Ljava/lang/String;)V"),
    ("<init>", "(Ljava/lang/Object;Ljavax/naming/Name;)V"),
    ("getResolvedObj", GET_OBJECT),
    ("setResolvedObj", "(Ljava/lang/Object;)V"),
    ("getRemainingName", "()Ljavax/naming/Name;"),
    ("setRemainingName", SET_NAME),
    ("appendRemainingName", SET_NAME),
    ("appendRemainingComponent", SET_TEXT),
];
fn link<T: Read + Seek>(
    class: u32,
    n: &str,
    d: &str,
    l: &mut Linker<T>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = word("javax.naming.LinkRef", l);
    let key = word("LinkAddress", l);
    if n == "<init>" {
        let (ty, init) =
            collections::constructor(class, ADDRESS, "(Ljava/lang/String;Ljava/lang/String;)V", l)?;
        if d == SET_NAME {
            nonnull(1, l, c)
        }
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(2),
            W::Call(key),
            W::LocalGet(1),
        ]);
        if d == SET_NAME {
            c.push(W::Call(virtual_call(
                Builtin::Object,
                "toString",
                GET_STRING,
                l,
            )?))
        }
        let base = l.builtin_instance(REFERENCE);
        let ctor = l
            .construct(
                class,
                &MethodRef {
                    class: REFERENCE.name().into(),
                    name: "<init>".into(),
                    descriptor: "(Ljava/lang/String;Ljavax/naming/RefAddr;)V".into(),
                },
                base,
                class,
            )?
            .expect("Reference constructor");
        c.extend([
            W::Call(init),
            W::LocalGet(0),
            W::Call(name),
            W::LocalGet(2),
            W::Call(ctor),
        ]);
    } else {
        c.push(W::Block(BlockType::Empty));
        field(class, 0, 0, c);
        c.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(1),
            W::Call(name),
            W::Call(l.string_equals()),
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(0),
            W::Call(key),
            W::Call(virtual_call(
                REFERENCE,
                "get",
                "(Ljava/lang/String;)Ljavax/naming/RefAddr;",
                l,
            )?),
            W::LocalTee(1),
        ]);
        let address = l.classes.load_builtin(ADDRESS);
        l.type_test(address, c);
        c.extend([
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(1),
            W::Call(virtual_call(ADDRESS, "getContent", GET_OBJECT, l)?),
            W::Return,
            W::End,
        ]);
        throw(Builtin::Naming(naming::Class::MalformedLinkException), l, c)
    }
    Ok(vec![PAYLOAD])
}
fn catch_invalid<T: Read + Seek>(local: u32, l: &mut Linker<T>, c: &mut Vec<W<'static>>) {
    c.push(W::Return);
    exceptions::close_catch(c);
    c.push(W::LocalTee(local));
    let ty = l.classes.load_builtin(INVALID);
    l.type_test(ty, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
}
pub(super) fn emit<T: Read + Seek>(
    Method(owner, n, d): Method,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner == LinkRef {
        return link(class, n, d, l, c);
    }
    let put = |field_index| W::StructSet {
        struct_type_index: class,
        field_index,
    };
    match n {
        "getResolvedObj" => field(class, 0, 0, c),
        "getRemainingName" => field(class, 1, 0, c),
        "<init>" if d == "()V" => {}
        "<init>" | "setResolvedObj" => {
            c.extend([W::LocalGet(0), cast(class), W::LocalGet(1), put(0)]);
            if d.ends_with("Ljava/lang/String;)V") {
                let (ty, init) = collections::constructor(class, COMPOSITE, SET_TEXT, l)?;
                exceptions::open_catch(c);
                c.extend([
                    W::StructNewDefault(ty),
                    W::LocalTee(3),
                    W::LocalGet(2),
                    W::Call(init),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(3),
                    put(1),
                ]);
                catch_invalid(3, l, c);
                return Ok(vec![PAYLOAD]);
            } else if n == "<init>" {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::Call(virtual_call(RESOLVE, "setRemainingName", SET_NAME, l)?),
                ])
            }
        }
        "appendRemainingComponent" => {
            let (ty, init) = collections::constructor(class, COMPOSITE, "()V", l)?;
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
                W::StructNewDefault(ty),
                W::LocalTee(2),
                W::Call(init),
                W::LocalGet(0),
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(virtual_call(COMPOSITE, "add", ADD, l)?),
                W::Call(virtual_call(RESOLVE, "appendRemainingName", SET_NAME, l)?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "setRemainingName" | "appendRemainingName" => {
            c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
            if n == "setRemainingName" {
                c.extend([W::LocalGet(0), cast(class), W::LocalGet(1), put(1)])
            }
            c.extend([W::Return, W::End]);
            if n == "appendRemainingName" {
                field(class, 1, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        NAME,
                        "addAll",
                        "(Ljavax/naming/Name;)Ljavax/naming/Name;",
                        l,
                    )?),
                    W::Drop,
                ]);
                catch_invalid(2, l, c);
                c.extend([W::Return, W::End]);
            }
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                W::Call(virtual_call(NAME, "clone", GET_OBJECT, l)?),
                put(1),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
