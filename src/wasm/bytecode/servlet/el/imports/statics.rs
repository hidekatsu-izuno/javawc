//! Validate static imports without making Class.getMethods/getFields reachable.
use super::*;
use crate::java::classfile::{PUBLIC, STATIC};
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{documents::field, standard},
    dynamic_class::MIRROR_ID,
};
use std::collections::BTreeSet;

const OWNER: u32 = 4;
const NAME: u32 = 6;
const PENDING: u32 = 7;
const NEXT: u32 = 8;
const CURRENT: u32 = 9;
const INTERFACES: u32 = 10;
const INDEX: u32 = 11;
const ID: u32 = 12;
const ITEM: u32 = 13;

pub(super) fn register<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(5),
        W::Call(virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?),
        W::LocalSet(2),
        W::LocalGet(1),
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(STR, "substring", "(I)Ljava/lang/String;", l)?),
        W::LocalSet(NAME),
    ]);
    candidate(class, l, c)?;
    let error = l.exception(Builtin::Servlet(ElException));
    c.extend([W::LocalGet(OWNER), W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(error));
    c.push(W::End);

    // Walk the actual mirrors so that loader identity and interface diamonds
    // are handled correctly. Never read a field or invoke a class initializer.
    let (list, init) =
        collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
    let interfaces = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([
        W::StructNewDefault(list),
        W::LocalTee(PENDING),
        W::Call(init),
        W::LocalGet(PENDING),
        W::LocalGet(OWNER),
        W::Call(add),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(NEXT),
        W::LocalGet(PENDING),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(error));
    c.extend([
        W::End,
        W::LocalGet(PENDING),
        W::LocalGet(NEXT),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::LocalSet(CURRENT),
        W::LocalGet(NEXT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(NEXT),
    ]);
    declared(l, c)?;
    c.extend([
        W::BrIf(1),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(
            Builtin::Class,
            "getSuperclass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PENDING),
        W::LocalGet(ITEM),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(CURRENT),
        W::Call(virtual_call(
            Builtin::Class,
            "getInterfaces",
            "()[Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(INTERFACES),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(INTERFACES),
        cast(interfaces),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PENDING),
        W::LocalGet(INTERFACES),
        cast(interfaces),
        W::LocalGet(INDEX),
        W::ArrayGet(interfaces),
        W::LocalTee(ITEM),
        W::Call(virtual_call(LIST, "contains", "(Ljava/lang/Object;)Z", l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PENDING),
        W::LocalGet(ITEM),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    // Publish only after validation. Even inherited members resolve to the
    // imported class, not to the class declaring the member.
    collection(class, 1, C::HashMap, l, c)?;
    c.extend([
        W::LocalGet(NAME),
        W::LocalGet(OWNER),
        W::Call(virtual_call(MAP, "putIfAbsent", PUT, l)?),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(error));
    c.push(W::End);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn declared<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let mirror = l.builtin_instance(Builtin::Class);
    if let Some(index) = l.reflection_class_index() {
        c.extend([W::LocalGet(CURRENT), W::Call(index)]);
    } else {
        field(mirror, MIRROR_ID, CURRENT, c);
    }
    c.extend([W::LocalSet(ID), W::Block(BlockType::Result(ValType::I32))]);
    let owners = match l.classes.native_classes() {
        Some(names) => names.to_vec(),
        None => l.classes.classpath_class_names(),
    };
    for owner in owners {
        if l.classes.runtime_class(&owner).is_some() {
            continue;
        }
        let Ok(id) = l.classes.load(&owner) else {
            continue;
        };
        let Some(file) = l.classes.file(id) else {
            continue;
        };
        let visible = |flags: u16| flags & (PUBLIC | STATIC) == PUBLIC | STATIC;
        let mut names = BTreeSet::new();
        for f in &file.fields {
            if visible(f.access) {
                names.insert(f.name.as_str());
            }
        }
        if !l.classes.is_interface(id) {
            for m in &file.methods {
                if visible(m.access) && !m.name.starts_with('<') {
                    names.insert(m.name.as_str());
                }
            }
        }
        // An application class may shadow a disabled optional runtime type.
        // Even its empty declaration must prevent a lookup in that type.
        if names.is_empty() && Builtin::by_name(&owner).is_none() {
            continue;
        }
        c.extend([
            W::LocalGet(ID),
            W::I32Const(id as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        for name in names {
            c.extend([
                W::I32Const(1),
                W::LocalGet(NAME),
                W::Call(word(name, l)),
                W::Call(l.string_equals()),
                W::BrIf(1),
                W::Drop,
            ]);
        }
        c.extend([W::I32Const(0), W::Br(1), W::End]);
    }
    c.extend([W::LocalGet(CURRENT), cast(mirror)]);
    let string = l.runtime_string();
    let chars = l.classes.load("[C")?;
    c.extend(standard::text(NAME, string, chars));
    c.extend([
        W::I32Const(i32::from(l.classes.target_release())),
        W::Call(l.import(Import::ElDeclaredStatic)),
        W::End,
    ]);
    Ok(())
}
