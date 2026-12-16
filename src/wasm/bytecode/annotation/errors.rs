use anyhow::Context;
use wasm_encoder::{BlockType, HeapType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    boxing::Primitive,
    concat,
    documents::{field, virtual_call},
    exceptions::{THROWABLE_FIELDS, throw_new},
};

use super::*;

const ERROR_FIELDS: u32 = THROWABLE_FIELDS.len() as u32;
const CLASS_ELEMENT: &str = "(Ljava/lang/Class;Ljava/lang/String;)V";

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    owner: Class,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let class = linker.classes.load_builtin(Builtin::Annotation(owner));
    let locals = match method {
        Method::EnumProxyConstructor => {
            save_fields(class, 0, &mut code);
            vec![]
        }
        Method::ProxyException(false) => {
            let exception = Builtin::Annotation(Class::EnumConstantMissing);
            let instance = linker.builtin_instance(exception);
            let init = constructor(class, exception, CLASS_ELEMENT, instance, linker)?;
            code.extend([W::StructNewDefault(instance), W::LocalTee(1)]);
            field(class, 0, 0, &mut code);
            field(class, 1, 0, &mut code);
            code.extend([W::Call(init), W::LocalGet(1)]);
            vec![PAYLOAD]
        }
        Method::EnumProxyText => {
            field(class, 1, 0, &mut code);
            code.push(W::LocalSet(1));
            concat::object_string(1, linker, &mut code)?;
            let suffix = concat::word(" /* Warning: constant not present! */", linker);
            code.extend([W::Call(suffix), W::Call(linker.concatenate_strings(2))]);
            vec![PAYLOAD]
        }
        Method::ExceptionConstructor => {
            exception_message(owner, linker, &mut code)?;
            let init = constructor(
                class,
                Builtin::RuntimeException,
                "(Ljava/lang/String;)V",
                class,
                linker,
            )?;
            code.extend([
                W::LocalSet(3),
                W::LocalGet(0),
                W::LocalGet(3),
                W::Call(init),
            ]);
            save_fields(class, ERROR_FIELDS, &mut code);
            vec![PAYLOAD]
        }
        Method::ExceptionField(index) => {
            field(class, ERROR_FIELDS + index, 0, &mut code);
            vec![]
        }
        Method::InvocationReturnType => {
            for primitive in Primitive::VALUES {
                let builtin = Builtin::Wrapper(primitive);
                let wrapper = linker.classes.load_builtin(builtin);
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.primitive_mirror(primitive).1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::Call(linker.class_mirror(wrapper).1),
                    W::Return,
                    W::End,
                ]);
            }
            code.push(W::LocalGet(0));
            vec![]
        }
        _ => unreachable!("annotation error method"),
    };
    code.push(W::End);
    Ok(Body::new(locals, code))
}

fn constructor<R: Read + Seek>(
    from: u32,
    class: Builtin,
    signature: &str,
    receiver: u32,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let owner = linker.classes.load_builtin(class);
    linker
        .construct(
            from,
            &MethodRef {
                class: class.name().into(),
                name: "<init>".into(),
                descriptor: signature.into(),
            },
            owner,
            receiver,
        )?
        .context("annotation exception constructor")
}

fn save_fields(class: u32, first: u32, code: &mut Vec<W<'static>>) {
    for offset in 0..2 {
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(class)),
            W::LocalGet(offset + 1),
            W::StructSet {
                struct_type_index: class,
                field_index: first + offset,
            },
        ]);
    }
}

fn exception_message<R: Read + Seek>(
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if owner == Class::TypeMismatch {
        code.push(W::Call(concat::word(
            "Incorrectly typed data found for annotation element ",
            linker,
        )));
        concat::object_string(1, linker, code)?;
        code.push(W::Call(concat::word(" (Found data of type ", linker)));
        concat::object_string(2, linker, code)?;
        code.push(W::Call(concat::word(")", linker)));
        code.push(W::Call(linker.concatenate_strings(5)));
    } else {
        let separator = if owner == Class::Incomplete {
            let npe = linker.exception(Builtin::NullPointerException);
            for arg in [1, 2] {
                code.extend([W::LocalGet(arg), W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend(throw_new(npe));
                code.push(W::End);
            }
            " missing element "
        } else {
            "."
        };
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Class,
                "getName",
                "()Ljava/lang/String;",
                linker,
            )?),
            W::Call(concat::word(separator, linker)),
        ]);
        concat::object_string(2, linker, code)?;
        code.push(W::Call(linker.concatenate_strings(3)));
    }
    Ok(())
}

pub(super) fn missing<R: Read + Seek>(
    proxy: u32,
    mirror: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let exception = Builtin::Annotation(Class::Incomplete);
    let instance = linker.builtin_instance(exception);
    let init = constructor(proxy, exception, CLASS_ELEMENT, instance, linker)?;
    code.extend([
        W::StructNewDefault(instance),
        W::LocalTee(1),
        W::Call(mirror),
        W::Call(concat::word(name, linker)),
        W::Call(init),
        W::LocalGet(1),
        W::Throw(crate::wasm::bytecode::exceptions::TAG),
    ]);
    Ok(())
}
