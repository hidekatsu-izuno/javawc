//! The JAXB linked exception is replaceable independently of Throwable's cause.
//! TypeConstraintException has the same fields but does not override getCause.
use super::{Class, Class::*, Op};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections,
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{Builtin, THROWABLE_FIELDS},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const CODE: u32 = THROWABLE_FIELDS.len() as u32;
const LINK: u32 = CODE + 1;
const STRING: &str = "()Ljava/lang/String;";
const GET_CAUSE: &str = "()Ljava/lang/Throwable;";
const MSG: &str = "(Ljava/lang/String;)V";
const MSG_CODE: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const CAUSE: &str = "(Ljava/lang/Throwable;)V";
const MSG_CAUSE: &str = "(Ljava/lang/String;Ljava/lang/Throwable;)V";
const FULL: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)V";
const PROPERTY: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const STREAM: &str = "(Ljava/io/PrintStream;)V";

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JAXBException | TypeConstraintException | MarshalException | UnmarshalException | ValidationException | PropertyException,
        "<init>", MSG | MSG_CODE | CAUSE | MSG_CAUSE | FULL) => Op::Error,
    (DataBindingException, "<init>", CAUSE | MSG_CAUSE) => Op::Error,
    (PropertyException, "<init>", PROPERTY) => Op::Error,
    (JAXBException | TypeConstraintException, "getErrorCode" | "toString", STRING) => Op::Error,
    (JAXBException | TypeConstraintException, "getLinkedException", GET_CAUSE) => Op::Error,
    (JAXBException | TypeConstraintException, "setLinkedException", CAUSE) => Op::Error,
    (JAXBException, "getCause", GET_CAUSE) => Op::Error,
    (JAXBException | TypeConstraintException, "printStackTrace", "()V" | STREAM) => Op::Error,
    (JAXBException, "printStackTrace", "(Ljava/io/PrintWriter;)V") => Op::Error,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Some(Builtin::Jaxb(ty)) = l.classes.builtin(class) else {
        unreachable!()
    };
    let desc = method.descriptor.as_str();
    let parent = match ty {
        DataBindingException | TypeConstraintException => Builtin::RuntimeException,
        JAXBException => Builtin::Exception,
        _ => Builtin::Jaxb(JAXBException),
    };
    let store = |index, value| {
        [
            W::LocalGet(0),
            cast(class),
            value,
            W::StructSet {
                struct_type_index: class,
                field_index: index,
            },
        ]
    };
    match method.name.as_str() {
        "<init>" if matches!(ty, JAXBException | TypeConstraintException) => {
            let (_, init) = collections::constructor(class, parent, MSG, l)?;
            let null = W::RefNull(NULL_REF);
            c.extend([
                W::LocalGet(0),
                if desc == CAUSE {
                    null.clone()
                } else {
                    W::LocalGet(1)
                },
                W::Call(init),
            ]);
            c.extend(store(
                CODE,
                if matches!(desc, MSG_CODE | FULL) {
                    W::LocalGet(2)
                } else {
                    null.clone()
                },
            ));
            c.extend(store(
                LINK,
                match desc {
                    CAUSE => W::LocalGet(1),
                    MSG_CAUSE => W::LocalGet(2),
                    FULL => W::LocalGet(3),
                    _ => null,
                },
            ));
        }
        "<init>" if desc == PROPERTY => {
            let (_, init) = collections::constructor(class, parent, MSG, l)?;
            nonnull(2, l, c);
            c.extend([
                W::LocalGet(0),
                W::Call(word("name: ", l)),
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(Ljava/lang/Object;)Ljava/lang/String;",
                    l,
                )?),
                W::Call(word(" value: ", l)),
                W::LocalGet(2),
                W::Call(virtual_call(Builtin::Object, "toString", STRING, l)?),
                W::Call(l.concatenate_strings(4)),
                W::Call(init),
            ]);
        }
        "<init>" => {
            let (_, init) = collections::constructor(class, parent, desc, l)?;
            let n = match desc {
                MSG | CAUSE => 1,
                FULL => 3,
                _ => 2,
            };
            c.extend((0..=n).map(W::LocalGet));
            c.push(W::Call(init));
        }
        "getErrorCode" => field(class, CODE, 0, c),
        "getLinkedException" | "getCause" => field(class, LINK, 0, c),
        "setLinkedException" => c.extend(store(LINK, W::LocalGet(1))),
        "printStackTrace" if ty == TypeConstraintException && desc == "()V" => {
            let (init, err) = l.standard_error();
            c.extend([
                W::LocalGet(0),
                W::Call(init),
                W::GlobalGet(err),
                W::Call(virtual_call(
                    Builtin::Jaxb(ty),
                    "printStackTrace",
                    STREAM,
                    l,
                )?),
            ]);
        }
        "toString" | "printStackTrace" => {
            let target = MethodRef {
                class: parent.name().into(),
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
            };
            let base = l.special_call(class, &target, false)?.0;
            if method.name == "toString" {
                field(class, LINK, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(base),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::Call(base),
                    W::Call(word("\n - with linked exception:\n[", l)),
                ]);
                field(class, LINK, 0, c);
                c.extend([
                    W::Call(virtual_call(Builtin::Throwable, "toString", STRING, l)?),
                    W::Call(word("]", l)),
                    W::Call(l.concatenate_strings(4)),
                ]);
            } else {
                if ty == TypeConstraintException {
                    field(class, LINK, 0, c);
                    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    field(class, LINK, 0, c);
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Throwable,
                            "printStackTrace",
                            STREAM,
                            l,
                        )?),
                        W::LocalGet(1),
                        W::Call(word("--------------- linked to ------------------", l)),
                        W::Call(virtual_call(Builtin::PrintStream, "println", MSG, l)?),
                        W::End,
                    ]);
                }
                c.push(W::LocalGet(0));
                if desc != "()V" {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(base));
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
