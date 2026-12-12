//! Array handles retain the component mirror for allocation. The signature
//! determines the exact array class, including its defining loader.
use super::*;
use crate::wasm::bytecode::{
    arrays::{self, Helper},
    exceptions,
};
use wasm_encoder::HeapType;

#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Operation {
    Get = invoker::END,
    Set,
    New,
    Length,
}
pub(super) const END: i32 = Operation::Length as i32 + 1;

impl Operation {
    pub(super) fn bit(self) -> u8 {
        1 << (self as i32 - invoker::END)
    }

    pub(super) fn create<R: Read + Seek>(
        self,
        caller: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (component, signature, result) = (1, 2, 3);
        let ty = linker.classes.load_builtin(method_type::BUILTIN);
        let handle = linker.builtin_instance(HANDLE);
        let integer = linker.primitive_mirror(Primitive::Int).1;
        nonnull(0, linker, code);
        let constructor = self == Self::New;
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Class,
                "getComponentType",
                "()Ljava/lang/Class;",
                linker,
            )?),
            W::LocalTee(component),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(concat::word(
                if constructor {
                    "not an array class: "
                } else {
                    "not an array: "
                },
                linker,
            )),
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Class,
                if constructor { "getName" } else { "toString" },
                "()Ljava/lang/String;",
                linker,
            )?),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(result),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(result),
            code,
        );
        code.push(W::End);
        match self {
            Self::New => code.extend([W::LocalGet(0), W::Call(integer)]),
            Self::Length => code.extend([W::Call(integer), W::LocalGet(0)]),
            Self::Get => code.extend([W::LocalGet(component), W::LocalGet(0), W::Call(integer)]),
            Self::Set => code.extend([
                W::Call(VOID.mirror(linker)),
                W::LocalGet(0),
                W::Call(integer),
                W::LocalGet(component),
            ]),
        }
        let count = match self {
            Self::Get => 2,
            Self::Set => 3,
            _ => 1,
        };
        code.extend([
            W::ArrayNewFixed {
                array_type_index: linker.classes.load("[Ljava/lang/Class;")?,
                array_size: count,
            },
            W::Call(static_call(
                caller,
                method_type::BUILTIN,
                "methodType",
                "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
            W::LocalSet(signature),
        ]);
        if !constructor {
            field(ty, method_type::ARRAY_ACCESSOR, signature, code);
            code.extend([
                W::LocalTee(result),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(result),
                W::Return,
                W::End,
                W::LocalGet(signature),
                cast(ty),
            ]);
        }
        code.extend([
            W::LocalGet(signature),
            W::LocalGet(component),
            W::I32Const(self as i32),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            W::StructNew(handle),
        ]);
        if !constructor {
            code.extend([
                W::LocalTee(result),
                W::StructSet {
                    struct_type_index: ty,
                    field_index: method_type::ARRAY_ACCESSOR,
                },
                W::LocalGet(result),
            ]);
        }
        Ok(vec![PAYLOAD; 3])
    }
}

pub(super) fn dispatch<R: Read + Seek>(
    enabled: u8,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use Operation::*;
    // Scratch locals from varargs::prepare are free after argument conversion.
    let (receiver, index) = (3, 4);
    let unbox = linker.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
        Primitive::Int,
    )));
    let storage = linker.classes.reference_array().expect("Object[] storage");
    let argument = |i| {
        [
            W::LocalGet(1),
            cast(storage),
            W::I32Const(i),
            W::ArrayGet(storage),
        ]
    };
    for op in [New, Length, Get, Set] {
        if enabled & op.bit() == 0 {
            continue;
        }
        field(class, KIND, 0, code);
        code.extend([W::I32Const(op as i32), W::I32Eq, W::If(BlockType::Empty)]);
        if op == New {
            field(class, TARGET, 0, code);
            code.extend(argument(0));
            code.extend([
                W::Call(unbox),
                W::Call(static_call(
                    class,
                    Builtin::ReflectArray,
                    "newInstance",
                    "(Ljava/lang/Class;I)Ljava/lang/Object;",
                    linker,
                )?),
                W::Return,
                W::End,
            ]);
            continue;
        }
        code.extend(argument(0));
        code.push(W::LocalSet(receiver));
        nonnull(receiver, linker, code);
        if op == Length {
            code.extend([
                W::LocalGet(receiver),
                W::RefCastNonNull(arrays::ARRAY_HEAP),
                W::ArrayLen,
                W::Call(linker.wrapper_factory(Primitive::Int)),
                W::Return,
                W::End,
            ]);
            continue;
        }
        code.extend(argument(1));
        code.extend([W::Call(unbox), W::LocalSet(index)]);
        if op == Set {
            // Array.set translates a covariant store failure to IllegalArgumentException.
            // JVM array handles expose the original aastore exception instead.
            code.extend([
                W::LocalGet(receiver),
                W::RefTestNonNull(HeapType::Concrete(storage)),
                W::If(BlockType::Empty),
            ]);
            arrays::check_index(
                receiver,
                index,
                linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                code,
            );
            code.push(W::LocalGet(receiver));
            code.extend(argument(2));
            code.extend([
                W::Call(linker.array_helper(Helper::Store)),
                W::LocalGet(receiver),
                cast(storage),
                W::LocalGet(index),
            ]);
            code.extend(argument(2));
            code.extend([
                W::ArraySet(storage),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::LocalGet(receiver), W::LocalGet(index)]);
        if op == Set {
            code.extend(argument(2));
            code.extend([
                W::Call(static_call(
                    class,
                    Builtin::ReflectArray,
                    "set",
                    "(Ljava/lang/Object;ILjava/lang/Object;)V",
                    linker,
                )?),
                W::RefNull(NULL_REF),
            ]);
        } else {
            code.push(W::Call(static_call(
                class,
                Builtin::ReflectArray,
                "get",
                "(Ljava/lang/Object;I)Ljava/lang/Object;",
                linker,
            )?));
        }
        code.extend([W::Return, W::End]);
    }
    Ok(())
}
