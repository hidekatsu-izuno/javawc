//! Reflection objects for proxy methods are shared within each generated proxy class.

use super::{
    BlockType, Body, Builtin, HeapType, Kind, Linker, PAYLOAD, Read, Result, Seek, Signature,
    Value, W, method_object_with_id,
};

pub(in crate::wasm::bytecode) struct Cache {
    array: u32,
    global: u32,
    method: u32,
}

impl Cache {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let array = linker.classes.load("[Ljava/lang/reflect/Method;")?;
        Ok(Self {
            array,
            global: linker.global(Value::Ref(array)),
            method: linker.builtin_instance(Builtin::Method),
        })
    }

    pub fn emit(self, slots: usize) -> (Signature, Body) {
        const SLOT: u32 = 0;
        const MEMBER: u32 = 1;
        const CACHE: u32 = 2;
        const METHOD: u32 = 3;

        let mut code = vec![
            W::GlobalGet(self.global),
            W::LocalTee(CACHE),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(slots as i32),
            W::ArrayNewDefault(self.array),
            W::LocalTee(CACHE),
            W::GlobalSet(self.global),
            W::End,
            W::LocalGet(CACHE),
            W::RefCastNonNull(HeapType::Concrete(self.array)),
            W::LocalGet(SLOT),
            W::ArrayGet(self.array),
            W::LocalTee(METHOD),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ];
        method_object_with_id(Kind::Method, self.method, W::LocalGet(MEMBER), &mut code);
        code.extend([
            W::LocalSet(METHOD),
            W::LocalGet(CACHE),
            W::RefCastNonNull(HeapType::Concrete(self.array)),
            W::LocalGet(SLOT),
            W::LocalGet(METHOD),
            W::ArraySet(self.array),
            W::End,
            W::LocalGet(METHOD),
            W::End,
        ]);
        (
            Signature {
                params: vec![Value::Int, Value::Int],
                result: Some(Value::Ref(self.method)),
            },
            Body::new([PAYLOAD, PAYLOAD], code),
        )
    }
}
