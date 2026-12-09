use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, ENUM, FINAL, STATIC};

use super::super::{
    Body, Signature,
    arrays::ARRAY_HEAP,
    boxing::Primitive,
    classes::Classes,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
};
use super::{Access, Call, Kind, Layout, Member, Registry, Type, field};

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
        let signature = call.signature(false, linker)?;
        if call == Call::CanAccess {
            let mut code = vec![W::LocalGet(0)];
            if member.kind == Kind::Constructor || member.access & STATIC != 0 {
                code.push(W::RefIsNull);
            } else {
                linker.type_test(member.owner, &mut code);
            }
            require_true(
                linker.exception(Builtin::IllegalArgumentException),
                &mut code,
            );
            code.push(W::End);
            return Ok(Self {
                signature,
                body: Body::new([], code),
                target: None,
                initializer: None,
            });
        }
        if call.kind() == Some(Kind::Field) {
            return field::adapter(member, call, signature, linker);
        }
        let constructing = call == Call::Construct;
        let owner_flags = linker.classes.access(member.owner);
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
        let wrapped = linker.exception(Builtin::InvocationTargetException);
        let illegal = linker.exception(Builtin::IllegalArgumentException);
        let null = linker.exception(Builtin::NullPointerException);
        let target = target.unwrap_or_else(|| linker.reflect_target(member));
        let instance = member.access & STATIC == 0;
        let initializer = linker.initialize(member.owner);
        // OpenJDK initializes the declaring class when it creates the accessor.
        let mut code = vec![W::Call(initializer)];
        let mut locals = vec![PAYLOAD]; // currently loaded argument
        if instance && !constructing {
            code.push(W::LocalGet(0));
            exceptions::check_nonnull(&mut code, 0, null);
            linker.type_test(member.owner, &mut code);
            require_true(illegal, &mut code);
        }
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(1),
            W::RefCastNonNull(ARRAY_HEAP),
            W::ArrayLen,
            W::End,
            W::I32Const(member.params.len() as i32),
            W::I32Eq,
        ]);
        require_true(illegal, &mut code);
        for (index, &param) in member.params.iter().enumerate() {
            code.extend([
                W::LocalGet(1),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::I32Const(index as i32),
                W::ArrayGet(array),
                W::LocalSet(2),
            ]);
            argument(param, 2, illegal, linker, &mut code);
            locals.push(
                param
                    .value()
                    .expect("a Java parameter cannot be void")
                    .wasm(),
            );
            code.push(W::LocalSet(3 + index as u32));
        }
        if constructing {
            linker.reflect_allocate(member.owner)?;
            code.extend([W::StructNewDefault(member.owner), W::LocalSet(0)]);
        }
        let result = member.result.value().map(|kind| {
            let index = 2 + locals.len() as u32;
            locals.push(kind.wasm());
            index
        });
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(&mut code);
        if instance {
            code.push(W::LocalGet(0));
        }
        code.extend((3..3 + member.params.len() as u32).map(W::LocalGet));
        code.push(W::Call(target));
        if let Some(result) = result {
            code.push(W::LocalSet(result));
        }
        code.push(W::Br(2));
        exceptions::close_catch(&mut code);
        code.push(W::LocalSet(2));
        code.extend(exceptions::new_throwable(
            wrapped,
            W::LocalGet(2),
            W::RefNull(NULL_REF),
            true,
        ));
        code.extend([W::Throw(TAG), W::End]);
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

pub(super) fn argument<R: Read + Seek>(
    param: Type,
    local: u32,
    illegal: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    match param {
        Type::Reference(expected) => {
            code.extend([
                W::LocalGet(local),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Else,
                W::LocalGet(local),
            ]);
            linker.type_test(expected, code);
            require_true(illegal, code);
            code.extend([W::End, W::LocalGet(local)]);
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
                    W::LocalGet(local),
                    W::RefTestNonNull(heap),
                    W::If(BlockType::Empty),
                    W::LocalGet(local),
                    W::RefCastNonNull(heap),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                ]);
                source.convert(target, code);
                code.extend([W::Br(1), W::End]);
            }
            code.extend(exceptions::throw_new(illegal));
            code.push(W::End);
        }
    }
}

pub(super) fn check_receiver(
    owner: u32,
    local: u32,
    null: u32,
    illegal: u32,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(code, local, null);
    code.push(W::RefTestNonNull(HeapType::Concrete(owner)));
    require_true(illegal, code);
}

fn require_true(illegal: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(illegal));
    code.push(W::End);
}

pub(in crate::wasm::bytecode) fn dispatcher<R>(
    layout: Layout,
    call: Call,
    caller: u32,
    registry: &Registry,
    classes: &Classes<R>,
    exceptions: [u32; 2],
    defined_invoke: Option<u32>,
) -> Body {
    let [null, denied] = exceptions;
    let mut code = vec![W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)];
    code.extend(exceptions::throw_new(null));
    code.push(W::End);
    let count = call.dispatch_arity();
    layout.member_id(&mut code);
    code.push(W::LocalSet(count));
    if call == Call::Invoke
        && let Some(defined_invoke) = defined_invoke
    {
        code.extend([
            W::LocalGet(count),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(2),
            W::Call(defined_invoke),
            W::Return,
            W::End,
        ]);
    }
    for (id, (member, access)) in registry
        .members
        .iter()
        .zip(&registry.access[&caller])
        .enumerate()
    {
        if let Some(adapter) = registry.adapter(caller, id, call) {
            code.extend([
                W::LocalGet(count),
                W::I32Const(id as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            if call == Call::CanAccess {
                code.extend([W::LocalGet(1), W::Call(adapter)]);
                accessible(layout, *access, &mut code);
                code.extend([W::Return, W::End]);
                continue;
            }
            if member.kind == Kind::Field && member.access & STATIC == 0 {
                layout.accessible(&mut code);
                code.extend([
                    W::I32Eqz,
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(null));
                code.push(W::End);
            }
            if !matches!(access, Access::Allowed) {
                accessible(layout, *access, &mut code);
                require_true(denied, &mut code);
            }
            if call.writes() && member.access & FINAL != 0 && !field::read_only(member, classes) {
                layout.accessible(&mut code);
                require_true(denied, &mut code);
            }
            if call == Call::Construct {
                code.push(W::RefNull(NULL_REF));
            }
            code.extend((1..count).map(W::LocalGet));
            code.extend([W::Call(adapter), W::Return, W::End]);
        }
    }
    code.extend([W::Unreachable, W::End]);
    Body::new([ValType::I32], code)
}

fn accessible(layout: Layout, access: Access, code: &mut Vec<W<'static>>) {
    if matches!(access, Access::Allowed) {
        code.push(W::I32Const(1));
        return;
    }
    layout.accessible(code);
    if let Access::Receiver(receiver) = access {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(receiver)),
            W::I32Or,
        ]);
    }
}
