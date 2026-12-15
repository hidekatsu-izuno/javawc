use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, ENUM, STATIC};

use super::super::{
    Body, Signature, Value,
    arrays::ARRAY_HEAP,
    boxing::Primitive,
    classes::OBJECT,
    exceptions::{self, Builtin, TAG},
    link::{Linker, NULL_REF},
};
use super::{Call, Kind, Member, Type, field};

pub(in crate::wasm::bytecode) struct Adapter {
    pub signature: Signature,
    pub body: Body,
    pub target: Option<u32>,
    pub initializer: Option<u32>,
}

impl Adapter {
    pub fn new<R: Read + Seek>(
        member: &Member,
        call: Call,
        target: Option<u32>,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let mut signature = call.signature(false, linker)?;
        // The final parameter selects the member within a Wasm function.
        signature.params.push(Value::Int);
        let first_local = signature.params.len() as u32;
        if call.kind() == Some(Kind::Field) {
            return field::adapter(member, call, signature, linker);
        }
        let constructing = call == Call::Construct;
        let allocation = member.serialization_target.unwrap_or(member.owner);
        let owner_flags = linker.classes.access(allocation);
        if constructing && owner_flags & (ENUM | ABSTRACT) != 0 {
            let error = if owner_flags & ENUM != 0 {
                Builtin::IllegalArgumentException
            } else {
                Builtin::InstantiationException
            };
            let mut code = Vec::from(exceptions::throw_new(linker.exception(error)));
            code.push(W::End);
            return Ok(Self {
                signature,
                body: Body::new([], code),
                target: None,
                initializer: None,
            });
        }
        let array = linker.classes.reference_array().unwrap();
        let target = target.unwrap_or_else(|| linker.reflect_target(member));
        let instance = member.access & STATIC == 0;
        let initializer = linker.initialize(allocation);
        // OpenJDK initializes the declaring class when it creates the accessor.
        let mut code = vec![W::Call(initializer)];
        let mut locals = Vec::new();
        if instance && !constructing {
            code.extend([
                W::LocalGet(0),
                W::Call(linker.reflect_helper(Helper::Receiver(member.owner))),
            ]);
        }
        code.extend([
            W::LocalGet(1),
            W::I32Const(member.params.len() as i32),
            W::Call(linker.reflect_helper(Helper::Arity)),
        ]);
        for (index, &param) in member.params.iter().enumerate() {
            code.extend([
                W::LocalGet(1),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::I32Const(index as i32),
                W::ArrayGet(array),
            ]);
            if param != Type::Reference(OBJECT) {
                let helper = if constructing {
                    Helper::ConstructorArgument(param)
                } else {
                    Helper::MethodArgument(param)
                };
                code.push(W::Call(linker.reflect_helper(helper)));
            }
            locals.push(
                param
                    .value()
                    .expect("a Java parameter cannot be void")
                    .wasm(),
            );
            code.push(W::LocalSet(first_local + index as u32));
        }
        if constructing {
            linker.reflect_allocate(allocation)?;
            code.extend([linker.new_object(allocation), W::LocalSet(0)]);
        }
        let result = member.result.value().map(|kind| {
            let index = first_local + locals.len() as u32;
            locals.push(kind.wasm());
            index
        });
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(&mut code);
        if instance {
            code.push(W::LocalGet(0));
        }
        code.extend((first_local..first_local + member.params.len() as u32).map(W::LocalGet));
        code.push(W::Call(target));
        if let Some(result) = result {
            code.push(W::LocalSet(result));
        }
        code.push(W::Br(2));
        exceptions::close_catch(&mut code);
        code.extend([
            W::Call(linker.reflect_helper(Helper::TargetException)),
            W::Unreachable,
            W::End,
        ]);
        if let Some(result) = result {
            code.push(W::LocalGet(result));
            if let Type::Primitive(primitive) = member.result {
                code.push(W::Call(linker.wrapper_factory(primitive)));
            }
        } else if constructing {
            code.push(W::LocalGet(0));
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.push(W::End);
        Ok(Self {
            signature,
            body: Body::new(locals, code),
            target: Some(target),
            initializer: Some(initializer),
        })
    }
}

/// Operations shared by member adapters with different targets.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Helper {
    Receiver(u32),
    Arity,
    Argument(Type),
    ConstructorArgument(Type),
    MethodArgument(Type),
    DefaultArgument(Type),
    HandleArgument(Type),
    TargetException,
}

impl Helper {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> (Signature, Body) {
        let mut signature = Signature {
            params: vec![Value::Ref(OBJECT)],
            result: None,
        };
        let mut code = Vec::new();
        match self {
            Self::Receiver(owner) => {
                let null = linker.exception(Builtin::NullPointerException);
                let illegal = linker.exception(Builtin::IllegalArgumentException);
                code.push(W::LocalGet(0));
                exceptions::check_nonnull(&mut code, 0, null);
                linker.type_test(owner, &mut code);
                require_true(illegal, &mut code);
            }
            Self::Arity => {
                signature.params.push(Value::Int);
                code.extend([
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(0),
                    W::RefCastNonNull(ARRAY_HEAP),
                    W::ArrayLen,
                    W::End,
                    W::LocalGet(1),
                    W::I32Eq,
                ]);
                require_true(
                    linker.exception(Builtin::IllegalArgumentException),
                    &mut code,
                );
            }
            Self::Argument(param)
            | Self::MethodArgument(param)
            | Self::ConstructorArgument(param)
            | Self::DefaultArgument(param)
            | Self::HandleArgument(param) => {
                signature.result = param.value();
                convert_argument(param, self, linker, &mut code);
            }
            Self::TargetException => {
                code.extend(exceptions::new_throwable(
                    linker.exception(Builtin::InvocationTargetException),
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    true,
                ));
                code.push(W::Throw(TAG));
            }
        }
        code.push(W::End);
        (signature, Body::new([], code))
    }
}

pub(super) fn argument<R: Read + Seek>(
    param: Type,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if param != Type::Reference(OBJECT) {
        code.push(W::Call(linker.reflect_helper(Helper::Argument(param))));
    }
}

fn convert_argument<R: Read + Seek>(
    param: Type,
    mode: Helper,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    match param {
        Type::Reference(expected) => {
            code.extend([
                W::LocalGet(0),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Else,
                W::LocalGet(0),
            ]);
            linker.type_test(expected, code);
            code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            invalid_argument(illegal, mode, false, linker, code);
            code.push(W::End);
            code.extend([W::End, W::LocalGet(0)]);
        }
        Type::Primitive(target) => {
            let result = target.value().unwrap().wasm();
            code.push(W::Block(BlockType::Result(result)));
            for source in Primitive::VALUES
                .into_iter()
                .filter(|source| source.widens_to(target))
            {
                let class = linker.classes.load_builtin(Builtin::Wrapper(source));
                let heap = HeapType::Concrete(class);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(heap),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::RefCastNonNull(heap),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                ]);
                source.convert(target, code);
                code.extend([W::Br(1), W::End]);
            }
            invalid_argument(illegal, mode, true, linker, code);
            code.push(W::End);
        }
    }
}

fn invalid_argument<R: Read + Seek>(
    illegal: u32,
    mode: Helper,
    unboxing: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if matches!(mode, Helper::HandleArgument(_)) {
        if unboxing {
            code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::NullPointerException),
            ));
            code.push(W::End);
        }
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        return;
    }
    let executable = matches!(
        mode,
        Helper::ConstructorArgument(_) | Helper::MethodArgument(_)
    );
    let modern = linker.classes.target_release() >= 21;
    if !executable && !matches!(mode, Helper::DefaultArgument(_)) {
        code.extend(exceptions::throw_new(illegal));
        return;
    }
    if unboxing && !modern && executable {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(illegal));
        code.push(W::End);
    } else if unboxing {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(exceptions::new_throwable(
            illegal,
            W::StructNewDefault(linker.exception(Builtin::NullPointerException)),
            W::RefNull(NULL_REF),
            true,
        ));
        code.extend([W::Throw(TAG), W::End]);
    }
    let message = if executable {
        W::Call(super::super::concat::word("argument type mismatch", linker))
    } else {
        W::RefNull(NULL_REF)
    };
    if executable && (!modern || matches!(mode, Helper::MethodArgument(_))) {
        exceptions::throw_new_with_message(illegal, message, code);
        return;
    }
    code.extend(exceptions::new_throwable(
        illegal,
        W::StructNewDefault(linker.exception(Builtin::ClassCastException)),
        message,
        true,
    ));
    code.push(W::Throw(TAG));
}

fn require_true(illegal: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(illegal));
    code.push(W::End);
}
