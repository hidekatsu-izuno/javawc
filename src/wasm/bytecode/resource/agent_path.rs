//! Extra JAR roots supplied by a packaged agent. Keep them separate from the
//! deployment index and from URLs explicitly owned by application loaders.
use super::*;
use crate::wasm::bytecode::{Value, collections, concat::word, documents::virtual_call, http, zip_reader};
use W::*;

const PATH: Builtin = Builtin::UrlClassLoader;
const EMPTY: BlockType = BlockType::Empty;

pub(super) fn path<R: Read + Seek>(system: bool, l: &mut Linker<R>) -> u32 {
    let key = if system {
        "agentSystemPath"
    } else {
        "agentBootstrapPath"
    };
    l.object_constant(PATH, key).index
}

// These private path objects always have exactly the built-in URLClassLoader
// class. Invoke its protected methods without exposing them to guest callers.
fn method<R: Read + Seek>(name: &str, descriptor: &str, l: &mut Linker<R>) -> Result<u32> {
    let owner = l.classes.load_builtin(PATH);
    let target = MethodRef {
        class: PATH.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(l.special_call(owner, &target, false)?.0)
}

pub(in crate::wasm::bytecode) fn append<R: Read + Seek>(
    caller: u32,
    system: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if l.classes.native_classes().is_none() {
        l.enable_agent_class_lookup();
    }
    let slot = path(system, l);
    let (loader, init) =
        collections::constructor(caller, PATH, "([Ljava/net/URL;Ljava/lang/ClassLoader;)V", l)?;
    let (file, new_file) =
        collections::constructor(caller, Builtin::File, "(Ljava/lang/String;)V", l)?;
    let zip = Builtin::ZipReader(zip_reader::Class::File);
    c.extend([
        GlobalGet(slot),
        RefIsNull,
        If(EMPTY),
        StructNewDefault(loader),
        LocalTee(2),
        I32Const(0),
        ArrayNewDefault(l.classes.load("[Ljava/net/URL;")?),
        RefNull(NULL_REF),
        Call(init),
        LocalGet(2),
        GlobalSet(slot),
        End,
        StructNewDefault(file),
        LocalTee(2),
        LocalGet(1),
        Call(virtual_call(zip, "getName", "()Ljava/lang/String;", l)?),
        Call(new_file),
        GlobalGet(slot),
        LocalGet(2),
        Call(virtual_call(Builtin::File, "toURI", "()Ljava/net/URI;", l)?),
        Call(virtual_call(
            Builtin::Http(http::Class::Uri),
            "toURL",
            "()Ljava/net/URL;",
            l,
        )?),
        Call(method("addURL", "(Ljava/net/URL;)V", l)?),
    ]);
    Ok(vec![PAYLOAD])
}

// Parameters match the indexed lookup: name, optional package prefix, scope,
// and whether to resolve the name relative to a Class mirror.
pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    kind: Lookup,
    l: &mut Linker<R>,
) -> Result<Body> {
    const FOUND: u32 = 4;
    const URL: u32 = 5;
    let slot = path(true, l);
    let index = l.indexed_resources(kind);
    let mut c = vec![GlobalGet(slot), RefIsNull];
    // Without a launcher boot class path, bootstrap appends do not publish
    // resources through the built-in loaders on JDK 11 through 25.
    for scope in [0, PLATFORM, PLATFORM_LOCAL, APPLICATION_LOCAL] {
        c.extend([LocalGet(2), I32Const(i32::from(scope)), I32Eq, I32Or]);
    }
    c.extend([
        If(EMPTY),
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        LocalGet(3),
        Call(index),
        Return,
        End,
    ]);
    let compound = (kind == Lookup::All).then(|| {
        l.builtin_instance(Builtin::Collections(
            collections::Class::CompoundEnumeration,
        ))
    });
    // Boot's nested application loader delegates to the outer loader first.
    // The agent's entries follow the outer archive, before nested dependencies.
    if l.classes.separate_application_loader() {
        c.extend([
            LocalGet(2),
            I32Const(i32::from(APPLICATION)),
            I32Eq,
            If(EMPTY),
            LocalGet(0),
            LocalGet(1),
            I32Const(i32::from(SYSTEM)),
            LocalGet(3),
            Call(l.resources(kind)),
            LocalSet(FOUND),
        ]);
        if compound.is_none() {
            return_if_found(FOUND, &mut c);
        } else {
            c.push(LocalGet(FOUND));
        }
        c.extend([
            LocalGet(0),
            LocalGet(1),
            I32Const(i32::from(APPLICATION_LOCAL)),
            LocalGet(3),
            Call(index),
        ]);
        if let Some(ty) = compound {
            c.push(StructNew(ty));
        }
        c.extend([Return, End]);
    }
    c.extend([
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        LocalGet(3),
        Call(index),
        LocalSet(FOUND),
    ]);
    if compound.is_none() {
        return_if_found(FOUND, &mut c);
    }
    // Class.getResource("path") supplies its package separately. The URL
    // loader expects an absolute entry name without a leading slash.
    c.extend([
        LocalGet(3),
        If(EMPTY),
        LocalGet(0),
        Call(word("/", l)),
        Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        If(EMPTY),
        LocalGet(0),
        I32Const(1),
        Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        LocalSet(0),
        Else,
        LocalGet(1),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(1),
        LocalGet(0),
        Call(l.concatenate_strings(2)),
        LocalSet(0),
        End,
        End,
        End,
    ]);
    lookup::remap_name(0, true, l, &mut c)?;
    if let Some(ty) = compound {
        c.extend([
            LocalGet(FOUND),
            GlobalGet(slot),
            LocalGet(0),
            Call(method(
                "findResources",
                "(Ljava/lang/String;)Ljava/util/Enumeration;",
                l,
            )?),
            StructNew(ty),
        ]);
    } else {
        c.extend([
            GlobalGet(slot),
            LocalGet(0),
            Call(method(
                "findResource",
                "(Ljava/lang/String;)Ljava/net/URL;",
                l,
            )?),
        ]);
        if kind == Lookup::Stream {
            loader::open_url(URL, Builtin::IOException, l, &mut c)?;
        }
    }
    c.push(End);
    Ok(Body::new([PAYLOAD; 2], c))
}

fn return_if_found(local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(local),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(local),
        Return,
        End,
    ]);
}

// Resolve only misses from the deployment. A class rejected for linkage or
// verification must never be replaced by one from a later JAR.
pub(in crate::wasm::bytecode) fn class_lookup<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const NAME: u32 = 0;
    const SCOPE: u32 = 1;
    const ERROR: u32 = 2;
    let find = method("findClass", "(Ljava/lang/String;)Ljava/lang/Class;", l)?;
    let loaded = l.find_loaded_class();
    let mut c = Vec::new();
    for system in [false, true] {
        if system && l.classes.system_loader().is_some() {
            continue;
        }
        let slot = path(system, l);
        c.extend([Block(EMPTY), GlobalGet(slot), RefIsNull, BrIf(0)]);
        if system {
            c.extend([
                LocalGet(SCOPE),
                I32Const(SYSTEM.into()),
                I32Eq,
                LocalGet(SCOPE),
                I32Const(APPLICATION.into()),
                I32Eq,
                I32Or,
                I32Eqz,
                BrIf(0),
            ]);
        }
        c.extend([
            Block(EMPTY),
            if system {
                Call(l.loader(SYSTEM))
            } else {
                GlobalGet(slot)
            },
            LocalGet(NAME),
            Call(loaded),
            BrOnNull(0),
            Return,
            End,
        ]);
        exceptions::open_catch(&mut c);
        c.extend([GlobalGet(slot), LocalGet(NAME), Call(find), Return]);
        exceptions::close_catch(&mut c);
        c.extend([
            LocalTee(ERROR),
            RefTestNonNull(HeapType::Concrete(
                l.exception(Builtin::ClassNotFoundException),
            )),
            BrIf(0),
            LocalGet(ERROR),
            Throw(exceptions::TAG),
            End,
        ]);
    }
    c.extend([RefNull(NULL_REF), End]);
    Ok((
        Signature {
            params: vec![Value::Ref(l.runtime_string()), Value::Int],
            result: Some(Value::Ref(l.builtin_instance(Builtin::Class))),
        },
        Body::new([PAYLOAD], c),
    ))
}
