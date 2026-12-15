//! One stable Context per built-in scope. The current request, session or
//! conversation is resolved by the same accessors as client proxy calls.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{Value, instant::static_call, servlet::deployment::injection::BeanScope},
};
use BeanScope::{Application, Conversation, Dependent, Request, Session, Singleton};

pub(crate) const API: &[(&str, &str)] = &[
    ("getScope", "()Ljava/lang/Class;"),
    ("isActive", "()Z"),
    (
        "get",
        "(Ljakarta/enterprise/context/spi/Contextual;)Ljava/lang/Object;",
    ),
    (
        "get",
        "(Ljakarta/enterprise/context/spi/Contextual;Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;",
    ),
    ("destroy", "(Ljakarta/enterprise/context/spi/Contextual;)V"),
];

fn mirror<R: Read + Seek>(scope: BeanScope, l: &mut Linker<R>) -> Result<u32> {
    let ty = l.classes.load(scope.name())?;
    Ok(l.class_mirror(ty).1)
}

fn require_active<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::Call(virtual_call(B(Context), "isActive", "()Z", l)?),
        W::I32Eqz,
        W::If(E),
    ]);
    throw(Builtin::ContextNotActiveException, l, c);
    c.push(W::End);
    Ok(())
}

// Each deployment owns a registry keyed by the scope mirror captured at
// registration. A list retains registration order and duplicate entries.
const MAP: &str = "java/util/HashMap";
const LIST: &str = "java/util/ArrayList";

fn registry<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    if let Some(&index) = l.cdi_contexts.get("extensions") {
        return index;
    }
    let ty = l.builtin_instance(Builtin::by_name(MAP).unwrap());
    let index = l.global(Value::Ref(ty));
    l.cdi_contexts.insert("extensions", index);
    index
}

fn registered<R: Read + Seek>(
    scope: u32,
    list: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::GlobalGet(registry(l)),
        W::LocalGet(scope),
        invoke(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?,
        W::LocalSet(list),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::cdi) fn register<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SCOPE: u32 = 2;
    const ITEMS: u32 = 3;
    nonnull(1, l, c);
    let map = registry(l);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            B(Context),
            "getScope",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(SCOPE),
    ]);
    nonnull(SCOPE, l, c);
    c.extend([W::GlobalGet(map), W::RefIsNull, W::If(E)]);
    allocate(id, MAP, ITEMS, l, c)?;
    c.extend([W::LocalGet(ITEMS), W::GlobalSet(map), W::End]);
    registered(SCOPE, ITEMS, l, c)?;
    c.extend([W::LocalGet(ITEMS), W::RefIsNull, W::If(E)]);
    allocate(id, LIST, ITEMS, l, c)?;
    // An extension may register another context for a built-in scope.
    builtin(SCOPE, l, c, |l, c| {
        c.extend([
            W::LocalSet(4),
            W::LocalGet(ITEMS),
            W::LocalGet(4),
            invoke(LIST, "add", "(Ljava/lang/Object;)Z", l)?,
            W::Drop,
        ]);
        Ok(())
    })?;
    c.extend([
        W::GlobalGet(map),
        W::LocalGet(SCOPE),
        W::LocalGet(ITEMS),
        invoke(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?,
        W::Drop,
        W::End,
        W::LocalGet(ITEMS),
        W::LocalGet(1),
        invoke(LIST, "add", "(Ljava/lang/Object;)Z", l)?,
        W::Drop,
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn builtin<R: Read + Seek>(
    scope_local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    mut found: impl FnMut(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    let context = l.builtin_instance(B(ScopeContext));
    for scope in [
        Application,
        Singleton,
        Request,
        Session,
        Conversation,
        Dependent,
    ] {
        let global = match l.cdi_contexts.get(scope.name()) {
            Some(&index) => index,
            None => {
                let index = l.global(Value::Ref(context));
                l.cdi_contexts.insert(scope.name(), index);
                index
            }
        };
        let ty = mirror(scope, l)?;
        c.extend([
            W::LocalGet(scope_local),
            W::Call(ty),
            W::RefEq,
            W::If(E),
            W::GlobalGet(global),
            W::RefIsNull,
            W::If(E),
            W::Call(ty),
            W::StructNew(context),
            W::GlobalSet(global),
            W::End,
            W::GlobalGet(global),
        ]);
        found(l, c)?;
        c.push(W::End);
    }
    Ok(())
}

fn lookup<R: Read + Seek>(
    all: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITEMS: u32 = 2;
    const INDEX: u32 = 3;
    const CURRENT: u32 = 4;
    const ACTIVE: u32 = 5;
    nonnull(1, l, c);
    let collections = Builtin::by_name("java/util/Collections").unwrap();
    c.extend([W::GlobalGet(registry(l)), W::RefIsNull, W::I32Eqz, W::If(E)]);
    registered(1, ITEMS, l, c)?;
    c.extend([W::LocalGet(ITEMS), W::RefIsNull, W::I32Eqz, W::If(E)]);
    if all {
        c.extend([
            W::LocalGet(ITEMS),
            W::Call(static_call(
                id,
                collections,
                "unmodifiableList",
                "(Ljava/util/List;)Ljava/util/List;",
                l,
            )?),
            W::Return,
        ]);
    } else {
        // Activity may change between calls, including on the same thread.
        c.extend([
            W::Block(E),
            W::Loop(E),
            W::LocalGet(INDEX),
            W::LocalGet(ITEMS),
            invoke(LIST, "size", "()I", l)?,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(ITEMS),
            W::LocalGet(INDEX),
            invoke(LIST, "get", "(I)Ljava/lang/Object;", l)?,
            W::LocalTee(CURRENT),
            W::Call(virtual_call(B(Context), "isActive", "()Z", l)?),
            W::If(E),
            W::LocalGet(ACTIVE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(E),
        ]);
        throw(Builtin::IllegalStateException, l, c);
        c.extend([
            W::End,
            W::LocalGet(CURRENT),
            W::LocalSet(ACTIVE),
            W::End,
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(ACTIVE),
            W::RefIsNull,
            W::If(E),
        ]);
        throw(Builtin::ContextNotActiveException, l, c);
        c.extend([W::End, W::LocalGet(ACTIVE), W::Return]);
    }
    c.extend([W::End, W::End]);
    builtin(1, l, c, |l, c| {
        if all {
            c.push(W::Call(static_call(
                id,
                collections,
                "singletonList",
                "(Ljava/lang/Object;)Ljava/util/List;",
                l,
            )?));
        } else {
            c.push(W::LocalTee(CURRENT));
            require_active(l, c)?;
            c.push(W::LocalGet(CURRENT));
        }
        c.push(W::Return);
        Ok(())
    })?;
    if all {
        c.push(W::Call(static_call(
            id,
            collections,
            "emptyList",
            "()Ljava/util/List;",
            l,
        )?));
    } else {
        throw(Builtin::ContextNotActiveException, l, c);
    }
    Ok(vec![PAYLOAD, I, PAYLOAD, PAYLOAD])
}

// Return the extension-owned reference when this descriptor was linked
// with a custom scope. The context retains the child creation queue even
// after the calling injection site releases its own dependents.
pub(in crate::wasm::bytecode) fn custom_reference<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let bean = l.builtin_instance(B(BeanDescriptor));
    field(bean, 17, local, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
    field(bean, 18, local, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
    field(bean, 18, local, c);
    c.extend([W::Return, W::End]);
    extension_context(local, l, c)?;
    existing_or_create(local, l, c)?;
    c.extend([W::Return, W::End]);
    Ok(())
}

fn extension_context<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let bean = l.builtin_instance(B(BeanDescriptor));
    field(bean, 17, local, c);
    field(bean, 3, local, c);
    c.push(spi::call(spi::Class::BeanContainer, "getContext", l)?);
    Ok(())
}

// The active context is on the stack. It owns the creation queue.
fn existing_or_create<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let bean = l.builtin_instance(B(BeanDescriptor));
    c.push(W::LocalGet(local));
    field(bean, 17, local, c);
    c.extend([
        W::LocalGet(local),
        spi::call(spi::Class::BeanContainer, "createCreationalContext", l)?,
        W::Call(virtual_call(B(Context), "get", "(Ljakarta/enterprise/context/spi/Contextual;Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;", l)?),
    ]);
    Ok(())
}

// A normal-scope proxy consults the one-argument overload first. Most
// calls reuse an existing instance and need no creational context.
pub(in crate::wasm::bytecode) fn proxy_target<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    extension_context(0, l, c)?;
    c.extend([
        W::LocalTee(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            B(Context),
            "get",
            "(Ljakarta/enterprise/context/spi/Contextual;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(2),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    existing_or_create(0, l, c)
}

// Instance.destroy and Handle.destroy receive the client proxy. Resolve
// the declaration even if the proxy has never been invoked. Only the
// registered context knows whether a contextual instance exists.
pub(in crate::wasm::bytecode) fn extension_destroy<R: Read + Seek>(
    proxy: u32,
    declaration: &[W<'static>],
    l: &mut Linker<R>,
) -> Result<()> {
    let mut c = vec![W::LocalGet(0), W::GlobalGet(proxy), W::RefEq, W::If(E)];
    c.extend_from_slice(declaration);
    c.push(W::LocalSet(1));
    extension_context(1, l, &mut c)?;
    c.push(W::LocalTee(2));
    let alterable = l.classes.load_builtin(B(AlterableContext));
    l.type_test(alterable, &mut c);
    c.extend([W::I32Eqz, W::If(E)]);
    throw(Builtin::UnsupportedOperationException, l, &mut c);
    c.extend([
        W::End,
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(
            B(AlterableContext),
            "destroy",
            "(Ljakarta/enterprise/context/spi/Contextual;)V",
            l,
        )?),
        W::Return,
        W::End,
    ]);
    l.client_destruction.extend(c);
    Ok(())
}

fn active<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    for scope in [Request, Session, Conversation] {
        field(id, 0, 0, c);
        c.extend([W::Call(mirror(scope, l)?), W::RefEq, W::If(E)]);
        if scope == Request {
            c.extend(control::thread(l));
            c.extend([
                NIL,
                W::I32Const(0),
                W::Call(l.import(Import::ServletRequestControl)),
            ]);
        } else {
            c.push(W::Call(l.import(Import::ServletRequestActive)));
        }
        c.extend([W::Return, W::End]);
    }
    c.push(W::I32Const(1));
    Ok(())
}

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    owner: Class,
    name: &str,
    descriptor: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    match (owner, name) {
        (CdiManager, "getContext" | "getContexts") => {
            return lookup(name == "getContexts", id, l, c);
        }
        (ScopeContext, "getScope") => field(id, 0, 0, c),
        (ScopeContext, "isActive") => active(id, l, c)?,
        (ScopeContext, "get" | "destroy") => {
            c.push(W::LocalGet(0));
            require_active(l, c)?;
            crate::wasm::bytecode::documents::nonnull_with(
                1,
                Builtin::IllegalArgumentException,
                l,
                c,
            );
            // A self metadata wrapper and the manager descriptor identify
            // the same contextual instance in this scope.
            let wrapper = l.builtin_instance(B(BeanMetadata));
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(wrapper)),
                W::If(E),
            ]);
            field(wrapper, 0, 1, c);
            c.extend([W::LocalSet(1), W::End]);
            let bean = l.builtin_instance(B(BeanDescriptor));
            let is_bean = wasm_encoder::HeapType::Concrete(bean);
            let creation = descriptor.contains("CreationalContext;");
            if name == "get" {
                field(id, 0, 0, c);
                c.extend([W::Call(mirror(Dependent, l)?), W::RefEq, W::If(E)]);
                if creation {
                    // Direct dependent lookups do not attach the newly created
                    // instance to the caller's queue. Custom Contextual objects
                    // must still receive the exact context passed by the caller.
                    c.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(E),
                        W::LocalGet(1),
                        W::LocalGet(1),
                        W::RefTestNonNull(is_bean),
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    let context = l.builtin_instance(B(Creation));
                    let array = l.classes.load("[Ljava/lang/Object;")?;
                    c.extend([
                        W::LocalGet(2),
                        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(context)),
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    field(context, 3, 2, c);
                    c.push(W::Else);
                    new_queue(array, c);
                    c.extend([W::End, NIL, W::LocalGet(1), NIL, W::StructNew(context),
                        W::Else, W::LocalGet(2), W::End,
                        W::Call(virtual_call(B(Contextual), "create",
                            "(Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;", l)?),
                        W::Return, W::End,
                    ]);
                }
                c.extend([NIL, W::Return, W::End]);
            }
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(is_bean),
                W::I32Eqz,
                W::If(E),
            ]);
            locals = injection::custom_context(id, creation, name == "destroy", l, c)?;
            c.push(W::End);
            field(bean, 3, 1, c);
            field(id, 0, 0, c);
            c.extend([W::RefEq, W::I32Eqz, W::If(E)]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(W::End);
            field(bean, 13, 1, c);
            if creation {
                c.extend([W::LocalGet(2), W::RefIsNull, W::I32Eqz]);
            } else {
                c.push(W::I32Const(if name == "destroy" { 2 } else { 0 }));
            }
            c.push(W::Call(l.context_access()));
            if name == "destroy" {
                c.push(W::Drop);
            }
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
