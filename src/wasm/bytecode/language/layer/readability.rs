//! Compute read edges only after all roots and service providers are known.
//! A static dependency contributes an edge if it was resolved independently.
use super::{
    finder::{begin, end},
    *,
};
use crate::{
    java::{classfile::TRANSITIVE, module_descriptor::DirectiveKind},
    wasm::bytecode::{
        collections::Class as C,
        documents::{cast, virtual_call},
    },
};

mod exports;

const CFG: Builtin = Builtin::Language(Class::Configuration);
const RESOLVED: Builtin = Builtin::Language(Class::ResolvedModule);
const DESC: Builtin = Builtin::Language(Class::ModuleDescriptor);
const REF: Builtin = Builtin::Language(Class::ModuleReference);
const REQ: Builtin = Builtin::Language(Class::ModuleDirective(DirectiveKind::Requires));
const OPT: Builtin = Builtin::Http(http::Class::Optional);
const LIST: Builtin = Builtin::Collections(C::List);
const SET: Builtin = Builtin::Collections(C::Set);
const EMPTY: BlockType = BlockType::Empty;
const CHILD: u32 = 5;
const SOURCES: u32 = 25;
const SOURCE: u32 = 26;
const SEEN: u32 = 27;
const QUEUE: u32 = 28;
const CURRENT: u32 = 29;
const DEPS: u32 = 30;
const DEP: u32 = 31;
const TARGET: u32 = 32;
const CONFIGS: u32 = 33;
const CONFIG: u32 = 34;
const MEMBERS: u32 = 35;
const PARENTS: u32 = 36;
const INDEX: u32 = 37;
const POS: u32 = 38;
const READ_PHASE: u32 = 39;
use crate::wasm::bytecode::Code;

fn collection<R: Read + Seek>(slot: u32, kind: C, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let caller = l.classes.load_builtin(CFG);
    let (class, init) = collections::constructor(caller, Builtin::Collections(kind), "()V", l)?;
    c.extend([W::StructNewDefault(class), W::LocalTee(slot), W::Call(init)]);
    Ok(())
}

fn append<R: Read + Seek>(list: u32, item: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(list),
        W::LocalGet(item),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
    ]);
    Ok(())
}

// Index-based iteration lets the traversal append new nodes to the same queue.
fn scan<R: Read + Seek>(
    list: u32,
    index: u32,
    item: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(index),
        W::LocalGet(list),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(list),
        W::LocalGet(index),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::LocalSet(item),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
    Ok(())
}

fn descriptor<R: Read + Seek>(module: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(module),
        W::Call(virtual_call(
            RESOLVED,
            "reference",
            "()Ljava/lang/module/ModuleReference;",
            l,
        )?),
        W::Call(virtual_call(
            REF,
            "descriptor",
            "()Ljava/lang/module/ModuleDescriptor;",
            l,
        )?),
    ]);
    Ok(())
}

fn enqueue<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(SEEN),
        W::LocalGet(TARGET),
        W::Call(virtual_call(SET, "add", "(Ljava/lang/Object;)Z", l)?),
        W::If(EMPTY),
    ]);
    append(QUEUE, TARGET, l, c)?;
    c.push(W::End);
    Ok(())
}

fn automatic<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    // An automatic module reads all observable modules. Only its edges to
    // other automatic modules are propagated to readers of the module.
    collection(CONFIGS, C::ArrayList, l, c)?;
    c.extend([
        W::LocalGet(CONFIGS),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(
            RESOLVED,
            "configuration",
            "()Ljava/lang/module/Configuration;",
            l,
        )?),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
    ]);
    scan(CONFIGS, POS, CONFIG, l, c)?;
    c.extend([
        W::LocalGet(CONFIG),
        W::Call(virtual_call(CFG, "modules", "()Ljava/util/Set;", l)?),
    ]);
    begin(MEMBERS, l, c)?;
    c.extend([
        W::LocalTee(TARGET),
        W::LocalGet(SOURCE),
        W::RefEq,
        W::BrIf(0),
        W::LocalGet(SOURCE),
        W::LocalGet(CURRENT),
        W::RefEq,
    ]);
    descriptor(TARGET, l, c)?;
    c.extend([
        W::Call(virtual_call(DESC, "isAutomatic", "()Z", l)?),
        W::I32Or,
        W::If(EMPTY),
    ]);
    enqueue(l, c)?;
    c.push(W::End);
    end(c);
    c.extend([
        W::LocalGet(CONFIG),
        W::Call(virtual_call(CFG, "parents", "()Ljava/util/List;", l)?),
    ]);
    begin(PARENTS, l, c)?;
    c.extend([
        W::LocalSet(TARGET),
        W::LocalGet(CONFIGS),
        W::LocalGet(TARGET),
        W::Call(virtual_call(LIST, "contains", "(Ljava/lang/Object;)Z", l)?),
        W::BrIf(0),
    ]);
    append(CONFIGS, TARGET, l, c)?;
    end(c);
    end(c);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let resolved = l.classes.load_builtin(RESOLVED);
    let requires = l.classes.load_builtin(REQ);
    let config = virtual_call(
        RESOLVED,
        "configuration",
        "()Ljava/lang/module/Configuration;",
        l,
    )?;
    c.extend([
        W::LocalGet(CHILD),
        W::Call(virtual_call(CFG, "modules", "()Ljava/util/Set;", l)?),
    ]);
    begin(SOURCES, l, c)?;
    // Walk all explicit requires first, rejecting cycles even when an edge
    // is non-transitive. Then retain just the readability closure.
    c.extend([
        W::LocalSet(SOURCE),
        W::I32Const(0),
        W::LocalSet(READ_PHASE),
        W::Loop(EMPTY),
    ]);
    collection(SEEN, C::HashSet, l, c)?;
    collection(QUEUE, C::ArrayList, l, c)?;
    append(QUEUE, SOURCE, l, c)?;
    scan(QUEUE, INDEX, CURRENT, l, c)?;
    descriptor(CURRENT, l, c)?;
    c.extend([
        W::Call(virtual_call(DESC, "isAutomatic", "()Z", l)?),
        W::LocalGet(READ_PHASE),
        W::I32And,
        W::If(EMPTY),
    ]);
    automatic(l, c)?;
    c.push(W::End);
    descriptor(CURRENT, l, c)?;
    c.push(W::Call(virtual_call(
        DESC,
        "requires",
        "()Ljava/util/Set;",
        l,
    )?));
    begin(DEPS, l, c)?;
    c.extend([
        W::LocalSet(DEP),
        W::LocalGet(READ_PHASE),
        W::LocalGet(CURRENT),
        W::LocalGet(SOURCE),
        W::RefEq,
        W::I32Eqz,
        W::I32And,
    ]);
    field(requires, 1, DEP, c);
    c.extend([
        W::I32Const(i32::from(TRANSITIVE)),
        W::I32And,
        W::I32Eqz,
        W::I32And,
        W::BrIf(0),
        // A parent's requires must be resolved in its original configuration.
        W::LocalGet(CURRENT),
        W::Call(config),
        W::LocalGet(DEP),
        W::Call(virtual_call(REQ, "name", "()Ljava/lang/String;", l)?),
        W::Call(virtual_call(
            CFG,
            "findModule",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            l,
        )?),
        W::LocalTee(TARGET),
        W::Call(virtual_call(OPT, "isPresent", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(TARGET),
        W::Call(virtual_call(OPT, "get", "()Ljava/lang/Object;", l)?),
        W::LocalSet(TARGET),
        W::LocalGet(READ_PHASE),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(TARGET),
        W::LocalGet(SOURCE),
        W::RefEq,
        W::If(EMPTY),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ModuleResolutionException),
    ));
    c.extend([
        W::End,
        W::LocalGet(TARGET),
        W::Call(config),
        W::LocalGet(CHILD),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(1),
        W::End,
    ]);
    enqueue(l, c)?;
    end(c);
    end(c);
    c.extend([
        W::LocalGet(READ_PHASE),
        W::I32Eqz,
        W::LocalTee(READ_PHASE),
        W::BrIf(0),
        W::End,
    ]);
    let extra = exports::check(l, c)?;
    c.extend([
        W::LocalGet(SOURCE),
        cast(resolved),
        W::LocalGet(SEEN),
        W::Call(factory(
            SET,
            "copyOf",
            "(Ljava/util/Collection;)Ljava/util/Set;",
            l,
        )?),
        W::StructSet {
            struct_type_index: resolved,
            field_index: 3,
        },
    ]);
    end(c);
    let mut locals = vec![PAYLOAD; (INDEX - SOURCES) as usize];
    locals.extend([ValType::I32; 3]);
    locals.extend(extra);
    Ok(locals)
}
