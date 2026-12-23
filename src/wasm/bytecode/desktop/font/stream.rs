//! Java Font streams contain logical properties, never the host face handle.
use super::*;
use crate::wasm::bytecode::{NIL, boxing::Primitive, collections};
use W::*;
use properties::{ATTRS, init_keys, key};

const FACE: Builtin = Builtin::Desktop(Font);
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const TABLE: Builtin = Builtin::Collections(collections::Class::Hashtable);
const EMPTY: BlockType = BlockType::Empty;
pub(in crate::wasm::bytecode) const LOCALS: [ValType; 4] =
    [PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];
const OUT: u32 = 2;
const VALUES: u32 = 3;
const VALUE: u32 = 4;
const DEFINED: u32 = 5;

pub(in crate::wasm::bytecode) fn attributes<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Plain fonts do not materialize the optional attribute table.
    field(class, HAS_VALUES, 1, c);
    c.push(If(EMPTY));
    let (table, init) = collections::constructor(class, TABLE, "()V", l)?;
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let serializable = l.classes.load_builtin(Builtin::Serializable);
    init_keys(l, c);
    c.extend([
        StructNewDefault(table),
        LocalTee(OUT),
        Call(init),
        LocalGet(1),
        Call(virtual_call(FACE, "getAttributes", "()Ljava/util/Map;", l)?),
        LocalSet(VALUES),
        // AttributeValues defines the seven leading primary attributes and tracking.
        I32Const(0x7f | (1 << 22)),
    ]);
    field(class, SECONDARY, 1, c);
    c.extend([I32Or, LocalSet(DEFINED)]);
    for (i, &name) in ATTRS.iter().enumerate() {
        // EAttribute reserves bit 7 for FONT, which Font itself does not retain.
        let bit = 1 << (i + usize::from(i >= 7));
        c.push(LocalGet(VALUES));
        key(name, l, c);
        c.extend([Call(get), LocalTee(VALUE)]);
        l.type_test(serializable, c);
        c.extend([
            If(EMPTY),
            LocalGet(DEFINED),
            I32Const(bit),
            I32Or,
            LocalSet(DEFINED),
            LocalGet(OUT),
        ]);
        key(name, l, c);
        c.extend([
            LocalGet(VALUE),
            Call(put),
            Drop,
            Else,
            LocalGet(VALUE),
            RefIsNull,
            I32Eqz,
            If(EMPTY),
            LocalGet(DEFINED),
            I32Const(!bit),
            I32And,
            LocalSet(DEFINED),
            End,
            End,
        ]);
    }
    c.extend([
        LocalGet(OUT),
        literal("sun.font.attributevalues.defined_key", l),
        LocalGet(DEFINED),
        Call(l.wrapper_factory(Primitive::Int)),
        Call(put),
        Drop,
        End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn restore<R: Read + Seek>(
    class: u32,
    obj: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (_, init) = collections::constructor(class, FACE, "(Ljava/lang/String;II)V", l)?;
    // Reopen by logical name and style, preserving fractional sizes. Streams
    // from before pointSize was introduced use the integer size instead.
    c.extend([LocalGet(obj), cast(class)]);
    field(class, 2, obj, c);
    c.extend([
        F32Const(0.0f32.into()),
        F32Eq,
        If(BlockType::Result(ValType::F32)),
    ]);
    field(class, 4, obj, c);
    c.extend([F32ConvertI32S, Else]);
    field(class, 2, obj, c);
    c.extend([End, LocalGet(obj)]);
    for slot in [0, 1, 4] {
        field(class, slot, obj, c);
    }
    c.push(Call(init));
    set(class, 2, c);

    // Discard the temporary Hashtable and use the same validation and
    // defensive transform copy as Font.deriveFont(Map).
    field(class, 6, obj, c);
    c.extend([
        LocalTee(tmp),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(obj),
        cast(class),
        NIL,
    ]);
    set(class, 6, c);
    // Hashtable cannot contain nulls. The mask restores explicitly defined
    // defaults before deriveFont merges the entries that carried values.
    let int = l.classes.load_builtin(Builtin::Wrapper(Primitive::Int));
    c.extend([
        LocalGet(tmp),
        LocalGet(tmp),
        literal("sun.font.attributevalues.defined_key", l),
        Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        LocalTee(tmp),
        RefTestNonNull(HeapType::Concrete(int)),
        If(EMPTY),
        LocalGet(obj),
        cast(class),
    ]);
    field(int, 0, tmp, c);
    c.extend([I32Const(SECONDARY_MASK), I32And]);
    set(class, SECONDARY, c);
    c.extend([
        End,
        LocalSet(tmp),
        LocalGet(obj),
        LocalGet(tmp),
        Call(virtual_call(
            FACE,
            "deriveFont",
            "(Ljava/util/Map;)Ljava/awt/Font;",
            l,
        )?),
        LocalSet(tmp),
    ]);
    for slot in [5, 6, WEIGHT, POSTURE, SECONDARY] {
        c.extend([LocalGet(obj), cast(class)]);
        field(class, slot, tmp, c);
        set(class, slot, c);
    }
    c.push(End);
    Ok(())
}
