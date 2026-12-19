//! Validate the completed read closure. QUEUE starts with the source and
//! contains exactly one entry for each module it can read after that.
use super::*;
use crate::java::classfile::STATIC_PHASE;

const MAP: Builtin = Builtin::Collections(C::HashMap);
const EXPORT: Builtin = Builtin::Language(Class::ModuleDirective(DirectiveKind::Exports));
const PROVIDE: Builtin = Builtin::Language(Class::ModuleDirective(DirectiveKind::Provides));
const STRING: &str = "()Ljava/lang/String;";
const GET_SET: &str = "()Ljava/util/Set;";
const HAS: &str = "(Ljava/lang/Object;)Z";
const NAMES: u32 = 40;
const SUPPLIERS: u32 = 41;
const READER: u32 = 42;
const OWNER: u32 = 43;
const PACKAGE: u32 = 44;
const PREVIOUS: u32 = 45;
const SERVICE: u32 = 46;
const DESC_SOURCE: u32 = 47;
const DESC_CURRENT: u32 = 48;
const DOT: u32 = 49;

fn fail<R: Read + Seek>(parts: &[W<'static>], l: &mut Linker<R>, c: &mut Code) {
    let join = l.concatenate_strings(parts.len() as u32);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::ModuleResolutionException),
        parts.iter().cloned().chain([W::Call(join)]),
        c,
    );
}

fn supply<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    use W::{Call, LocalGet as Get};
    c.extend([
        W::LocalSet(PACKAGE),
        Get(SUPPLIERS),
        Get(PACKAGE),
        Get(OWNER),
        Call(virtual_call(
            MAP,
            "putIfAbsent",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(PREVIOUS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        Get(PREVIOUS),
        Get(READER),
        Call(l.string_equals()),
        W::If(EMPTY),
    ]);
    fail(
        &[
            Call(concat::word("Module ", l)),
            Get(READER),
            Call(concat::word(" contains package ", l)),
            Get(PACKAGE),
            Call(concat::word(", module ", l)),
            Get(OWNER),
            Call(concat::word(" exports package ", l)),
            Get(PACKAGE),
            Call(concat::word(" to ", l)),
            Get(READER),
        ],
        l,
        c,
    );
    c.push(W::Else);
    fail(
        &[
            Call(concat::word("Modules ", l)),
            Get(OWNER),
            Call(concat::word(" and ", l)),
            Get(PREVIOUS),
            Call(concat::word(" export package ", l)),
            Get(PACKAGE),
            Call(concat::word(" to module ", l)),
            Get(READER),
        ],
        l,
        c,
    );
    c.extend([W::End, W::End]);
    Ok(())
}

// A missing optional requirement may have supplied the service type. Only
// transitive requirements can do this on behalf of a different reader.
fn optional<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let req = l.classes.load_builtin(REQ);
    c.push(W::Block(BlockType::Result(ValType::I32)));
    scan(QUEUE, POS, CURRENT, l, c)?;
    descriptor(CURRENT, l, c)?;
    c.push(W::Call(virtual_call(DESC, "requires", GET_SET, l)?));
    begin(DEPS, l, c)?;
    c.push(W::LocalSet(DEP));
    field(req, 1, DEP, c);
    c.extend([
        W::I32Const(STATIC_PHASE.into()),
        W::I32And,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    field(req, 1, DEP, c);
    c.extend([
        W::I32Const(TRANSITIVE.into()),
        W::I32And,
        W::LocalGet(CURRENT),
        W::LocalGet(SOURCE),
        W::RefEq,
        W::I32Or,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(NAMES),
        W::LocalGet(DEP),
        W::Call(virtual_call(REQ, "name", STRING, l)?),
        W::Call(virtual_call(SET, "contains", HAS, l)?),
        W::BrIf(0),
        W::I32Const(1),
        W::Br(4),
    ]);
    end(c);
    end(c);
    c.extend([W::I32Const(0), W::End]);
    Ok(())
}

pub(super) fn check<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    use W::{Call, LocalGet as Get, LocalSet as Set};
    collection(NAMES, C::HashSet, l, c)?;
    collection(SUPPLIERS, C::HashMap, l, c)?;
    let name = virtual_call(DESC, "name", STRING, l)?;
    let automatic = virtual_call(DESC, "isAutomatic", "()Z", l)?;
    let contains = virtual_call(SET, "contains", HAS, l)?;
    descriptor(SOURCE, l, c)?;
    c.extend([W::LocalTee(DESC_SOURCE), Call(name), Set(READER)]);
    scan(QUEUE, INDEX, CURRENT, l, c)?;
    descriptor(CURRENT, l, c)?;
    c.extend([
        W::LocalTee(DESC_CURRENT),
        Call(name),
        Set(OWNER),
        Get(NAMES),
        Get(OWNER),
        Call(virtual_call(SET, "add", HAS, l)?),
        W::I32Eqz,
        W::If(EMPTY),
        Get(DESC_CURRENT),
        Get(DESC_SOURCE),
        W::RefEq,
        W::BrIf(1),
        Get(OWNER),
        Get(READER),
        Call(l.string_equals()),
        W::If(EMPTY),
    ]);
    fail(
        &[
            Call(concat::word("Module ", l)),
            Get(READER),
            Call(concat::word(" reads another module named ", l)),
            Get(OWNER),
        ],
        l,
        c,
    );
    c.push(W::Else);
    fail(
        &[
            Call(concat::word("Module ", l)),
            Get(READER),
            Call(concat::word(" reads more than one module named ", l)),
            Get(OWNER),
        ],
        l,
        c,
    );
    c.extend([
        W::End,
        W::End,
        Get(CURRENT),
        Get(SOURCE),
        W::RefEq,
        Get(DESC_CURRENT),
        Call(automatic),
        W::I32Or,
        W::If(EMPTY),
        Get(DESC_CURRENT),
        Call(virtual_call(DESC, "packages", GET_SET, l)?),
    ]);
    begin(MEMBERS, l, c)?;
    supply(l, c)?;
    end(c);
    c.extend([
        W::Else,
        Get(DESC_CURRENT),
        Call(virtual_call(DESC, "exports", GET_SET, l)?),
    ]);
    begin(MEMBERS, l, c)?;
    c.extend([
        W::LocalTee(DEP),
        Call(virtual_call(EXPORT, "isQualified", "()Z", l)?),
        W::If(EMPTY),
        Get(DEP),
        Call(virtual_call(EXPORT, "targets", GET_SET, l)?),
        Get(READER),
        Call(contains),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        Get(DEP),
        Call(virtual_call(EXPORT, "source", STRING, l)?),
    ]);
    supply(l, c)?;
    end(c);
    c.push(W::End);
    end(c);
    c.extend([Get(DESC_SOURCE), Call(automatic), W::I32Eqz, W::If(EMPTY)]);
    for op in ["uses", "provides"] {
        c.extend([Get(DESC_SOURCE), Call(virtual_call(DESC, op, GET_SET, l)?)]);
        begin(MEMBERS, l, c)?;
        if op == "provides" {
            c.push(Call(virtual_call(PROVIDE, "service", STRING, l)?));
        }
        c.extend([
            W::LocalTee(SERVICE),
            W::I32Const('.' as i32),
            Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
            Set(DOT),
            Get(SUPPLIERS),
            Get(SERVICE),
            W::I32Const(0),
            Get(DOT),
            Call(virtual_call(
                Builtin::String,
                "substring",
                "(II)Ljava/lang/String;",
                l,
            )?),
            W::LocalTee(PACKAGE),
            Call(virtual_call(MAP, "containsKey", HAS, l)?),
            W::BrIf(0),
        ]);
        optional(l, c)?;
        c.push(W::BrIf(0));
        fail(
            &[
                Call(concat::word("Module ", l)),
                Get(READER),
                Call(concat::word(&format!(" {op} "), l)),
                Get(SERVICE),
                Call(concat::word(" but does not read a module that exports ", l)),
                Get(PACKAGE),
                Call(concat::word(" to ", l)),
                Get(READER),
            ],
            l,
            c,
        );
        end(c);
    }
    c.push(W::End);
    let mut locals = vec![PAYLOAD; (DOT - NAMES) as usize];
    locals.push(ValType::I32);
    Ok(locals)
}
