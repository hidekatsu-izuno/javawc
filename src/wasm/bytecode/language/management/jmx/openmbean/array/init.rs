use super::*;
const RANK: u32 = 3;
const PRIMITIVE: u32 = 4;
const LEAF: u32 = 5;
const LABEL: u32 = 6;
const SUFFIX: u32 = 7;
const DESC: u32 = 8;
const BAD: Builtin = Builtin::IllegalArgumentException;
fn positive<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(RANK), W::I32Const(1), W::I32LtS]);
    data::fail(
        BAD,
        "Value of argument dimension must be greater than 0",
        l,
        c,
    );
}

pub(super) fn emit<R: Read + Seek>(
    simple: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if simple {
        c.extend([
            W::I32Const(1),
            W::LocalSet(RANK),
            W::LocalGet(2),
            W::LocalSet(PRIMITIVE),
            W::LocalGet(1),
            W::LocalSet(LEAF),
        ]);
    } else {
        c.extend([
            W::LocalGet(1),
            W::LocalSet(RANK),
            W::LocalGet(2),
            W::LocalTee(LEAF),
            W::Call(virtual_call(OPEN, "isArray", "()Z", l)?),
            W::If(BlockType::Empty),
            W::LocalGet(2),
        ]);
        l.checked_cast(class, LEAF, c);
        c.extend([
            W::Call(virtual_call(THIS, "isPrimitiveArray", "()Z", l)?),
            W::LocalSet(PRIMITIVE),
            W::End,
        ]);
        positive(l, c);
        c.extend([
            W::LocalGet(2),
            W::Call(virtual_call(OPEN, "isArray", "()Z", l)?),
            W::If(BlockType::Empty),
            W::LocalGet(RANK),
            W::LocalGet(2),
            W::Call(virtual_call(THIS, "getDimension", "()I", l)?),
            W::I32Add,
            W::LocalSet(RANK),
            W::LocalGet(2),
            W::Call(virtual_call(THIS, "getElementOpenType", ELEMENT_TYPE, l)?),
            W::LocalSet(LEAF),
            W::End,
        ]);
    }
    initialize(class, l, c)?;
    Ok(vec![INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD])
}

// The stream uses the wrapper's array class name while preserving the
// primitiveArray flag. Never mutate the caller's ArrayType during replacement.
pub(in crate::wasm::bytecode::language::management::jmx::openmbean) fn wire<R: Read + Seek>(
    write: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, PRIM, 0, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    field(class, DIM, 0, c);
    c.push(W::LocalSet(RANK));
    field(class, ELEMENT, 0, c);
    c.push(W::LocalSet(LEAF));
    c.extend([
        W::I32Const(i32::from(!write)),
        W::LocalSet(PRIMITIVE),
        W::StructNewDefault(class),
        W::LocalSet(0),
    ]);
    initialize(class, l, c)?;
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: class,
            field_index: PRIM,
        },
        W::LocalGet(0),
    ]);
    Ok(vec![
        PAYLOAD, PAYLOAD, INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
    ])
}
fn initialize<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(LEAF),
        W::Call(virtual_call(OPEN, "getClassName", TEXT, l)?),
        W::LocalSet(LABEL),
        W::LocalGet(PRIMITIVE),
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    for p in Primitive::VALUES {
        c.extend([
            W::LocalGet(LABEL),
            W::Call(word(&p.wrapper().replace('/', "."), l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(word(p.descriptor(), l)),
            W::LocalSet(SUFFIX),
            W::Call(word(p.name(), l)),
            W::LocalSet(LABEL),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::Call(word("Element type is not primitive: ", l)),
        W::LocalGet(LABEL),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(LABEL),
    ]);
    exceptions::throw_new_with_message(
        l.exception(builtin(OpenDataException)),
        W::LocalGet(LABEL),
        c,
    );
    c.extend([
        W::End,
        W::Else,
        W::Call(word("L", l)),
        W::LocalGet(LABEL),
        W::Call(word(";", l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(SUFFIX),
        W::End,
    ]);
    let (_, parent) = collections::constructor(class, OPEN, INIT, l)?;
    // A nested rank can overflow, and deserialization bypasses the constructor.
    positive(l, c);
    c.extend([
        W::LocalGet(0),
        // Build the prefix directly, including for releases before String.repeat.
        W::I32Const(i32::from(b'[')),
        W::LocalGet(RANK),
        W::ArrayNew(l.classes.load("[C")?),
        W::StructNew(l.runtime_string()),
        W::LocalGet(SUFFIX),
        W::Call(l.concatenate_strings(2)),
        W::LocalTee(DESC),
        W::LocalGet(DESC),
        W::LocalGet(RANK),
        W::Call(number(class, l)?),
        W::Call(word("-dimension array of ", l)),
        W::LocalGet(LABEL),
        W::Call(l.concatenate_strings(3)),
        W::Call(parent),
    ]);
    for (field_index, local) in [(DIM, RANK), (ELEMENT, LEAF), (PRIM, PRIMITIVE)] {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(local),
            W::StructSet {
                struct_type_index: class,
                field_index,
            },
        ]);
    }
    Ok(())
}

pub(super) fn factory<R: Read + Seek>(
    primitive: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, new) = collections::constructor(class, THIS, STANDARD, l)?;
    if !primitive {
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(1),
            W::I32Const(1),
            W::LocalGet(0),
            W::Call(new),
            W::LocalGet(1),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let is_array = virtual_call(Builtin::Class, "isArray", "()Z", l)?;
    c.extend([W::LocalGet(0), W::Call(is_array), W::I32Eqz]);
    data::fail(BAD, "arrayClass must be an array", l, c);
    c.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            COMPONENT,
            l,
        )?),
        W::LocalTee(0),
        W::Call(is_array),
        W::BrIf(0),
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", l)?),
        W::I32Eqz,
    ]);
    data::fail(
        BAD,
        "component type of the array must be a primitive type",
        l,
        c,
    );
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        W::LocalSet(0),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for p in Primitive::VALUES {
        let key = p.wrapper().rsplit('/').next().unwrap().to_ascii_uppercase();
        let slot = l.object_constant(builtin(SimpleType), &key);
        c.extend([
            W::LocalGet(0),
            W::Call(word(p.name(), l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(l.initialize(slot.owner)),
            W::GlobalGet(slot.index),
            W::Br(1),
            W::End,
        ]);
    }
    let (_, simple) = collections::constructor(class, THIS, SIMPLE, l)?;
    c.extend([
        W::Unreachable,
        W::End,
        W::LocalSet(0),
        W::StructNewDefault(ty),
        W::LocalTee(2),
        W::LocalGet(0),
        W::I32Const(1),
        W::Call(simple),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(0),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(2),
        W::Call(new),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![INT, PAYLOAD])
}
