//! BeanManager.createBean builds a standalone contextual object. It is
//! visible to its factory but does not join the deployment's discovery set.
use super::*;
use crate::wasm::bytecode::exceptions;
use spi::{Class as S, call};

const ATTRIBUTES: u32 = 0;
const CLASS: u32 = 1;
const PRODUCER: u32 = 2;
const CLASS_BEAN: u32 = 3;

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match name {
        "createBean" => {
            for arg in 1..=3 {
                nonnull(arg, l, c);
            }
            const BEAN: u32 = 4;
            let class_bean = descriptor.contains("InjectionTargetFactory;");
            let ty = l.builtin_instance(B(CreatedBean));
            let factory = if class_bean {
                call(S::InjectionTargetFactory, "createInjectionTarget", l)?
            } else {
                call(S::ProducerFactory, "createProducer", l)?
            };
            // Give the factory the same Bean instance that callers will
            // receive. Its attributes must already be available at this point.
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                NIL,
                W::I32Const(i32::from(class_bean)),
                W::StructNew(ty),
                W::LocalTee(BEAN),
                cast(ty),
                W::LocalGet(3),
                W::LocalGet(BEAN),
                factory,
                W::StructSet {
                    struct_type_index: ty,
                    field_index: PRODUCER,
                },
                W::LocalGet(BEAN),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "getBeanClass" => field(id, CLASS, 0, c),
        "getInjectionPoints" => {
            field(id, PRODUCER, 0, c);
            c.push(call(S::Producer, name, l)?);
        }
        "create" => {
            const INSTANCE: u32 = 2;
            field(id, PRODUCER, 0, c);
            c.extend([
                W::LocalGet(1),
                call(S::Producer, "produce", l)?,
                W::LocalSet(INSTANCE),
            ]);
            field(id, CLASS_BEAN, 0, c);
            c.push(W::If(E));
            field(id, PRODUCER, 0, c);
            c.extend([
                W::LocalGet(INSTANCE),
                W::LocalGet(1),
                call(S::InjectionTarget, "inject", l)?,
            ]);
            field(id, PRODUCER, 0, c);
            c.extend([
                W::LocalGet(INSTANCE),
                call(S::InjectionTarget, "postConstruct", l)?,
                W::End,
                W::LocalGet(INSTANCE),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "destroy" => {
            const FAILURE: u32 = 3;
            // Release the caller's context even when a callback fails.
            c.push(W::Block(E));
            exceptions::open_catch(c);
            field(id, CLASS_BEAN, 0, c);
            c.push(W::If(E));
            field(id, PRODUCER, 0, c);
            c.extend([
                W::LocalGet(1),
                call(S::InjectionTarget, "preDestroy", l)?,
                W::End,
            ]);
            field(id, PRODUCER, 0, c);
            c.extend([W::LocalGet(1), call(S::Producer, "dispose", l)?, W::Br(2)]);
            exceptions::close_catch(c);
            c.extend([
                W::LocalSet(FAILURE),
                W::End,
                W::LocalGet(2),
                W::Call(virtual_call(B(CreationalContext), "release", "()V", l)?),
                W::LocalGet(FAILURE),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(FAILURE),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
            return Ok(vec![PAYLOAD]);
        }
        _ => {
            field(id, ATTRIBUTES, 0, c);
            c.push(call(S::BeanAttributes, name, l)?);
        }
    }
    Ok(vec![])
}
