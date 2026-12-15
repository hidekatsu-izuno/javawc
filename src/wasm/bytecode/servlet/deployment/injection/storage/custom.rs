//! Application Contextual implementations have no statically assigned bean ID.
//! Store one mutable list per live scope in the ordinary bean storage. Slot zero
//! links both the sentinel and each entry to the next entry.
use super::*;
use crate::wasm::bytecode::{
    cdi,
    documents::{cast, field, virtual_call},
};
use BeanScope::*;
use std::rc::Rc;
type Code = Vec<W<'static>>;
const E: BlockType = BlockType::Empty;
const NIL: W<'static> = W::RefNull(NULL_REF);
const HEAD: u32 = 3;
const PREV: u32 = 4;
const ENTRY: u32 = 5;
const VALUE: u32 = 6;
const KEY: u32 = 1;
const INSTANCE: u32 = 2;
const OWNER: u32 = 3;
const CONTEXTUAL: Builtin = Builtin::Cdi(cdi::Class::Contextual);

fn read(array: u32, local: u32, slot: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(local),
        cast(array),
        W::I32Const(slot as i32),
        W::ArrayGet(array),
    ]);
}

// Detach first. A callback can query or destroy another entry in this scope.
fn remove(array: u32, prev: u32, node: u32, destroy: u32, c: &mut Code) {
    c.extend([W::LocalGet(prev), cast(array), W::I32Const(0)]);
    read(array, node, 0, c);
    c.push(W::ArraySet(array));
    for slot in [KEY, INSTANCE, OWNER] {
        read(array, node, slot, c);
    }
    c.push(W::Call(destroy));
}

fn cleanup(array: u32, destroy: u32) -> Body {
    let mut c = vec![W::Block(E), W::Loop(E)];
    read(array, 0, 0, &mut c);
    c.extend([W::LocalTee(1), W::RefIsNull, W::BrIf(1)]);
    let mut callback = vec![];
    remove(array, 0, 1, destroy, &mut callback);
    remember_failure_at(callback, 2, 3, &mut c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(2),
        W::Throw(TAG),
        W::End,
        W::End,
    ]);
    Body::new([PAYLOAD; 3], c)
}

fn stores<R: Read + Seek>(
    array: u32,
    destroy: u32,
    l: &mut Linker<R>,
) -> Result<Rc<[(BeanScope, Storage)]>> {
    if let Some(existing) = &l.bean_discovery.custom_contexts {
        return Ok(existing.clone());
    }
    let disposer = l.synthetic_disposer(cleanup(array, destroy));
    let mut stores = Vec::new();
    for scope in [Application, Singleton, Request, Session, Conversation] {
        if l.servlet_deployment().is_none() && matches!(scope, Request | Session | Conversation) {
            continue;
        }
        let storage = Storage::new(scope, array, HEAD, 0, l)?;
        match &storage {
            Storage::Global { index, .. } => l.servlet_singletons.push((*index, vec![disposer])),
            Storage::Context { .. } => l.contextual_callbacks.push(vec![disposer]),
            Storage::Dependent => unreachable!(),
        }
        stores.push((scope, storage));
    }
    let stores: Rc<[_]> = stores.into();
    l.bean_discovery.custom_contexts = Some(stores.clone());
    Ok(stores)
}

fn publish(storage: &Storage, c: &mut Code) {
    match storage {
        Storage::Global { index, .. } => c.extend([W::LocalGet(HEAD), W::GlobalSet(*index)]),
        Storage::Context {
            thread,
            session,
            slot,
            access,
            ..
        } => {
            c.extend_from_slice(thread);
            if let Some((get, _)) = session {
                c.push(W::Call(*get));
            }
            c.extend([
                W::I32Const(*slot),
                W::LocalGet(HEAD),
                W::Call(*access),
                W::Drop,
            ]);
        }
        Storage::Dependent => unreachable!(),
    }
}

pub(in crate::wasm::bytecode) fn access<R: Read + Seek>(
    id: u32,
    creation: bool,
    delete: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let destroy = virtual_call(
        CONTEXTUAL,
        "destroy",
        "(Ljava/lang/Object;Ljakarta/enterprise/context/spi/CreationalContext;)V",
        l,
    )?;
    c.push(W::Block(E));
    for (scope, store) in stores(array, destroy, l)?.iter() {
        let class = l.classes.load(scope.name())?;
        field(id, 0, 0, c);
        c.extend([W::Call(l.class_mirror(class).1), W::RefEq, W::If(E)]);
        store.read(false, c);
        c.push(W::LocalSet(HEAD));
        if creation {
            c.extend([
                W::LocalGet(HEAD),
                W::RefIsNull,
                W::LocalGet(2),
                W::RefIsNull,
                W::I32Eqz,
                W::I32And,
                W::If(E),
                W::I32Const(1),
                W::ArrayNewDefault(array),
                W::LocalSet(HEAD),
            ]);
            publish(store, c);
            c.push(W::End);
        }
        c.extend([W::Br(1), W::End]);
    }
    c.extend([
        W::End,
        W::LocalGet(HEAD),
        W::LocalTee(PREV),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::Block(E),
        W::Loop(E),
    ]);
    read(array, PREV, 0, c);
    c.extend([W::LocalTee(ENTRY), W::RefIsNull, W::BrIf(1)]);
    // Weld indexes passivation-capable contextuals by their stable ID and
    // ordinary contextuals by Java key equality.
    let capable = cdi::spi::Class::PassivationCapable;
    let ty = l.classes.load_builtin(Builtin::CdiSpi(capable));
    c.push(W::LocalGet(1));
    l.type_test(ty, c);
    c.push(W::If(BlockType::Result(ValType::I32)));
    read(array, ENTRY, KEY, c);
    l.type_test(ty, c);
    c.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(1),
        cdi::spi::call(capable, "getId", l)?,
    ]);
    read(array, ENTRY, KEY, c);
    c.extend([
        cdi::spi::call(capable, "getId", l)?,
        W::Call(l.string_equals()),
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::LocalGet(1),
    ]);
    read(array, ENTRY, KEY, c);
    c.extend([
        W::Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::End,
        W::If(E),
    ]);
    if delete {
        remove(array, PREV, ENTRY, destroy, c);
    } else {
        read(array, ENTRY, INSTANCE, c);
    }
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(ENTRY),
        W::LocalSet(PREV),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if creation {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(E),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                CONTEXTUAL,
                "create",
                "(Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;",
                l,
            )?),
            W::LocalTee(VALUE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(E),
            W::LocalGet(HEAD),
            cast(array),
            W::I32Const(0),
        ]);
        read(array, HEAD, 0, c);
        c.extend([
            W::LocalGet(1),
            W::LocalGet(VALUE),
            W::LocalGet(2),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 4,
            },
            W::ArraySet(array),
            W::LocalGet(VALUE),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    c.push(W::End);
    if !delete {
        c.push(NIL);
    }
    c.push(W::Return);
    Ok(vec![PAYLOAD; if creation { 4 } else { 5 }])
}
