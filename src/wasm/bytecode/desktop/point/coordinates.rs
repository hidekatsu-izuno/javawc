//! IEEE floating-point coordinates for the two Point2D value classes.

use super::*;

pub(in crate::wasm::bytecode) const FLOAT: Builtin = Builtin::Desktop(Point2DFloat);
pub(in crate::wasm::bytecode) const DOUBLE: Builtin = Builtin::Desktop(Point2DDouble);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Empty,
    Set { narrow: bool },
    Get(u32),
    Display,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Builtin,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let single = owner == FLOAT;
        match self {
            Self::Empty => {}
            Self::Set { narrow } => {
                for field in [0, 1] {
                    code.extend([W::LocalGet(0), cast(class), W::LocalGet(field + 1)]);
                    if narrow {
                        code.push(W::F32DemoteF64);
                    }
                    set(class, field, code);
                }
            }
            Self::Get(field) => {
                get(class, 0, field, code);
                if single {
                    code.push(W::F64PromoteF32);
                }
            }
            Self::Display => {
                let (prefix, descriptor) = if single {
                    ("Point2D.Float[", "(F)Ljava/lang/String;")
                } else {
                    ("Point2D.Double[", "(D)Ljava/lang/String;")
                };
                let number = static_call(class, Builtin::String, "valueOf", descriptor, linker)?;
                for (field, separator) in [(0, prefix), (1, ", ")] {
                    code.push(literal(separator, linker));
                    get(class, 0, field, code);
                    code.push(W::Call(number));
                }
                code.extend([literal("]", linker), W::Call(linker.concatenate_strings(5))]);
            }
        }
        Ok(())
    }
}
