//! Materialize a configuration in two passes. All modules have a loader and
//! a layer before we translate the resolved edges to live Module identities.
use super::super::module::{self, Update};
use super::*;
use crate::wasm::bytecode::{
    collections::Class as C,
    documents::{cast, virtual_call},
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use controller::fail_if;
use finder::{begin, end};

const LAYER: Builtin = Builtin::Language(Class::ModuleLayer);
const MODULE: Builtin = Builtin::Language(Class::Module);
const RESOLVED: Builtin = Builtin::Language(Class::ResolvedModule);
const CONFIG: Builtin = Builtin::Language(Class::Configuration);
const SET: Builtin = Builtin::Collections(C::Set);
const MAP: Builtin = Builtin::Collections(C::Map);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const PRED: &str = "(Ljava/lang/Object;)Z";
const GET_SET: &str = "()Ljava/util/Set;";
const ERROR: Builtin = Builtin::LayerInstantiationException;
const EMPTY: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;

// 0..5 belong to controller::define. Local 24 is reserved by loader::create.
const CHILD: u32 = 6;
const MEMBERS: u32 = 7;
const LOADERS: u32 = 8;
const ITER: u32 = 9;
const NODE: u32 = 10;
const NAME: u32 = 11;
const LOADER: u32 = 12;
const PACKAGES: u32 = 13;
const READS: u32 = 14;
const EXPORTS: u32 = 15;
const OPENS: u32 = 16;
const LIVE: u32 = 17;
const ITEMS: u32 = 18;
const ITEM: u32 = 19;
const LAYERS: u32 = 20;
const PENDING: u32 = 21;
const PARENT: u32 = 22;
const POSITION: u32 = 5; // controller has finished checking the parents

fn new_collection<R: Read + Seek>(
    kind: C,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let caller = l.classes.load_builtin(LAYER);
    let (ty, init) = collections::constructor(caller, Builtin::Collections(kind), "()V", l)?;
    c.extend([W::StructNewDefault(ty), Tee(slot), Call(init)]);
    Ok(())
}

fn targets<R: Read + Seek>(
    map: u32,
    key: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        Get(map),
        Get(key),
        Call(virtual_call(MAP, "get", GET, l)?),
        Tee(slot),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    new_collection(C::HashSet, slot, l, c)?;
    c.extend([
        Get(map),
        Get(key),
        Get(slot),
        Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    cfg: u32,
    mapping: bool,
    many: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let layer = l.builtin_instance(LAYER);
    let module = l.builtin_instance(MODULE);
    let name = virtual_call(RESOLVED, "name", "()Ljava/lang/String;", l)?;
    let add = virtual_call(SET, "add", PRED, l)?;
    new_collection(C::HashSet, MEMBERS, l, c)?;
    new_collection(C::IdentityHashMap, LOADERS, l, c)?;
    c.extend([
        W::I32Const(0),
        Get(MEMBERS),
        Get(3),
        Get(cfg),
        W::StructNew(layer),
        Set(CHILD),
    ]);
    if !mapping && !many {
        loader::create(2, None, l, c)?;
        c.push(Set(LOADER));
    }
    c.extend([Get(cfg), Call(virtual_call(CONFIG, "modules", GET_SET, l)?)]);
    begin(ITER, l, c)?;
    c.extend([
        Tee(NODE),
        Call(name),
        Tee(NAME),
        Call(concat::word("java.base", l)),
        Call(l.string_equals()),
    ]);
    fail_if(ERROR, l, c);
    if mapping {
        let function = Builtin::by_name("java/util/function/Function").unwrap();
        c.extend([
            Get(2),
            Get(NAME),
            Call(virtual_call(function, "apply", GET, l)?),
            Tee(LOADER),
            W::RefIsNull,
        ]);
        fail_if(ERROR, l, c);
        c.extend([
            Get(LOADER),
            Call(factory(
                Builtin::ClassLoader,
                "getPlatformClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?),
            W::RefEq,
        ]);
        fail_if(ERROR, l, c);
    } else if many {
        loader::create(2, Some(NAME), l, c)?;
        c.push(Set(LOADER));
    }
    new_collection(C::HashSet, READS, l, c)?;
    new_collection(C::HashMap, EXPORTS, l, c)?;
    new_collection(C::HashMap, OPENS, l, c)?;
    c.extend([
        Get(MEMBERS),
        Get(NAME),
        Get(LOADER),
        W::I32Const(i32::MIN),
        Get(CHILD),
        Get(NODE),
        Get(READS),
        Get(EXPORTS),
        Get(OPENS),
        W::I32Const(0),
        W::StructNew(module),
        Tee(LIVE),
        Call(add),
        W::Drop,
    ]);
    if !mapping {
        // Keep a stable search list separate from the mutable reader cache.
        // A ModuleReader callback can recursively load another resource.
        let loader = l.classes.load_builtin(Builtin::LayerClassLoader);
        let slot = l.classes.field_index(loader, 1);
        field(loader, slot, LOADER, c);
        c.extend([Tee(ITEMS), W::RefIsNull, W::If(EMPTY)]);
        new_collection(C::ArrayList, ITEMS, l, c)?;
        c.extend([
            Get(LOADER),
            cast(loader),
            Get(ITEMS),
            W::StructSet {
                struct_type_index: loader,
                field_index: slot,
            },
            W::End,
            Get(ITEMS),
            Get(LIVE),
            Call(virtual_call(Builtin::Collections(C::List), "add", PRED, l)?),
            W::Drop,
        ]);
    }
    targets(LOADERS, LOADER, PACKAGES, l, c)?;
    if mapping {
        // Use the same disjoint key spaces as the loader registry below.
        c.extend([
            Get(PACKAGES),
            Call(concat::word("/", l)),
            Get(NAME),
            Call(l.concatenate_strings(2)),
            Call(add),
            W::Drop,
        ]);
    }
    c.extend([
        Get(LIVE),
        Call(virtual_call(MODULE, "getPackages", GET_SET, l)?),
    ]);
    begin(ITEMS, l, c)?;
    c.extend([Set(ITEM), Get(PACKAGES), Get(ITEM), Call(add), W::I32Eqz]);
    fail_if(ERROR, l, c);
    c.extend([
        Get(ITEM),
        Call(concat::word("java.", l)),
        Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        Get(ITEM),
        Call(concat::word("java", l)),
        Call(l.string_equals()),
        W::I32Or,
    ]);
    fail_if(ERROR, l, c);
    end(c);
    end(c);
    if mapping {
        check_boot_modules(l, c)?;
    }
    c.extend([
        Get(CHILD),
        cast(layer),
        Get(MEMBERS),
        Call(factory(
            SET,
            "copyOf",
            "(Ljava/util/Collection;)Ljava/util/Set;",
            l,
        )?),
        W::StructSet {
            struct_type_index: layer,
            field_index: MODULES,
        },
    ]);
    // A transitive edge can target an ancestor whose name is shadowed in
    // this layer. Resolve each edge against its defining configuration.
    new_collection(C::IdentityHashMap, LAYERS, l, c)?;
    new_collection(C::ArrayList, PENDING, l, c)?;
    let list = Builtin::Collections(C::List);
    c.extend([
        Get(PENDING),
        Get(CHILD),
        Call(virtual_call(list, "add", PRED, l)?),
        W::Drop,
        W::I32Const(0),
        Set(POSITION),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(POSITION),
        Get(PENDING),
        Call(virtual_call(list, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        Get(PENDING),
        Get(POSITION),
        Call(virtual_call(list, "get", "(I)Ljava/lang/Object;", l)?),
        Set(PARENT),
        Get(POSITION),
        W::I32Const(1),
        W::I32Add,
        Set(POSITION),
        Get(LAYERS),
        Get(PARENT),
        Call(virtual_call(
            LAYER,
            "configuration",
            "()Ljava/lang/module/Configuration;",
            l,
        )?),
        Get(PARENT),
        Call(virtual_call(MAP, "putIfAbsent", PUT, l)?),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        Get(PENDING),
        Get(PARENT),
        Call(virtual_call(LAYER, "parents", "()Ljava/util/List;", l)?),
        Call(virtual_call(
            list,
            "addAll",
            "(Ljava/util/Collection;)Z",
            l,
        )?),
        W::Drop,
    ]);
    end(c);
    c.push(Get(MEMBERS));
    begin(ITER, l, c)?;
    c.push(Set(LIVE));
    field(module, module::RESOLVED, LIVE, c);
    c.push(Call(virtual_call(RESOLVED, "reads", GET_SET, l)?));
    begin(ITEMS, l, c)?;
    c.extend([Tee(NODE), Call(name), Set(NAME)]);
    field(module, module::READS, LIVE, c);
    c.extend([
        Get(LAYERS),
        Get(NODE),
        Call(virtual_call(
            RESOLVED,
            "configuration",
            "()Ljava/lang/module/Configuration;",
            l,
        )?),
        Call(virtual_call(MAP, "get", GET, l)?),
        Get(NAME),
        Call(virtual_call(
            LAYER,
            "findModule",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Http(http::Class::Optional),
            "get",
            "()Ljava/lang/Object;",
            l,
        )?),
        Tee(ITEM),
        Call(add),
        W::Drop,
    ]);
    if !mapping {
        remote_packages(module, l, c)?;
    }
    end(c);
    end(c);
    // Run mapper callbacks and validate the entire layer before publishing
    // any loader-owned entries. A failed definition must not reserve names.
    register_modules(module, false, l, c)?;
    register_modules(module, true, l, c)?;
    c.push(Get(CHILD));
    Ok(())
}

// Only an explicit mapping can reuse a boot loader. Boot modules predate
// the child registry, so check the proposed keys before publishing anything.
fn check_boot_modules<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        Call(factory(LAYER, "boot", "()Ljava/lang/ModuleLayer;", l)?),
        Call(virtual_call(LAYER, "modules", GET_SET, l)?),
    ]);
    begin(ITER, l, c)?;
    c.extend([
        Set(LIVE),
        Get(LOADERS),
        Get(LIVE),
        Call(virtual_call(
            MODULE,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        Call(virtual_call(MAP, "get", GET, l)?),
        Tee(PACKAGES),
        W::RefIsNull,
        W::BrIf(0),
        Get(PACKAGES),
        Call(concat::word("/", l)),
        Get(LIVE),
        Call(virtual_call(MODULE, "getName", "()Ljava/lang/String;", l)?),
        Call(l.concatenate_strings(2)),
        Call(virtual_call(SET, "contains", PRED, l)?),
    ]);
    fail_if(ERROR, l, c);
    c.extend([
        Get(PACKAGES),
        Get(LIVE),
        Call(virtual_call(MODULE, "getPackages", GET_SET, l)?),
        Call(factory(
            Builtin::Collections(C::Collections),
            "disjoint",
            "(Ljava/util/Collection;Ljava/util/Collection;)Z",
            l,
        )?),
        W::I32Eqz,
    ]);
    fail_if(ERROR, l, c);
    end(c);
    Ok(())
}

fn register_modules<R: Read + Seek>(
    module: u32,
    publish: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use crate::wasm::bytecode::resource::{LOADER_MODULES, ensure_class_map_for};
    const REGISTRY: u32 = 23;
    let contains = virtual_call(MAP, "containsKey", PRED, l)?;
    let put = virtual_call(MAP, "put", PUT, l)?;
    let check_or_insert = |l: &mut Linker<R>, c: &mut Code| {
        if publish {
            c.extend([Get(LIVE), Call(put), W::Drop]);
        } else {
            c.push(Call(contains));
            fail_if(ERROR, l, c);
        }
    };
    c.push(Get(MEMBERS));
    begin(ITER, l, c)?;
    c.push(Set(LIVE));
    field(module, module::LOADER, LIVE, c);
    c.push(Set(LOADER));
    ensure_class_map_for(LOADER, LOADER_MODULES, REGISTRY, l, c)?;
    // Binary package names never contain '/', distinguishing module keys
    // even when a module and a package have the same name.
    c.extend([
        Get(REGISTRY),
        Call(concat::word("/", l)),
        Get(LIVE),
        Call(virtual_call(MODULE, "getName", "()Ljava/lang/String;", l)?),
        Call(l.concatenate_strings(2)),
    ]);
    check_or_insert(l, c);
    if !publish {
        c.extend([
            Get(LOADER),
            Call(virtual_call(
                Builtin::ClassLoader,
                "getUnnamedModule",
                "()Ljava/lang/Module;",
                l,
            )?),
            Call(virtual_call(MODULE, "getPackages", GET_SET, l)?),
            Set(PACKAGES),
        ]);
    }
    c.extend([
        Get(LIVE),
        Call(virtual_call(MODULE, "getPackages", GET_SET, l)?),
    ]);
    begin(ITEMS, l, c)?;
    c.push(Set(ITEM));
    if !publish {
        c.extend([
            Get(PACKAGES),
            Get(ITEM),
            Call(virtual_call(SET, "contains", PRED, l)?),
        ]);
        fail_if(ERROR, l, c);
    }
    c.extend([Get(REGISTRY), Get(ITEM)]);
    check_or_insert(l, c);
    end(c);
    end(c);
    Ok(())
}

pub(super) fn grant<R: Read + Seek>(
    ty: u32,
    op: Update,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if op == Update::Read {
        field(ty, module::READS, 1, c);
        c.push(Get(2));
    } else {
        c.extend([
            Get(1),
            Call(virtual_call(MODULE, "getPackages", GET_SET, l)?),
            Get(2),
            Call(virtual_call(SET, "contains", PRED, l)?),
            W::I32Eqz,
        ]);
        fail_if(Builtin::IllegalArgumentException, l, c);
        field(
            ty,
            if op == Update::Open {
                module::OPENS
            } else {
                module::EXPORTS
            },
            1,
            c,
        );
        c.push(Set(4));
        targets(4, 2, 5, l, c)?;
        c.extend([Get(5), Get(3)]);
    }
    c.extend([Call(virtual_call(SET, "add", PRED, l)?), W::Drop]);
    Ok(())
}

pub(super) fn text<R: Read + Seek>(view: View, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let list = Builtin::Collections(C::List);
    new_collection(C::ArrayList, 1, l, c)?;
    c.extend([
        Get(0),
        Call(virtual_call(
            Builtin::Language(view.class()),
            "modules",
            GET_SET,
            l,
        )?),
    ]);
    begin(2, l, c)?;
    let (owner, method) = if view == View::Configuration {
        (RESOLVED, "name")
    } else {
        (MODULE, "getName")
    };
    c.extend([
        Set(3),
        Get(1),
        Get(3),
        Call(virtual_call(owner, method, "()Ljava/lang/String;", l)?),
        Call(virtual_call(list, "add", PRED, l)?),
        W::Drop,
    ]);
    end(c);
    c.extend([
        Call(concat::word(", ", l)),
        Get(1),
        Call(factory(
            Builtin::String,
            "join",
            "(Ljava/lang/CharSequence;Ljava/lang/Iterable;)Ljava/lang/String;",
            l,
        )?),
    ]);
    Ok(())
}

// LIVE reads ITEM. Build delegation from descriptors while the configuration
// is installed. Subsequent addExports/addReads grants affect access checks,
// but do not change the loader chosen for a package.
fn remote_packages<R: Read + Seek>(module: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    use crate::java::module_descriptor::DirectiveKind;
    const DESC: Builtin = Builtin::Language(Class::ModuleDescriptor);
    const EXPORT: Builtin = Builtin::Language(Class::ModuleDirective(DirectiveKind::Exports));
    // Reuse scratch slots after parent traversal and module construction.
    const REMOTE: u32 = PENDING;
    const DESCRIPTOR: u32 = PARENT;
    const DIRECTIVES: u32 = OPENS;
    const DIRECTIVE: u32 = EXPORTS;
    const PREVIOUS: u32 = READS;
    let loader = l.classes.load_builtin(Builtin::LayerClassLoader);
    let slot = l.classes.field_index(loader, 0);
    field(module, module::LOADER, LIVE, c);
    c.push(Set(LOADER));
    field(module, module::LOADER, ITEM, c);
    c.extend([
        Tee(REMOTE),
        Get(LOADER),
        W::RefEq,
        W::BrIf(0),
        Get(REMOTE),
        W::RefIsNull,
        W::If(EMPTY),
        Call(factory(
            Builtin::ClassLoader,
            "getPlatformClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        Set(REMOTE),
        W::End,
    ]);
    field(loader, slot, LOADER, c);
    c.extend([Tee(PACKAGES), W::RefIsNull, W::If(EMPTY)]);
    new_collection(C::HashMap, PACKAGES, l, c)?;
    c.extend([
        Get(LOADER),
        cast(loader),
        Get(PACKAGES),
        W::StructSet {
            struct_type_index: loader,
            field_index: slot,
        },
        W::End,
    ]);
    let put = virtual_call(MAP, "putIfAbsent", PUT, l)?;
    let insert = |l: &mut Linker<R>, c: &mut Code| {
        c.extend([
            Get(REMOTE),
            Call(put),
            Tee(PREVIOUS),
            W::RefIsNull,
            W::I32Eqz,
            Get(PREVIOUS),
            Get(REMOTE),
            W::RefEq,
            W::I32Eqz,
            W::I32And,
        ]);
        fail_if(ERROR, l, c);
    };
    c.extend([
        Get(ITEM),
        Call(virtual_call(
            MODULE,
            "getDescriptor",
            "()Ljava/lang/module/ModuleDescriptor;",
            l,
        )?),
        Tee(DESCRIPTOR),
        Call(virtual_call(DESC, "isAutomatic", "()Z", l)?),
        W::If(EMPTY),
        Get(DESCRIPTOR),
        Call(virtual_call(DESC, "packages", GET_SET, l)?),
    ]);
    begin(DIRECTIVES, l, c)?;
    c.extend([Set(DIRECTIVE), Get(PACKAGES), Get(DIRECTIVE)]);
    insert(l, c);
    end(c);
    c.extend([
        W::Else,
        Get(DESCRIPTOR),
        Call(virtual_call(DESC, "exports", GET_SET, l)?),
    ]);
    begin(DIRECTIVES, l, c)?;
    c.extend([
        Tee(DIRECTIVE),
        Call(virtual_call(EXPORT, "isQualified", "()Z", l)?),
        W::If(EMPTY),
    ]);
    // Only a target in the exporting layer can receive a qualified export.
    field(module, module::LAYER, ITEM, c);
    c.extend([
        Get(CHILD),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(1),
        Get(DIRECTIVE),
        Call(virtual_call(EXPORT, "targets", GET_SET, l)?),
        Get(LIVE),
        Call(virtual_call(MODULE, "getName", "()Ljava/lang/String;", l)?),
        Call(virtual_call(SET, "contains", PRED, l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        Get(PACKAGES),
        Get(DIRECTIVE),
        Call(virtual_call(EXPORT, "source", "()Ljava/lang/String;", l)?),
    ]);
    insert(l, c);
    end(c);
    c.push(W::End);
    Ok(())
}
