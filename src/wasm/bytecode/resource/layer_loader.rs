//! Load the packages assigned to a one-loader or many-loader child layer.
//! A caller-provided loader retains its own delegation and findClass methods.
use super::*;
use crate::wasm::bytecode::{
    concat,
    documents::{field, virtual_call},
    http,
    language::{self, Class},
    security_domain,
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};

const MODULE: Builtin = Builtin::Language(Class::Module);
const READER: Builtin = Builtin::Language(Class::ModuleReader);
const REFERENCE: Builtin = Builtin::Language(Class::ModuleReference);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const EMPTY: BlockType = BlockType::Empty;
const MAP: u32 = 3;
const OWNER: u32 = 4;
const DOT: u32 = 5;
const REF: u32 = 6;
const INPUT: u32 = 7;
const BUFFER: u32 = 8;
const RESULT: u32 = 9;
const ERROR: u32 = 10;

fn owner<R: Read + Seek>(
    class: u32,
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, LOADER_MODULES, 0, c);
    c.extend([
        Tee(MAP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        Get(name),
        W::I32Const(46),
        Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        Set(DOT),
        Get(MAP),
    ]);
    loader::package_name(name, DOT, l, c)?;
    c.extend([
        Call(class_map_call(
            l,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        Set(OWNER),
        W::End,
    ]);
    Ok(())
}

pub(super) fn load<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    lookup::remap_name(1, false, l, c)?;
    c.extend([
        Get(0),
        Get(1),
        Call(l.find_loaded_class()),
        Tee(OWNER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        Get(OWNER),
        W::Return,
        W::End,
    ]);
    owner(class, 1, l, c)?;
    let parent = l
        .special_call(
            class,
            &MethodRef {
                class: Builtin::ClassLoader.name().into(),
                name: "loadClass".into(),
                descriptor: "(Ljava/lang/String;Z)Ljava/lang/Class;".into(),
            },
            false,
        )?
        .0;
    let base = l.classes.load_builtin(Builtin::ClassLoader);
    let local = loader_method(l, base, "loadClass", lookup::MODULE_DESCRIPTOR)?;
    c.extend([Get(OWNER), W::RefIsNull, W::If(EMPTY)]);
    // Local packages take priority. Delegate only ordinary loadClass calls,
    // never the module-specific Class.forName(Module, name) lookup.
    field(class, l.classes.field_index(class, 0), 0, c);
    c.extend([Tee(MAP), W::RefIsNull, W::I32Eqz, W::If(EMPTY), Get(MAP)]);
    loader::package_name(1, DOT, l, c)?;
    c.extend([
        Call(class_map_call(
            l,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        Tee(OWNER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        Get(OWNER),
        Get(1),
        Call(loader_method(
            l,
            base,
            "loadClass",
            lookup::CALLER_DESCRIPTOR,
        )?),
        W::Return,
        W::End,
        W::End,
        Get(0),
        Get(1),
        Get(2),
        Call(parent),
        W::Return,
        W::End,
        Get(0),
        Get(OWNER),
        Get(1),
        Call(local),
        Tee(OWNER),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    exceptions::throw_new_with_message(l.exception(Builtin::ClassNotFoundException), Get(1), c);
    c.extend([W::End, Get(OWNER)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn require<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        Tee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(l.exception(error))),
        W::I32Eqz,
        W::If(EMPTY),
        Get(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
}

pub(super) fn find<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    owner(class, 2, l, c)?;
    c.extend([
        Get(OWNER),
        W::RefIsNull,
        W::If(EMPTY),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        Get(OWNER),
        Call(virtual_call(MODULE, "getName", "()Ljava/lang/String;", l)?),
        Get(1),
        Call(l.string_equals()),
        W::I32Eqz,
        W::If(EMPTY),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    reader(l, c)?;
    let unwrap = virtual_call(
        OPTIONAL,
        "orElse",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let release = virtual_call(READER, "release", "(Ljava/nio/ByteBuffer;)V", l)?;
    exceptions::open_catch(c);
    c.extend([
        Get(INPUT),
        Get(2),
        W::I32Const(46),
        W::I32Const(47),
        Call(virtual_call(
            Builtin::String,
            "replace",
            "(CC)Ljava/lang/String;",
            l,
        )?),
        Call(concat::word(".class", l)),
        Call(l.concatenate_strings(2)),
        Call(virtual_call(
            READER,
            "read",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            l,
        )?),
        W::RefNull(NULL_REF),
        Call(unwrap),
        Tee(BUFFER),
        W::RefIsNull,
        W::If(EMPTY),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    c.push(W::Block(EMPTY));
    exceptions::open_catch(c);
    c.extend([
        Get(REF),
        Call(virtual_call(
            REFERENCE,
            "location",
            "()Ljava/util/Optional;",
            l,
        )?),
        Set(RESULT),
    ]);
    optional_url(l, c)?;
    let define = l.special_call(class,&MethodRef{
        class:Builtin::SecureClassLoader.name().into(),name:"defineClass".into(),
        descriptor:"(Ljava/lang/String;Ljava/nio/ByteBuffer;Ljava/security/CodeSource;)Ljava/lang/Class;".into()
    },false)?.0;
    c.extend([
        Get(0),
        Get(2),
        Get(BUFFER),
        Get(RESULT),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(
            l.builtin_instance(Builtin::SecurityDomain(security_domain::Class::CodeSource)),
        ),
        Call(define),
        Set(RESULT),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        Set(ERROR),
        Get(INPUT),
        Get(BUFFER),
        Call(release),
        Get(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
        Get(INPUT),
        Get(BUFFER),
        Call(release),
        Get(RESULT),
        W::Return,
    ]);
    exceptions::close_catch(c);
    require(Builtin::IOException, l, c);
    c.push(W::RefNull(NULL_REF));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

// The class and resource paths share the module reader and failed-open sentinel.
fn reader<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let module = l.classes.load_builtin(MODULE);
    field(module, language::module::RESOLVED, OWNER, c);
    c.extend([
        Call(virtual_call(
            Builtin::Language(Class::ResolvedModule),
            "reference",
            "()Ljava/lang/module/ModuleReference;",
            l,
        )?),
        Set(REF),
        Get(MAP),
        Get(OWNER),
        Call(class_map_call(
            l,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        Tee(INPUT),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    // Module keys are distinct from the registry's string keys. An open
    // failure is permanent, but an IOException from read is per request.
    c.push(W::Block(EMPTY));
    exceptions::open_catch(c);
    c.extend([
        Get(REF),
        Call(virtual_call(
            REFERENCE,
            "open",
            "()Ljava/lang/module/ModuleReader;",
            l,
        )?),
        Set(INPUT),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    require(Builtin::IOException, l, c);
    c.extend([
        Get(OWNER),
        Set(INPUT),
        W::End,
        Get(MAP),
        Get(OWNER),
        Get(INPUT),
        Call(class_map_call(
            l,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        W::Drop,
        W::End,
        Get(INPUT),
        Get(OWNER),
        W::RefEq,
        W::If(EMPTY),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    Ok(())
}

// RESULT holds Optional<URI> on entry and a nullable URL on return.
fn optional_url<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let unwrap = virtual_call(
        OPTIONAL,
        "orElse",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    c.push(W::Block(EMPTY));
    exceptions::open_catch(c);
    c.extend([
        Get(RESULT),
        W::RefNull(NULL_REF),
        Call(unwrap),
        Tee(RESULT),
        W::RefIsNull,
        W::BrIf(2),
        Get(RESULT),
        Call(virtual_call(
            Builtin::Http(http::Class::Uri),
            "toURL",
            "()Ljava/net/URL;",
            l,
        )?),
        Set(RESULT),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        Tee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::MalformedURLException),
        )),
        Get(ERROR),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::IllegalArgumentException),
        )),
        W::I32Or,
        W::I32Eqz,
        W::If(EMPTY),
        Get(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
        W::RefNull(NULL_REF),
        Set(RESULT),
        W::End,
    ]);
    Ok(())
}

pub(super) fn resource<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([
        Get(1),
        W::RefIsNull,
        W::If(EMPTY),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, LOADER_MODULES, 0, c);
    c.extend([
        Tee(MAP),
        W::RefIsNull,
        W::If(EMPTY),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        Get(MAP),
        Call(concat::word("/", l)),
        Get(1),
        Call(l.concatenate_strings(2)),
        Call(class_map_call(
            l,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        Tee(OWNER),
        W::RefIsNull,
        W::If(EMPTY),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    reader(l, c)?;
    c.extend([
        Get(INPUT),
        Get(2),
        Call(virtual_call(
            READER,
            "find",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            l,
        )?),
        Set(RESULT),
    ]);
    optional_url(l, c)?;
    c.push(Get(RESULT));
    Ok(vec![PAYLOAD; 8])
}

// For a package owned by this loader only its defining module participates.
// Other names (including META-INF/services) can occur in every local module.
pub(super) fn search<R: Read + Seek>(
    lookup: Lookup,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{
        collections::{self, Class as C},
        instant::static_call,
    };
    const PACKAGE: u32 = 2;
    const TARGET: u32 = 3;
    const MODULES: u32 = 4;
    const INDEX: u32 = 5;
    const CURRENT: u32 = 6;
    const URL: u32 = 7;
    const RESULTS: u32 = 8;
    const LIST: Builtin = Builtin::Collections(C::List);
    let all = lookup == Lookup::All;
    if all {
        let (list, init) =
            collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
        c.extend([W::StructNewDefault(list), Tee(RESULTS), Call(init)]);
    }
    c.extend([
        Get(1),
        W::I32Const(47),
        Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        Set(INDEX),
    ]);
    field(class, LOADER_MODULES, 0, c);
    loader::package_name(1, INDEX, l, c)?;
    c.extend([
        W::I32Const(47),
        W::I32Const(46),
        Call(virtual_call(
            Builtin::String,
            "replace",
            "(CC)Ljava/lang/String;",
            l,
        )?),
        Tee(PACKAGE),
        Call(class_map_call(
            l,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        Set(TARGET),
        W::I32Const(0),
        Set(INDEX),
    ]);
    field(class, l.classes.field_index(class, 1), 0, c);
    c.extend([
        Set(MODULES),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(TARGET),
        W::RefIsNull,
        W::If(EMPTY),
        Get(INDEX),
        Get(MODULES),
        Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(2),
        Get(MODULES),
        Get(INDEX),
        Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        Set(CURRENT),
        Get(INDEX),
        W::I32Const(1),
        W::I32Add,
        Set(INDEX),
        W::Else,
        Get(TARGET),
        Set(CURRENT),
        W::End,
        W::Block(EMPTY),
    ]);
    if !all {
        c.push(W::Block(EMPTY));
        exceptions::open_catch(c);
    }
    c.extend([
        Get(0),
        Get(CURRENT),
        Call(virtual_call(MODULE, "getName", "()Ljava/lang/String;", l)?),
        Get(1),
        Call(virtual_call(
            Builtin::ClassLoader,
            "findResource",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/net/URL;",
            l,
        )?),
        Set(URL),
    ]);
    if !all {
        // Single lookup continues after an IOException. Enumeration propagates it.
        c.push(W::Br(2));
        exceptions::close_catch(c);
        require(Builtin::IOException, l, c);
        c.push(W::Br(1));
        c.push(W::End);
    }
    let ends = virtual_call(Builtin::String, "endsWith", "(Ljava/lang/String;)Z", l)?;
    c.extend([
        Get(URL),
        W::RefIsNull,
        W::BrIf(0),
        W::Block(EMPTY),
        Get(TARGET),
        W::RefIsNull,
        W::BrIf(0),
        Get(1),
        Call(concat::word(".class", l)),
        Call(ends),
        W::BrIf(0),
        Get(URL),
        Call(virtual_call(
            Builtin::Url,
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        Call(concat::word("/", l)),
        Call(ends),
        W::BrIf(0),
        Get(TARGET),
        Get(PACKAGE),
        Call(virtual_call(MODULE, "isOpen", "(Ljava/lang/String;)Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
    ]);
    if all {
        c.extend([
            Get(RESULTS),
            Get(URL),
            Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
        ]);
    } else {
        c.extend([Get(URL), W::Return]);
    }
    c.extend([
        W::End,
        Get(TARGET),
        W::RefIsNull,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    if all {
        c.extend([
            Get(RESULTS),
            Call(static_call(
                class,
                Builtin::Collections(C::Collections),
                "enumeration",
                "(Ljava/util/Collection;)Ljava/util/Enumeration;",
                l,
            )?),
        ]);
    } else {
        c.push(W::RefNull(NULL_REF));
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}
