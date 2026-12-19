//! Resolve application ModuleFinder results in the guest. Keep the graph local
//! to this invocation so exceptions cannot publish a partially built configuration.
use super::*;
use crate::java::{classfile::STATIC_PHASE, module_descriptor::DirectiveKind};
use crate::wasm::bytecode::{
    collections::Class as C,
    documents::{cast, virtual_call},
};
use controller::fail_if;
use finder::{begin, end};

const CONFIG: Builtin = Builtin::Language(Class::Configuration);
const FINDER: Builtin = Builtin::Language(Class::ModuleFinder);
const RESOLVED: Builtin = Builtin::Language(Class::ResolvedModule);
const REFERENCE: Builtin = Builtin::Language(Class::ModuleReference);
const DESC: Builtin = Builtin::Language(Class::ModuleDescriptor);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const COLLECTION: Builtin = Builtin::Collections(C::Collection);
const LIST: Builtin = Builtin::Collections(C::List);
const SET: Builtin = Builtin::Collections(C::Set);
const FIND: &str = "(Ljava/lang/String;)Ljava/util/Optional;";
const GET_SET: &str = "()Ljava/util/Set;";
const PRED: &str = "(Ljava/lang/Object;)Z";
const EMPTY: BlockType = BlockType::Empty;
const CFG: u32 = 5;
const QUEUE: u32 = 6;
const INDEX: u32 = 7;
const NAME: u32 = 8;
const SEEN: u32 = 9;
const LOCAL: u32 = 10;
const REF: u32 = 11;
const DESCRIPTOR: u32 = 12;
const USES: u32 = 13;
const ANCESTORS: u32 = 14;
const CANDIDATES: u32 = 15;
const AUTO: u32 = 16;
use crate::wasm::bytecode::Code;

pub(super) fn emit<R: Read + Seek>(
    associated: bool,
    bind: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let before = u32::from(!associated);
    for arg in 0..4 {
        nonnull(arg, l, c);
    }
    controller::parents(associated, l, c)?;
    let size = virtual_call(COLLECTION, "size", "()I", l)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    let add = virtual_call(COLLECTION, "add", PRED, l)?;
    let extend = virtual_call(COLLECTION, "addAll", "(Ljava/util/Collection;)Z", l)?;
    let descriptor = virtual_call(
        REFERENCE,
        "descriptor",
        "()Ljava/lang/module/ModuleDescriptor;",
        l,
    )?;
    let uses = virtual_call(DESC, "uses", GET_SET, l)?;
    let find = virtual_call(FINDER, "find", FIND, l)?;
    let present = virtual_call(OPTIONAL, "isPresent", "()Z", l)?;
    let unwrap = virtual_call(OPTIONAL, "get", "()Ljava/lang/Object;", l)?;
    let lookup = virtual_call(CONFIG, "findModule", FIND, l)?;
    let automatic = virtual_call(DESC, "isAutomatic", "()Z", l)?;
    let requires = Builtin::Language(Class::ModuleDirective(DirectiveKind::Requires));
    c.extend([W::LocalTee(4), W::Call(size), W::I32Eqz]);
    fail_if(Builtin::IllegalArgumentException, l, c);
    for (slot, kind) in [
        (QUEUE, C::ArrayList),
        (SEEN, C::HashSet),
        (LOCAL, C::HashSet),
        (USES, C::HashSet),
        (ANCESTORS, C::ArrayList),
        (CANDIDATES, C::ArrayList),
    ] {
        if !bind && (slot == USES || slot == ANCESTORS) {
            continue;
        }
        let (ty, init) = collections::constructor(class, Builtin::Collections(kind), "()V", l)?;
        c.extend([W::StructNewDefault(ty), W::LocalTee(slot), W::Call(init)]);
    }
    c.extend([
        W::I32Const(0),
        W::LocalGet(LOCAL),
        W::LocalGet(4),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(CONFIG)),
        W::LocalSet(CFG),
        W::LocalGet(QUEUE),
        W::LocalGet(3),
        W::Call(extend),
        W::Drop,
    ]);
    // Drain roots and required dependencies before enumerating service providers.
    c.extend([
        W::Loop(EMPTY),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(INDEX),
        W::LocalGet(QUEUE),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(QUEUE),
        W::LocalGet(INDEX),
        W::Call(get),
        W::LocalSet(NAME),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
    ]);
    nonnull(NAME, l, c);
    c.extend([
        W::LocalGet(SEEN),
        W::LocalGet(NAME),
        W::Call(add),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(before),
        W::LocalGet(NAME),
        W::Call(find),
        W::LocalTee(REF),
        W::Call(present),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(CFG),
        W::LocalGet(NAME),
        W::Call(lookup),
        W::Call(present),
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(NAME),
        W::Call(find),
        W::LocalTee(REF),
        W::Call(present),
        W::I32Eqz,
    ]);
    fail_if(Builtin::ModuleFindException, l, c);
    c.extend([
        W::End,
        W::LocalGet(LOCAL),
        W::LocalGet(NAME),
        W::LocalGet(CFG),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::LocalGet(REF),
        W::Call(unwrap),
        W::LocalTee(REF),
        W::StructNew(l.builtin_instance(RESOLVED)),
        W::Call(add),
        W::Drop,
        W::LocalGet(REF),
        W::Call(descriptor),
        W::LocalTee(DESCRIPTOR),
        W::Call(automatic),
        W::LocalGet(AUTO),
        W::I32Or,
        W::LocalSet(AUTO),
    ]);
    if bind {
        c.extend([
            W::LocalGet(USES),
            W::LocalGet(DESCRIPTOR),
            W::Call(uses),
            W::Call(extend),
            W::Drop,
        ]);
    }
    c.extend([
        W::LocalGet(DESCRIPTOR),
        W::Call(virtual_call(DESC, "requires", GET_SET, l)?),
    ]);
    begin(17, l, c)?;
    c.push(W::LocalSet(18));
    field(l.classes.load_builtin(requires), 1, 18, c);
    c.extend([
        W::I32Const(STATIC_PHASE.into()),
        W::I32And,
        W::BrIf(0),
        W::LocalGet(QUEUE),
        W::LocalGet(18),
        W::Call(virtual_call(requires, "name", "()Ljava/lang/String;", l)?),
        W::Call(add),
        W::Drop,
    ]);
    end(c);
    end(c);
    if !bind {
        c.extend([W::LocalGet(AUTO), W::If(EMPTY)]);
    }
    // Snapshot observable candidates once. A parent or a before-finder
    // reference hides an after-finder entry of the same name.
    c.extend([
        W::LocalGet(19),
        W::I32Eqz,
        W::If(EMPTY),
        W::I32Const(1),
        W::LocalSet(19),
    ]);
    let name = virtual_call(DESC, "name", "()Ljava/lang/String;", l)?;
    for source in [before, 2] {
        c.extend([
            W::LocalGet(source),
            W::Call(virtual_call(FINDER, "findAll", GET_SET, l)?),
        ]);
        begin(17, l, c)?;
        c.push(W::LocalSet(REF));
        if source == 2 {
            c.extend([
                W::LocalGet(REF),
                W::Call(descriptor),
                W::Call(name),
                W::LocalSet(NAME),
                W::LocalGet(CFG),
                W::LocalGet(NAME),
                W::Call(lookup),
                W::Call(present),
                W::BrIf(0),
                W::LocalGet(before),
                W::LocalGet(NAME),
                W::Call(find),
                W::Call(present),
                W::BrIf(0),
            ]);
        }
        c.extend([
            W::LocalGet(CANDIDATES),
            W::LocalGet(REF),
            W::Call(add),
            W::Drop,
        ]);
        end(c);
    }
    if bind {
        c.extend([
            W::LocalGet(ANCESTORS),
            W::LocalGet(4),
            W::Call(extend),
            W::Drop,
            W::Block(EMPTY),
            W::Loop(EMPTY),
            W::LocalGet(20),
            W::LocalGet(ANCESTORS),
            W::Call(size),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(ANCESTORS),
            W::LocalGet(20),
            W::Call(get),
            W::LocalTee(21),
            W::Call(virtual_call(CONFIG, "modules", GET_SET, l)?),
        ]);
        begin(17, l, c)?;
        c.extend([
            W::LocalSet(18),
            W::LocalGet(USES),
            W::LocalGet(18),
            W::Call(virtual_call(
                RESOLVED,
                "reference",
                "()Ljava/lang/module/ModuleReference;",
                l,
            )?),
            W::Call(descriptor),
            W::Call(uses),
            W::Call(extend),
            W::Drop,
        ]);
        end(c);
        c.extend([
            W::LocalGet(21),
            W::Call(virtual_call(CONFIG, "parents", "()Ljava/util/List;", l)?),
        ]);
        begin(17, l, c)?;
        c.extend([
            W::LocalSet(18),
            W::LocalGet(ANCESTORS),
            W::LocalGet(18),
            W::Call(virtual_call(COLLECTION, "contains", PRED, l)?),
            W::BrIf(0),
            W::LocalGet(ANCESTORS),
            W::LocalGet(18),
            W::Call(add),
            W::Drop,
        ]);
        end(c);
        c.extend([W::LocalGet(20), W::I32Const(1), W::I32Add, W::LocalSet(20)]);
        end(c);
    }
    c.extend([W::End, W::LocalGet(CANDIDATES)]);
    begin(17, l, c)?;
    let contains = virtual_call(COLLECTION, "contains", PRED, l)?;
    c.extend([
        W::Call(descriptor),
        W::LocalTee(DESCRIPTOR),
        W::Call(name),
        W::LocalSet(NAME),
        W::LocalGet(SEEN),
        W::LocalGet(NAME),
        W::Call(contains),
        W::BrIf(0),
        W::LocalGet(AUTO),
        W::LocalGet(DESCRIPTOR),
        W::Call(automatic),
        W::I32And,
        W::LocalSet(22),
    ]);
    if bind {
        let provides = Builtin::Language(Class::ModuleDirective(DirectiveKind::Provides));
        c.extend([
            W::LocalGet(DESCRIPTOR),
            W::Call(virtual_call(DESC, "provides", GET_SET, l)?),
        ]);
        begin(18, l, c)?;
        c.extend([
            W::LocalSet(23),
            W::LocalGet(USES),
            W::LocalGet(23),
            W::Call(virtual_call(
                provides,
                "service",
                "()Ljava/lang/String;",
                l,
            )?),
            W::Call(contains),
            W::LocalGet(22),
            W::I32Or,
            W::LocalSet(22),
        ]);
        end(c);
    }
    c.extend([
        W::LocalGet(22),
        W::If(EMPTY),
        W::LocalGet(QUEUE),
        W::LocalGet(NAME),
        W::Call(add),
        W::Drop,
        W::End,
    ]);
    end(c);
    if !bind {
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(QUEUE),
        W::Call(size),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(CFG),
        cast(class),
        W::LocalGet(LOCAL),
        W::Call(factory(
            SET,
            "copyOf",
            "(Ljava/util/Collection;)Ljava/util/Set;",
            l,
        )?),
        W::StructSet {
            struct_type_index: class,
            field_index: MODULES,
        },
    ]);
    let mut locals = vec![PAYLOAD; 21];
    for i in [INDEX, AUTO, 19, 20, 22] {
        locals[(i - 4) as usize] = ValType::I32;
    }
    locals.extend(readability::emit(l, c)?);
    c.push(W::LocalGet(CFG));
    Ok(locals)
}
