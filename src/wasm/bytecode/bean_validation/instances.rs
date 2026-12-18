//! A ValidatorFactory owns initialized application constraint validators.
//! The bucket key includes the selected factory identity, declaration,
//! validated type and validator class. Failed initializations are never stored.
use super::*;

const BUCKETS: i32 = 32;
const CACHE: u32 = 6;
const PROVIDER: u32 = 5;
const FACTORY_TYPE: &str = "jakarta/validation/ConstraintValidatorFactory";

pub(super) fn provider() -> Builtin {
    Builtin::by_name(FACTORY_TYPE).unwrap()
}

// Arguments: declaration id, validated type, validator class and an optional
// initialized instance. Null requests a lookup, non-null publishes the entry.
pub(super) fn access<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    const OWNER: u32 = 5;
    const TABLE: u32 = 6;
    const SLOT: u32 = 7;
    const ENTRY: u32 = 8;
    let factory = l.builtin_instance(B(BuiltinFactory));
    let engine = l.builtin_instance(B(Engine));
    let entry = l.builtin_instance(B(ValidatorEntry));
    let array = l.classes.load("[Ljava/lang/Object;")?;
    field(engine, 6, 0, c);
    c.push(W::LocalSet(OWNER));
    field(factory, CACHE, OWNER, c);
    c.extend([
        W::LocalTee(TABLE),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(OWNER),
        cast(factory),
        W::I32Const(BUCKETS),
        W::ArrayNewDefault(array),
        W::LocalTee(TABLE),
        W::StructSet {
            struct_type_index: factory,
            field_index: CACHE,
        },
        W::End,
        W::LocalGet(1),
        W::I32Const(BUCKETS - 1),
        W::I32And,
        W::LocalSet(SLOT),
        W::LocalGet(TABLE),
        cast(array),
        W::LocalGet(SLOT),
        W::ArrayGet(array),
        W::LocalSet(ENTRY),
        W::LocalGet(4),
        W::RefIsNull,
        W::If(EMPTY),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(ENTRY),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(entry, 0, ENTRY, c);
    c.extend([W::LocalGet(1), W::I32Eq]);
    field(entry, 1, ENTRY, c);
    c.extend([W::LocalGet(2), W::RefEq, W::I32And]);
    field(entry, 2, ENTRY, c);
    c.extend([W::LocalGet(3), W::I32Eq, W::I32And]);
    field(entry, 3, ENTRY, c);
    field(engine, PROVIDER, 0, c);
    c.extend([W::RefEq, W::I32And, W::If(EMPTY)]);
    field(entry, 4, ENTRY, c);
    c.extend([W::Return, W::End]);
    field(entry, 5, ENTRY, c);
    c.extend([
        W::LocalSet(ENTRY),
        W::Br(0),
        W::End,
        W::End,
        W::Else,
        W::LocalGet(TABLE),
        cast(array),
        W::LocalGet(SLOT),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
    ]);
    field(engine, PROVIDER, 0, c);
    c.extend([
        W::LocalGet(4),
        W::LocalGet(ENTRY),
        W::StructNew(entry),
        W::ArraySet(array),
        W::End,
        W::LocalGet(4),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn close<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let entry = l.builtin_instance(B(ValidatorEntry));
    // Detach first so reentrant or repeated close cannot release twice.
    field(class, CACHE, 0, c);
    c.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(EMPTY),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::RefNull(NULL_REF),
        W::StructSet {
            struct_type_index: class,
            field_index: CACHE,
        },
        W::Loop(EMPTY),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(2),
        W::ArrayGet(array),
        W::LocalSet(3),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(3),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(entry, 3, 3, c);
    c.extend([
        W::LocalTee(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(4),
    ]);
    field(entry, 4, 3, c);
    c.extend([
        W::Call(virtual_call(
            provider(),
            "releaseInstance",
            "(Ljakarta/validation/ConstraintValidator;)V",
            l,
        )?),
        W::End,
    ]);
    field(entry, 5, 3, c);
    c.extend([
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(2),
        W::I32Const(BUCKETS),
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
