//! Per-registry provider sets. A category contains one instance per concrete class.
use super::*;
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
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(_, n, d, _) = m;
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
            a = vec![PAYLOAD, PAYLOAD, PAYLOAD, INT]
        }
        "getServiceProviders" => {
            let filter = d.contains("$Filter;");
            let b = if filter { 4 } else { 3 };
            bucket(class, 1, b, l, c)?;
            create(class, LIST, b + 1, l, c)?;
            c.extend([W::LocalGet(b), call(LIST, "iterator", ITERATOR, l)?]);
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
            a = vec![PAYLOAD; 4];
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
            callback(false, 4, 1, l, c)?;
            end(c);
            a = vec![PAYLOAD; 3]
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
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(2),
                call(MAP, "get", GET, l)?,
                W::LocalGet(3),
                W::RefEq,
            ]);
            if n == "setOrdering" {
                c.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
                field(class, 1, 0, c);
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(3),
                    call(MAP, "put", PUT, l)?,
                    W::Drop,
                    W::LocalGet(4),
                    W::LocalGet(2),
                    call(LIST, "remove", HAS, l)?,
                    W::Drop,
                    W::LocalGet(4),
                    W::LocalGet(4),
                    W::LocalGet(3),
                    call(LIST, "indexOf", "(Ljava/lang/Object;)I", l)?,
                    W::LocalGet(2),
                    call(LIST, "add", "(ILjava/lang/Object;)V", l)?,
                    W::I32Const(1),
                ]);
            } else {
                c.extend([W::If(BlockType::Result(INT))]);
                field(class, 1, 0, c);
                c.extend([
                    W::LocalGet(2),
                    call(MAP, "remove", GET, l)?,
                    W::Drop,
                    W::I32Const(1),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            a.push(PAYLOAD)
        }
        _ => throw(Builtin::UnsupportedOperationException, l, c),
    }
    Ok(a)
}

fn registry_slot<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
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
    c.push(W::LocalSet(VALUES));
    if declared {
        c.push(default_registry(class, l)?);
    } else {
        c.push(W::GlobalGet(registry_slot(l)));
    }
    c.extend([
        W::LocalTee(REGISTRY),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(VALUES),
        W::Return,
        W::End,
        W::LocalGet(REGISTRY),
        mirror(category, l),
        W::I32Const(1),
        call(
            io(ServiceRegistry),
            "getServiceProviders",
            "(Ljava/lang/Class;Z)Ljava/util/Iterator;",
            l,
        )?,
        W::LocalTee(PROVIDERS),
        call(ITER, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUES),
        W::Return,
        W::End,
    ]);
    create(class, set, SET, l, c)?;
    // First collect built-ins, then each provider's aliases. Suffix and MIME
    // lists can be null and overlapping names must be reported only once.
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
