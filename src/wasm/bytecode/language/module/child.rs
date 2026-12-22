//! Queries on live child-layer modules. Controller grants are scoped to
//! module instances, never to names shared by unrelated layers.
use super::*;
use crate::java::module_descriptor::DirectiveKind;
use crate::wasm::bytecode::{
    collections::Class as C, documents::virtual_call, http, language::Class, link::NULL_REF,
};

const MODULE: Builtin = Builtin::Language(Class::Module);
const DESC: Builtin = Builtin::Language(Class::ModuleDescriptor);
const SET: Builtin = Builtin::Collections(C::Set);
const ITER: Builtin = Builtin::Collections(C::Iterator);
const EMPTY: BlockType = BlockType::Empty;
const GET_SET: &str = "()Ljava/util/Set;";
const CONTAINS: &str = "(Ljava/lang/Object;)Z";
use crate::wasm::bytecode::Code;

fn accept(c: &mut Code) {
    c.extend([W::If(EMPTY), W::I32Const(1), W::Return, W::End]);
}

pub(super) fn query<R: Read + Seek>(
    op: Query,
    class: u32,
    desc: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // Runtime-linked methods query objects built by the defining image.
    // Keep those receiver types reachable without a local layer constructor.
    if l.classes.shared_builtin_state() {
        l.builtin_instance(DESC);
        for ty in [C::HashSet, C::ImmutableSet, C::HashMap] {
            l.builtin_instance(Builtin::Collections(ty));
        }
        if matches!(op, Query::Package { .. }) {
            l.builtin_instance(Builtin::Language(Class::ModuleLayer));
            for kind in [DirectiveKind::Opens, DirectiveKind::Exports] {
                l.builtin_instance(Builtin::Language(Class::ModuleDirective(kind)));
            }
        }
    }
    let contains = virtual_call(SET, "contains", CONTAINS, l)?;
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            MODULE,
            "getDescriptor",
            "()Ljava/lang/module/ModuleDescriptor;",
            l,
        )?),
        W::LocalSet(desc),
    ]);
    let automatic = virtual_call(DESC, "isAutomatic", "()Z", l)?;
    match op {
        Query::Read => {
            c.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]);
            accept(c);
            // Automatic modules also have an implicit edge to all unnamed modules.
            field(class, 0, 1, c);
            c.extend([
                W::RefIsNull,
                W::LocalGet(desc),
                W::Call(automatic),
                W::I32And,
            ]);
            accept(c);
            field(class, READS, 0, c);
            c.extend([W::LocalGet(1), W::Call(contains)]);
        }
        Query::Use => {
            c.extend([W::LocalGet(desc), W::Call(automatic)]);
            accept(c);
            c.extend([
                W::LocalGet(desc),
                W::Call(virtual_call(DESC, "uses", GET_SET, l)?),
            ]);
            field(l.classes.load_builtin(Builtin::Class), NAME, 1, c);
            c.push(W::Call(contains));
        }
        Query::Package { open, qualified } => {
            c.extend([
                W::LocalGet(desc),
                W::Call(virtual_call(DESC, "packages", GET_SET, l)?),
                W::LocalGet(1),
                W::Call(contains),
                W::I32Eqz,
                W::If(EMPTY),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            if qualified {
                c.extend([W::LocalGet(0), W::LocalGet(2), W::RefEq]);
                accept(c);
            }
            c.extend([
                W::LocalGet(desc),
                W::Call(automatic),
                W::LocalGet(desc),
                W::Call(virtual_call(DESC, "isOpen", "()Z", l)?),
                W::I32Or,
            ]);
            accept(c);
            // An open package is also exported for runtime access checks.
            directive(class, desc, qualified, DirectiveKind::Opens, l, c)?;
            if !open {
                directive(class, desc, qualified, DirectiveKind::Exports, l, c)?;
            }
            c.push(W::I32Const(0));
            return Ok(vec![PAYLOAD; 3]);
        }
    }
    Ok(vec![PAYLOAD])
}

fn directive<R: Read + Seek>(
    class: u32,
    desc: u32,
    qualified: bool,
    kind: DirectiveKind,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let iterator = desc + 1;
    let entry = desc + 2;
    let (get, slot) = match kind {
        DirectiveKind::Opens => ("opens", OPENS),
        DirectiveKind::Exports => ("exports", EXPORTS),
        _ => unreachable!(),
    };
    let owner = Builtin::Language(Class::ModuleDirective(kind));
    let contains = virtual_call(SET, "contains", CONTAINS, l)?;
    if qualified {
        field(class, slot, 0, c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Collections(C::Map),
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::LocalTee(entry),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
            W::LocalGet(entry),
            W::LocalGet(2),
            W::Call(contains),
        ]);
        accept(c);
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(desc),
        W::Call(virtual_call(DESC, get, GET_SET, l)?),
        W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(iterator),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(iterator),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::LocalTee(entry),
        W::Call(virtual_call(owner, "source", "()Ljava/lang/String;", l)?),
        W::LocalGet(1),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(entry),
        W::Call(virtual_call(owner, "isQualified", "()Z", l)?),
        W::I32Eqz,
    ]);
    accept(c);
    if qualified {
        // A same-named target in a sibling layer has no grant.
        field(class, 0, 2, c);
        c.extend([
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(entry),
            W::Call(virtual_call(owner, "targets", GET_SET, l)?),
        ]);
        field(class, 0, 2, c);
        c.extend([W::Call(contains), W::I32Eqz, W::BrIf(1)]);
        field(class, LAYER, 0, c);
        field(class, 0, 2, c);
        c.extend([
            W::Call(virtual_call(
                Builtin::Language(Class::ModuleLayer),
                "findModule",
                "(Ljava/lang/String;)Ljava/util/Optional;",
                l,
            )?),
            W::RefNull(NULL_REF),
            W::Call(virtual_call(
                Builtin::Http(http::Class::Optional),
                "orElse",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::LocalGet(2),
            W::RefEq,
        ]);
        accept(c);
    }
    c.extend([W::End, W::End]);
    Ok(())
}
