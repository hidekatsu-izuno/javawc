//! Serialization primitive block data over a guest OutputStream.

use super::*;

pub(super) const TARGET: u32 = 0;
const BUFFER: u32 = 1;
const POSITION: u32 = 2;
pub(super) const MODE: u32 = 3;
pub(super) const CAPACITY: i32 = 1024;

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Byte,
    Range,
    Drain,
}

impl Method {
    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        match (name, descriptor) {
            ("write", INT) => Some(Self::Byte),
            ("write", RANGE) => Some(Self::Range),
            ("drain", VOID) => Some(Self::Drain),
            _ => None,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Byte => byte(class, linker, &mut code)?,
            Self::Range => range(class, linker, &mut code)?,
            Self::Drain => drain(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn byte<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    field(class, MODE, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    target_byte(class, [W::LocalGet(1)], linker, code)?;
    code.extend([W::Return, W::End]);
    position(class, 2, linker, code)?;
    field(class, BUFFER, 0, code);
    code.extend([
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(1),
        W::ArraySet(bytes),
    ]);
    put(
        class,
        POSITION,
        0,
        [W::LocalGet(2), W::I32Const(1), W::I32Add],
        code,
    );
    Ok(vec![ValType::I32])
}

fn range<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (available, count, pos) = (4, 5, 6);
    let bytes = linker.classes.load("[B")?;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(available),
    ]);
    if linker.classes.target_release() == 8 {
        code.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(3),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::LocalGet(2),
            W::LocalGet(available),
            W::LocalGet(3),
            W::I32Sub,
            W::I32GtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IndexOutOfBoundsException),
        ));
        code.push(W::End);
    } else {
        let check = linker.call(
            class,
            &MethodRef {
                class: Builtin::Objects.name().into(),
                name: "checkFromIndexSize".into(),
                descriptor: "(III)I".into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(available),
            W::Call(check),
            W::Drop,
        ]);
    }
    field(class, MODE, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(OUTPUT, "write", RANGE, linker)?),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    position(class, pos, linker, code)?;
    code.extend([
        W::I32Const(CAPACITY),
        W::LocalGet(pos),
        W::I32Sub,
        W::LocalSet(available),
        W::LocalGet(3),
        W::LocalGet(available),
        W::LocalGet(3),
        W::LocalGet(available),
        W::I32LtU,
        W::Select,
        W::LocalSet(count),
    ]);
    field(class, BUFFER, 0, code);
    code.extend([
        cast(bytes),
        W::LocalGet(pos),
        W::LocalGet(1),
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(count),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
    ]);
    put(
        class,
        POSITION,
        0,
        [W::LocalGet(pos), W::LocalGet(count), W::I32Add],
        code,
    );
    code.extend([
        W::LocalGet(2),
        W::LocalGet(count),
        W::I32Add,
        W::LocalSet(2),
        W::LocalGet(3),
        W::LocalGet(count),
        W::I32Sub,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![ValType::I32; 3])
}

fn drain<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 1;
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalTee(COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(COUNT),
        W::I32Const(255),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    target_byte(class, [W::I32Const(0x77)], linker, code)?;
    target_byte(class, [W::LocalGet(COUNT)], linker, code)?;
    code.push(W::Else);
    target_byte(class, [W::I32Const(0x7a)], linker, code)?;
    for shift in [24, 16, 8, 0] {
        target_byte(
            class,
            [
                W::LocalGet(COUNT),
                W::I32Const(shift),
                W::I32ShrU,
                W::I32Const(255),
                W::I32And,
            ],
            linker,
            code,
        )?;
    }
    code.push(W::End);
    field(class, TARGET, 0, code);
    field(class, BUFFER, 0, code);
    code.extend([
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(virtual_call(OUTPUT, "write", RANGE, linker)?),
    ]);
    put(class, POSITION, 0, [W::I32Const(0)], code);
    Ok(vec![ValType::I32])
}

fn position<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalTee(local),
        W::I32Const(CAPACITY),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(block_call(class, "drain", VOID, linker)?),
        W::I32Const(0),
        W::LocalSet(local),
        W::End,
    ]);
    Ok(())
}

fn target_byte<R: Read + Seek>(
    class: u32,
    value: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, TARGET, 0, code);
    code.extend(value);
    code.push(W::Call(virtual_call(OUTPUT, "write", INT, linker)?));
    Ok(())
}
