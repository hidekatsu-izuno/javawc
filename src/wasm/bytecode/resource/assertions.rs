use super::super::{documents::virtual_call, reflection::CLASS_ID};
use super::*;
use crate::wasm::archive_runtime::assertions as abi;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Update {
    Default,
    Class,
    Package,
    Clear,
}

impl Update {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let has_name = matches!(self, Self::Class | Self::Package);
        let chars = linker.classes.load("[C")?;
        let receiver = [W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))];
        code.extend_from_slice(&receiver);
        code.extend_from_slice(&receiver);
        code.push(state(class));
        if has_name {
            let string = linker.classes.load_builtin(Builtin::String);
            optional_chars(1, string, chars, code);
        } else {
            code.push(W::RefNull(HeapType::Concrete(chars)));
        }
        let operation = match self {
            Self::Default => abi::DEFAULT,
            Self::Class => abi::CLASS,
            Self::Package => abi::PACKAGE,
            Self::Clear => abi::CLEAR,
        };
        code.extend([
            W::I32Const(operation),
            match self {
                Self::Default => W::LocalGet(1),
                Self::Class | Self::Package => W::LocalGet(2),
                Self::Clear => W::I32Const(0),
            },
            W::Call(linker.import(Import::UpdateAssertionStatus)),
            W::StructSet {
                struct_type_index: class,
                field_index: ASSERTION_STATE,
            },
        ]);
        Ok(())
    }
}

pub(super) fn desired<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LOADER: u32 = 1;
    const NAME: u32 = 2;
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let string = linker.classes.load_builtin(Builtin::String);
    let chars = linker.classes.load("[C")?;
    let get_loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let field = |field_index| W::StructGet {
        struct_type_index: class,
        field_index,
    };
    let receiver = [W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))];
    code.extend_from_slice(&receiver);
    code.extend([
        field(CLASS_ID),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(get_loader),
        W::LocalTee(LOADER),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType::EXTERNREF))),
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::Else,
        W::LocalGet(LOADER),
        W::RefCastNonNull(HeapType::Concrete(loader)),
        state(loader),
        W::End,
    ]);
    code.extend_from_slice(&receiver);
    code.extend([field(2), W::LocalSet(NAME)]);
    code.extend(standard::text(NAME, string, chars));
    code.extend([
        W::LocalGet(LOADER),
        W::RefIsNull,
        W::Call(linker.import(Import::DesiredAssertionStatus)),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn state(class: u32) -> W<'static> {
    W::StructGet {
        struct_type_index: class,
        field_index: ASSERTION_STATE,
    }
}
