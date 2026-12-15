//! MethodHandles invokers take the actual target as their first argument.
use super::super::var_handle;
use super::*;

pub(super) const VAR_DESC: &str = "(Ljava/lang/invoke/VarHandle$AccessMode;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;";
use crate::wasm::bytecode::classes::OBJECT;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub(in crate::wasm::bytecode) enum Mode {
    Exact = FORMAT_TEMPLATE + 1,
    Generic,
    Spread,
    VarExact,
    VarGeneric,
}
pub(super) const END: i32 = Mode::VarGeneric as i32 + 1;

fn reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
}

impl Mode {
    pub(super) fn create<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = linker.classes.load_builtin(method_type::BUILTIN);
        let handle = linker.builtin_instance(HANDLE);
        let classes = linker.classes.load("[Ljava/lang/Class;")?;
        let insert = virtual_call(
            method_type::BUILTIN,
            "insertParameterTypes",
            "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?;
        let cache = match self {
            Self::Exact => Some(method_type::EXACT_INVOKER),
            Self::Generic => Some(method_type::INVOKER),
            Self::Spread => None,
            Self::VarExact | Self::VarGeneric => {
                return self.create_variable(ty, handle, classes, insert, linker, code);
            }
        };
        nonnull(0, linker, code);
        let (prefix, expected, rest) = (2, 3, 4);
        let locals = if let Some(slot) = cache {
            field(ty, slot, 0, code);
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
                W::LocalGet(0),
                W::LocalSet(prefix),
                W::LocalGet(0),
                W::LocalSet(expected),
            ]);
            vec![PAYLOAD, PAYLOAD, PAYLOAD]
        } else {
            let objects = linker.classes.load("[Ljava/lang/Object;")?;
            let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
            let drop = virtual_call(
                method_type::BUILTIN,
                "dropParameterTypes",
                "(II)Ljava/lang/invoke/MethodType;",
                linker,
            )?;
            code.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                W::Call(count),
                W::LocalTee(rest),
                W::I32GtU,
            ]);
            reject(linker, code);
            // Erase just the spread arguments. A large target can be legal
            // here even when its unspread invoker would exceed the slot limit.
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(rest),
                W::Call(drop),
                W::LocalSet(prefix),
                W::LocalGet(prefix),
                W::LocalGet(1),
                W::Call(linker.class_mirror(OBJECT).1),
                W::LocalGet(rest),
                W::LocalGet(1),
                W::I32Sub,
                W::ArrayNew(classes),
                W::Call(insert),
                W::LocalSet(expected),
                W::LocalGet(prefix),
                W::LocalGet(1),
                W::Call(linker.class_mirror(objects).1),
                W::ArrayNewFixed {
                    array_type_index: classes,
                    array_size: 1,
                },
                W::Call(insert),
                W::LocalSet(prefix),
            ]);
            vec![PAYLOAD, PAYLOAD, ValType::I32]
        };
        // Reserve one slot for the invoker receiver and one for its target.
        field(ty, method_type::PARAMETER_SLOTS, prefix, code);
        code.extend([W::I32Const(253), W::I32GtU]);
        reject(linker, code);
        if cache.is_some() {
            code.extend([W::LocalGet(0), cast(ty)]);
        }
        code.extend([
            W::LocalGet(prefix),
            W::I32Const(0),
            W::Call(linker.class_mirror(handle).1),
            W::ArrayNewFixed {
                array_type_index: classes,
                array_size: 1,
            },
            W::Call(insert),
            W::LocalGet(expected),
            W::I32Const(self as i32),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            W::StructNew(handle),
        ]);
        if let Some(slot) = cache {
            code.extend([
                W::LocalTee(1),
                W::StructSet {
                    struct_type_index: ty,
                    field_index: slot,
                },
                W::LocalGet(1),
            ]);
        }
        Ok(locals)
    }
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Reuse argument preparation locals after any bound arguments are restored.
    let (target, kind, leading, expected, args, rest, values) = (3, 4, 5, 6, 7, 8, 9);
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let as_type = virtual_call(HANDLE, "asType", adapt::AS_TYPE, linker)?;
    // Java accepts any reference array for the spread tail. Its concrete
    // WasmGC type can be a sibling of Object[] under the shared array type.
    let storage = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    let copy = W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: storage,
    };
    field(class, KIND, 0, code);
    code.extend([
        W::LocalTee(kind),
        W::I32Const(Mode::Exact as i32),
        W::I32Sub,
        W::I32Const(END - Mode::Exact as i32),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalSet(expected),
        W::LocalGet(1),
        cast(storage),
        W::I32Const(0),
        W::ArrayGet(storage),
        W::LocalSet(target),
    ]);
    nonnull(target, linker, code);
    if linker.handle_features.var_invoker {
        // A variable invoker stores [access mode, requested MethodType].
        // Resolve its first argument to a bound accessor, then share the
        // ordinary invoker's adaptation and argument forwarding.
        code.extend([
            W::LocalGet(kind),
            W::I32Const(Mode::VarExact as i32),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::LocalGet(expected),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::LocalSet(values),
            W::LocalGet(expected),
            cast(array),
            W::I32Const(1),
            W::ArrayGet(array),
            W::LocalSet(expected),
            W::LocalGet(kind),
            W::I32Const(Mode::VarExact as i32),
            W::I32Eq,
        ]);
        if linker.classes.target_release() >= 16 {
            let exact = virtual_call(var_handle::HANDLE, "hasInvokeExactBehavior", "()Z", linker)?;
            code.extend([W::LocalGet(target), W::Call(exact), W::I32Or]);
        }
        let accessor = virtual_call(
            var_handle::HANDLE,
            "toMethodHandle",
            "(Ljava/lang/invoke/VarHandle$AccessMode;)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?;
        code.extend([
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(Mode::Exact as i32),
            W::Else,
            W::I32Const(Mode::Generic as i32),
            W::End,
            W::LocalSet(kind),
            W::LocalGet(target),
            W::LocalGet(values),
            W::Call(accessor),
            W::LocalSet(target),
        ]);
        // Unsupported operations take precedence over adapting the requested type.
        field(class, KIND, target, code);
        code.extend([
            W::I32Const(variable::UNSUPPORTED),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        variable::unsupported(values, linker, code)?;
        code.extend([W::End, W::End]);
    }
    code.extend([
        W::LocalGet(kind),
        W::I32Const(Mode::Exact as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, TYPE, target, code);
    code.extend([
        W::LocalGet(expected),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(WRONG, linker, code);
    code.extend([
        W::End,
        W::Else,
        W::LocalGet(target),
        W::LocalGet(expected),
        W::Call(as_type),
        W::LocalSet(target),
        W::End,
        W::LocalGet(expected),
        W::Call(count),
        W::LocalTee(leading),
        W::ArrayNewDefault(array),
        W::LocalSet(args),
        W::LocalGet(kind),
        W::I32Const(Mode::Spread as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(leading),
        W::LocalGet(1),
        cast(storage),
        W::ArrayLen,
        W::I32Const(2),
        W::I32Sub,
        W::LocalTee(leading),
        W::I32Sub,
        W::LocalSet(rest),
        W::LocalGet(1),
        cast(storage),
        W::LocalGet(leading),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(storage),
        W::LocalSet(values),
    ]);
    array::check_spread(values, rest, linker, code);
    code.extend([
        W::LocalGet(rest),
        W::If(BlockType::Empty),
        W::LocalGet(args),
        cast(array),
        W::LocalGet(leading),
        W::LocalGet(values),
        cast(storage),
        W::I32Const(0),
        W::LocalGet(rest),
        copy.clone(),
        W::End,
        W::End,
        W::LocalGet(args),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(storage),
        W::I32Const(1),
        W::LocalGet(leading),
        copy,
        W::LocalGet(target),
        W::LocalGet(args),
        W::LocalGet(expected),
        W::Call(linker.handle_dispatch()),
        W::Return,
        W::End,
    ]);
    Ok(())
}

impl Mode {
    fn create_variable<R: Read + Seek>(
        self,
        ty: u32,
        handle: u32,
        classes: u32,
        insert: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load("[Ljava/lang/Object;")?;
        let mode = linker.classes.load_builtin(var_handle::MODE);
        let receiver = linker.classes.load_builtin(var_handle::HANDLE);
        let (cache, index, result) = (2, 3, 4);
        let modes = var_handle::modes::NAMES.len() as i32;
        nonnull(0, linker, code);
        nonnull(1, linker, code);
        field(ty, method_type::PARAMETER_SLOTS, 1, code);
        code.extend([W::I32Const(253), W::I32GtU]);
        reject(linker, code);
        // OpenJDK 11 creates a fresh invoker even for repeated requests.
        let cached = linker.classes.target_release() >= 17;
        if cached {
            // Interned MethodTypes own a lazily allocated cache. Keep exact
            // and adapting invokers distinct for every AccessMode ordinal.
            field(ty, method_type::VAR_INVOKERS, 1, code);
            code.extend([
                W::LocalTee(cache),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                cast(ty),
                W::I32Const(2 * modes),
                W::ArrayNewDefault(array),
                W::LocalTee(cache),
                W::StructSet {
                    struct_type_index: ty,
                    field_index: method_type::VAR_INVOKERS,
                },
                W::End,
            ]);
            field(mode, 1, 0, code);
            if self == Self::VarGeneric {
                code.extend([W::I32Const(modes), W::I32Add]);
            }
            code.extend([
                W::LocalSet(index),
                W::LocalGet(cache),
                cast(array),
                W::LocalGet(index),
                W::ArrayGet(array),
                W::LocalTee(result),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(cache),
                cast(array),
                W::LocalGet(index),
            ]);
        }
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::Call(linker.class_mirror(receiver).1),
            W::ArrayNewFixed {
                array_type_index: classes,
                array_size: 1,
            },
            W::Call(insert),
            W::LocalGet(0),
            W::LocalGet(1),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 2,
            },
            W::I32Const(self as i32),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            W::StructNew(handle),
        ]);
        if !cached {
            return Ok(vec![]);
        }
        code.extend([
            W::LocalTee(result),
            W::ArraySet(array),
            W::End,
            W::LocalGet(result),
        ]);
        Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
    }
}
