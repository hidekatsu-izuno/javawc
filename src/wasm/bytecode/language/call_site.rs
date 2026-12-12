//! A call site holds a replaceable target with an invariant method type.
use super::*;
use crate::java::classfile::FINAL;
use crate::wasm::bytecode::{
    documents::{cast, field, nonnull, throw, virtual_call},
    link::NULL_REF,
};

pub(in crate::wasm::bytecode) const BASE: Builtin = Builtin::Language(Class::CallSite);
pub(in crate::wasm::bytecode) const SWITCH_POINT: Builtin = Builtin::Language(Class::SwitchPoint);
const GET: &str = "()Ljava/lang/invoke/MethodHandle;";
const SET: &str = "(Ljava/lang/invoke/MethodHandle;)V";
const TYPE: &str = "()Ljava/lang/invoke/MethodType;";

pub(in crate::wasm::bytecode) fn get_target<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(BASE, "getTarget", GET, linker)
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    ConstantInit,
    ConstantGet,
    Hook,
    Empty,
    Type,
    Get,
    Set,
    Immutable,
    Invoker,
    Sync,
    Abstract,
    SwitchInit,
    Invalidated,
    Guard,
    InvalidateAll,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::SwitchPoint, "<init>", "()V") => Self::SwitchInit,
        (Class::SwitchPoint, "hasBeenInvalidated", "()Z") => Self::Invalidated,
        (Class::SwitchPoint, "guardWithTest", "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;") => Self::Guard,
        (Class::SwitchPoint, "invalidateAll", "([Ljava/lang/invoke/SwitchPoint;)V") => Self::InvalidateAll,
        (Class::ConstantCallSite, "<init>", SET) => Self::ConstantInit,
        (Class::ConstantCallSite, "<init>", "(Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;)V") => Self::Hook,
        (Class::MutableCallSite | Class::VolatileCallSite, "<init>", SET) => Self::Init,
        (Class::MutableCallSite | Class::VolatileCallSite, "<init>", "(Ljava/lang/invoke/MethodType;)V") => Self::Empty,
        (Class::CallSite, "type", TYPE) => Self::Type,
        (Class::CallSite, "getTarget" | "dynamicInvoker", GET) => Self::Abstract,
        (Class::CallSite, "setTarget", SET) => Self::Abstract,
        (Class::MutableCallSite | Class::VolatileCallSite, "getTarget", GET) => Self::Get,
        (Class::ConstantCallSite, "getTarget" | "dynamicInvoker", GET) => Self::ConstantGet,
        (Class::MutableCallSite | Class::VolatileCallSite, "dynamicInvoker", GET) => Self::Invoker,
        (Class::ConstantCallSite, "setTarget", SET) => Self::Immutable,
        (Class::MutableCallSite | Class::VolatileCallSite, "setTarget", SET) => Self::Set,
        (Class::MutableCallSite, "syncAll", "([Ljava/lang/invoke/MutableCallSite;)V") => Self::Sync,
    }

    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        let class = match owner {
            Builtin::Language(c) => Some(c),
            _ => None,
        };
        class.into_iter().flat_map(Self::operation_signatures)
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Sync | Self::InvalidateAll => STATIC,
            Self::Get | Self::ConstantGet | Self::Invoker | Self::Immutable => FINAL,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let base = linker.classes.load_builtin(BASE);
        match self {
            Self::SwitchInit => return Ok(vec![]),
            Self::Invalidated => {
                field(linker.classes.load_builtin(SWITCH_POINT), 0, 0, code);
                return Ok(vec![]);
            }
            Self::Guard => return method_handle::routing::switch_guard(linker, code),
            Self::InvalidateAll => return invalidate_all(linker, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::Get => field(base, 0, 0, code),
            Self::ConstantGet => {
                let constant = linker
                    .classes
                    .load_builtin(Builtin::Language(Class::ConstantCallSite));
                field(constant, 1, 0, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(Builtin::IllegalStateException, linker, code);
                code.push(W::End);
                field(base, 0, 0, code);
            }
            Self::ConstantInit | Self::Hook => {
                let constant = linker
                    .classes
                    .load_builtin(Builtin::Language(Class::ConstantCallSite));
                if matches!(self, Self::Hook) {
                    // type() is available during the hook. getTarget() is only
                    // legal once the returned target has passed the type check.
                    Self::Empty.emit(linker, code)?;
                    nonnull(2, linker, code);
                    let call = virtual_call(
                        method_handle::HANDLE,
                        "invokeWithArguments",
                        "([Ljava/lang/Object;)Ljava/lang/Object;",
                        linker,
                    )?;
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(0),
                        W::ArrayNewFixed {
                            array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
                            array_size: 1,
                        },
                        W::Call(call),
                    ]);
                    let handle = linker.classes.load_builtin(method_handle::HANDLE);
                    linker.checked_cast(handle, 1, code);
                    code.push(W::LocalSet(1));
                    Self::Set.emit(linker, code)?;
                } else {
                    Self::Init.emit(linker, code)?;
                }
                code.extend([
                    W::LocalGet(0),
                    cast(constant),
                    W::I32Const(1),
                    W::StructSet {
                        struct_type_index: constant,
                        field_index: 1,
                    },
                ]);
            }
            Self::Type => {
                field(base, 0, 0, code);
                code.push(W::Call(virtual_call(
                    method_handle::HANDLE,
                    "type",
                    TYPE,
                    linker,
                )?));
            }
            Self::Immutable => throw(Builtin::UnsupportedOperationException, linker, code),
            Self::Init | Self::Set | Self::Empty => {
                nonnull(1, linker, code);
                if matches!(self, Self::Set) {
                    let ty = virtual_call(method_handle::HANDLE, "type", TYPE, linker)?;
                    field(base, 0, 0, code);
                    code.extend([
                        W::Call(ty),
                        W::LocalGet(1),
                        W::Call(ty),
                        W::RefEq,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::WrongMethodTypeException, linker, code);
                    code.push(W::End);
                }
                code.extend([W::LocalGet(0), cast(base), W::LocalGet(1)]);
                if matches!(self, Self::Empty) {
                    code.push(W::RefNull(NULL_REF));
                    adapter(method_handle::UNINITIALIZED, linker, code);
                }
                code.push(W::StructSet {
                    struct_type_index: base,
                    field_index: 0,
                });
            }
            Self::Invoker => {
                field(base, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(method_handle::HANDLE, "type", TYPE, linker)?),
                    W::LocalGet(0),
                ]);
                adapter(method_handle::SITE_INVOKER, linker, code);
            }
            Self::Sync => {
                // All guest threads read the same WasmGC field on each call.
                nonnull(0, linker, code);
                let array = linker.classes.load("[Ljava/lang/invoke/MutableCallSite;")?;
                code.extend([
                    W::LocalGet(0),
                    cast(array),
                    W::ArrayLen,
                    W::LocalSet(1),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(0),
                    cast(array),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Sub,
                    W::LocalTee(1),
                    W::ArrayGet(array),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NullPointerException, linker, code);
                code.extend([W::End, W::Br(0), W::End, W::End]);
            }
        }
        Ok(if matches!(self, Self::Sync) {
            vec![ValType::I32]
        } else {
            vec![]
        })
    }
}

fn adapter<R: Read + Seek>(kind: i32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    linker.handle_features.call_site = true;
    code.extend([
        W::I32Const(kind),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(method_handle::HANDLE)),
    ]);
}

// Visit in array order. If an entry is null, earlier points stay invalidated.
fn invalidate_all<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/invoke/SwitchPoint;")?;
    let point = linker.classes.load_builtin(SWITCH_POINT);
    let (index, entry) = (1, 2);
    nonnull(0, linker, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(entry),
    ]);
    nonnull(entry, linker, code);
    code.extend([
        W::LocalGet(entry),
        cast(point),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: point,
            field_index: 0,
        },
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}
