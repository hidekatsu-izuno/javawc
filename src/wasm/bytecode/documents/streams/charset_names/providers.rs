//! Charset SPI calls stay in the application image so overrides and exceptions
//! use the same Java objects as the code requesting a charset.
use super::*;
use crate::wasm::bytecode::{Value, services, threads};

const SPI: Builtin = Builtin::Document(CharsetProvider);
const LOADER: Builtin = Builtin::Services(services::Class::Loader);
const ITER: Builtin = Builtin::Collections(Collection::Iterator);
const LOCAL: Builtin = Builtin::ThreadLocal(threads::local::Class::ThreadLocal);
const ITERATOR: &str = "()Ljava/util/Iterator;";
const OBJECT: &str = "()Ljava/lang/Object;";

// Charset.lookup uses the exact requested spelling for its two most recent
// successful lookups. Built-in hits participate in eviction too.
#[derive(Clone, Copy)]
pub(super) struct Cache {
    names: [u32; 2],
    values: [u32; 2],
}

impl Cache {
    pub(super) fn new<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Self {
        let string = linker.runtime_string();
        let charset = linker.classes.load_builtin(Builtin::Document(Charset));
        let names = [0, 1].map(|i| {
            linker.builtin_global(
                &format!("java/nio/charset/Charset/key/{i}"),
                Value::Ref(string),
            )
        });
        let values = [0, 1].map(|i| {
            linker.builtin_global(
                &format!("java/nio/charset/Charset/value/{i}"),
                Value::Ref(charset),
            )
        });
        let cache = Self { names, values };
        let equals = linker.string_equals();
        for index in 0..2 {
            code.extend([
                W::LocalGet(0),
                W::GlobalGet(names[index]),
                W::Call(equals),
                W::If(BlockType::Empty),
                W::GlobalGet(values[index]),
                W::LocalSet(NAME),
            ]);
            if index == 1 {
                cache.insert(code);
            }
            code.extend([W::LocalGet(NAME), W::Return, W::End]);
        }
        cache
    }

    pub(super) fn insert(self, code: &mut Vec<W<'static>>) {
        for (slots, local) in [(self.names, 0), (self.values, NAME)] {
            code.extend([
                W::GlobalGet(slots[0]),
                W::GlobalSet(slots[1]),
                W::LocalGet(local),
                W::GlobalSet(slots[0]),
            ]);
        }
    }
}

fn iterator<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Java 8 opens service descriptors with InputStreamReader(in, "utf-8").
    // The name lookup affects which two entries remain cached even though
    // javawc has already parsed the descriptor while linking the archive.
    if linker.classes.target_release() == 8 {
        code.extend([
            W::Call(word("utf-8", linker)),
            W::Call(static_call(
                class,
                Builtin::Document(Charset),
                "forName",
                LOOKUP,
                linker,
            )?),
            W::Drop,
        ]);
    }
    let spi = linker.classes.load_builtin(SPI);
    code.extend([
        W::Call(linker.class_mirror(spi).1),
        W::Call(static_call(
            class,
            Builtin::ClassLoader,
            "getSystemClassLoader",
            "()Ljava/lang/ClassLoader;",
            linker,
        )?),
        W::Call(static_call(
            class,
            LOADER,
            "load",
            "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
            linker,
        )?),
        W::Call(virtual_call(LOADER, "iterator", ITERATOR, linker)?),
    ]);
    Ok(())
}

fn begin_loop<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalSet(local),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(local),
        W::Call(virtual_call(ITER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(local),
        W::Call(virtual_call(ITER, "next", OBJECT, linker)?),
    ]);
    Ok(())
}

pub(super) fn lookup<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const PROVIDERS: u32 = 2;
    const ERROR: u32 = 3;
    let (kind, init) = collections::constructor(class, LOCAL, "()V", linker)?;
    let guard = linker.builtin_global("java/nio/charset/Charset/lookupGuard", Value::Ref(kind));
    let remove = virtual_call(LOCAL, "remove", "()V", linker)?;
    code.extend([
        W::GlobalGet(guard),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(kind),
        W::LocalTee(PROVIDERS),
        W::Call(init),
        W::LocalGet(PROVIDERS),
        W::GlobalSet(guard),
        W::End,
        W::GlobalGet(guard),
        W::Call(virtual_call(LOCAL, "get", OBJECT, linker)?),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::GlobalGet(guard),
        W::GlobalGet(guard),
        W::Call(virtual_call(LOCAL, "set", "(Ljava/lang/Object;)V", linker)?),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    iterator(class, linker, code)?;
    begin_loop(PROVIDERS, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(SPI, "charsetForName", LOOKUP, linker)?),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::BrIf(0),
        W::End,
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(ERROR),
        W::GlobalGet(guard),
        W::Call(remove),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
        W::GlobalGet(guard),
        W::Call(remove),
        W::End,
    ]);
    Ok(())
}

pub(super) fn enumerate<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const PROVIDERS: u32 = 2;
    const CHARSETS: u32 = 3;
    iterator(class, linker, code)?;
    begin_loop(PROVIDERS, linker, code)?;
    code.push(W::Call(virtual_call(SPI, "charsets", ITERATOR, linker)?));
    begin_loop(CHARSETS, linker, code)?;
    let charset = linker.classes.load_builtin(Builtin::Document(Charset));
    linker.checked_cast(charset, 1, code);
    code.extend([
        W::LocalSet(1),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Document(Charset),
            "name",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Collections(Collection::Map),
            "putIfAbsent",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
