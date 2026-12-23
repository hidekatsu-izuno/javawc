//! NumericShaper snapshots the selected ranges into an ordinal bitset.
use super::*;
use crate::wasm::{
    archive_runtime::{Import, numeric::NAMES},
    bytecode::{
        collections,
        documents::{cast, field, nonnull, throw},
        enums,
    },
};
use W::*;
pub(in crate::wasm::bytecode) const CLASS: Builtin = Builtin::Desktop(NumericShaper);
pub(super) const FIELDS: &[ValType] = &[
    ValType::I64,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];
const RANGE: Builtin = Builtin::Desktop(NumericRange);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const E: BlockType = BlockType::Empty;
const B: BlockType = BlockType::Result(ValType::I32);
const MASK: u32 = 0;
const KEY: u32 = 1;
const CONTEXT: u32 = 2;
const LEGACY: u32 = 3;
const JAVA_MASK: u32 = 4;
const SHAPING_RANGE: u32 = 5;
const LEGACY_COUNT: i32 = 19;
const ALL_RANGES: i32 = (1 << LEGACY_COUNT) - 1;

pub(in crate::wasm::bytecode) fn serial_slot(name: &str) -> Option<u32> {
    match name {
        "key" => Some(KEY),
        "mask" => Some(JAVA_MASK),
        "shapingRange" => Some(SHAPING_RANGE),
        _ => None,
    }
}

// writeObject updates the observable integer mask while preserving the live
// EnumSet. Only the original 19 ranges have an integer representation.
pub(in crate::wasm::bytecode) fn prepare_stream(
    class: u32,
    receiver: u32,
    c: &mut Vec<W<'static>>,
) {
    c.extend([LocalGet(receiver), cast(class)]);
    field(class, JAVA_MASK, receiver, c);
    field(class, MASK, receiver, c);
    c.extend([
        I32WrapI64,
        I32Const(ALL_RANGES),
        I32And,
        I32Or,
        StructSet {
            struct_type_index: class,
            field_index: JAVA_MASK,
        },
    ]);
}

pub(in crate::wasm::bytecode) fn stream_key(class: u32, receiver: u32) -> Vec<W<'static>> {
    let mut code = Vec::new();
    field(class, KEY, receiver, &mut code);
    code.push(I32Const(0));
    field(class, KEY, receiver, &mut code);
    code.extend([I32Const(LEGACY_COUNT), I32LtU, Select]);
    code
}

// The enum set is transient. After a read, contextual shaping uses the
// integer mask, but fixed shaping still honors a retained shapingRange.
pub(in crate::wasm::bytecode) fn restore_mask(class: u32, receiver: u32, c: &mut Vec<W<'static>>) {
    for slot in [MASK, CONTEXT, LEGACY] {
        c.extend([LocalGet(receiver), cast(class)]);
        if slot == LEGACY {
            c.push(I32Const(1));
        } else {
            field(class, JAVA_MASK, receiver, c);
            if slot == MASK {
                c.extend([I32Const(i32::MAX), I32And, I64ExtendI32U]);
            } else {
                c.extend([I32Const(31), I32ShrU]);
            }
        }
        c.push(StructSet {
            struct_type_index: class,
            field_index: slot,
        });
    }
}

fn range_or_key<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, SHAPING_RANGE, 0, c);
    c.extend([RefIsNull, If(B)]);
    field(class, KEY, 0, c);
    c.push(Else);
    field(class, SHAPING_RANGE, 0, c);
    c.extend([Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?), End]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Enum(bool),
    New {
        legacy: bool,
        contextual: bool,
        explicit: bool,
    },
    Shape(Option<bool>),
    Ranges,
    Set,
    Context,
    Hash,
    Equals,
    String,
}

impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (NumericRange,"values","()[Ljava/awt/font/NumericShaper$Range;")=>Self::Enum(false),
    (NumericRange,"valueOf","(Ljava/lang/String;)Ljava/awt/font/NumericShaper$Range;")=>Self::Enum(true),
    (NumericShaper,"getShaper","(I)Ljava/awt/font/NumericShaper;"|"(Ljava/awt/font/NumericShaper$Range;)Ljava/awt/font/NumericShaper;")=>Self::New{legacy:descriptor.starts_with("(I"),contextual:false,explicit:false},
    (NumericShaper,"getContextualShaper","(I)Ljava/awt/font/NumericShaper;"|"(II)Ljava/awt/font/NumericShaper;"|"(Ljava/util/Set;)Ljava/awt/font/NumericShaper;"|"(Ljava/util/Set;Ljava/awt/font/NumericShaper$Range;)Ljava/awt/font/NumericShaper;")=>Self::New{legacy:descriptor.starts_with("(I"),contextual:true,explicit:descriptor.starts_with("(II")||descriptor.starts_with("(Ljava/util/Set;L")},
    (NumericShaper,"shape","([CII)V")=>Self::Shape(None),
    (NumericShaper,"shape","([CIII)V")=>Self::Shape(Some(true)),
    (NumericShaper,"shape","([CIILjava/awt/font/NumericShaper$Range;)V")=>Self::Shape(Some(false)),
    (NumericShaper,"getRanges","()I")=>Self::Ranges,
    (NumericShaper,"getRangeSet","()Ljava/util/Set;")=>Self::Set,
    (NumericShaper,"isContextual","()Z")=>Self::Context,
    (NumericShaper,"hashCode","()I")=>Self::Hash,
    (NumericShaper,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
    (NumericShaper,"toString","()Ljava/lang/String;")=>Self::String,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Enum(_) | Self::New { .. } => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::Enum(true) => enums::value_of(RANGE, l, c),
            Self::Enum(false) => enums::values(RANGE, l, c)?,
            Self::New {
                legacy,
                contextual,
                explicit,
            } => {
                let bits = 1 + u32::from(explicit);
                let key = bits + 1;
                locals.extend([ValType::I64, ValType::I32]);
                if !contextual || explicit {
                    single(u32::from(explicit), legacy, l, c)?;
                    c.push(LocalSet(key));
                }
                if !contextual {
                    c.extend([
                        I64Const(1),
                        LocalGet(key),
                        I64ExtendI32U,
                        I64Shl,
                        LocalSet(bits),
                    ]);
                } else if legacy {
                    c.extend([
                        LocalGet(0),
                        I32Const(i32::MAX),
                        I32And,
                        I64ExtendI32U,
                        LocalSet(bits),
                    ]);
                } else {
                    nonnull(0, l, c);
                    let copy = static_call(
                        class,
                        Builtin::Collections(collections::Class::EnumSet),
                        "copyOf",
                        "(Ljava/util/Collection;)Ljava/util/EnumSet;",
                        l,
                    )?;
                    c.extend([LocalGet(0), Call(copy), LocalSet(0)]);
                    let contains = virtual_call(SET, "contains", "(Ljava/lang/Object;)Z", l)?;
                    let range = l.classes.load_builtin(RANGE);
                    c.push(Call(l.initialize(range)));
                    for (i, &name) in NAMES.iter().enumerate() {
                        c.extend([
                            LocalGet(0),
                            GlobalGet(l.object_constant(RANGE, name).index),
                            Call(contains),
                            If(E),
                            LocalGet(bits),
                            I64Const(1 << i),
                            I64Or,
                            LocalSet(bits),
                            End,
                        ]);
                    }
                    for hi in [2, 32] {
                        c.extend([
                            LocalGet(bits),
                            I64Const(1 << hi),
                            I64And,
                            I64Eqz,
                            I32Eqz,
                            If(E),
                            LocalGet(bits),
                            I64Const(!(1 << (hi - 1))),
                            I64And,
                            LocalSet(bits),
                            End,
                        ]);
                    }
                }
                c.extend([
                    LocalGet(bits),
                    LocalGet(key),
                    I32Const(contextual.into()),
                    I32Const(legacy.into()),
                    I32Const(if contextual { i32::MIN } else { 0 }),
                ]);
                if legacy {
                    c.extend([
                        LocalGet(bits),
                        I32WrapI64,
                        I32Or,
                        crate::wasm::bytecode::NIL,
                    ]);
                } else if explicit || !contextual {
                    c.push(LocalGet(u32::from(explicit)));
                } else {
                    c.push(GlobalGet(l.object_constant(RANGE, "EUROPEAN").index));
                }
                c.push(StructNew(l.builtin_instance(CLASS)));
            }
            Self::Ranges => {
                field(class, JAVA_MASK, 0, c);
                c.extend([I32Const(i32::MAX), I32And]);
            }
            Self::Context => field(class, CONTEXT, 0, c),
            Self::Set => {
                locals.push(PAYLOAD);
                let ty = l.classes.load_builtin(RANGE);
                let empty = static_call(
                    class,
                    Builtin::Collections(collections::Class::EnumSet),
                    "noneOf",
                    "(Ljava/lang/Class;)Ljava/util/EnumSet;",
                    l,
                )?;
                let add = virtual_call(SET, "add", "(Ljava/lang/Object;)Z", l)?;
                c.extend([
                    Call(l.initialize(ty)),
                    Call(l.class_mirror(ty).1),
                    Call(empty),
                    LocalSet(1),
                ]);
                for (i, &name) in NAMES.iter().enumerate() {
                    if i == LEGACY_COUNT as usize {
                        field(class, LEGACY, 0, c);
                        c.extend([If(E), LocalGet(1), Return, End]);
                    }
                    field(class, MASK, 0, c);
                    c.extend([
                        I64Const(1 << i),
                        I64And,
                        I64Eqz,
                        I32Eqz,
                        If(E),
                        LocalGet(1),
                        GlobalGet(l.object_constant(RANGE, name).index),
                        Call(add),
                        Drop,
                        End,
                    ]);
                }
                c.push(LocalGet(1));
            }
            Self::Equals => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(class)),
                    If(B),
                ]);
                for slot in [MASK, KEY, CONTEXT] {
                    field(class, slot, 0, c);
                    field(class, slot, 1, c);
                    if slot == MASK {
                        c.push(I64Eq)
                    } else {
                        c.extend([I32Eq, I32And]);
                    }
                }
                c.extend([Else, I32Const(0), End]);
            }
            Self::Hash => {
                field(class, LEGACY, 0, c);
                c.push(If(B));
                field(class, MASK, 0, c);
                c.extend([
                    I32WrapI64,
                    Else,
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Desktop(NumericShaper),
                        "getRangeSet",
                        "()Ljava/util/Set;",
                        l,
                    )?),
                    Call(virtual_call(SET, "hashCode", "()I", l)?),
                    End,
                ]);
                field(class, CONTEXT, 0, c);
                c.extend([I32Const(31), I32Shl, I32Xor]);
            }
            Self::String => {
                let chars = l.classes.load("[C")?;
                c.extend([I32Const(0), ArrayNewDefault(chars)]);
                field(class, MASK, 0, c);
                range_or_key(class, l, c)?;
                field(class, CONTEXT, 0, c);
                field(class, LEGACY, 0, c);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Desktop(NumericShaper),
                        "hashCode",
                        "()I",
                        l,
                    )?),
                    Call(l.import(Import::NumericDescription)),
                    cast(chars),
                    StructNew(l.runtime_string()),
                ]);
            }
            Self::Shape(context) => {
                let chars = l.classes.load("[C")?;
                nonnull(1, l, c);
                for end in [false, true] {
                    c.push(LocalGet(2));
                    if end {
                        c.extend([LocalGet(3), I32Add]);
                    }
                    c.extend([LocalGet(1), cast(chars), ArrayLen, I32GtU, If(E)]);
                    throw(Builtin::IndexOutOfBoundsException, l, c);
                    c.push(End);
                }
                if context == Some(false) {
                    nonnull(4, l, c);
                }
                c.extend([LocalGet(1), cast(chars), LocalGet(2), LocalGet(3)]);
                field(class, MASK, 0, c);
                field(class, CONTEXT, 0, c);
                c.push(If(B));
                if let Some(legacy) = context {
                    single(4, legacy, l, c)?;
                } else {
                    field(class, KEY, 0, c);
                }
                c.push(Else);
                range_or_key(class, l, c)?;
                c.push(End);
                field(class, CONTEXT, 0, c);
                field(class, LEGACY, 0, c);
                c.push(Call(l.import(Import::NumericShape)));
            }
        }
        Ok(locals)
    }
}
fn single<R: Read + Seek>(
    slot: u32,
    legacy: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if legacy {
        c.extend([
            LocalGet(slot),
            I32Popcnt,
            I32Const(1),
            I32Ne,
            LocalGet(slot),
            I32Const(1 << 18),
            I32GtU,
            I32Or,
            If(E),
        ]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.extend([End, LocalGet(slot), I32Ctz]);
    } else {
        nonnull(slot, l, c);
        c.extend([
            LocalGet(slot),
            Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
        ]);
    }
    Ok(())
}
