//! Nominal VarHandle descriptors (java.lang.invoke.VarHandle$VarHandleDesc)
//! and VarHandle.describeConstable().
use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::{
    class_file::{
        self,
        constants::{ARRAY_ARGUMENTS, OWNER as DESCS},
    },
    documents::{cast, virtual_call},
    http,
    instant::static_call,
};

pub(in crate::wasm::bytecode) const DESC: Builtin = Builtin::Language(Class::VarHandleDesc);
const CLASS_DESC: Builtin = Builtin::ClassFileApi(class_file::Class::ClassDesc);
const CONST_DESC: Builtin = Builtin::ClassFileApi(class_file::Class::ConstantDesc);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const LOOKUP: Builtin = super::super::lookup::BUILTIN;

const OF_FIELD: &str =
    "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/invoke/VarHandle$VarHandleDesc;";
const OF_ARRAY: &str = "(Ljava/lang/constant/ClassDesc;)Ljava/lang/invoke/VarHandle$VarHandleDesc;";
const RESOLVE: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/VarHandle;";
const RESOLVE_BRIDGE: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;";
const TEXT: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    OfField { is_static: bool },
    OfArray,
    VarType,
    Resolve,
    ResolveBridge,
    ToString,
}

impl Operation {
    const METHODS: &[(&str, &str, Self)] = &[
        ("ofField", OF_FIELD, Self::OfField { is_static: false }),
        ("ofStaticField", OF_FIELD, Self::OfField { is_static: true }),
        ("ofArray", OF_ARRAY, Self::OfArray),
        ("varType", "()Ljava/lang/constant/ClassDesc;", Self::VarType),
        ("resolveConstantDesc", RESOLVE, Self::Resolve),
        ("resolveConstantDesc", RESOLVE_BRIDGE, Self::ResolveBridge),
        ("toString", TEXT, Self::ToString),
    ];

    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(n, d, op)| ((name, descriptor) == (n, d)).then_some(op))
    }

    pub(super) fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS.iter().map(|&(n, d, _)| (n, d))
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::OfField { .. } | Self::OfArray => STATIC,
                Self::ResolveBridge => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let descs = linker.classes.load_builtin(DESCS);
        let const_array = linker.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
        match self {
            Self::OfField { is_static } => {
                nonnull(0, linker, code);
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                // declaringClass must be a class or interface (not primitive or array)
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        CLASS_DESC,
                        "isClassOrInterface",
                        "()Z",
                        linker,
                    )?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, code);
                code.push(W::End);
                // Validate member name: non-empty and free of . ; [ / < >
                let index = virtual_call(Builtin::String, "indexOf", "(I)I", linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
                ]);
                for b in b".;[/<>" {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(i32::from(*b)),
                        W::Call(index),
                        W::I32Const(0),
                        W::I32GeS,
                        W::I32Or,
                    ]);
                }
                code.push(W::If(BlockType::Empty));
                throw(Builtin::IllegalArgumentException, linker, code);
                code.extend([
                    W::End,
                    W::Call(linker.initialize(descs)),
                    W::LocalGet(2),
                    W::GlobalGet(linker.object_constant(DESCS, "CD_void").index),
                    W::Call(virtual_call(
                        CLASS_DESC,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, code);
                let bsm = if is_static {
                    "BSM_VARHANDLE_STATIC_FIELD"
                } else {
                    "BSM_VARHANDLE_FIELD"
                };
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::GlobalGet(linker.object_constant(DESCS, "CD_VarHandle").index),
                    W::GlobalGet(linker.object_constant(DESCS, bsm).index),
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::ArrayNewFixed {
                        array_type_index: const_array,
                        array_size: 2,
                    },
                    W::I32Const(ARRAY_ARGUMENTS),
                    W::StructNew(linker.builtin_instance(DESC)),
                ]);
            }
            Self::OfArray => {
                nonnull(0, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(CLASS_DESC, "isArray", "()Z", linker)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, code);
                code.extend([
                    W::End,
                    W::Call(linker.initialize(descs)),
                    W::Call(concat::word("_", linker)),
                    W::GlobalGet(linker.object_constant(DESCS, "CD_VarHandle").index),
                    W::GlobalGet(linker.object_constant(DESCS, "BSM_VARHANDLE_ARRAY").index),
                    W::LocalGet(0),
                    W::ArrayNewFixed {
                        array_type_index: const_array,
                        array_size: 1,
                    },
                    W::I32Const(ARRAY_ARGUMENTS),
                    W::StructNew(linker.builtin_instance(DESC)),
                ]);
            }
            Self::VarType => {
                code.push(W::Call(linker.initialize(descs)));
                field(class, 2, 0, code);
                code.extend([
                    W::GlobalGet(linker.object_constant(DESCS, "BSM_VARHANDLE_ARRAY").index),
                    W::RefEq,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(0),
                    W::ArrayGet(const_array),
                    W::Call(virtual_call(
                        CLASS_DESC,
                        "componentType",
                        "()Ljava/lang/constant/ClassDesc;",
                        linker,
                    )?),
                    W::Else,
                ]);
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(1),
                    W::ArrayGet(const_array),
                    W::End,
                ]);
            }
            Self::ToString => {
                let display = virtual_call(CLASS_DESC, "displayName", TEXT, linker)?;
                code.push(W::Call(linker.initialize(descs)));
                field(class, 2, 0, code);
                code.extend([
                    W::GlobalGet(linker.object_constant(DESCS, "BSM_VARHANDLE_ARRAY").index),
                    W::RefEq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("VarHandleDesc[", linker)),
                ]);
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(0),
                    W::ArrayGet(const_array),
                    W::Call(display),
                    W::Call(concat::word("]", linker)),
                    W::Call(linker.concatenate_strings(3)),
                    W::Else,
                ]);
                field(class, 2, 0, code);
                code.extend([
                    W::GlobalGet(
                        linker
                            .object_constant(DESCS, "BSM_VARHANDLE_STATIC_FIELD")
                            .index,
                    ),
                    W::RefEq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("VarHandleDesc[static ", linker)),
                    W::Else,
                    W::Call(concat::word("VarHandleDesc[", linker)),
                    W::End,
                ]);
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(0),
                    W::ArrayGet(const_array),
                    W::Call(display),
                    W::Call(concat::word(".", linker)),
                ]);
                field(class, 0, 0, code);
                code.push(W::Call(concat::word(":", linker)));
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(1),
                    W::ArrayGet(const_array),
                    W::Call(display),
                    W::Call(concat::word("]", linker)),
                    W::Call(linker.concatenate_strings(7)),
                    W::End,
                ]);
            }
            Self::Resolve => {
                nonnull(1, linker, code);
                let resolve_desc = virtual_call(
                    CONST_DESC,
                    "resolveConstantDesc",
                    RESOLVE_BRIDGE,
                    linker,
                )?;
                code.push(W::Call(linker.initialize(descs)));
                field(class, 2, 0, code);
                code.extend([
                    W::GlobalGet(linker.object_constant(DESCS, "BSM_VARHANDLE_ARRAY").index),
                    W::RefEq,
                    W::If(BlockType::Empty),
                ]);
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(0),
                    W::ArrayGet(const_array),
                    W::LocalGet(1),
                    W::Call(resolve_desc),
                    W::Call(static_call(
                        class,
                        HANDLES,
                        "arrayElementVarHandle",
                        ARRAY_FACTORY,
                        linker,
                    )?),
                    W::Return,
                    W::End,
                ]);
                // Field or static field
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(0),
                    W::ArrayGet(const_array),
                    W::LocalGet(1),
                    W::Call(resolve_desc),
                    W::LocalSet(2),
                ]);
                field(class, 3, 0, code);
                code.extend([
                    cast(const_array),
                    W::I32Const(1),
                    W::ArrayGet(const_array),
                    W::LocalGet(1),
                    W::Call(resolve_desc),
                    W::LocalSet(3),
                ]);
                field(class, 2, 0, code);
                code.extend([
                    W::GlobalGet(
                        linker
                            .object_constant(DESCS, "BSM_VARHANDLE_STATIC_FIELD")
                            .index,
                    ),
                    W::RefEq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::LocalGet(2),
                ]);
                field(class, 0, 0, code);
                code.extend([
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        LOOKUP,
                        "findStaticVarHandle",
                        fields::FIND,
                        linker,
                    )?),
                    W::Else,
                    W::LocalGet(1),
                    W::LocalGet(2),
                ]);
                field(class, 0, 0, code);
                code.extend([
                    W::LocalGet(3),
                    W::Call(virtual_call(LOOKUP, "findVarHandle", fields::FIND, linker)?),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            Self::ResolveBridge => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(DESC, "resolveConstantDesc", RESOLVE, linker)?),
                ]);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn describe_constable<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class_desc = virtual_call(Builtin::Class, "describeConstable", "()Ljava/util/Optional;", linker)?;
    let is_present = virtual_call(OPTIONAL, "isPresent", "()Z", linker)?;
    let opt_get = virtual_call(OPTIONAL, "get", "()Ljava/lang/Object;", linker)?;
    let opt_of = static_call(
        class,
        OPTIONAL,
        "of",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        linker,
    )?;
    let opt_empty = static_call(class, OPTIONAL, "empty", "()Ljava/util/Optional;", linker)?;

    // ArrayVarHandle -> VarHandleDesc.ofArray(arrayClassDesc)
    let array_vh = linker.classes.load_builtin(ARRAY);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(array_vh)),
        W::If(BlockType::Empty),
    ]);
    field(array_vh, 3, 0, code);
    code.extend([
        W::Call(class_desc),
        W::LocalTee(1),
        W::Call(is_present),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(opt_get),
        W::Call(static_call(class, DESC, "ofArray", OF_ARRAY, linker)?),
        W::Call(opt_of),
        W::Return,
        W::End,
        W::Call(opt_empty),
        W::Return,
        W::End,
    ]);

    // FieldVarHandle -> VarHandleDesc.ofField / ofStaticField
    let field_vh = linker.classes.load_builtin(fields::FIELD_HANDLE);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(field_vh)),
        W::If(BlockType::Empty),
    ]);
    field(field_vh, 3, 0, code); // Field member
    code.extend([
        W::Call(virtual_call(
            Builtin::Field,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(class_desc),
        W::LocalTee(1),
        W::Call(is_present),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
    ]);
    field(field_vh, 5, 0, code); // variable Class<?>
    code.extend([
        W::Call(class_desc),
        W::LocalTee(2),
        W::Call(is_present),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(opt_get),
    ]);
    field(field_vh, 3, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Field, "getName", TEXT, linker)?),
        W::LocalGet(2),
        W::Call(opt_get),
    ]);
    field(field_vh, 4, 0, code); // coordinate (null if static)
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(static_call(class, DESC, "ofStaticField", OF_FIELD, linker)?),
        W::Else,
        W::Call(static_call(class, DESC, "ofField", OF_FIELD, linker)?),
        W::End,
        W::Call(opt_of),
        W::Return,
        W::End,
    ]);

    // ByteArrayVarHandle, ByteBufferVarHandle, SegmentVarHandle, AdaptedVarHandle
    code.push(W::Call(opt_empty));
    Ok(vec![PAYLOAD, PAYLOAD])
}
