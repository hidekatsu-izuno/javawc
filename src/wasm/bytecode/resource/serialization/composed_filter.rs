//! Java 17 object input filter composition. Keep application callbacks virtual.
use super::*;

const INFO: Builtin = Builtin::Serialization(Class::FilterInfo);
const STATUS: Builtin = Builtin::Serialization(Class::FilterStatus);

pub(super) fn require<R: Read + Seek>(
    local: u32,
    message: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}

pub(super) fn create<R: Read + Seek>(
    kind: Class,
    allow: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    if kind == Class::PredicateFilter {
        require(0, "predicate", linker, code);
        require(1, "otherStatus", linker, code);
        let status = linker
            .object_constant(STATUS, if allow { "ALLOWED" } else { "REJECTED" })
            .index;
        code.extend([W::LocalGet(0), W::GlobalGet(status), W::LocalGet(1)]);
    } else {
        require(0, "filter", linker, code);
        if kind == Class::MergeFilter {
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::LocalGet(0),
                W::LocalGet(1),
            ]);
        } else {
            code.push(W::LocalGet(0));
        }
    }
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Serialization(kind)),
    ));
    vec![]
}

// Only serialClass changes. Delegate the metrics lazily so an application
// FilterInfo observes precisely the getters requested by its filter.
pub(super) fn info<R: Read + Seek>(
    class: u32,
    name: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name == "serialClass" {
        field(class, 1, 0, code);
    } else {
        field(class, 0, 0, code);
        code.push(W::Call(virtual_call(INFO, name, "()J", linker)?));
    }
    Ok(vec![])
}

pub(super) fn check<R: Read + Seek>(
    class: u32,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let undecided = linker.object_constant(STATUS, "UNDECIDED").index;
    let serial = virtual_call(INFO, "serialClass", "()Ljava/lang/Class;", linker)?;
    if kind == Class::PredicateFilter {
        nonnull(1, linker, code);
        code.extend([
            W::LocalGet(1),
            W::Call(serial),
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::GlobalGet(undecided),
            W::Return,
            W::End,
        ]);
        field(class, 0, 0, code);
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Sam(sam::PREDICATE),
                "test",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        field(class, 1, 0, code);
        code.push(W::Else);
        field(class, 2, 0, code);
        code.push(W::End);
        return Ok(vec![PAYLOAD]);
    }
    let check = virtual_call(
        Builtin::Serialization(Class::Filter),
        "checkInput",
        "(Ljava/io/ObjectInputFilter$FilterInfo;)Ljava/io/ObjectInputFilter$Status;",
        linker,
    )?;
    let rejected = linker.object_constant(STATUS, "REJECTED").index;
    field(class, 0, 0, code);
    code.extend([W::LocalGet(1), W::Call(check), W::LocalSet(2)]);
    require(2, "status", linker, code);
    if kind == Class::MergeFilter {
        code.extend([
            W::LocalGet(2),
            W::GlobalGet(rejected),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Return,
            W::End,
        ]);
        field(class, 1, 0, code);
        code.extend([W::LocalGet(1), W::Call(check), W::LocalSet(3)]);
        require(3, "other status", linker, code);
        // The first result is no longer REJECTED, so a decisive second
        // result always wins. Otherwise retain the first result.
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(3),
            W::GlobalGet(undecided),
            W::RefEq,
            W::TypedSelect(PAYLOAD),
        ]);
    } else {
        nonnull(1, linker, code);
        code.extend([
            W::LocalGet(1),
            W::Call(serial),
            W::LocalTee(3),
            W::RefIsNull,
            W::LocalGet(2),
            W::GlobalGet(undecided),
            W::RefEq,
            W::I32Eqz,
            W::I32Or,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Return,
            W::End,
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::Call(virtual_call(Builtin::Class, "isArray", "()Z", linker)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Class,
                "getComponentType",
                "()Ljava/lang/Class;",
                linker,
            )?),
            W::LocalSet(3),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(3),
            W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?),
            W::If(BlockType::Empty),
            W::GlobalGet(undecided),
            W::Return,
            W::End,
        ]);
        let allowed = linker.object_constant(STATUS, "ALLOWED").index;
        field(class, 0, 0, code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(3),
            W::StructNew(linker.builtin_instance(Builtin::Serialization(Class::ComponentInfo))),
            W::Call(check),
            W::GlobalGet(allowed),
            W::RefEq,
            W::If(BlockType::Result(PAYLOAD)),
            W::GlobalGet(allowed),
            W::Else,
            W::GlobalGet(rejected),
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let parts: &[&'static str] = match kind {
        Class::PredicateFilter => &["predicate(", ", ifTrue: ", ", ifFalse:"],
        Class::MergeFilter => &["merge(", ", "],
        _ => &["rejectUndecidedClass("],
    };
    for (i, part) in parts.iter().enumerate() {
        code.push(W::Call(concat::word(part, linker)));
        field(class, i as u32, 0, code);
        code.push(W::Call(linker.object_to_string()?));
    }
    code.extend([
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings((parts.len() * 2 + 1) as u32)),
    ]);
    Ok(vec![])
}
