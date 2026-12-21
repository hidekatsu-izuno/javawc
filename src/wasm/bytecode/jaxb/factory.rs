//! Context paths combine package registries with UTF-8 jaxb.index resources.
//! Only the selected packages contribute classes to the runtime context.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    concat::word,
    documents::Class as D,
    filesystem::path::Cleanup,
    instant::static_call,
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
const PATH: &str = "(Ljava/lang/String;)Ljakarta/xml/bind/JAXBContext;";
const LOADED: &str = "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljakarta/xml/bind/JAXBContext;";
const PROPERTIES: &str =
    "(Ljava/lang/String;Ljava/lang/ClassLoader;Ljava/util/Map;)Ljakarta/xml/bind/JAXBContext;";
const TYPES: &str = "([Ljava/lang/Class;Ljava/util/Map;)Ljakarta/xml/bind/JAXBContext;";
const LOADER: u32 = 3;
const CLASSES: u32 = 4;
const PATHS: u32 = 5;
const INDEX: u32 = 6;
const PACKAGE: u32 = 7;
const FOUND: u32 = 8;
const INPUT: u32 = 9;
const TEXT: u32 = 10;
const READER: u32 = 11;
const LINE: u32 = 12;
const COMMENT: u32 = 13;
const ERROR: u32 = 14;
const SUPPRESSED: u32 = 15;
const CL: u32 = 16;
const EMPTY: BlockType = BlockType::Empty;
const STR: Builtin = Builtin::String;
const LIST: Builtin = Builtin::Collections(C::List);
use crate::wasm::bytecode::Code;
runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (JAXBContext,"newInstance",PATH|LOADED|PROPERTIES)=>Op::Factory,
    (JAXBContextFactory,"createContext",PROPERTIES|TYPES)=>Op::Abstract,
}

fn fail<R: Read + Seek>(class: u32, reason: &str, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    binding::fail(class, JAXBException, reason, l, c)
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let argc = match m.descriptor.as_str() {
        PATH => 1,
        LOADED => 2,
        _ => 3,
    };
    let mut locals = vec![PAYLOAD; 17 - argc];
    for slot in [INDEX, FOUND, COMMENT] {
        locals[slot as usize - argc] = ValType::I32;
    }
    c.extend([Get(0), W::RefIsNull, W::If(EMPTY)]);
    fail(class, "No package name is given", l, c)?;
    c.push(W::End);
    if argc == 1 {
        c.extend([
            Call(static_call(
                class,
                Builtin::Thread,
                "currentThread",
                "()Ljava/lang/Thread;",
                l,
            )?),
            Call(virtual_call(
                Builtin::Thread,
                "getContextClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?),
        ]);
    } else {
        c.push(Get(1));
    }
    c.extend([
        Tee(LOADER),
        W::RefIsNull,
        W::If(EMPTY),
        Call(static_call(
            class,
            Builtin::ClassLoader,
            "getSystemClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        Set(LOADER),
        W::End,
    ]);
    let (list, init) =
        collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
    let empty = virtual_call(STR, "isEmpty", "()Z", l)?;
    c.extend([
        W::StructNewDefault(list),
        Tee(CLASSES),
        Call(init),
        Get(0),
        Call(word(":", l)),
        Call(virtual_call(
            STR,
            "split",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            l,
        )?),
        Set(PATHS),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(INDEX),
        Get(PATHS),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        Get(PATHS),
        cast(strings),
        Get(INDEX),
        W::ArrayGet(strings),
        Set(PACKAGE),
        Get(INDEX),
        W::I32Const(1),
        W::I32Add,
        Set(INDEX),
        Get(PACKAGE),
        Call(empty),
        W::BrIf(0),
        W::I32Const(0),
        Set(FOUND),
    ]);
    // XJC factories expose model classes through their create* methods.
    for name in l.classes.classpath_class_names() {
        let Some(package) = name.strip_suffix("/ObjectFactory") else {
            continue;
        };
        let Some(file) = l.classes.bean_file(&name) else {
            continue;
        };
        c.extend([
            Get(PACKAGE),
            Call(word(&package.replace('/', "."), l)),
            Call(l.string_equals()),
            W::If(EMPTY),
        ]);
        c.push(W::Block(EMPTY));
        exceptions::open_catch(c);
        c.extend([
            Get(PACKAGE),
            Call(word(".ObjectFactory", l)),
            Call(l.concatenate_strings(2)),
            W::I32Const(0),
            Get(LOADER),
            Call(l.for_name_without_initialization()),
            Set(CL),
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        c.extend([
            Tee(ERROR),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
                l.classes.load_builtin(Builtin::ClassNotFoundException),
            )),
            W::I32Eqz,
            W::If(EMPTY),
            Get(ERROR),
            W::Throw(exceptions::TAG),
            W::End,
            W::RefNull(NULL_REF),
            Set(CL),
            W::End,
            Get(CL),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
            W::I32Const(1),
            Set(FOUND),
            Get(CLASSES),
            Get(CL),
            Call(add),
            W::Drop,
        ]);
        if !file
            .runtime_annotations(|s| s == "Ljakarta/xml/bind/annotation/XmlRegistry;")?
            .is_empty()
        {
            for method in &file.methods {
                if !method.name.starts_with("create") {
                    continue;
                }
                let Some(target) = method
                    .descriptor
                    .strip_prefix("()L")
                    .and_then(|s| s.strip_suffix(';'))
                else {
                    continue;
                };
                if l.classes.bean_file(target).is_none() {
                    continue;
                }
                let ty = l.classes.load(target)?;
                c.extend([Get(CLASSES), Call(l.class_mirror(ty).1), Call(add), W::Drop]);
            }
        }
        c.extend([W::End, W::End]);
    }

    c.push(W::Block(EMPTY));
    exceptions::open_catch(c);
    c.extend([
        Get(LOADER),
        Get(PACKAGE),
        W::I32Const('.' as i32),
        W::I32Const('/' as i32),
        Call(virtual_call(STR, "replace", "(CC)Ljava/lang/String;", l)?),
        Call(word("/jaxb.index", l)),
        Call(l.concatenate_strings(2)),
        Call(virtual_call(
            Builtin::ClassLoader,
            "getResourceAsStream",
            "(Ljava/lang/String;)Ljava/io/InputStream;",
            l,
        )?),
        Tee(INPUT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::I32Const(1),
        Set(FOUND),
    ]);
    let cleanup = Cleanup::new(INPUT, ERROR, SUPPRESSED, Builtin::InputStream, l)?;
    Cleanup::begin(c);
    let buffered = Builtin::Document(D::BufferedReader);
    let (input, decode) = collections::constructor(
        class,
        Builtin::Document(D::InputStreamReader),
        "(Ljava/io/InputStream;Ljava/lang/String;)V",
        l,
    )?;
    let (reader, wrap) = collections::constructor(class, buffered, "(Ljava/io/Reader;)V", l)?;
    c.extend([
        W::StructNewDefault(input),
        Tee(TEXT),
        Get(INPUT),
        Call(word("UTF-8", l)),
        Call(decode),
        W::StructNewDefault(reader),
        Tee(READER),
        Get(TEXT),
        Call(wrap),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(READER),
        Call(virtual_call(buffered, "readLine", STRING, l)?),
        Tee(LINE),
        W::RefIsNull,
        W::BrIf(1),
        Get(LINE),
        W::I32Const('#' as i32),
        Call(virtual_call(STR, "indexOf", "(I)I", l)?),
        Tee(COMMENT),
        W::I32Const(0),
        W::I32GeS,
        W::If(EMPTY),
        Get(LINE),
        W::I32Const(0),
        Get(COMMENT),
        Call(virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?),
        Set(LINE),
        W::End,
        Get(LINE),
        Call(virtual_call(STR, "trim", STRING, l)?),
        Tee(LINE),
        Call(empty),
        W::BrIf(0),
        Get(LINE),
        Call(word(".class", l)),
        Call(virtual_call(STR, "endsWith", "(Ljava/lang/String;)Z", l)?),
        W::If(EMPTY),
    ]);
    fail(class, "Illegal entry in jaxb.index", l, c)?;
    c.extend([
        W::End,
        Get(CLASSES),
        Get(PACKAGE),
        Call(word(".", l)),
        Get(LINE),
        Call(l.concatenate_strings(3)),
        W::I32Const(0),
        Get(LOADER),
        Call(l.for_name_without_initialization()),
        Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    cleanup.end(c);
    c.extend([W::End, W::Br(2)]);
    exceptions::close_catch(c);
    c.push(Set(ERROR));
    for ty in [Builtin::ClassNotFoundException, Builtin::IOException] {
        c.extend([
            Get(ERROR),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(l.classes.load_builtin(ty))),
            W::If(EMPTY),
        ]);
        fail(class, "Cannot read classes from jaxb.index", l, c)?;
        c.push(W::End);
    }
    c.extend([
        Get(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
        Get(FOUND),
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    fail(class, "Package has no ObjectFactory or jaxb.index", l, c)?;
    c.extend([
        W::End,
        W::Br(0),
        W::End,
        W::End,
        Get(CLASSES),
        Call(virtual_call(LIST, "isEmpty", "()Z", l)?),
        W::If(EMPTY),
    ]);
    fail(class, "No classes in context path", l, c)?;
    let array = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([
        W::End,
        Get(CLASSES),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        Call(virtual_call(
            LIST,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
        if argc == 3 {
            Get(2)
        } else {
            W::RefNull(NULL_REF)
        },
        Call(static_call(class, J(JAXBContext), "newInstance", TYPES, l)?),
    ]);
    Ok(locals)
}
