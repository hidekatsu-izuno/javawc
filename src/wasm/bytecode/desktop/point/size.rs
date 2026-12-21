//! Integer sizes and margins shared by the browser and headless AWT.
use super::*;

pub(in crate::wasm::bytecode) const DIMENSION: Builtin = Builtin::Desktop(Dimension);
pub(in crate::wasm::bytecode) const INSETS: Builtin = Builtin::Desktop(Insets);

pub(in crate::wasm::bytecode) fn size_slot(owner: Builtin, name: &str) -> Option<u32> {
    match (owner, name) {
        (DIMENSION, "width") | (INSETS, "top") => Some(0),
        (DIMENSION, "height") | (INSETS, "left") => Some(1),
        (INSETS, "bottom") => Some(2),
        (INSETS, "right") => Some(3),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    CopyVirtual,
    Ceil,
    SetInsets,
    Equals,
    Hash,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let fields = if owner == Insets { 4 } else { 2 };
        match self {
            Self::CopyVirtual => {
                require_argument(
                    r#"invoke "java.awt.geom.Dimension2D.getWidth()""#,
                    "d",
                    linker,
                    code,
                );
                let base = Builtin::Desktop(Dimension2D);
                code.push(W::LocalGet(0));
                for name in ["getWidth", "getHeight"] {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(base, name, "()D", linker)?),
                    ]);
                }
                code.push(W::Call(virtual_call(base, "setSize", "(DD)V", linker)?));
            }
            Self::Ceil | Self::SetInsets => {
                for index in 0..fields {
                    code.extend([W::LocalGet(0), cast(class), W::LocalGet(index + 1)]);
                    if matches!(self, Self::Ceil) {
                        code.extend([W::F64Ceil, W::I32TruncSatF64S]);
                    }
                    set(class, index, code);
                }
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for index in 0..fields {
                    get(class, 0, index, code);
                    get(class, 1, index, code);
                    code.push(W::I32Eq);
                    if index != 0 {
                        code.push(W::I32And);
                    }
                }
            }
            Self::Hash => {
                // AWT pairs two integers with (x+y)*(x+y+1)/2 + x.
                // Keep Java's signed 32-bit overflow before the division.
                let pair = |x, y, code: &mut Vec<W<'static>>| {
                    get(class, 0, x, code);
                    get(class, 0, y, code);
                    triangular_sum(code);
                    get(class, 0, x, code);
                    code.push(W::I32Add);
                };
                if owner == Insets {
                    pair(1, 2, code);
                    pair(0, 3, code);
                    code.push(W::LocalTee(2));
                    triangular_sum(code);
                    code.extend([W::LocalGet(2), W::I32Add]);
                    return Ok(vec![ValType::I32; 2]);
                }
                pair(0, 1, code);
                return Ok(vec![ValType::I32]);
            }
        }
        Ok(Vec::new())
    }
}

fn triangular_sum(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Add,
        W::LocalTee(1),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Add,
        W::I32Mul,
        W::I32Const(2),
        W::I32DivS,
    ]);
}
