//! Signature transformations over the original runtime class mirrors.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{classes::OBJECT, reflection::CLASS_ID};

use super::{
    BUILTIN, Builtin, Linker, PARAMETERS, PAYLOAD, PRIMITIVES, Primitive, RETURN, WRAPPERS, load,
};

const ORIGINAL: u32 = 1;
const RESULT: u32 = 2;
const COUNT: u32 = 3;
const INDEX: u32 = 4;
const COMPONENT: u32 = 5;
const ID: u32 = 6;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Rewrite {
    Erase,
    Generic,
    Wrap,
    Unwrap,
}

impl Rewrite {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load("[Ljava/lang/Class;")?;
        if matches!(self, Self::Generic) {
            let generic = MethodRef {
                class: BUILTIN.name().into(),
                name: "genericMethodType".into(),
                descriptor: "(I)Ljava/lang/invoke/MethodType;".into(),
            };
            load(class, PARAMETERS, code);
            code.extend([
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::ArrayLen,
                W::Call(linker.call(class, &generic, false)?),
            ]);
            return Ok(Vec::new());
        }
        let flag = match self {
            Self::Wrap => Some(PRIMITIVES),
            Self::Unwrap => Some(WRAPPERS),
            _ => None,
        };
        if let Some(flag) = flag {
            load(class, flag, code);
            code.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
            ]);
        }
        load(class, RETURN, code);
        code.push(W::LocalSet(COMPONENT));
        self.component(true, linker, code);
        load(class, PARAMETERS, code);
        code.extend([
            W::LocalTee(ORIGINAL),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::ArrayLen,
            W::LocalTee(COUNT),
            W::ArrayNewDefault(array),
            W::LocalSet(RESULT),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(COUNT),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(ORIGINAL),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::LocalSet(COMPONENT),
            W::LocalGet(RESULT),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(INDEX),
        ]);
        self.component(false, linker, code);
        code.extend([
            W::ArraySet(array),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(RESULT),
            W::Call(linker.create_method_type()),
        ]);
        Ok(vec![
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            ValType::I32,
        ])
    }

    fn component<R: Read + Seek>(
        self,
        returns: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let mirror = linker.classes.load_builtin(Builtin::Class);
        code.extend([
            W::LocalGet(COMPONENT),
            W::RefCastNonNull(HeapType::Concrete(mirror)),
            W::StructGet {
                struct_type_index: mirror,
                field_index: CLASS_ID,
            },
        ]);
        if matches!(self, Self::Erase) {
            code.extend([
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(COMPONENT),
                W::Else,
                W::Call(linker.class_mirror(OBJECT).1),
                W::End,
            ]);
            return;
        }
        let wrap = matches!(self, Self::Wrap);
        code.extend([W::LocalSet(ID), W::Block(BlockType::Result(PAYLOAD))]);
        for primitive in Primitive::VALUES
            .into_iter()
            .chain(returns.then_some(Primitive::Void))
        {
            let wrapper = linker.classes.load_builtin(Builtin::Wrapper(primitive));
            let (from, to) = if wrap {
                (primitive.mirror_id(), linker.class_mirror(wrapper).1)
            } else {
                (wrapper as i32, linker.primitive_mirror(primitive).1)
            };
            code.extend([
                W::LocalGet(ID),
                W::I32Const(from),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::Call(to),
                W::Br(1),
                W::End,
            ]);
        }
        code.extend([W::LocalGet(COMPONENT), W::End]);
    }
}
