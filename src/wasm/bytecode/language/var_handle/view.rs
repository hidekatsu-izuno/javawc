//! Byte-array and ByteBuffer views use absolute byte offsets in the handle's order.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct View {
    pub class: u32,
    pub receiver: u32,
    pub buffer: Option<nio::Layout>,
}

impl View {
    pub fn both<R: Read + Seek>(linker: &mut Linker<R>) -> Result<[Self; 2]> {
        Ok([
            Self {
                class: linker.classes.load_builtin(VIEW),
                receiver: linker.classes.load("[B")?,
                buffer: None,
            },
            Self {
                class: linker.classes.load_builtin(BUFFER_VIEW),
                receiver: linker.classes.load_builtin(BUFFER),
                buffer: Some(nio::Layout::load(linker)?),
            },
        ])
    }
}

#[derive(Clone, Copy)]
pub(super) struct ViewAccess {
    pub view: View,
    pub input: u32,
    pub index: u32,
    pub little: u32,
    pub width: i32,
}

impl ViewAccess {
    pub fn prepare<R: Read + Seek>(
        self,
        write: bool,
        ordered: bool,
        text: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let Self {
            view,
            input,
            index,
            little,
            width,
        } = self;
        nonnull(input, linker, code);
        if let Some(layout) = view.buffer {
            if ordered && linker.classes.target_release() >= 25 {
                layout.flag(input, nio::DIRECT, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalStateException),
                    W::Call(concat::word(
                        "Atomic access not supported for heap buffer",
                        linker,
                    )),
                    code,
                );
                code.push(W::End);
            }
            if write {
                layout.require_writable(input, linker, code);
            }
        }
        bounds(view, [input, index, little], width, text, linker, code);
        if ordered {
            // Alignment includes the slice offset. Diagnostics use the supplied index.
            if let Some(layout) = view.buffer {
                layout.address(input, index, code);
            } else {
                code.push(W::LocalGet(index));
            }
            aligned(index, width, text, input, linker, code);
        }
        if let Some(layout) = view.buffer {
            layout.address(input, index, code);
            code.push(W::LocalSet(index));
            layout.backing(input, code);
            code.push(W::LocalSet(input));
        }
        field(view.class, LITTLE, 0, code);
        code.push(W::LocalSet(little));
    }

    pub fn bits<R: Read + Seek>(
        self,
        value: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let Self {
            view,
            input,
            index,
            little,
            width,
        } = self;
        // Local 1 still holds the ByteBuffer. The input scratch local now holds
        // its backing array or mapped storage, shared by duplicates and slices.
        let array = if let Some(layout) = view.buffer {
            nio::mapping::test(layout, 1, code);
            code.push(W::If(if value.is_some() {
                BlockType::Empty
            } else {
                BlockType::Result(ValType::I64)
            }));
            nio::mapping::bits(
                layout,
                1,
                |code| code.push(W::LocalGet(index)),
                width,
                W::LocalGet(little),
                [value.map_or(W::I64Const(0), W::LocalGet)],
                value.is_some(),
                linker,
                code,
            );
            code.push(W::Else);
            layout.array
        } else {
            view.receiver
        };
        primitive::packed_access(array, input, index, little, value, width, code);
        if view.buffer.is_some() {
            code.push(W::End);
        }
    }
}
