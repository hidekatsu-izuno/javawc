//! Per-registry provider sets. A category contains one instance per concrete class.
use super::*;
use crate::wasm::bytecode::exceptions;
const CATEGORIES: [Class; 5] = [
    ImageReaderSpi,
    ImageWriterSpi,
    ImageTranscoderSpi,
    ImageInputStreamSpi,
    ImageOutputStreamSpi,
];
const REG: &str = "(Ljava/lang/Object;Ljava/lang/Class;)Z";
const NOTIFY: &str = "(Ljavax/imageio/spi/ServiceRegistry;Ljava/lang/Class;)V";
const EACH: &str = "(Ljava/lang/Object;)V";
fn mirror<R: Read + Seek>(k: Class, l: &mut Linker<R>) -> W<'static> {
    let t = l.classes.load_builtin(io(k));
    W::Call(l.class_mirror(t).1)
}
fn categories<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(class, 0, 0, c);
    c.extend([
        call(MAP, "keySet", "()Ljava/util/Set;", l)?,
        call(api("java/util/Set"), "iterator", ITERATOR, l)?,
    ]);
    Ok(())
}
fn begin<R: Read + Seek>(iter: u32, current: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalSet(iter),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iter),
        call(ITER, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iter),
        call(ITER, "next", "()Ljava/lang/Object;", l)?,
        W::LocalSet(current),
    ]);
    Ok(())
}
fn end(c: &mut Code) {
    c.extend([W::Br(0), W::End, W::End])
}
fn bucket<R: Read + Seek>(
    class: u32,
    category: u32,
    list: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    field(class, 0, 0, c);
    c.extend([
        W::LocalGet(category),
        call(MAP, "get", GET, l)?,
        W::LocalTee(list),
        W::RefIsNull,
    ]);
    reject(BAD, l, c);
    Ok(())
}
fn callback<R: Read + Seek>(
    register: bool,
    provider: u32,
    category: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::LocalGet(provider),
        W::LocalGet(0),
        W::LocalGet(category),
        call(
            io(RegisterableService),
            if register {
                "onRegistration"
            } else {
                "onDeregistration"
            },
            NOTIFY,
            l,
        )?,
    ]);
    Ok(())
}
fn initialize<R: Read + Seek>(
    class: u32,
    obj: u32,
    map: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    create(class, api("java/util/LinkedHashMap"), map, l, c)?;
    threads::store(class, obj, 0, W::LocalGet(map), c);
    create(class, api("java/util/HashMap"), tmp, l, c)?;
    threads::store(class, obj, 1, W::LocalGet(tmp), c);
    Ok(())
}
// The five supported categories are disjoint SPI classes. Each provider
// therefore has just one set of direct predecessors in this registry.
fn forget<R: Read + Seek>(
    class: u32,
    provider: u32,
    iter: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    field(class, 1, 0, c);
    c.extend([W::LocalGet(provider), call(MAP, "remove", GET, l)?, W::Drop]);
    field(class, 1, 0, c);
    c.extend([
        call(MAP, "values", "()Ljava/util/Collection;", l)?,
        call(api("java/util/Collection"), "iterator", ITERATOR, l)?,
    ]);
    begin(iter, iter + 1, l, c)?;
    c.extend([
        W::LocalGet(iter + 1),
        W::LocalGet(provider),
        call(api("java/util/Set"), "remove", HAS, l)?,
        W::Drop,
    ]);
    end(c);
    Ok(())
}

// Scan the small registry in registration order until no more providers
// are ready. Cycles and providers blocked by them stay out of the result.
// Apply the caller's filter only after resolving all dependencies.
fn ordered<R: Read + Seek>(class: u32, b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let set = api("java/util/Set");
    let ready = b + 1;
    let provider = b + 3;
    let deps = b + 4;
    let size = b + 5;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(b - 1),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    field(class, 1, 0, c);
    c.extend([call(MAP, "isEmpty", "()Z", l)?, W::BrIf(0)]);
    create(
        class,
        Builtin::Collections(Coll::LinkedHashSet),
        ready,
        l,
        c,
    )?;
    c.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(ready),
        call(set, "size", "()I", l)?,
        W::LocalSet(size),
        W::LocalGet(b),
        call(LIST, "iterator", ITERATOR, l)?,
    ]);
    begin(b + 2, provider, l, c)?;
    field(class, 1, 0, c);
    c.extend([
        W::LocalGet(provider),
        call(MAP, "get", GET, l)?,
        W::LocalTee(deps),
        W::RefIsNull,
        W::If(BlockType::Result(INT)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(ready),
        W::LocalGet(deps),
        call(set, "containsAll", "(Ljava/util/Collection;)Z", l)?,
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(ready),
        W::LocalGet(provider),
        call(set, "add", HAS, l)?,
        W::Drop,
        W::End,
    ]);
    end(c);
    c.extend([
        W::LocalGet(ready),
        call(set, "size", "()I", l)?,
        W::LocalGet(size),
        W::I32Ne,
        W::BrIf(0),
        W::End,
        W::LocalGet(ready),
        call(set, "iterator", ITERATOR, l)?,
        W::LocalSet(b + 2),
        W::End,
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(_, n, d, _) = m;
    if matches!(n, "deregisterServiceProvider" | "deregisterAll") {
        l.image_provider_removal = true;
    }
    let mut a = vec![];
    match n {
        "getDefaultInstance" => {
            let global = registry_slot(l);
            c.extend([
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::StructNewDefault(l.builtin_instance(io(IIORegistry))),
                W::LocalSet(0),
            ]);
            initialize(class, 0, 1, 2, l, c)?;
            for k in CATEGORIES {
                create(class, LIST, 2, l, c)?;
                streams::install(k, 2, l, c)?;
                codecs::install(k, 2, l, c)?;
                c.extend([
                    W::LocalGet(1),
                    mirror(k, l),
                    W::LocalGet(2),
                    call(MAP, "put", PUT, l)?,
                    W::Drop,
                ]);
            }
            if CATEGORIES
                .iter()
                .any(|&k| l.classes.declares_service(io(k)))
            {
                c.extend([
                    W::LocalGet(0),
                    call(
                        io(IIORegistry),
                        "registerApplicationClasspathSpis",
                        "()V",
                        l,
                    )?,
                ]);
            }
            c.extend([
                W::LocalGet(0),
                W::GlobalSet(global),
                W::End,
                W::GlobalGet(global),
            ]);
            a = vec![PAYLOAD; 3];
        }
        "<init>" => {
            required(1, l, c);
            initialize(class, 0, 2, 3, l, c)?;
            c.push(W::LocalGet(1));
            begin(1, 4, l, c)?;
            c.push(W::I32Const(0));
            for k in CATEGORIES {
                c.extend([W::LocalGet(4), mirror(k, l), W::RefEq, W::I32Or]);
            }
            c.push(W::I32Eqz);
            reject(BAD, l, c);
            create(class, LIST, 3, l, c)?;
            c.extend([
                W::LocalGet(2),
                W::LocalGet(4),
                W::LocalGet(3),
                call(MAP, "put", PUT, l)?,
                W::Drop,
            ]);
            end(c);
            a = vec![PAYLOAD; 3];
        }
        "getCategories" => categories(class, l, c)?,
        "lookupProviders" => {
            required(0, l, c);
            let loader = api("java/util/ServiceLoader");
            c.push(W::LocalGet(0));
            if d.contains("ClassLoader") {
                c.push(W::LocalGet(1));
            }
            c.extend([
                W::Call(static_call(
                    class,
                    loader,
                    "load",
                    &d.replace("Ljava/util/Iterator;", "Ljava/util/ServiceLoader;"),
                    l,
                )?),
                call(loader, "iterator", ITERATOR, l)?,
            ]);
        }
        "registerApplicationClasspathSpis" => {
            categories(class, l, c)?;
            begin(1, 2, l, c)?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(2),
                W::Call(static_call(
                    class,
                    io(ServiceRegistry),
                    "lookupProviders",
                    "(Ljava/lang/Class;)Ljava/util/Iterator;",
                    l,
                )?),
                call(
                    io(ServiceRegistry),
                    "registerServiceProviders",
                    "(Ljava/util/Iterator;)V",
                    l,
                )?,
            ]);
            end(c);
            a = vec![PAYLOAD; 2]
        }
        "registerServiceProviders" => {
            required(1, l, c);
            c.push(W::LocalGet(1));
            begin(1, 2, l, c)?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(2),
                call(io(ServiceRegistry), "registerServiceProvider", EACH, l)?,
            ]);
            end(c);
            a.push(PAYLOAD)
        }
        "registerServiceProvider" | "deregisterServiceProvider" if d == EACH => {
            required(1, l, c);
            categories(class, l, c)?;
            begin(2, 3, l, c)?;
            c.extend([
                W::LocalGet(3),
                W::LocalGet(1),
                call(Builtin::Class, "isInstance", HAS, l)?,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(3),
                call(io(ServiceRegistry), n, REG, l)?,
                W::Drop,
                W::End,
            ]);
            end(c);
            a = vec![PAYLOAD; 2]
        }
        "registerServiceProvider" | "deregisterServiceProvider" => {
            let add = n == "registerServiceProvider";
            required(1, l, c);
            bucket(class, 2, 3, l, c)?;
            c.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                call(Builtin::Class, "isInstance", HAS, l)?,
                W::I32Eqz,
            ]);
            reject(api("java/lang/ClassCastException"), l, c);
            c.extend([W::LocalGet(3), call(LIST, "iterator", ITERATOR, l)?]);
            begin(4, 5, l, c)?;
            for obj in [1, 5] {
                c.push(W::LocalGet(obj));
                if add {
                    c.push(W::Call(l.object_class_function()));
                }
            }
            c.extend([
                W::RefEq,
                W::If(BlockType::Empty),
                W::LocalGet(4),
                call(ITER, "remove", "()V", l)?,
            ]);
            forget(class, 5, 7, l, c)?;
            callback(false, 5, 2, l, c)?;
            c.extend([W::I32Const(1), W::LocalSet(6), W::Br(2), W::End]);
            end(c);
            if add {
                c.extend([
                    W::LocalGet(3),
                    W::LocalGet(1),
                    call(LIST, "add", HAS, l)?,
                    W::Drop,
                ]);
                callback(true, 1, 2, l, c)?;
            }
            c.push(W::LocalGet(6));
            if add {
                c.push(W::I32Eqz);
            }
            a = vec![PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD]
        }
        "getServiceProviders" => {
            let filter = d.contains("$Filter;");
            let b = if filter { 4 } else { 3 };
            bucket(class, 1, b, l, c)?;
            c.extend([
                W::LocalGet(b),
                call(LIST, "iterator", ITERATOR, l)?,
                W::LocalSet(b + 2),
            ]);
            ordered(class, b, l, c)?;
            create(class, LIST, b + 1, l, c)?;
            c.push(W::LocalGet(b + 2));
            begin(b + 2, b + 3, l, c)?;
            if filter {
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(b + 3),
                    call(io(Filter), "filter", HAS, l)?,
                    W::I32Eqz,
                    W::BrIf(0),
                ]);
            }
            c.extend([
                W::LocalGet(b + 1),
                W::LocalGet(b + 3),
                call(LIST, "add", HAS, l)?,
                W::Drop,
            ]);
            end(c);
            c.extend([W::LocalGet(b + 1), call(LIST, "iterator", ITERATOR, l)?]);
            a = vec![PAYLOAD; 5];
            a.push(INT);
        }
        "contains" | "getServiceProviderByClass" => {
            required(1, l, c);
            categories(class, l, c)?;
            begin(2, 3, l, c)?;
            bucket(class, 3, 4, l, c)?;
            c.extend([W::LocalGet(4), call(LIST, "iterator", ITERATOR, l)?]);
            begin(5, 6, l, c)?;
            c.push(W::LocalGet(6));
            if n != "contains" {
                c.push(W::Call(l.object_class_function()));
            }
            c.extend([
                W::LocalGet(1),
                W::RefEq,
                W::If(BlockType::Empty),
                if n == "contains" {
                    W::I32Const(1)
                } else {
                    W::LocalGet(6)
                },
                W::Return,
                W::End,
            ]);
            end(c);
            end(c);
            c.push(if n == "contains" { W::I32Const(0) } else { NIL });
            a = vec![PAYLOAD; 5];
        }
        "deregisterAll" | "finalize" if d == "()V" => {
            categories(class, l, c)?;
            begin(1, 2, l, c)?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(2),
                call(
                    io(ServiceRegistry),
                    "deregisterAll",
                    "(Ljava/lang/Class;)V",
                    l,
                )?,
            ]);
            end(c);
            a = vec![PAYLOAD; 2]
        }
        "deregisterAll" => {
            bucket(class, 1, 2, l, c)?;
            c.extend([W::LocalGet(2), call(LIST, "iterator", ITERATOR, l)?]);
            begin(3, 4, l, c)?;
            c.extend([W::LocalGet(3), call(ITER, "remove", "()V", l)?]);
            forget(class, 4, 5, l, c)?;
            callback(false, 4, 1, l, c)?;
            end(c);
            a = vec![PAYLOAD; 5]
        }
        "setOrdering" | "unsetOrdering" => {
            bucket(class, 1, 4, l, c)?;
            required(2, l, c);
            required(3, l, c);
            c.extend([W::LocalGet(2), W::LocalGet(3), W::RefEq]);
            reject(BAD, l, c);
            for x in [2, 3] {
                c.extend([
                    W::LocalGet(4),
                    W::LocalGet(x),
                    call(LIST, "contains", HAS, l)?,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            }
            let set = api("java/util/Set");
            // Either operation first removes the reverse edge.
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(2),
                call(MAP, "get", GET, l)?,
                W::LocalTee(5),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Else,
                W::LocalGet(5),
                W::LocalGet(3),
                call(set, "remove", HAS, l)?,
            ]);
            if n == "unsetOrdering" {
                c.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
            } else {
                c.push(W::Drop);
            }
            c.push(W::End);
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(3),
                call(MAP, "get", GET, l)?,
                W::LocalTee(5),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            if n == "setOrdering" {
                create(class, Builtin::Collections(Coll::HashSet), 5, l, c)?;
                field(class, 1, 0, c);
                c.extend([
                    W::LocalGet(3),
                    W::LocalGet(5),
                    call(MAP, "put", PUT, l)?,
                    W::Drop,
                ]);
            } else {
                c.extend([W::I32Const(0), W::Return]);
            }
            c.extend([
                W::End,
                W::LocalGet(5),
                W::LocalGet(2),
                call(
                    set,
                    if n == "setOrdering" { "add" } else { "remove" },
                    HAS,
                    l,
                )?,
            ]);
            a = vec![PAYLOAD; 2];
        }
        _ => throw(Builtin::UnsupportedOperationException, l, c),
    }
    Ok(a)
}

pub(super) fn registry_slot<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    if let Some(g) = l.image_registry {
        return g;
    }
    let class = l.classes.load_builtin(io(IIORegistry));
    let g = l.builtin_global("javax/imageio/spi/IIORegistry/default", Value::Ref(class));
    l.image_registry = Some(g);
    g
}

fn default_registry<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        io(IIORegistry),
        "getDefaultInstance",
        "()Ljavax/imageio/spi/IIORegistry;",
        l,
    )?))
}

pub(in crate::wasm::bytecode) fn scan<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    c.extend([
        default_registry(class, l)?,
        call(
            io(IIORegistry),
            "registerApplicationClasspathSpis",
            "()V",
            l,
        )?,
    ]);
    Ok(vec![])
}

// The built-in names are already on the stack. Keep the direct array return
// for applications with neither a service declaration nor a live registry.
pub(in crate::wasm::bytecode) fn names<R: Read + Seek>(
    class: u32,
    reader: bool,
    getter: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const VALUES: u32 = 0;
    const REGISTRY: u32 = 1;
    const SET: u32 = 2;
    const PROVIDERS: u32 = 3;
    const INDEX: u32 = 4;
    let category = if reader {
        ImageReaderSpi
    } else {
        ImageWriterSpi
    };
    let declared = l.classes.declares_service(io(category));
    if !declared && !l.image_registry_reachable() {
        return Ok(vec![]);
    }
    let array = l.classes.load("[Ljava/lang/String;")?;
    let set = Builtin::Collections(Coll::LinkedHashSet);
    c.extend([
        default_registry(class, l)?,
        W::LocalSet(REGISTRY),
        W::LocalGet(REGISTRY),
        mirror(category, l),
        W::I32Const(1),
        call(
            io(ServiceRegistry),
            "getServiceProviders",
            "(Ljava/lang/Class;Z)Ljava/util/Iterator;",
            l,
        )?,
        W::LocalSet(PROVIDERS),
    ]);
    create(class, set, SET, l, c)?;
    // Enumerate only registered providers, including the built-ins. A removed
    // provider must not leave its aliases behind.
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::LocalGet(VALUES),
        W::RefIsNull,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(VALUES),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SET),
        W::LocalGet(VALUES),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        call(set, "add", HAS, l)?,
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(PROVIDERS),
        call(ITER, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(PROVIDERS),
        call(ITER, "next", "()Ljava/lang/Object;", l)?,
        call(io(ImageReaderWriterSpi), getter, "()[Ljava/lang/String;", l)?,
        W::LocalSet(VALUES),
    ]);
    // Java 8 passes null lists to Collections.addAll. Newer versions skip them.
    if l.classes.target_release() == 8 {
        crate::wasm::bytecode::documents::nonnull(VALUES, l, c);
    }
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(SET),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        call(
            set,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT])
}

// ImageIO reader and writer lookup uses a snapshot of matching providers. Store
// factories in the list so hasNext() never constructs a plug-in codec.
pub(in crate::wasm::bytecode) fn codecs<R: Read + Seek>(
    class: u32,
    getter: &str,
    read: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<bool> {
    let category = if read { ImageReaderSpi } else { ImageWriterSpi };
    let declared = l.classes.declares_service(io(category));
    if !declared && !l.image_registry_reachable() {
        return Ok(false);
    }
    const PROVIDERS: u32 = 3;
    const PROVIDER: u32 = 4;
    const NAMES: u32 = 5;
    const INDEX: u32 = 6;
    const SIGNATURE: u32 = 8;
    if getter == "canDecodeInput" {
        c.extend([W::LocalGet(INDEX), W::LocalSet(SIGNATURE)]);
    }
    let strings = l.classes.load("[Ljava/lang/String;")?;
    c.push(W::Block(BlockType::Empty));
    c.extend([
        default_registry(class, l)?,
        mirror(category, l),
        W::I32Const(1),
        call(
            io(ServiceRegistry),
            "getServiceProviders",
            "(Ljava/lang/Class;Z)Ljava/util/Iterator;",
            l,
        )?,
    ]);
    begin(PROVIDERS, PROVIDER, l, c)?;
    if getter == "canDecodeInput" {
        // One saved signature suffices for all built-ins. Insert a match at
        // its registry position without consuming input or invoking six probes.
        for id in 0..codecs::FORMATS.len() {
            let k = CodecSpi(id as u8, true);
            if k.since() > l.classes.target_release() {
                continue;
            }
            let provider = l.classes.load_builtin(io(k));
            c.push(W::LocalGet(PROVIDER));
            l.type_test(provider, c);
            c.extend([
                W::If(BlockType::Empty),
                W::LocalGet(SIGNATURE),
                W::I32Const(id as i32 + 1),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::LocalGet(PROVIDER),
                call(LIST, "add", HAS, l)?,
                W::Drop,
                W::End,
                W::Br(1),
                W::End,
            ]);
        }
        let stream = api("javax/imageio/stream/ImageInputStream");
        let ty = l.classes.load_builtin(stream);
        let reset = call(stream, "reset", "()V", l)?;
        c.extend([
            W::Call(l.class_mirror(ty).1),
            W::LocalGet(0),
            call(Builtin::Class, "isInstance", HAS, l)?,
            W::LocalTee(7),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            call(stream, "mark", "()V", l)?,
            W::End,
            W::Block(BlockType::Empty),
        ]);
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(PROVIDER),
            W::LocalGet(0),
            call(
                io(ImageReaderSpi),
                "canDecodeInput",
                "(Ljava/lang/Object;)Z",
                l,
            )?,
            W::LocalSet(INDEX),
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        // A failed probe must not consume input intended for another provider.
        c.extend([
            W::LocalSet(NAMES),
            W::LocalGet(7),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            reset.clone(),
            W::End,
            W::LocalGet(NAMES),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
                l.classes.load_builtin(Builtin::IOException),
            )),
            W::BrIf(1),
            W::LocalGet(NAMES),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(7),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            reset,
            W::End,
            W::LocalGet(INDEX),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::LocalGet(PROVIDER),
            call(LIST, "add", HAS, l)?,
            W::Drop,
            W::End,
        ]);
        end(c);
        c.push(W::End);
        return Ok(true);
    }
    let typed = getter == "canEncodeImage";
    let getter = if typed { "getFormatNames" } else { getter };
    c.extend([
        W::LocalGet(PROVIDER),
        call(io(ImageReaderWriterSpi), getter, "()[Ljava/lang/String;", l)?,
        W::LocalTee(NAMES),
        W::RefIsNull,
        W::BrIf(0),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(NAMES),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(NAMES),
        cast(strings),
        W::LocalGet(INDEX),
        W::ArrayGet(strings),
        if typed {
            W::Call(l.string_equals())
        } else {
            call(
                Builtin::String,
                "equalsIgnoreCase",
                "(Ljava/lang/String;)Z",
                l,
            )?
        },
        W::If(BlockType::Empty),
    ]);
    if typed {
        c.extend([
            W::LocalGet(PROVIDER),
            W::LocalGet(8),
            call(
                io(ImageWriterSpi),
                "canEncodeImage",
                "(Ljavax/imageio/ImageTypeSpecifier;)Z",
                l,
            )?,
            W::I32Eqz,
            W::BrIf(2),
        ]);
    }
    c.extend([
        W::LocalGet(1),
        W::LocalGet(PROVIDER),
        call(LIST, "add", HAS, l)?,
        W::Drop,
        W::Br(2),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
    ]);
    end(c);
    end(c);
    c.push(W::End);
    Ok(true)
}
