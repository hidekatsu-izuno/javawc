//! TIFF metadata. Each Wasm module materializes only the standard sets it references.
pub(super) mod directory;
mod node;
mod parse;
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections::{self, Class as C},
    documents::{cast, field, nonnull, nonnull_with},
    link::NULL_REF,
};

const TAG: Builtin = Builtin::Desktop(TiffTag);
const SET: Builtin = Builtin::Desktop(TiffTagSet);
const TREE: Builtin = Builtin::Collections(C::TreeMap);
const INT: Builtin = Builtin::Wrapper(Primitive::Int);
const BAD: Builtin = Builtin::IllegalArgumentException;
const TYPES: [(&str, i32); 13] = [
    ("Byte", 1),
    ("Ascii", 1),
    ("Short", 2),
    ("Long", 4),
    ("Rational", 8),
    ("SByte", 1),
    ("Undefined", 1),
    ("SShort", 2),
    ("SLong", 4),
    ("SRational", 8),
    ("Float", 4),
    ("Double", 8),
    ("IFDPointer", 4),
];
const TAGS: &str = include_str!("../../../runtime_data/tiff-tags.tsv");
const CTOR: &str = "(Ljava/lang/String;III)V";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool, bool),
    Size,
    Read(u32),
    Allowed,
    Pointer,
    HasNames,
    AddName,
    Lookup(u32),
    Values,
    InitSet,
    Keys(u32),
    Instance,
    Field(bool),
    Scalar,
    ValueString,
    NativeNode,
    FromNode,
    Numeric(ValType),
    Ints,
    Create,
    Array(&'static str, bool),
    Integral,
    TypeName,
    TypeByName,
}
impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (TiffTag, "<init>", CTOR) => Self::Init(true, false),
        (TiffTag, "<init>", "(Ljava/lang/String;II)V") => Self::Init(false, false),
        (TiffTag, "<init>", "(Ljava/lang/String;ILjavax/imageio/plugins/tiff/TIFFTagSet;)V") => Self::Init(false, true),
        (TiffTag, "getSizeOfType", "(I)I") => Self::Size,
        (TiffTag, "getName", STRING) => Self::Read(0),
        (TiffTag, "getNumber", "()I") => Self::Read(1),
        (TiffTag, "getDataTypes", "()I") => Self::Read(2),
        (TiffTag, "getCount", "()I") => Self::Read(3),
        (TiffTag, "isDataTypeOK", "(I)Z") => Self::Allowed,
        (TiffTag, "getTagSet", "()Ljavax/imageio/plugins/tiff/TIFFTagSet;") => Self::Read(4),
        (TiffTag, "isIFDPointer", "()Z") => Self::Pointer,
        (TiffTag, "hasValueNames", "()Z") => Self::HasNames,
        (TiffTag, "addValueName", "(ILjava/lang/String;)V") => Self::AddName,
        (TiffTag, "getValueName", "(I)Ljava/lang/String;") => Self::Lookup(5),
        (TiffTag, "getNamedValues", "()[I") => Self::Values,
        (TiffTagSet, "<init>", "(Ljava/util/List;)V") => Self::InitSet,
        (TiffTagSet, "getTag", "(I)Ljavax/imageio/plugins/tiff/TIFFTag;") => Self::Lookup(0),
        (TiffTagSet, "getTag", "(Ljava/lang/String;)Ljavax/imageio/plugins/tiff/TIFFTag;") => Self::Lookup(1),
        (TiffTagSet, "getTagNumbers", "()Ljava/util/SortedSet;") => Self::Keys(0),
        (TiffTagSet, "getTagNames", "()Ljava/util/SortedSet;") => Self::Keys(1),
        (TiffField, "getValueAsString", "(I)Ljava/lang/String;") => Self::ValueString,
        (TiffField, "getAsNativeNode", "()Lorg/w3c/dom/Node;") => Self::NativeNode,
        (TiffField, "createFromMetadataNode", "(Ljavax/imageio/plugins/tiff/TIFFTagSet;Lorg/w3c/dom/Node;)Ljavax/imageio/plugins/tiff/TIFFField;") => Self::FromNode,
        (TiffField, "getAsInts", "()[I") => Self::Ints,
        (TiffField, "getAsInt", "(I)I") => Self::Numeric(ValType::I32),
        (TiffField, "getAsLong", "(I)J") => Self::Numeric(ValType::I64),
        (TiffField, "getAsFloat", "(I)F") => Self::Numeric(ValType::F32),
        (TiffField, "getAsDouble", "(I)D") => Self::Numeric(ValType::F64),
        (TiffField, "<init>", "(Ljavax/imageio/plugins/tiff/TIFFTag;IILjava/lang/Object;)V") => Self::Field(true),
        (TiffField, "<init>", "(Ljavax/imageio/plugins/tiff/TIFFTag;II)V") => Self::Field(false),
        (TiffField, "<init>", "(Ljavax/imageio/plugins/tiff/TIFFTag;J)V") => Self::Scalar,
        (TiffField, "createArrayForType", "(II)Ljava/lang/Object;") => Self::Create,
        (TiffField, "getTag", "()Ljavax/imageio/plugins/tiff/TIFFTag;") => Self::Read(0),
        (TiffField, "getType", "()I") => Self::Read(1),
        (TiffField, "getCount", "()I") => Self::Read(2),
        (TiffField, "getData", "()Ljava/lang/Object;") => Self::Read(3),
        (TiffField, "getTagNumber", "()I") => Self::Read(4),
        (TiffField, "isIntegral", "()Z") => Self::Integral,
        (TiffField, "getAsBytes", "()[B") => Self::Array("[B", false),
        (TiffField, "getAsChars", "()[C") => Self::Array("[C", false),
        (TiffField, "getAsShorts", "()[S") => Self::Array("[S", false),
        (TiffField, "getAsLongs", "()[J") => Self::Array("[J", false),
        (TiffField, "getAsFloats", "()[F") => Self::Array("[F", false),
        (TiffField, "getAsDoubles", "()[D") => Self::Array("[D", false),
        (TiffField, "getAsSRationals", "()[[I") => Self::Array("[[I", false),
        (TiffField, "getAsRationals", "()[[J") => Self::Array("[[J", false),
        (TiffField, "getAsString", "(I)Ljava/lang/String;") => Self::Array("[Ljava/lang/String;", true),
        (TiffField, "getAsSRational", "(I)[I") => Self::Array("[[I", true),
        (TiffField, "getAsRational", "(I)[J") => Self::Array("[[J", true),
        (TiffField, "getTypeName", "(I)Ljava/lang/String;") => Self::TypeName,
        (TiffField, "getTypeByName", "(Ljava/lang/String;)I") => Self::TypeByName,
        (BaselineTiffTagSet, "getInstance", "()Ljavax/imageio/plugins/tiff/BaselineTIFFTagSet;") => Self::Instance,
        (ExifGpsTagSet, "getInstance", "()Ljavax/imageio/plugins/tiff/ExifGPSTagSet;") => Self::Instance,
        (ExifInteroperabilityTagSet, "getInstance", "()Ljavax/imageio/plugins/tiff/ExifInteroperabilityTagSet;") => Self::Instance,
        (ExifParentTiffTagSet, "getInstance", "()Ljavax/imageio/plugins/tiff/ExifParentTIFFTagSet;") => Self::Instance,
        (ExifTiffTagSet, "getInstance", "()Ljavax/imageio/plugins/tiff/ExifTIFFTagSet;") => Self::Instance,
        (FaxTiffTagSet, "getInstance", "()Ljavax/imageio/plugins/tiff/FaxTIFFTagSet;") => Self::Instance,
        (GeoTiffTagSet, "getInstance", "()Ljavax/imageio/plugins/tiff/GeoTIFFTagSet;") => Self::Instance,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::FromNode
            | Self::Create
            | Self::Instance
            | Self::Size
            | Self::TypeName
            | Self::TypeByName => PUBLIC | STATIC,
            Self::AddName => PROTECTED,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use self::Method::*;
        let locals = match self {
            NativeNode => return node::emit(class, l, c),
            FromNode => return parse::emit(class, l, c),
            ValueString => {
                bounds(class, l, c);
                for (i, desc) in ARRAYS.into_iter().enumerate() {
                    let ty = i as i32 + 1;
                    let array = l.classes.load(desc)?;
                    field(class, 1, 0, c);
                    c.extend([W::I32Const(ty), W::I32Eq, W::If(BlockType::Empty)]);
                    field(class, 3, 0, c);
                    c.extend([cast(array), W::LocalGet(1)]);
                    c.push(match ty {
                        1 | 3 | 7 => W::ArrayGetU(array),
                        6 | 8 => W::ArrayGetS(array),
                        _ => W::ArrayGet(array),
                    });
                    match ty {
                        2 => {}
                        5 | 10 => {
                            let pair = l.classes.load(&desc[1..])?;
                            c.push(W::LocalSet(2));
                            nonnull(2, l, c);
                            c.extend([
                                W::LocalGet(2),
                                cast(pair),
                                W::ArrayLen,
                                W::I32Const(2),
                                W::I32LtU,
                                W::If(BlockType::Empty),
                            ]);
                            c.extend(exceptions::throw_new(
                                l.exception(Builtin::ArrayIndexOutOfBoundsException),
                            ));
                            c.push(W::End);
                            for j in 0..2 {
                                c.extend([
                                    W::LocalGet(2),
                                    cast(pair),
                                    W::I32Const(j),
                                    W::ArrayGet(pair),
                                ]);
                                if ty == 10 {
                                    c.push(W::I64ExtendI32S);
                                }
                                c.push(W::LocalSet(3 + j as u32));
                            }
                            let text = static_call(
                                class,
                                Builtin::Wrapper(Primitive::Long),
                                "toString",
                                "(J)Ljava/lang/String;",
                                l,
                            )?;
                            // Reduce only integral fractions. A zero denominator is retained.
                            c.extend([
                                W::LocalGet(4),
                                W::I64Eqz,
                                W::I32Eqz,
                                W::If(BlockType::Empty),
                                W::LocalGet(3),
                                W::LocalGet(4),
                                W::I64RemS,
                                W::I64Eqz,
                                W::If(BlockType::Empty),
                                W::LocalGet(3),
                                W::LocalGet(4),
                                W::I64DivS,
                            ]);
                            if ty == 10 {
                                c.extend([W::I32WrapI64, W::I64ExtendI32S]);
                            }
                            c.extend([
                                W::LocalSet(3),
                                W::I64Const(1),
                                W::LocalSet(4),
                                W::End,
                                W::End,
                                W::LocalGet(3),
                                W::Call(text),
                                literal("/", l),
                                W::LocalGet(4),
                                W::Call(text),
                                W::Call(l.concatenate_strings(3)),
                            ]);
                        }
                        _ => {
                            let (kind, sig) = match ty {
                                4 | 13 => (Primitive::Long, "(J)Ljava/lang/String;"),
                                11 => (Primitive::Float, "(F)Ljava/lang/String;"),
                                12 => (Primitive::Double, "(D)Ljava/lang/String;"),
                                _ => (Primitive::Int, "(I)Ljava/lang/String;"),
                            };
                            c.push(W::Call(static_call(
                                class,
                                Builtin::Wrapper(kind),
                                "toString",
                                sig,
                                l,
                            )?));
                        }
                    }
                    c.extend([W::Return, W::End]);
                }
                c.push(W::Unreachable);
                vec![PAYLOAD, ValType::I64, ValType::I64]
            }
            Numeric(out) => {
                bounds(class, l, c);
                for (i, desc) in ARRAYS.into_iter().enumerate() {
                    let ty = i as i32 + 1;
                    field(class, 1, 0, c);
                    c.extend([W::I32Const(ty), W::I32Eq, W::If(BlockType::Empty)]);
                    let array = l.classes.load(desc)?;
                    field(class, 3, 0, c);
                    c.extend([cast(array), W::LocalGet(1)]);
                    match ty {
                        1 | 3 | 7 => c.extend([W::ArrayGetU(array), W::F64ConvertI32S]),
                        6 | 8 => c.extend([W::ArrayGetS(array), W::F64ConvertI32S]),
                        9 => c.extend([W::ArrayGet(array), W::F64ConvertI32S]),
                        2 => c.extend([
                            W::ArrayGet(array),
                            W::Call(static_call(
                                class,
                                Builtin::Wrapper(Primitive::Double),
                                "parseDouble",
                                "(Ljava/lang/String;)D",
                                l,
                            )?),
                        ]),
                        4 | 13 => {
                            c.push(W::ArrayGet(array));
                            // Java narrows a long by discarding high bits, whereas d2i saturates.
                            if out == ValType::I32 {
                                c.extend([W::I32WrapI64, W::Return]);
                            }
                            c.push(W::F64ConvertI64S);
                        }
                        5 | 10 => {
                            let pair = l.classes.load(&desc[1..])?;
                            c.extend([W::ArrayGet(array), W::LocalSet(2)]);
                            nonnull(2, l, c);
                            c.extend([
                                W::LocalGet(2),
                                cast(pair),
                                W::ArrayLen,
                                W::I32Const(2),
                                W::I32LtU,
                                W::If(BlockType::Empty),
                            ]);
                            c.extend(exceptions::throw_new(
                                l.exception(Builtin::ArrayIndexOutOfBoundsException),
                            ));
                            c.push(W::End);
                            for j in 0..2 {
                                c.extend([
                                    W::LocalGet(2),
                                    cast(pair),
                                    W::I32Const(j),
                                    W::ArrayGet(pair),
                                    if ty == 5 {
                                        W::F64ConvertI64S
                                    } else {
                                        W::F64ConvertI32S
                                    },
                                ]);
                            }
                            c.push(W::F64Div);
                        }
                        11 => c.extend([W::ArrayGet(array), W::F64PromoteF32]),
                        _ => c.push(W::ArrayGet(array)),
                    }
                    match out {
                        ValType::I32 => c.push(W::I32TruncSatF64S),
                        ValType::I64 => c.push(W::I64TruncSatF64S),
                        ValType::F32 => c.push(W::F32DemoteF64),
                        _ => {}
                    }
                    c.extend([W::Return, W::End]);
                }
                c.push(W::Unreachable);
                vec![PAYLOAD]
            }
            Ints => {
                let dst = l.classes.load("[I")?;
                field(class, 3, 0, c);
                c.extend([
                    W::RefTestNonNull(HeapType::Concrete(dst)),
                    W::If(BlockType::Empty),
                ]);
                field(class, 3, 0, c);
                c.extend([W::Return, W::End]);
                for name in ["[C", "[S"] {
                    let array = l.classes.load(name)?;
                    field(class, 3, 0, c);
                    c.extend([
                        W::RefTestNonNull(HeapType::Concrete(array)),
                        W::If(BlockType::Empty),
                    ]);
                    field(class, 2, 0, c);
                    c.extend([
                        W::LocalTee(1),
                        W::ArrayNewDefault(dst),
                        W::LocalSet(2),
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(1),
                        W::I32Eqz,
                        W::BrIf(1),
                        W::LocalGet(2),
                        cast(dst),
                        W::LocalGet(1),
                        W::I32Const(1),
                        W::I32Sub,
                        W::LocalTee(1),
                    ]);
                    field(class, 3, 0, c);
                    c.extend([
                        cast(array),
                        W::LocalGet(1),
                        if name == "[C" {
                            W::ArrayGetU(array)
                        } else {
                            W::ArrayGetS(array)
                        },
                        W::ArraySet(dst),
                        W::Br(0),
                        W::End,
                        W::End,
                        W::LocalGet(2),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::ClassCastException),
                ));
                vec![ValType::I32, PAYLOAD]
            }
            Create => {
                check_type(0, l, c);
                count(0, 1, l, c);
                for (i, desc) in ARRAYS.into_iter().enumerate() {
                    let array = l.classes.load(desc)?;
                    c.extend([
                        W::LocalGet(0),
                        W::I32Const(i as i32 + 1),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::ArrayNewDefault(array),
                    ]);
                    if desc.starts_with("[[") {
                        let pair = l.classes.load(&desc[1..])?;
                        c.extend([
                            W::LocalSet(2),
                            W::Block(BlockType::Empty),
                            W::Loop(BlockType::Empty),
                            W::LocalGet(1),
                            W::I32Eqz,
                            W::BrIf(1),
                            W::LocalGet(2),
                            cast(array),
                            W::LocalGet(1),
                            W::I32Const(1),
                            W::I32Sub,
                            W::LocalTee(1),
                            W::I32Const(2),
                            W::ArrayNewDefault(pair),
                            W::ArraySet(array),
                            W::Br(0),
                            W::End,
                            W::End,
                            W::LocalGet(2),
                        ]);
                    }
                    c.extend([W::Return, W::End]);
                }
                c.push(W::Unreachable);
                vec![PAYLOAD]
            }
            Field(existing) => {
                if !existing {
                    c.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::Call(static_call(
                            class,
                            Builtin::Desktop(TiffField),
                            "createArrayForType",
                            "(II)Ljava/lang/Object;",
                            l,
                        )?),
                        W::LocalSet(4),
                    ]);
                }
                nonnull(1, l, c);
                check_type(2, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(TAG, "isDataTypeOK", "(I)Z", l)?),
                    W::I32Eqz,
                ]);
                reject(l, c);
                count(2, 3, l, c);
                nonnull(4, l, c);
                for (i, desc) in ARRAYS.into_iter().enumerate() {
                    let array = l.classes.load(desc)?;
                    c.extend([
                        W::LocalGet(2),
                        W::I32Const(i as i32 + 1),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::LocalGet(4),
                        W::RefTestNonNull(HeapType::Concrete(array)),
                        W::I32Eqz,
                    ]);
                    reject(l, c);
                    c.extend([
                        W::LocalGet(4),
                        cast(array),
                        W::ArrayLen,
                        W::LocalGet(3),
                        W::I32Ne,
                    ]);
                    reject(l, c);
                    if desc == "[J" || desc.starts_with("[[") {
                        c.extend([
                            W::Block(BlockType::Empty),
                            W::Loop(BlockType::Empty),
                            W::LocalGet(5),
                            W::LocalGet(3),
                            W::I32GeU,
                            W::BrIf(1),
                            W::LocalGet(4),
                            cast(array),
                            W::LocalGet(5),
                            W::ArrayGet(array),
                        ]);
                        if desc == "[J" {
                            c.extend([W::I64Const(u32::MAX as i64), W::I64GtU]);
                            reject(l, c);
                        } else {
                            let pair = l.classes.load(&desc[1..])?;
                            c.push(W::LocalSet(6));
                            nonnull_with(6, BAD, l, c);
                            c.extend([
                                W::LocalGet(6),
                                cast(pair),
                                W::ArrayLen,
                                W::I32Const(2),
                                W::I32Ne,
                            ]);
                            reject(l, c);
                            if desc == "[[J" {
                                for j in 0..2 {
                                    c.extend([
                                        W::LocalGet(6),
                                        cast(pair),
                                        W::I32Const(j),
                                        W::ArrayGet(pair),
                                        W::I64Const(u32::MAX as i64),
                                        W::I64GtU,
                                    ]);
                                    reject(l, c);
                                }
                            }
                        }
                        c.extend([
                            W::LocalGet(5),
                            W::I32Const(1),
                            W::I32Add,
                            W::LocalSet(5),
                            W::Br(0),
                            W::End,
                            W::End,
                        ]);
                    }
                    c.push(W::End);
                }
                for i in 0..4 {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(i + 1),
                        put(class, i),
                    ]);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::Call(virtual_call(TAG, "getNumber", "()I", l)?),
                    put(class, 4),
                ]);
                if existing {
                    vec![ValType::I32, PAYLOAD]
                } else {
                    vec![PAYLOAD, ValType::I32, PAYLOAD]
                }
            }
            Scalar => {
                nonnull(1, l, c);
                c.extend([W::LocalGet(2), W::I64Const(u32::MAX as i64), W::I64GtU]);
                reject(l, c);
                c.extend([
                    W::LocalGet(2),
                    W::I64Const(65536),
                    W::I64LtU,
                    W::If(BlockType::Empty),
                ]);
                for ty in [3, 4] {
                    if ty == 4 {
                        c.push(W::Else);
                    }
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(ty),
                        W::Call(virtual_call(TAG, "isDataTypeOK", "(I)Z", l)?),
                        W::I32Eqz,
                    ]);
                    reject(l, c);
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::I32Const(ty),
                        put(class, 1),
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(2),
                    ]);
                    if ty == 3 {
                        c.push(W::I32WrapI64);
                    }
                    c.extend([
                        W::ArrayNewFixed {
                            array_type_index: l.classes.load(if ty == 3 { "[C" } else { "[J" })?,
                            array_size: 1,
                        },
                        put(class, 3),
                    ]);
                }
                c.extend([
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    put(class, 0),
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(1),
                    put(class, 2),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::Call(virtual_call(TAG, "getNumber", "()I", l)?),
                    put(class, 4),
                ]);
                vec![]
            }
            Integral => {
                c.push(W::I32Const(0b1111011010));
                field(class, 1, 0, c);
                c.extend([W::I32ShrU, W::I32Const(1), W::I32And]);
                vec![]
            }
            Array(desc, indexed) => {
                let array = l.classes.load(desc)?;
                field(class, 3, 0, c);
                c.extend([
                    W::RefTestNonNull(HeapType::Concrete(array)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::ClassCastException),
                ));
                c.push(W::End);
                if indexed {
                    bounds(class, l, c);
                }
                field(class, 3, 0, c);
                if indexed {
                    c.extend([cast(array), W::LocalGet(1), W::ArrayGet(array)]);
                }
                vec![]
            }
            Init(explicit, pointer) => {
                nonnull(1, l, c);
                c.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
                if !pointer {
                    c.extend([W::LocalGet(3), W::I32Const(16383), W::I32GtU, W::I32Or]);
                }
                reject(l, c);
                if pointer {
                    nonnull(3, l, c);
                }
                for (idx, value) in [
                    W::LocalGet(1),
                    W::LocalGet(2),
                    if pointer {
                        W::I32Const(8208)
                    } else {
                        W::LocalGet(3)
                    },
                    if explicit {
                        W::LocalGet(4)
                    } else {
                        W::I32Const(if pointer { 1 } else { -1 })
                    },
                    if pointer {
                        W::LocalGet(3)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                ]
                .into_iter()
                .enumerate()
                {
                    c.extend([W::LocalGet(0), cast(class), value, put(class, idx as u32)]);
                }
                vec![]
            }
            Read(index) => {
                field(class, index, 0, c);
                vec![]
            }
            Allowed | Pointer => {
                if matches!(self, Allowed) {
                    check_type(1, l, c);
                }
                field(class, 2, 0, c);
                c.extend([
                    W::I32Const(1),
                    if matches!(self, Allowed) {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(13)
                    },
                    W::I32Shl,
                    W::I32And,
                    W::I32Eqz,
                    W::I32Eqz,
                ]);
                vec![]
            }
            Size | TypeName | TypeByName => {
                let by_name = matches!(self, TypeByName);
                if by_name {
                    nonnull(0, l, c);
                } else {
                    check_type(0, l, c);
                }
                for (index, (name, size)) in TYPES.into_iter().enumerate() {
                    let id = index as i32 + 1;
                    c.push(W::LocalGet(0));
                    if by_name {
                        c.extend([
                            literal(name, l),
                            W::Call(virtual_call(
                                Builtin::String,
                                "equals",
                                "(Ljava/lang/Object;)Z",
                                l,
                            )?),
                        ]);
                    } else {
                        c.extend([W::I32Const(id), W::I32Eq]);
                    }
                    c.extend([
                        W::If(BlockType::Empty),
                        match self {
                            Size => W::I32Const(size),
                            TypeName => literal(name, l),
                            _ => W::I32Const(id),
                        },
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(if by_name {
                    W::I32Const(-1)
                } else {
                    W::Unreachable
                });
                vec![]
            }
            HasNames => {
                field(class, 5, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz]);
                vec![]
            }
            AddName => {
                field(class, 5, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                new_map(class, 0, 5, 3, l, c)?;
                c.push(W::End);
                field(class, 5, 0, c);
                c.extend([
                    W::LocalGet(1),
                    boxed(class, l)?,
                    W::LocalGet(2),
                    W::Call(virtual_call(TREE, "put", PUT, l)?),
                    W::Drop,
                ]);
                vec![PAYLOAD]
            }
            Lookup(i) => {
                if i == 1 {
                    nonnull_with(1, BAD, l, c);
                }
                if i == 5 {
                    empty_names(class, c);
                }
                field(class, i, 0, c);
                c.push(W::LocalGet(1));
                if i != 1 {
                    c.push(boxed(class, l)?);
                }
                c.push(W::Call(virtual_call(
                    TREE,
                    "get",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?));
                vec![]
            }
            Keys(i) => {
                field(class, i, 0, c);
                c.extend([
                    W::Call(virtual_call(
                        TREE,
                        "navigableKeySet",
                        "()Ljava/util/NavigableSet;",
                        l,
                    )?),
                    W::Call(static_call(
                        class,
                        Builtin::Collections(C::Collections),
                        "unmodifiableSortedSet",
                        "(Ljava/util/SortedSet;)Ljava/util/SortedSet;",
                        l,
                    )?),
                ]);
                vec![]
            }
            Values => {
                empty_names(class, c);
                let array = l.classes.load("[I")?;
                field(class, 5, 0, c);
                c.extend([
                    W::Call(virtual_call(TREE, "size", "()I", l)?),
                    W::ArrayNewDefault(array),
                    W::LocalSet(1),
                ]);
                field(class, 5, 0, c);
                c.push(W::Call(virtual_call(
                    TREE,
                    "keySet",
                    "()Ljava/util/Set;",
                    l,
                )?));
                iterate(C::Set, 2, l, c)?;
                c.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Collections(C::Iterator),
                        "next",
                        "()Ljava/lang/Object;",
                        l,
                    )?),
                    W::Call(virtual_call(INT, "intValue", "()I", l)?),
                    W::ArraySet(array),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(3),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD, PAYLOAD, ValType::I32]
            }
            InitSet => {
                nonnull_with(1, BAD, l, c);
                for i in 0..2 {
                    new_map(class, 0, i, 2, l, c)?;
                }
                c.push(W::LocalGet(1));
                iterate(C::List, 2, l, c)?;
                let tag = l.builtin_instance(TAG);
                c.extend([
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Collections(C::Iterator),
                        "next",
                        "()Ljava/lang/Object;",
                        l,
                    )?),
                    W::LocalTee(3),
                    W::RefTestNonNull(HeapType::Concrete(tag)),
                    W::I32Eqz,
                ]);
                reject(l, c);
                insert(class, 3, l, c)?;
                c.extend([W::Br(0), W::End, W::End]);
                vec![PAYLOAD, PAYLOAD]
            }
            Instance => instance(owner, class, l, c)?,
        };
        Ok(locals)
    }
}
fn iterate<R: Read + Seek>(
    kind: C,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(virtual_call(
            Builtin::Collections(kind),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(local),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(local),
        W::Call(virtual_call(
            Builtin::Collections(C::Iterator),
            "hasNext",
            "()Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    Ok(())
}
fn empty_names(class: u32, c: &mut Vec<W<'static>>) {
    field(class, 5, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
}
fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    c.extend(exceptions::throw_new(l.exception(BAD)));
    c.push(W::End);
}
fn check_type<R: Read + Seek>(i: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(12),
        W::I32GtU,
    ]);
    reject(l, c);
}
fn put(class: u32, i: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: i,
    }
}
fn boxed<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        INT,
        "valueOf",
        "(I)Ljava/lang/Integer;",
        l,
    )?))
}
fn new_map<R: Read + Seek>(
    class: u32,
    local: u32,
    i: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (map, init) = collections::constructor(class, TREE, "()V", l)?;
    c.extend([
        W::StructNewDefault(map),
        W::LocalTee(temp),
        W::Call(init),
        W::LocalGet(local),
        cast(class),
        W::LocalGet(temp),
        put(class, i),
    ]);
    Ok(())
}
fn insert<R: Read + Seek>(
    class: u32,
    tag: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let set = l.builtin_instance(SET);
    for i in 0..2 {
        field(set, i, 0, c);
        c.push(W::LocalGet(tag));
        if i == 0 {
            c.extend([
                W::Call(virtual_call(TAG, "getNumber", "()I", l)?),
                boxed(class, l)?,
            ]);
        } else {
            c.push(W::Call(virtual_call(TAG, "getName", STRING, l)?));
        }
        c.extend([
            W::LocalGet(tag),
            W::Call(virtual_call(TREE, "put", PUT, l)?),
            W::Drop,
        ]);
    }
    Ok(())
}
fn instance<R: Read + Seek>(
    owner: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let cache = l.object_constant(Builtin::Desktop(owner), "instance").index;
    c.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(class),
        W::LocalSet(0),
    ]);
    for i in 0..2 {
        new_map(class, 0, i, 1, l, c)?;
    }
    let (tag, init) = collections::constructor(class, TAG, CTOR, l)?;
    // The same-package caller can invoke this protected method directly.
    let add = l
        .virtual_call(
            class,
            &crate::java::classfile::MethodRef {
                class: TAG.name().into(),
                name: "addValueName".into(),
                descriptor: "(ILjava/lang/String;)V".into(),
            },
            false,
        )?
        .0;
    let name = owner.name().rsplit('/').next().unwrap();
    for row in TAGS
        .lines()
        .filter(|row| row.split_once('\t').is_some_and(|(s, _)| s == name))
    {
        let mut columns = row.split('\t').skip(1);
        let number = columns.next().unwrap().parse()?;
        let tag_name = columns.next().unwrap();
        let mask = columns.next().unwrap().parse()?;
        let count = columns.next().unwrap().parse()?;
        let target = columns.next().unwrap();
        c.extend([
            W::StructNewDefault(tag),
            W::LocalTee(1),
            literal(tag_name, l),
            W::I32Const(number),
            W::I32Const(mask),
            W::I32Const(count),
            W::Call(init),
        ]);
        if target != "-" {
            let other = Class::ALL
                .iter()
                .copied()
                .find(|t| t.name().rsplit('/').next() == Some(target))
                .unwrap();
            let descriptor = format!("()L{};", other.name());
            c.extend([
                W::LocalGet(1),
                cast(tag),
                W::Call(static_call(
                    class,
                    Builtin::Desktop(other),
                    "getInstance",
                    &descriptor,
                    l,
                )?),
                put(tag, 4),
            ]);
        }
        for pair in columns {
            let (number, text) = pair.split_once('=').unwrap();
            c.extend([
                W::LocalGet(1),
                W::I32Const(number.parse()?),
                literal(text, l),
                W::Call(add),
            ]);
        }
        insert(class, 1, l, c)?;
    }
    c.extend([
        W::LocalGet(0),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
const ARRAYS: [&str; 13] = [
    "[B",
    "[Ljava/lang/String;",
    "[C",
    "[J",
    "[[J",
    "[B",
    "[B",
    "[S",
    "[I",
    "[[I",
    "[F",
    "[D",
    "[J",
];
fn count<R: Read + Seek>(ty: u32, n: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(n),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(ty),
        W::I32Const(5),
        W::I32Eq,
        W::LocalGet(ty),
        W::I32Const(10),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(n),
        W::I32Eqz,
        W::I32And,
        W::I32Or,
        W::LocalGet(ty),
        W::I32Const(13),
        W::I32Eq,
        W::LocalGet(n),
        W::I32Const(1),
        W::I32Ne,
        W::I32And,
        W::I32Or,
    ]);
    reject(l, c);
}
fn bounds<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::LocalGet(1));
    field(class, 2, 0, c);
    c.extend([W::I32GeU, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    c.push(W::End);
}

pub(super) fn directory_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    directory::Method::operation_signatures(class)
}
