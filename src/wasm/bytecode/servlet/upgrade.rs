//! Guest protocol upgrade handlers and WebConnection objects.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use super::{Class, asynchronous, emit};
use crate::wasm::{
    archive_runtime::{self as abi, Import},
    bytecode::{
        Body, Signature, Value,
        classes::OBJECT,
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
};

pub(super) const INIT: &str = "(Ljakarta/servlet/http/WebConnection;)V";
pub(super) const UPGRADE: &str = "(Ljava/lang/Class;)Ljakarta/servlet/http/HttpUpgradeHandler;";
pub(super) const INPUT: &str = "()Ljakarta/servlet/ServletInputStream;";
pub(super) const OUTPUT: &str = "()Ljakarta/servlet/ServletOutputStream;";

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Start,
    Close,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let registration = linker.import(Import::ServletUpgrade);
        let locals: &[wasm_encoder::ValType] = match self {
            Self::Start => {
                code.extend(emit::get(class, 0, 0));
                code.extend([
                    W::I32Const(abi::UPGRADE_CHECK),
                    W::RefNull(NULL_REF),
                    W::Call(registration),
                ]);
                require(linker, &mut code);
                asynchronous::create_component(Class::UpgradeHandler, false, linker, &mut code)?;
                code.push(W::LocalSet(2));
                code.extend(emit::get(class, 0, 0));
                code.extend([
                    W::I32Const(abi::UPGRADE_REGISTER),
                    W::LocalGet(2),
                    W::Call(registration),
                ]);
                require(linker, &mut code);
                code.push(W::LocalGet(2));
                &[PAYLOAD; 2]
            }
            Self::Close => {
                code.extend(emit::get(class, 0, 0));
                code.extend([
                    W::I32Const(abi::UPGRADE_CLOSE),
                    W::RefNull(NULL_REF),
                    W::Call(registration),
                ]);
                require(linker, &mut code);
                &[]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals.iter().copied(), code))
    }
}

fn require<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IOException),
    ));
    code.push(W::End);
}

pub(super) struct Plan {
    connection: u32,
    input: u32,
    output: u32,
    init: u32,
    destroy: u32,
}

impl Plan {
    pub(super) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            connection: linker.builtin_instance(Builtin::Servlet(Class::WebConnectionImpl)),
            input: linker.builtin_instance(Builtin::Servlet(Class::InputImpl)),
            output: linker.builtin_instance(Builtin::Servlet(Class::OutputImpl)),
            init: emit::virtual_method(OBJECT, Class::UpgradeHandler, "init", INIT, linker)?,
            destroy: emit::virtual_method(OBJECT, Class::UpgradeHandler, "destroy", "()V", linker)?,
        })
    }

    pub(super) fn emit(&self, init: bool) -> (Signature, Body) {
        let handler = Value::Ref(OBJECT);
        let (params, mut code) = if init {
            (
                vec![Value::Long, handler],
                vec![
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::LocalGet(0),
                    W::StructNew(self.input),
                    W::LocalGet(0),
                    W::StructNew(self.output),
                    W::StructNew(self.connection),
                    W::Call(self.init),
                ],
            )
        } else {
            (vec![handler], vec![W::LocalGet(0), W::Call(self.destroy)])
        };
        code.push(W::End);
        (
            Signature {
                params,
                result: None,
            },
            Body::new([], code),
        )
    }
}
