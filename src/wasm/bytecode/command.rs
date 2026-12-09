use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::Import;

use super::{
    Body, Signature,
    exceptions::{self, PAYLOAD},
    link::Linker,
    stack_trace,
};

pub(super) const MAIN_DESCRIPTOR: &str = "([Ljava/lang/String;)V";

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) struct Launch {
    pub args: bool,
    pub main: u32,
    pub initialize: u32,
    pub receiver: Option<(u32, u32)>,
}

pub(super) fn signature() -> Signature {
    Signature {
        params: Vec::new(),
        result: None,
    }
}

pub(super) fn emit<R: Read + Seek>(
    launch: Launch,
    status: u32,
    linker: &mut Linker<R>,
) -> Result<Body> {
    linker.catch_type(None)?;
    let mut code = Vec::new();
    exceptions::open_catch(&mut code);
    code.push(W::Call(launch.initialize));
    if let Some((class, constructor)) = launch.receiver {
        code.extend([
            W::StructNewDefault(class),
            W::LocalTee(0),
            W::Call(constructor),
            W::LocalGet(0),
        ]);
    }
    let mut locals = if launch.args {
        command_arguments(linker, &mut code)?;
        vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]
    } else {
        launch.receiver.iter().map(|_| PAYLOAD).collect()
    };
    code.extend([W::Call(launch.main), W::Return]);
    exceptions::close_catch(&mut code);
    let exception = locals.len() as u32;
    locals.push(PAYLOAD);
    code.push(W::LocalSet(exception));
    stack_trace::uncaught(exception, linker, &mut code)?;
    code.extend([W::I32Const(1), W::GlobalSet(status), W::End]);
    Ok(Body::new(locals, code))
}

fn command_arguments<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let array = linker.classes.load("[Ljava/lang/String;")?;
    let chars = linker.classes.load("[C")?;
    let (args, text, count, index) = (1, 2, 3, 4);
    code.extend([
        W::Call(linker.import(Import::ArgumentCount)),
        W::LocalTee(count),
        W::ArrayNewDefault(array),
        W::LocalSet(args),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(index),
        W::LocalGet(index),
        W::Call(linker.import(Import::ArgumentLength)),
        W::ArrayNewDefault(chars),
        W::LocalTee(text),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(linker.import(Import::ReadArgument)),
        W::LocalGet(args),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(index),
        W::LocalGet(text),
        W::StructNew(string),
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(args),
    ]);
    Ok(())
}
